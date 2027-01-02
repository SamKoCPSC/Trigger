use godot::classes::http_client::Method as HttpMethod;
use godot::classes::Node;
use godot::prelude::*;
use serde_json::json;
use trigger_core::{PROTOCOL_VERSION, is_insecure_non_loopback_http};

use crate::backend_http::{
    DEFAULT_AUTH_CFG_PATH, HttpSlot, LobbyJoinTicketDto, MatchmakingStatusResponse,
    ProfileStatsResponse, ServerBrowserEntry, ServerListResponse, StoredAuthSession,
    extract_error_message,
};

const MATCHMAKING_POLL_INTERVAL_MS: u64 = 1_500;

#[derive(Debug, Clone)]
pub struct RejoinOffer {
    pub match_id: String,
    pub public_host: String,
    pub public_port: u16,
    pub map_id: String,
    pub join_ticket: String,
}

#[derive(Debug, Clone)]
pub enum ClientControlAction {
    ConnectWithTicket {
        host: String,
        port: u16,
        join_ticket: String,
        target_label: String,
    },
    StatusNotice(String),
    UiDirty,
}

#[derive(Debug, Clone)]
struct PendingQueueRequest {
    mode_id: u8,
    region: String,
    weapon_hash_hex: String,
}

/// Client-side control-plane state machine coordinating `user://auth.cfg` persistence,
/// Argon2/JWT/Guest auth, persistent profile stats, two-phase matchmaking polling,
/// active-match "Rejoin Match" offers, and the public Server Browser.
pub struct ClientControlPlane {
    backend_url: String,
    auth_cfg_path: String,
    session: Option<StoredAuthSession>,
    profile: Option<ProfileStatsResponse>,
    servers: Vec<ServerBrowserEntry>,
    queue_state: String,
    queue_status_text: String,
    auth_feedback: String,
    server_browser_status: String,
    rejoin_offer: Option<RejoinOffer>,
    pending_queue: Option<PendingQueueRequest>,
    in_flight_queue: Option<PendingQueueRequest>,
    pending_lobby_join: Option<String>,
    in_flight_lobby_join: Option<String>,
    next_mm_poll_ms: u64,
    auth_slot: HttpSlot,
    profile_slot: HttpSlot,
    mm_slot: HttpSlot,
    servers_slot: HttpSlot,
}

impl ClientControlPlane {
    pub fn attach(
        parent: &mut Gd<Node>,
        backend_url: String,
        ca_file: Option<&str>,
        auth_cfg_path: Option<String>,
    ) -> Self {
        let auth_slot = HttpSlot::attach(parent, "ClientAuthHttp", ca_file);
        let profile_slot = HttpSlot::attach(parent, "ClientProfileHttp", ca_file);
        let mm_slot = HttpSlot::attach(parent, "ClientMatchmakingHttp", ca_file);
        let servers_slot = HttpSlot::attach(parent, "ClientServersHttp", ca_file);

        let resolved_auth_path = auth_cfg_path.unwrap_or_else(|| DEFAULT_AUTH_CFG_PATH.to_string());
        let restored = StoredAuthSession::load_from_disk(&resolved_auth_path);
        let mut me = Self {
            backend_url,
            auth_cfg_path: resolved_auth_path,
            session: restored,
            profile: None,
            servers: Vec::new(),
            queue_state: "idle".to_string(),
            queue_status_text: String::new(),
            auth_feedback: String::new(),
            server_browser_status: "Press REFRESH to query live servers.".to_string(),
            rejoin_offer: None,
            pending_queue: None,
            in_flight_queue: None,
            pending_lobby_join: None,
            in_flight_lobby_join: None,
            next_mm_poll_ms: 0,
            auth_slot,
            profile_slot,
            mm_slot,
            servers_slot,
        };

        if me.session.is_some() {
            me.refresh_profile();
            me.poll_matchmaking_once();
        }
        me
    }

