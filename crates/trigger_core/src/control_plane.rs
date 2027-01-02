use crate::{MatchEndReason, TeamId};

/// Default control-plane URL used when no build-time `TRIGGER_DEFAULT_BACKEND_URL` is configured.
pub const DEFAULT_LOCAL_BACKEND_URL: &str = "http://127.0.0.1:8080";

/// Maximum URL length accepted for persisted `backend_url` configuration.
pub const MAX_BACKEND_URL_CHARS: usize = 256;

/// Returns the compile-time default backend URL if `TRIGGER_DEFAULT_BACKEND_URL` was set at build
/// time, otherwise falls back to loopback `http://127.0.0.1:8080`.
pub fn default_backend_url() -> String {
    match option_env!("TRIGGER_DEFAULT_BACKEND_URL") {
        Some(raw) => sanitize_backend_url(raw),
        None => DEFAULT_LOCAL_BACKEND_URL.to_string(),
    }
}

/// Sanitizes a backend URL to `http://` or `https://` with no trailing slash or control chars.
pub fn sanitize_backend_url(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| !c.is_control() && !c.is_whitespace())
        .take(MAX_BACKEND_URL_CHARS)
        .collect();
    let trimmed = cleaned.trim_end_matches('/');
    if (trimmed.starts_with("http://") || trimmed.starts_with("https://")) && trimmed.len() > 8 {
        trimmed.to_string()
    } else {
        DEFAULT_LOCAL_BACKEND_URL.to_string()
    }
}

/// Returns `true` if `url` uses plain `http://` to a non-loopback host (meaning credentials would
/// cross the network in plaintext unless guarded or switched to `https://`).
pub fn is_insecure_non_loopback_http(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed
        .as_bytes()
        .get(..7)
        .is_none_or(|p| !p.eq_ignore_ascii_case(b"http://"))
    {
        return false;
    }
    let rest = &trimmed[7..];
    let authority = rest.split('/').next().unwrap_or("");
    let host_part = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    let host = if let Some(bracketed) = host_part.strip_prefix('[') {
        bracketed.split(']').next().unwrap_or("")
    } else {
        host_part.split(':').next().unwrap_or("")
    };
    if host.eq_ignore_ascii_case("localhost") {
        return false;
    }
    !host
        .parse::<std::net::IpAddr>()
        .is_ok_and(|ip| ip.is_loopback())
}

/// Formats a 64-bit content hash (such as `WeaponRegistry::content_hash()`) as 16 lowercase hex chars.
pub fn format_content_hash_hex(hash: u64) -> String {
    format!("{hash:016x}")
}

/// Parses a 16-character hexadecimal weapon content hash.
pub fn parse_content_hash_hex(raw: &str) -> Option<u64> {
    let trimmed = raw.trim().strip_prefix("0x").unwrap_or(raw.trim());
    if trimmed.is_empty() || trimmed.len() > 16 {
        return None;
    }
    u64::from_str_radix(trimmed, 16).ok()
}

/// Authoritative pool status reported by dedicated servers on every heartbeat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ServerPoolStatus {
    #[default]
    Idle,
    Reserved,
    InMatch,
    Draining,
}

impl ServerPoolStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Reserved => "reserved",
            Self::InMatch => "in_match",
            Self::Draining => "draining",
        }
    }

    pub fn from_str_opt(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "idle" => Some(Self::Idle),
            "reserved" => Some(Self::Reserved),
            "in_match" | "inmatch" => Some(Self::InMatch),
            "draining" => Some(Self::Draining),
            _ => None,
        }
    }
}

/// Match assignment pushed by the control plane to an `Idle` server via its heartbeat response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchAssignment {
    pub match_id: String,
    pub map_id: String,
    pub mode_id: u8,
    pub expected_accounts: Vec<String>,
    pub assigned_at_unix: u64,
}

/// Client-visible matchmaking queue state returned by `GET /api/v1/matchmaking/status`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum QueueState {
    #[default]
    Idle,
    Queued,
    Preparing,
    Matched,
    InMatchRejoin,
}

impl QueueState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Queued => "queued",
            Self::Preparing => "preparing",
            Self::Matched => "matched",
            Self::InMatchRejoin => "in_match_rejoin",
        }
    }

    pub fn from_str_opt(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "idle" => Some(Self::Idle),
            "queued" => Some(Self::Queued),
            "preparing" => Some(Self::Preparing),
            "matched" => Some(Self::Matched),
            "in_match_rejoin" | "inmatchrejoin" => Some(Self::InMatchRejoin),
            _ => None,
        }
    }
}

/// Summary row for a recently completed match shown in a player's profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentMatchSummary {
    pub match_id: String,
    pub map_id: String,
    pub mode_id: u8,
    pub kills: u16,
    pub deaths: u16,
    pub score: i32,
    pub won: bool,
    pub abandoned: bool,
    pub end_reason: MatchEndReason,
    pub finished_at_unix: u64,
}

/// Persistent player profile and aggregate match statistics returned by `GET /api/v1/profile/me`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerProfileStats {
    pub account_id: String,
    pub username: String,
    pub display_name: String,
    pub is_guest: bool,
    pub wins: u32,
    pub losses: u32,
    pub abandons: u32,
    pub kills: u32,
    pub deaths: u32,
    pub matches_played: u32,
    pub recent_matches: Vec<RecentMatchSummary>,
}

/// Per-account final match row included inside `MatchResultReport`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchParticipantResult {
    pub account_id: String,
    pub display_name: String,
    pub is_guest: bool,
    pub team_id: TeamId,
    pub kills: u16,
    pub deaths: u16,
    pub score: i32,
    pub won: bool,
    pub abandoned: bool,
}

/// Authoritative match result posted by a dedicated server to `POST /api/v1/matches/{match_id}/result`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchResultReport {
    pub match_id: String,
    pub server_id: String,
    pub map_id: String,
    pub mode_id: u8,
    pub winner_account_id: Option<String>,
    pub winner_team_id: TeamId,
    pub duration_sec: u32,
    pub end_reason: MatchEndReason,
    pub participants: Vec<MatchParticipantResult>,
}

/// Public server-browser directory entry returned by `GET /api/v1/servers`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicServerInfo {
    pub server_id: String,
    pub server_name: String,
    pub region: String,
    pub public_host: String,
    pub public_port: u16,
    pub status: ServerPoolStatus,
    pub map_id: String,
    pub mode_id: u8,
    pub player_count: u8,
    pub max_players: u8,
    pub protocol_version: u16,
    pub weapon_content_hash_hex: String,
    pub requires_ticket: bool,
}
