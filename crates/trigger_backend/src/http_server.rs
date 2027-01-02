use std::io::Read;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Deserialize;
use serde_json::json;
use tiny_http::{Header, Method, Request, Response, Server, StatusCode};
use trigger_core::{MatchResultReport, ServerPoolStatus, constant_time_eq};

use crate::allocator::WarmPoolAllocator;
use crate::auth::LocalAuthProvider;
use crate::config::{BackendConfig, MAX_HTTP_BODY_BYTES, MAX_HTTP_HEADERS_BYTES};
use crate::matchmaker::MatchmakerService;
use crate::rate_limit::{IpRateLimiter, resolve_client_ip};
use crate::sqlite_store::SqliteStore;
use crate::traits::{
    AllocError, AuthError, AuthProvider, LoginRequest, MatchResultReportDto,
    PlayerProfileStatsDto, PublicServerInfoDto, RecordResultOutcome, RegisterRequest,
    ServerAllocator, ServerHeartbeatRequest, ServerRegisterRequest, StatsStore, StoreError,
};

pub fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

pub struct BackendApp {
    pub config: BackendConfig,
    pub store: Arc<SqliteStore>,
    pub auth: Arc<LocalAuthProvider<SqliteStore>>,
    pub allocator: Arc<WarmPoolAllocator<SqliteStore>>,
    pub matchmaker: Arc<MatchmakerService<SqliteStore>>,
    pub rate_limiter: Arc<IpRateLimiter>,
    pub log_requests: bool,
}

impl BackendApp {
    pub fn open(config: BackendConfig) -> Result<Arc<Self>, String> {
        config.validate()?;
        let store = if config.db_path == ":memory:" {
            Arc::new(SqliteStore::open_in_memory().map_err(|e| e.to_string())?)
        } else {
            Arc::new(SqliteStore::open(&config.db_path).map_err(|e| e.to_string())?)
        };
        let auth = Arc::new(LocalAuthProvider::new(
            Arc::clone(&store),
            config.jwt_secret.as_bytes().to_vec(),
            config.max_argon2_concurrency,
        ));
        let allocator = Arc::new(WarmPoolAllocator::new(
            Arc::clone(&store),
            config.is_loopback_bind(),
            config.server_heartbeat_timeout_sec,
        ));
        let matchmaker = Arc::new(MatchmakerService::new(
            Arc::clone(&allocator),
            Arc::clone(&store),
            config.ticket_secret.as_bytes().to_vec(),
            config.mm_min_players,
            config.mm_fill_wait_sec,
            config.queue_poll_ttl_sec,
            config.pending_timeout_sec,
            config.reserved_timeout_sec,
            config.ticket_ttl_sec,
        ));
        let rate_limiter = Arc::new(IpRateLimiter::new(config.auth_rate_limit_per_min, 60));

        Ok(Arc::new(Self {
            config,
            store,
            auth,
            allocator,
            matchmaker,
            rate_limiter,
            log_requests: true,
        }))
    }

    pub fn handle_request(&self, req: &mut Request, now_unix: u64) -> (u16, String) {
        // 1. Enforce strict header size cap (8 KiB) and reject Transfer-Encoding (request smuggling protection).
        let mut header_bytes = 0usize;
        for h in req.headers() {
            let name = h.field.as_str().as_str();
            let val = h.value.as_str();
            header_bytes = header_bytes.saturating_add(name.len() + val.len() + 4);
            if name.eq_ignore_ascii_case("transfer-encoding") {
                return (
                    400,
                    json_error("Transfer-Encoding is not supported; send explicit Content-Length."),
                );
            }
        }
        if header_bytes > MAX_HTTP_HEADERS_BYTES {
            return (431, json_error("Request headers exceed 8 KiB limit."));
        }

        let tcp_peer_ip: Option<IpAddr> = req.remote_addr().map(|a| a.ip());
        let xff = get_header(req, "x-forwarded-for");
        let client_ip = resolve_client_ip(tcp_peer_ip, xff.as_deref(), &self.config.trusted_proxies);

        let method = req.method().clone();
        let raw_url = req.url().to_string();
        let path = raw_url.split('?').next().unwrap_or(&raw_url);

        let (status, body) = self.dispatch(&method, path, &client_ip, req, now_unix);

        if self.log_requests {
            println!(
                "{}",
                json!({
                    "event": "http_request",
                    "method": method.as_str(),
                    "path": path,
                    "status": status,
                    "ip": client_ip,
                    "ts": now_unix,
                })
            );
        }

        (status, body)
    }