    pub fn set_backend_url(&mut self, url: String) {
        self.backend_url = url;
    }

    pub fn backend_url(&self) -> &str {
        &self.backend_url
    }

    pub fn session(&self) -> Option<&StoredAuthSession> {
        self.session.as_ref()
    }

    pub fn profile(&self) -> Option<&ProfileStatsResponse> {
        self.profile.as_ref()
    }

    pub fn servers(&self) -> &[ServerBrowserEntry] {
        &self.servers
    }

    pub fn queue_state(&self) -> &str {
        &self.queue_state
    }

    pub fn queue_status_text(&self) -> &str {
        &self.queue_status_text
    }

    pub fn auth_feedback(&self) -> &str {
        &self.auth_feedback
    }

    pub fn server_browser_status(&self) -> &str {
        &self.server_browser_status
    }

    pub fn rejoin_offer(&self) -> Option<&RejoinOffer> {
        self.rejoin_offer.as_ref()
    }

    pub fn is_searching(&self) -> bool {
        matches!(self.queue_state.as_str(), "queued" | "preparing")
    }

    fn check_secure_transport(&mut self, allow_insecure_http: bool) -> Result<(), String> {
        if is_insecure_non_loopback_http(&self.backend_url) && !allow_insecure_http {
            let msg = format!(
                "Warning: '{}' uses unencrypted http://. Switch to https:// or check 'Allow insecure HTTP' to confirm.",
                self.backend_url
            );
            self.auth_feedback = msg.clone();
            return Err(msg);
        }
        Ok(())
    }

    pub fn register(
        &mut self,
        username: &str,
        password: &str,
        display_name: &str,
        allow_insecure_http: bool,
    ) -> Result<(), String> {
        self.check_secure_transport(allow_insecure_http)?;
        let body = json!({
            "username": username.trim(),
            "password": password,
            "display_name": if display_name.trim().is_empty() { None } else { Some(display_name.trim()) },
        })
        .to_string();
        self.auth_feedback = "Registering account...".to_string();
        let url = format!("{}/api/v1/auth/register", self.backend_url);
        self.auth_slot
            .send("register", HttpMethod::POST, &url, &[], &body)
            .inspect_err(|e| {
                self.auth_feedback = e.clone();
            })
    }

    pub fn login(
        &mut self,
        username: &str,
        password: &str,
        allow_insecure_http: bool,
    ) -> Result<(), String> {
        self.check_secure_transport(allow_insecure_http)?;
        let body = json!({
            "username": username.trim(),
            "password": password,
        })
        .to_string();
        self.auth_feedback = "Signing in...".to_string();
        let url = format!("{}/api/v1/auth/login", self.backend_url);
        self.auth_slot
            .send("login", HttpMethod::POST, &url, &[], &body)
            .inspect_err(|e| {
                self.auth_feedback = e.clone();
            })
    }

    pub fn play_as_guest(&mut self, display_name: &str) -> Result<(), String> {
        let body = json!({
            "display_name": if display_name.trim().is_empty() { None } else { Some(display_name.trim()) },
        })
        .to_string();
        self.auth_feedback = "Starting guest session...".to_string();
        let url = format!("{}/api/v1/auth/guest", self.backend_url);
        self.auth_slot
            .send("guest", HttpMethod::POST, &url, &[], &body)
            .inspect_err(|e| {
                self.auth_feedback = e.clone();
            })
    }

