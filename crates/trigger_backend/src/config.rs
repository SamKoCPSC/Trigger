use std::collections::HashSet;
use std::net::{IpAddr, SocketAddr};

use trigger_core::load_secret_env_or_file;

pub const MIN_PRODUCTION_SECRET_BYTES: usize = 32;
pub const DEFAULT_BIND_ADDR: &str = "127.0.0.1:8080";
pub const DEFAULT_DB_PATH: &str = "trigger_backend.db";
pub const DEFAULT_HTTP_WORKERS: usize = 8;
pub const DEFAULT_MAX_ARGON2_CONCURRENCY: usize = 4;
pub const DEFAULT_AUTH_RATE_LIMIT_PER_MIN: usize = 30;
pub const DEFAULT_MM_MIN_PLAYERS: usize = 2;
pub const DEFAULT_MM_FILL_WAIT_SEC: u64 = 3;
pub const DEFAULT_QUEUE_POLL_TTL_SEC: u64 = 10;
pub const DEFAULT_SERVER_HEARTBEAT_TIMEOUT_SEC: u64 = 15;
pub const DEFAULT_PENDING_TIMEOUT_SEC: u64 = 10;
pub const DEFAULT_RESERVED_TIMEOUT_SEC: u64 = 45;
pub const DEFAULT_TICKET_TTL_SEC: u64 = 90;
pub const MAX_HTTP_HEADERS_BYTES: usize = 8 * 1024;
pub const MAX_HTTP_BODY_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone)]
pub struct BackendConfig {
    pub bind_addr: SocketAddr,
    pub db_path: String,
    pub jwt_secret: String,
    pub ticket_secret: String,
    pub server_secret: String,
    pub trusted_proxies: HashSet<IpAddr>,
    pub http_workers: usize,
    pub max_argon2_concurrency: usize,
    pub auth_rate_limit_per_min: usize,
    pub mm_min_players: usize,
    pub mm_fill_wait_sec: u64,
    pub queue_poll_ttl_sec: u64,
    pub server_heartbeat_timeout_sec: u64,
    pub pending_timeout_sec: u64,
    pub reserved_timeout_sec: u64,
    pub ticket_ttl_sec: u64,
}

impl BackendConfig {
    pub fn is_loopback_bind(&self) -> bool {
        self.bind_addr.ip().is_loopback()
    }

    pub fn validate(&self) -> Result<(), String> {
        let secrets = [
            ("TRIGGER_JWT_SECRET", &self.jwt_secret),
            ("TRIGGER_TICKET_SECRET", &self.ticket_secret),
            ("TRIGGER_BACKEND_SECRET", &self.server_secret),
        ];
        if !self.is_loopback_bind() {
            for (name, val) in secrets {
                if val.len() < MIN_PRODUCTION_SECRET_BYTES {
                    return Err(format!(
                        "Refusing to bind non-loopback address {}: {name} (or {name}_FILE) must be explicitly set and at least {MIN_PRODUCTION_SECRET_BYTES} bytes.",
                        self.bind_addr
                    ));
                }
            }
        } else {
            for (name, val) in secrets {
                if val.is_empty() {
                    return Err(format!(
                        "{name} (or {name}_FILE) must be set. Set env vars or pass --dev-secrets on loopback binds."
                    ));
                }
            }
        }
        if self.mm_min_players == 0 {
            return Err("mm_min_players must be >= 1".to_string());
        }
        Ok(())
    }

    /// Parses CLI arguments and environment/`*_FILE` secrets with fail-closed non-loopback checks.
    pub fn from_args_and_env<I, S>(args: I) -> Result<Self, String>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut bind_str = DEFAULT_BIND_ADDR.to_string();
        let mut db_path = DEFAULT_DB_PATH.to_string();
        let mut trusted_raw = "127.0.0.1,::1".to_string();
        let mut http_workers = DEFAULT_HTTP_WORKERS;
        let mut max_argon2_concurrency = DEFAULT_MAX_ARGON2_CONCURRENCY;
        let mut auth_rate_limit_per_min = DEFAULT_AUTH_RATE_LIMIT_PER_MIN;
        let mut mm_min_players = DEFAULT_MM_MIN_PLAYERS;
        let mut mm_fill_wait_sec = DEFAULT_MM_FILL_WAIT_SEC;
        let mut queue_poll_ttl_sec = DEFAULT_QUEUE_POLL_TTL_SEC;
        let mut server_heartbeat_timeout_sec = DEFAULT_SERVER_HEARTBEAT_TIMEOUT_SEC;
        let mut dev_secrets = false;