    fn dispatch(
        &self,
        method: &Method,
        path: &str,
        client_ip: &str,
        req: &mut Request,
        now_unix: u64,
    ) -> (u16, String) {
        match (method, path) {
            (Method::Get, "/healthz") => (200, json!({ "ok": true }).to_string()),
            (Method::Get, "/readyz") => match self.store.ping() {
                Ok(()) => (200, json!({ "ready": true }).to_string()),
                Err(e) => (
                    503,
                    json!({ "ready": false, "error": e.to_string() }).to_string(),
                ),
            },

            (Method::Post, "/api/v1/auth/register") => {
                if !self.rate_limiter.check_and_record(client_ip, now_unix) {
                    return (429, json_error("Too many auth requests; try again later."));
                }
                let body: RegisterRequest = match read_json_body(req) {
                    Ok(v) => v,
                    Err((code, msg)) => return (code, json_error(&msg)),
                };
                match self.auth.register(body, now_unix) {
                    Ok(session) => ok_json(&session),
                    Err(e) => auth_err_response(e),
                }
            }

            (Method::Post, "/api/v1/auth/login") => {
                if !self.rate_limiter.check_and_record(client_ip, now_unix) {
                    return (429, json_error("Too many auth requests; try again later."));
                }
                let body: LoginRequest = match read_json_body(req) {
                    Ok(v) => v,
                    Err((code, msg)) => return (code, json_error(&msg)),
                };
                match self.auth.login(body, now_unix) {
                    Ok(session) => ok_json(&session),
                    Err(e) => auth_err_response(e),
                }
            }

            (Method::Post, "/api/v1/auth/refresh") => {
                if !self.rate_limiter.check_and_record(client_ip, now_unix) {
                    return (429, json_error("Too many auth requests; try again later."));
                }
                let body: RefreshBody = match read_json_body(req) {
                    Ok(v) => v,
                    Err((code, msg)) => return (code, json_error(&msg)),
                };
                match self.auth.refresh(&body.refresh_token, now_unix) {
                    Ok(session) => ok_json(&session),
                    Err(e) => auth_err_response(e),
                }
            }

            (Method::Post, "/api/v1/auth/logout") => {
                let claims = match self.require_bearer(req, now_unix) {
                    Ok(c) => c,
                    Err(resp) => return resp,
                };
                let body: LogoutBody = match read_optional_json_body(req) {
                    Ok(v) => v,
                    Err((code, msg)) => return (code, json_error(&msg)),
                };
                match self.auth.logout(
                    &claims.sub,
                    body.refresh_token.as_deref(),
                    body.all_sessions,
                ) {
                    Ok(()) => (200, json!({ "ok": true }).to_string()),
                    Err(e) => auth_err_response(e),
                }
            }

            (Method::Post, "/api/v1/auth/guest") => {
                if !self.rate_limiter.check_and_record(client_ip, now_unix) {
                    return (429, json_error("Too many auth requests; try again later."));
                }
                let body: GuestBody = match read_optional_json_body(req) {
                    Ok(v) => v,
                    Err((code, msg)) => return (code, json_error(&msg)),
                };
                match self
                    .auth
                    .create_guest(body.display_name.as_deref(), now_unix)
                {
                    Ok(session) => ok_json(&session),
                    Err(e) => auth_err_response(e),
                }
            }

            (Method::Post, "/api/v1/auth/guest/refresh") => {
                if !self.rate_limiter.check_and_record(client_ip, now_unix) {
                    return (429, json_error("Too many auth requests; try again later."));
                }
                let body: RefreshBody = match read_json_body(req) {
                    Ok(v) => v,
                    Err((code, msg)) => return (code, json_error(&msg)),
                };
                match self.auth.refresh_guest(&body.refresh_token, now_unix) {
                    Ok(session) => ok_json(&session),
                    Err(e) => auth_err_response(e),
                }
            }

            (Method::Get, "/api/v1/profile/me") => {
                let claims = match self.require_bearer(req, now_unix) {
                    Ok(c) => c,
                    Err(resp) => return resp,
                };
                if claims.is_guest {
                    let dto = PlayerProfileStatsDto {
                        account_id: claims.sub,
                        username: claims.username,
                        display_name: claims.display_name,
                        is_guest: true,
                        wins: 0,
                        losses: 0,
                        abandons: 0,
                        kills: 0,
                        deaths: 0,
                        matches_played: 0,
                        recent_matches: Vec::new(),
                    };
                    return ok_json(&dto);
                }
                match self.store.get_profile_stats(&claims.sub, 10) {
                    Ok(Some(stats)) => ok_json(&PlayerProfileStatsDto::from(stats)),
                    Ok(None) => (404, json_error("Account not found.")),
                    Err(e) => (500, json_error(&e.to_string())),
                }
            }

            (Method::Post, "/api/v1/matchmaking/queue") => {
                let claims = match self.require_bearer(req, now_unix) {
                    Ok(c) => c,
                    Err(resp) => return resp,
                };
                let body: QueueJoinBody = match read_json_body(req) {
                    Ok(v) => v,
                    Err((code, msg)) => return (code, json_error(&msg)),
                };
                match self.matchmaker.enqueue(
                    &claims,
                    body.mode_id,
                    &body.region,
                    body.protocol_version,
                    &body.weapon_content_hash_hex,
                    now_unix,
                ) {
                    Ok(status) => ok_json(&status),
                    Err(e) => alloc_err_response(e),
                }
            }

            (Method::Get, "/api/v1/matchmaking/status") => {
                let claims = match self.require_bearer(req, now_unix) {
                    Ok(c) => c,
                    Err(resp) => return resp,
                };
                match self.matchmaker.poll_status(&claims, now_unix) {
                    Ok(status) => ok_json(&status),
                    Err(e) => alloc_err_response(e),
                }
            }

            (Method::Delete, "/api/v1/matchmaking/queue") => {
                let claims = match self.require_bearer(req, now_unix) {
                    Ok(c) => c,
                    Err(resp) => return resp,
                };
                let removed = self.matchmaker.leave_queue(&claims.sub);
                (200, json!({ "ok": true, "removed": removed }).to_string())
            }

            (Method::Get, "/api/v1/servers") => {
                self.matchmaker.tick_housekeeping(now_unix);
                let servers: Vec<PublicServerInfoDto> = self
                    .allocator
                    .list_public_servers(now_unix)
                    .into_iter()
                    .map(PublicServerInfoDto::from)
                    .collect();
                (200, json!({ "servers": servers }).to_string())
            }

            (Method::Post, "/api/v1/servers/register") => {
                let Some(secret) = get_header(req, "x-trigger-server-secret") else {
                    return (401, json_error("Missing X-Trigger-Server-Secret header."));
                };
                if !constant_time_eq(secret.as_bytes(), self.config.server_secret.as_bytes()) {
                    return (403, json_error("Invalid X-Trigger-Server-Secret."));
                }
                let body: ServerRegisterRequest = match read_json_body(req) {
                    Ok(v) => v,
                    Err((code, msg)) => return (code, json_error(&msg)),
                };
                match self.allocator.register_server(body, client_ip, now_unix) {
                    Ok(resp) => ok_json(&resp),
                    Err(e) => alloc_err_response(e),
                }
            }

            (Method::Post, "/api/v1/servers/heartbeat") => {
                let server_id = match self.require_server_auth(req) {
                    Ok(id) => id,
                    Err(resp) => return resp,
                };
                let body: ServerHeartbeatRequest = match read_json_body(req) {
                    Ok(v) => v,
                    Err((code, msg)) => return (code, json_error(&msg)),
                };
                if body.server_id != server_id {
                    return (
                        403,
                        json_error("Heartbeat server_id does not match X-Trigger-Server-Id."),
                    );
                }
                let parsed_status = ServerPoolStatus::from_str_opt(&body.status);
                let active_mid = body.active_match_id.clone();

                match self.allocator.heartbeat(body, client_ip, now_unix) {
                    Ok((resp, confirmed)) => {
                        if let Some(conf) = confirmed {
                            self.matchmaker
                                .on_server_confirmed_reservation(conf, now_unix);
                        }
                        if let Some(st) = parsed_status {
                            self.matchmaker.on_server_heartbeat_status(
                                &server_id,
                                st,
                                active_mid.as_deref(),
                            );
                        }
                        ok_json(&resp)
                    }
                    Err(e) => alloc_err_response(e),
                }
            }

            _ => self.dispatch_dynamic(method, path, req, now_unix),
        }
    }