    pub fn sign_out(&mut self, all_sessions: bool) {
        self.auth_slot.cancel();
        if let Some(sess) = self.session.take()
            && !sess.is_guest
        {
            let bearer = format!("Bearer {}", sess.access_token);
            let body = json!({
                "refresh_token": sess.refresh_token,
                "all_sessions": all_sessions,
            })
            .to_string();
            let url = format!("{}/api/v1/auth/logout", self.backend_url);
            let _ = self.auth_slot.send(
                "logout",
                HttpMethod::POST,
                &url,
                &[("Authorization", &bearer)],
                &body,
            );
        }
        StoredAuthSession::clear_from_disk(&self.auth_cfg_path);
        self.profile = None;
        self.rejoin_offer = None;
        self.queue_state = "idle".to_string();
        self.queue_status_text.clear();
        self.pending_queue = None;
        self.in_flight_queue = None;
        self.pending_lobby_join = None;
        self.in_flight_lobby_join = None;
        self.auth_feedback = if all_sessions {
            "Signed out on all devices.".to_string()
        } else {
            "Signed out.".to_string()
        };
    }

    pub fn refresh_profile(&mut self) {
        let Some(sess) = &self.session else {
            return;
        };
        if self.profile_slot.is_busy() {
            return;
        }
        let bearer = format!("Bearer {}", sess.access_token);
        let url = format!("{}/api/v1/profile/me", self.backend_url);
        let _ = self.profile_slot.send(
            "profile",
            HttpMethod::GET,
            &url,
            &[("Authorization", &bearer)],
            "",
        );
    }

    pub fn find_match(
        &mut self,
        mode_id: u8,
        region: &str,
        weapon_hash_hex: &str,
        fallback_name: &str,
    ) {
        self.rejoin_offer = None;
        let req = PendingQueueRequest {
            mode_id,
            region: region.to_string(),
            weapon_hash_hex: weapon_hash_hex.to_string(),
        };
        if self.session.is_none() {
            self.pending_queue = Some(req);
            self.in_flight_queue = None;
            self.queue_status_text = "Creating guest session before queueing...".to_string();
            let _ = self.play_as_guest(fallback_name);
            return;
        }
        self.in_flight_queue = Some(req.clone());
        self.send_queue_join(req.mode_id, &req.region, &req.weapon_hash_hex);
    }

    pub fn cancel_matchmaking(&mut self) {
        self.pending_queue = None;
        self.in_flight_queue = None;
        self.queue_state = "idle".to_string();
        self.queue_status_text = "Matchmaking cancelled.".to_string();
        if let Some(sess) = &self.session {
            self.mm_slot.cancel();
            let bearer = format!("Bearer {}", sess.access_token);
            let url = format!("{}/api/v1/matchmaking/queue", self.backend_url);
            let _ = self.mm_slot.send(
                "mm_leave",
                HttpMethod::DELETE,
                &url,
                &[("Authorization", &bearer)],
                "",
            );
        }
    }

    pub fn poll_matchmaking_once(&mut self) {
        let Some(sess) = &self.session else {
            return;
        };
        if self.mm_slot.is_busy() {
            return;
        }
        let bearer = format!("Bearer {}", sess.access_token);
        let url = format!("{}/api/v1/matchmaking/status", self.backend_url);
        let _ = self.mm_slot.send(
            "mm_status",
            HttpMethod::GET,
            &url,
            &[("Authorization", &bearer)],
            "",
        );
    }

    pub fn refresh_servers(&mut self) {
        if self.servers_slot.is_busy() {
            return;
        }
        self.server_browser_status = "Refreshing server list...".to_string();
        let url = format!("{}/api/v1/servers", self.backend_url);
        let _ = self
            .servers_slot
            .send("servers_list", HttpMethod::GET, &url, &[], "");
    }

    pub fn join_browser_server(
        &mut self,
        server_id: &str,
        fallback_name: &str,
    ) -> Option<ClientControlAction> {
        let entry = self
            .servers
            .iter()
            .find(|s| s.server_id == server_id)?
            .clone();
        if !entry.requires_ticket {
            return Some(ClientControlAction::ConnectWithTicket {
                host: entry.public_host.clone(),
                port: entry.public_port,
                join_ticket: String::new(),
                target_label: format!("{}:{}", entry.public_host, entry.public_port),
            });
        }
        if self.session.is_none() {
            self.pending_lobby_join = Some(entry.server_id);
            self.in_flight_lobby_join = None;
            self.server_browser_status = "Signing in as Guest to request lobby ticket...".to_string();
            let _ = self.play_as_guest(fallback_name);
            return None;
        }
        self.in_flight_lobby_join = Some(entry.server_id.clone());
        self.send_lobby_join(&entry.server_id);
        None
    }