        for raw in args {
            let arg = raw.as_ref();
            if arg == "--dev-secrets" {
                dev_secrets = true;
                continue;
            }
            let Some((flag, val)) = arg.split_once('=') else {
                continue;
            };
            match flag {
                "--bind" => bind_str = val.trim().to_string(),
                "--db" => db_path = val.trim().to_string(),
                "--trusted-proxies" => trusted_raw = val.trim().to_string(),
                "--http-workers" => {
                    http_workers = val
                        .parse::<usize>()
                        .map_err(|_| format!("invalid --http-workers='{val}'"))?
                        .clamp(1, 64);
                }
                "--max-argon2" => {
                    max_argon2_concurrency = val
                        .parse::<usize>()
                        .map_err(|_| format!("invalid --max-argon2='{val}'"))?
                        .clamp(1, 32);
                }
                "--auth-rate-limit-per-min" => {
                    auth_rate_limit_per_min = val
                        .parse::<usize>()
                        .map_err(|_| format!("invalid --auth-rate-limit-per-min='{val}'"))?
                        .max(1);
                }
                "--mm-min-players" => {
                    mm_min_players = val
                        .parse::<usize>()
                        .map_err(|_| format!("invalid --mm-min-players='{val}'"))?
                        .clamp(1, 32);
                }
                "--mm-fill-wait-sec" => {
                    mm_fill_wait_sec = val
                        .parse::<u64>()
                        .map_err(|_| format!("invalid --mm-fill-wait-sec='{val}'"))?
                        .min(60);
                }
                "--queue-poll-ttl-sec" => {
                    queue_poll_ttl_sec = val
                        .parse::<u64>()
                        .map_err(|_| format!("invalid --queue-poll-ttl-sec='{val}'"))?
                        .clamp(2, 120);
                }
                "--server-timeout-sec" => {
                    server_heartbeat_timeout_sec = val
                        .parse::<u64>()
                        .map_err(|_| format!("invalid --server-timeout-sec='{val}'"))?
                        .clamp(3, 120);
                }
                _ => {}
            }
        }

        let bind_addr: SocketAddr = bind_str
            .parse()
            .map_err(|e| format!("invalid --bind='{bind_str}': {e}"))?;

        let mut trusted_proxies = HashSet::new();
        for tok in trusted_raw.split(',') {
            let trimmed = tok.trim();
            if trimmed.is_empty() {
                continue;
            }
            let ip: IpAddr = trimmed
                .parse()
                .map_err(|e| format!("invalid IP '{trimmed}' in --trusted-proxies: {e}"))?;
            trusted_proxies.insert(ip);
        }

        let mut jwt_secret =
            load_secret_env_or_file("TRIGGER_JWT_SECRET", "TRIGGER_JWT_SECRET_FILE")?
                .unwrap_or_default();
        let mut ticket_secret =
            load_secret_env_or_file("TRIGGER_TICKET_SECRET", "TRIGGER_TICKET_SECRET_FILE")?
                .unwrap_or_default();
        let mut server_secret =
            load_secret_env_or_file("TRIGGER_BACKEND_SECRET", "TRIGGER_BACKEND_SECRET_FILE")?
                .unwrap_or_default();

        if dev_secrets && bind_addr.ip().is_loopback() {
            if jwt_secret.is_empty() {
                jwt_secret = "dev-loopback-only-jwt-secret-0123456789abcdef".to_string();
            }
            if ticket_secret.is_empty() {
                ticket_secret = "dev-loopback-only-ticket-secret-0123456789abc".to_string();
            }
            if server_secret.is_empty() {
                server_secret = "dev-loopback-only-server-secret-0123456789abc".to_string();
            }
        }

        let cfg = Self {
            bind_addr,
            db_path,
            jwt_secret,
            ticket_secret,
            server_secret,
            trusted_proxies,
            http_workers,
            max_argon2_concurrency,
            auth_rate_limit_per_min,
            mm_min_players,
            mm_fill_wait_sec,
            queue_poll_ttl_sec,
            server_heartbeat_timeout_sec,
            pending_timeout_sec: DEFAULT_PENDING_TIMEOUT_SEC,
            reserved_timeout_sec: DEFAULT_RESERVED_TIMEOUT_SEC,
            ticket_ttl_sec: DEFAULT_TICKET_TTL_SEC,
        };
        cfg.validate()?;
        Ok(cfg)
    }
}