    fn dispatch_dynamic(
        &self,
        method: &Method,
        path: &str,
        req: &mut Request,
        now_unix: u64,
    ) -> (u16, String) {
        // POST /api/v1/servers/{server_id}/join
        if *method == Method::Post
            && let Some(rest) = path.strip_prefix("/api/v1/servers/")
            && let Some(server_id) = rest.strip_suffix("/join")
            && !server_id.is_empty()
            && !server_id.contains('/')
        {
            let claims = match self.require_bearer(req, now_unix) {
                Ok(c) => c,
                Err(resp) => return resp,
            };
            return match self
                .matchmaker
                .issue_lobby_ticket(server_id, &claims, now_unix)
            {
                Ok(resp) => ok_json(&resp),
                Err(e) => alloc_err_response(e),
            };
        }

        // POST /api/v1/matches/{match_id}/cancel
        if *method == Method::Post
            && let Some(rest) = path.strip_prefix("/api/v1/matches/")
            && let Some(match_id) = rest.strip_suffix("/cancel")
            && !match_id.is_empty()
            && !match_id.contains('/')
        {
            let server_id = match self.require_server_auth(req) {
                Ok(id) => id,
                Err(resp) => return resp,
            };
            let body: CancelMatchBody = match read_optional_json_body(req) {
                Ok(v) => v,
                Err((code, msg)) => return (code, json_error(&msg)),
            };
            return match self.matchmaker.cancel_match_no_show(
                match_id,
                &server_id,
                &body.present_accounts,
                now_unix,
            ) {
                Ok(()) => (200, json!({ "ok": true, "cancelled": true }).to_string()),
                Err(e) => alloc_err_response(e),
            };
        }

        // POST /api/v1/matches/{match_id}/result
        if *method == Method::Post
            && let Some(rest) = path.strip_prefix("/api/v1/matches/")
            && let Some(match_id) = rest.strip_suffix("/result")
            && !match_id.is_empty()
            && !match_id.contains('/')
        {
            let server_id = match self.require_server_auth(req) {
                Ok(id) => id,
                Err(resp) => return resp,
            };
            let dto: MatchResultReportDto = match read_json_body(req) {
                Ok(v) => v,
                Err((code, msg)) => return (code, json_error(&msg)),
            };
            if dto.match_id != match_id {
                return (
                    400,
                    json_error("Body match_id does not match URL match_id."),
                );
            }
            if dto.server_id != server_id {
                return (
                    403,
                    json_error("Body server_id does not match X-Trigger-Server-Id."),
                );
            }
            let report: MatchResultReport = match dto.try_into() {
                Ok(r) => r,
                Err(msg) => return (400, json_error(&msg)),
            };
            return match self.store.record_match_result(&report, now_unix) {
                Ok(RecordResultOutcome::Recorded) => {
                    self.matchmaker.on_match_finalized(match_id);
                    (200, json!({ "ok": true, "recorded": true }).to_string())
                }
                Ok(RecordResultOutcome::AlreadyRecorded) => {
                    self.matchmaker.on_match_finalized(match_id);
                    (200, json!({ "ok": true, "recorded": false, "duplicate": true }).to_string())
                }
                Err(StoreError::NotFound(m)) => (404, json_error(&m)),
                Err(StoreError::Forbidden(m)) => (403, json_error(&m)),
                Err(StoreError::Conflict(m)) => (409, json_error(&m)),
                Err(StoreError::InvalidInput(m)) => (400, json_error(&m)),
                Err(e) => (500, json_error(&e.to_string())),
            };
        }

        (404, json_error("Endpoint not found."))
    }