    pub fn trigger_rejoin(&mut self) -> Option<ClientControlAction> {
        let offer = self.rejoin_offer.take()?;
        Some(ClientControlAction::ConnectWithTicket {
            host: offer.public_host.clone(),
            port: offer.public_port,
            join_ticket: offer.join_ticket,
            target_label: format!(
                "Rejoining {} ({}:{})",
                offer.map_id, offer.public_host, offer.public_port
            ),
        })
    }

    /// Called after returning to the menu from an in-game session to refresh stats and check for
    /// any active-match rejoin offer.
    pub fn on_returned_to_menu(&mut self) {
        if self.session.is_some() {
            self.refresh_profile();
            self.poll_matchmaking_once();
        }
    }

    pub fn step(&mut self, now_ms: u64) -> Vec<ClientControlAction> {
        let mut actions = Vec::new();
        let mut dirty = false;

        // 1. Auth responses
        for out in self.auth_slot.drain() {
            dirty = true;
            if out.tag == "logout" {
                continue;
            }
            if out.is_ok() {
                match serde_json::from_str::<StoredAuthSession>(&out.body) {
                    Ok(sess) => {
                        if !sess.is_guest {
                            sess.save_to_disk(&self.auth_cfg_path);
                        }
                        self.auth_feedback = if sess.is_guest {
                            format!("Signed in as Guest ({}).", sess.display_name)
                        } else {
                            format!("Signed in as {}.", sess.display_name)
                        };
                        self.session = Some(sess);
                        self.refresh_profile();

                        if let Some(pq) = self.pending_queue.take() {
                            self.mm_slot.cancel();
                            self.send_queue_join(pq.mode_id, &pq.region, &pq.weapon_hash_hex);
                        } else if let Some(server_id) = self.pending_lobby_join.take() {
                            self.servers_slot.cancel();
                            self.send_lobby_join(&server_id);
                        } else {
                            self.poll_matchmaking_once();
                        }
                    }
                    Err(e) => {
                        self.auth_feedback = format!("Invalid auth response: {e}");
                    }
                }
            } else {
                let err_msg = extract_error_message(&out);
                if out.tag == "refresh" || out.tag == "guest_refresh" {
                    self.pending_queue = None;
                    self.pending_lobby_join = None;
                    self.queue_state = "idle".to_string();
                    if out.transport_ok && matches!(out.status_code, 400 | 401 | 403) {
                        StoredAuthSession::clear_from_disk(&self.auth_cfg_path);
                        self.session = None;
                        self.profile = None;
                        self.auth_feedback = "Session expired — please sign in again.".to_string();
                    } else {
                        self.auth_feedback =
                            "Backend temporarily unavailable — session kept.".to_string();
                    }
                } else {
                    self.auth_feedback = err_msg.clone();
                    self.pending_queue = None;
                    self.pending_lobby_join = None;
                    self.queue_state = "idle".to_string();
                }
                actions.push(ClientControlAction::StatusNotice(err_msg));
            }
        }

        // 2. Profile responses
        for out in self.profile_slot.drain() {
            dirty = true;
            if out.is_ok() {
                if let Ok(prof) = serde_json::from_str::<ProfileStatsResponse>(&out.body) {
                    self.profile = Some(prof);
                }
            } else if out.is_unauthorized() {
                self.try_auto_refresh_session();
            }
        }

        // 3. Matchmaking responses
        for out in self.mm_slot.drain() {
            dirty = true;
            if out.tag == "mm_leave" {
                continue;
            }
            if out.is_ok() {
                if out.tag == "mm_join" {
                    self.in_flight_queue = None;
                }
                if let Ok(resp) = serde_json::from_str::<MatchmakingStatusResponse>(&out.body) {
                    self.apply_matchmaking_response(resp, now_ms, &mut actions);
                }
            } else if out.is_unauthorized() {
                if out.tag == "mm_join" {
                    self.queue_state = "idle".to_string();
                    if let Some(req) = self.in_flight_queue.take() {
                        self.pending_queue = Some(req);
                    }
                }
                self.try_auto_refresh_session();
            } else {
                if out.tag == "mm_join" {
                    self.in_flight_queue = None;
                }
                let err = extract_error_message(&out);
                self.queue_status_text = format!("Matchmaking error: {err}");
                self.queue_state = "idle".to_string();
                actions.push(ClientControlAction::StatusNotice(err));
            }
        }

        // 4. Server browser & lobby join responses
        for out in self.servers_slot.drain() {
            dirty = true;
            if out.tag == "servers_list" {
                if out.is_ok() {
                    match serde_json::from_str::<ServerListResponse>(&out.body) {
                        Ok(list) => {
                            let count = list.servers.len();
                            self.servers = list.servers;
                            self.server_browser_status = if count == 0 {
                                "No public servers online.".to_string()
                            } else {
                                format!("{count} public server(s) online.")
                            };
                        }
                        Err(e) => {
                            self.server_browser_status = format!("Invalid server list: {e}");
                        }
                    }
                } else {
                    self.server_browser_status = extract_error_message(&out);
                }
            } else if out.tag == "server_join" {
                if out.is_ok() {
                    self.in_flight_lobby_join = None;
                    if let Ok(tkt) = serde_json::from_str::<LobbyJoinTicketDto>(&out.body) {
                        actions.push(ClientControlAction::ConnectWithTicket {
                            host: tkt.public_host.clone(),
                            port: tkt.public_port,
                            join_ticket: tkt.join_ticket,
                            target_label: format!("{}:{}", tkt.public_host, tkt.public_port),
                        });
                    }
                } else if out.is_unauthorized() {
                    if let Some(server_id) = self.in_flight_lobby_join.take() {
                        self.pending_lobby_join = Some(server_id);
                    }
                    self.try_auto_refresh_session();
                } else {
                    self.in_flight_lobby_join = None;
                    let err = extract_error_message(&out);
                    self.server_browser_status = err.clone();
                    actions.push(ClientControlAction::StatusNotice(err));
                }
            }
        }

        // 5. Periodic matchmaking status poll while Queued / Preparing
        if self.is_searching()
            && self.pending_queue.is_none()
            && !self.auth_slot.is_busy()
            && now_ms >= self.next_mm_poll_ms
            && !self.mm_slot.is_busy()
        {
            self.poll_matchmaking_once();
            self.next_mm_poll_ms = now_ms.saturating_add(MATCHMAKING_POLL_INTERVAL_MS);
        }

        if dirty {
            actions.push(ClientControlAction::UiDirty);
        }
        actions
    }