    fn require_bearer(
        &self,
        req: &Request,
        now_unix: u64,
    ) -> Result<crate::traits::JwtClaims, (u16, String)> {
        let Some(auth) = get_header(req, "authorization") else {
            return Err((401, json_error("Missing Authorization header.")));
        };
        let Some(token) = auth
            .strip_prefix("Bearer ")
            .or_else(|| auth.strip_prefix("bearer "))
        else {
            return Err((401, json_error("Expected Bearer token.")));
        };
        self.auth
            .verify_access_token(token, now_unix)
            .map_err(auth_err_response)
    }

    fn require_server_auth(&self, req: &Request) -> Result<String, (u16, String)> {
        let Some(server_id) = get_header(req, "x-trigger-server-id") else {
            return Err((401, json_error("Missing X-Trigger-Server-Id header.")));
        };
        let Some(server_token) = get_header(req, "x-trigger-server-token") else {
            return Err((401, json_error("Missing X-Trigger-Server-Token header.")));
        };
        if !self.allocator.authenticate_server(&server_id, &server_token) {
            return Err((401, json_error("Invalid server credentials.")));
        }
        Ok(server_id)
    }
}

/// Running multi-threaded `tiny_http` backend server handle supporting graceful shutdown & WAL checkpoint.
pub struct RunningBackend {
    addr: SocketAddr,
    app: Arc<BackendApp>,
    server: Arc<Server>,
    shutdown_flag: Arc<AtomicBool>,
    workers: Vec<JoinHandle<()>>,
}