    fn apply_matchmaking_response(
        &mut self,
        resp: MatchmakingStatusResponse,
        now_ms: u64,
        actions: &mut Vec<ClientControlAction>,
    ) {
        let was_searching = self.is_searching();
        self.queue_state = resp.state.clone();
        match resp.state.as_str() {
            "queued" => {
                self.rejoin_offer = None;
                self.queue_status_text = format!(
                    "Searching for match... (queued: {}, {}s)",
                    resp.queued_count, resp.wait_sec
                );
                self.next_mm_poll_ms = now_ms.saturating_add(MATCHMAKING_POLL_INTERVAL_MS);
            }
            "preparing" => {
                self.rejoin_offer = None;
                self.queue_status_text = "Match Found — Preparing server...".to_string();
                self.next_mm_poll_ms = now_ms.saturating_add(1_000);
            }
            "matched" => {
                self.rejoin_offer = None;
                self.queue_state = "idle".to_string();
                self.queue_status_text = "Match ready — connecting...".to_string();
                if let (Some(host), Some(port), Some(ticket)) =
                    (resp.public_host, resp.public_port, resp.join_ticket)
                {
                    actions.push(ClientControlAction::ConnectWithTicket {
                        host: host.clone(),
                        port,
                        join_ticket: ticket,
                        target_label: format!("{host}:{port}"),
                    });
                }
            }
            "in_match_rejoin" => {
                self.queue_state = "idle".to_string();
                if was_searching {
                    self.rejoin_offer = None;
                    self.queue_status_text = "Match ready — connecting...".to_string();
                    if let (Some(host), Some(port), Some(ticket)) =
                        (resp.public_host, resp.public_port, resp.join_ticket)
                    {
                        actions.push(ClientControlAction::ConnectWithTicket {
                            host: host.clone(),
                            port,
                            join_ticket: ticket,
                            target_label: format!("{host}:{port}"),
                        });
                    }
                } else {
                    self.queue_status_text.clear();
                    if let (Some(mid), Some(host), Some(port), Some(map_id), Some(ticket)) = (
                        resp.match_id,
                        resp.public_host,
                        resp.public_port,
                        resp.map_id,
                        resp.join_ticket,
                    ) {
                        self.rejoin_offer = Some(RejoinOffer {
                            match_id: mid,
                            public_host: host,
                            public_port: port,
                            map_id,
                            join_ticket: ticket,
                        });
                    }
                }
            }
            _ => {
                self.rejoin_offer = None;
                self.queue_status_text.clear();
            }
        }
    }

    fn send_queue_join(&mut self, mode_id: u8, region: &str, weapon_hash_hex: &str) {
        let Some(sess) = &self.session else {
            return;
        };
        let bearer = format!("Bearer {}", sess.access_token);
        let body = json!({
            "mode_id": mode_id,
            "region": region,
            "protocol_version": PROTOCOL_VERSION,
            "weapon_content_hash_hex": weapon_hash_hex,
        })
        .to_string();
        let url = format!("{}/api/v1/matchmaking/queue", self.backend_url);
        self.mm_slot.cancel();
        self.queue_state = "queued".to_string();
        self.queue_status_text = "Joining matchmaking queue...".to_string();
        if let Err(err) = self.mm_slot.send(
            "mm_join",
            HttpMethod::POST,
            &url,
            &[("Authorization", &bearer)],
            &body,
        ) {
            self.queue_state = "idle".to_string();
            self.queue_status_text = format!("Matchmaking error: {err}");
        }
    }

    fn send_lobby_join(&mut self, server_id: &str) {
        let Some(sess) = &self.session else {
            return;
        };
        let bearer = format!("Bearer {}", sess.access_token);
        let url = format!("{}/api/v1/servers/{server_id}/join", self.backend_url);
        self.servers_slot.cancel();
        self.server_browser_status = format!("Requesting lobby ticket for {server_id}...");
        if let Err(err) = self.servers_slot.send(
            "server_join",
            HttpMethod::POST,
            &url,
            &[("Authorization", &bearer)],
            "",
        ) {
            self.server_browser_status = format!("Lobby join error: {err}");
        }
    }

    fn try_auto_refresh_session(&mut self) {
        if self.auth_slot.is_busy() {
            return;
        }
        let Some(sess) = &self.session else {
            return;
        };
        let Some(ref rt) = sess.refresh_token else {
            return;
        };
        let (tag, path) = if sess.is_guest {
            ("guest_refresh", "/api/v1/auth/guest/refresh")
        } else {
            ("refresh", "/api/v1/auth/refresh")
        };
        let body = json!({ "refresh_token": rt }).to_string();
        let url = format!("{}{path}", self.backend_url);
        let _ = self
            .auth_slot
            .send(tag, HttpMethod::POST, &url, &[], &body);
    }
}