impl RunningBackend {
    pub fn start(app: Arc<BackendApp>) -> Result<Self, String> {
        let server = Server::http(app.config.bind_addr)
            .map_err(|e| format!("Failed to bind {}: {e}", app.config.bind_addr))?;
        let addr = server
            .server_addr()
            .to_ip()
            .ok_or_else(|| "Bound server does not have a SocketAddr".to_string())?;
        let server = Arc::new(server);
        let shutdown_flag = Arc::new(AtomicBool::new(false));

        let mut workers = Vec::with_capacity(app.config.http_workers);
        for idx in 0..app.config.http_workers {
            let srv = Arc::clone(&server);
            let app_clone = Arc::clone(&app);
            let flag = Arc::clone(&shutdown_flag);
            let handle = thread::Builder::new()
                .name(format!("trigger-http-{idx}"))
                .spawn(move || {
                    while !flag.load(Ordering::Acquire) {
                        match srv.recv_timeout(std::time::Duration::from_millis(50)) {
                            Ok(Some(mut req)) => {
                                let (status, body) = app_clone.handle_request(&mut req, unix_now());
                                let content_type = Header::from_bytes(
                                    &b"Content-Type"[..],
                                    &b"application/json; charset=utf-8"[..],
                                )
                                .unwrap();
                                let conn_close =
                                    Header::from_bytes(&b"Connection"[..], &b"close"[..]).unwrap();
                                let resp = Response::from_string(body)
                                    .with_status_code(StatusCode(status))
                                    .with_header(content_type)
                                    .with_header(conn_close);
                                let _ = req.respond(resp);
                            }
                            Ok(None) => {}
                            Err(_) => break,
                        }
                    }
                })
                .map_err(|e| format!("failed to spawn http worker: {e}"))?;
            workers.push(handle);
        }

        Ok(Self {
            addr,
            app,
            server,
            shutdown_flag,
            workers,
        })
    }

    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    pub fn app(&self) -> &Arc<BackendApp> {
        &self.app
    }

    pub fn shutdown_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.shutdown_flag)
    }

    pub fn server_handle(&self) -> Arc<Server> {
        Arc::clone(&self.server)
    }

    pub fn shutdown(mut self) {
        self.stop_inner();
    }

    fn stop_inner(&mut self) {
        self.shutdown_flag.store(true, Ordering::Release);
        for _ in 0..self.workers.len().max(1) {
            self.server.unblock();
        }
        for w in self.workers.drain(..) {
            let _ = w.join();
        }
        let _ = self.app.store.checkpoint_wal();
    }
}

impl Drop for RunningBackend {
    fn drop(&mut self) {
        self.stop_inner();
    }
}

#[derive(Deserialize)]
struct RefreshBody {
    refresh_token: String,
}

#[derive(Default, Deserialize)]
struct LogoutBody {
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default)]
    all_sessions: bool,
}

#[derive(Default, Deserialize)]
struct GuestBody {
    #[serde(default)]
    display_name: Option<String>,
}

#[derive(Deserialize)]
struct QueueJoinBody {
    mode_id: u8,
    #[serde(default)]
    region: String,
    protocol_version: u16,
    weapon_content_hash_hex: String,
}

#[derive(Default, Deserialize)]
struct CancelMatchBody {
    #[serde(default)]
    present_accounts: Vec<String>,
}

fn get_header(req: &Request, name: &str) -> Option<String> {
    req.headers()
        .iter()
        .find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(name))
        .map(|h| h.value.as_str().trim().to_string())
}

fn read_bounded_body(req: &mut Request) -> Result<Vec<u8>, (u16, String)> {
    let mut buf = Vec::new();
    let mut limited = req.as_reader().take((MAX_HTTP_BODY_BYTES + 1) as u64);
    limited
        .read_to_end(&mut buf)
        .map_err(|e| (400, format!("Failed to read request body: {e}")))?;
    if buf.len() > MAX_HTTP_BODY_BYTES {
        return Err((
            413,
            format!("Request body exceeds {MAX_HTTP_BODY_BYTES} byte limit."),
        ));
    }
    Ok(buf)
}

fn read_json_body<T: for<'de> Deserialize<'de>>(req: &mut Request) -> Result<T, (u16, String)> {
    let bytes = read_bounded_body(req)?;
    serde_json::from_slice(&bytes).map_err(|e| (400, format!("Invalid JSON body: {e}")))
}

fn read_optional_json_body<T: Default + for<'de> Deserialize<'de>>(
    req: &mut Request,
) -> Result<T, (u16, String)> {
    let bytes = read_bounded_body(req)?;
    if bytes.iter().all(|b| b.is_ascii_whitespace()) {
        return Ok(T::default());
    }
    serde_json::from_slice(&bytes).map_err(|e| (400, format!("Invalid JSON body: {e}")))
}

fn ok_json<T: serde::Serialize>(val: &T) -> (u16, String) {
    match serde_json::to_string(val) {
        Ok(s) => (200, s),
        Err(e) => (500, json_error(&e.to_string())),
    }
}

fn json_error(msg: &str) -> String {
    json!({ "error": msg }).to_string()
}

fn auth_err_response(err: AuthError) -> (u16, String) {
    match err {
        AuthError::InvalidInput(m) => (400, json_error(&m)),
        AuthError::UsernameTaken => (409, json_error(&err.to_string())),
        AuthError::InvalidCredentials => (401, json_error(&err.to_string())),
        AuthError::Unauthorized(m) => (401, json_error(&m)),
        AuthError::Busy => (503, json_error(&err.to_string())),
        AuthError::Internal(m) => (500, json_error(&m)),
    }
}

fn alloc_err_response(err: AllocError) -> (u16, String) {
    match err {
        AllocError::InvalidInput(m) => (400, json_error(&m)),
        AllocError::Conflict(m) => (409, json_error(&m)),
        AllocError::Unauthorized(m) => (403, json_error(&m)),
        AllocError::NotFound(m) => (404, json_error(&m)),
        AllocError::Internal(m) => (500, json_error(&m)),
    }
}
