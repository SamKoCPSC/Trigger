use serde::{Deserialize, Serialize};
use trigger_core::{
    MatchAssignment, MatchEndReason, MatchResultReport, PlayerProfileStats, PublicServerInfo,
    QueueState, ServerPoolStatus, TeamId,
};

/// Persistence error returned by `AccountStore` and `StatsStore`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreError {
    DuplicateUsername,
    NotFound(String),
    Forbidden(String),
    Conflict(String),
    InvalidInput(String),
    Internal(String),
}

impl std::fmt::Display for StoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DuplicateUsername => f.write_str("username is already taken"),
            Self::NotFound(m) => write!(f, "not found: {m}"),
            Self::Forbidden(m) => write!(f, "forbidden: {m}"),
            Self::Conflict(m) => write!(f, "conflict: {m}"),
            Self::InvalidInput(m) => write!(f, "invalid input: {m}"),
            Self::Internal(m) => write!(f, "internal storage error: {m}"),
        }
    }
}

impl std::error::Error for StoreError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewAccount {
    pub id: String,
    pub username: String,
    pub display_name: String,
    pub password_hash: String,
    pub created_at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountRecord {
    pub id: String,
    pub username: String,
    pub display_name: String,
    pub password_hash: String,
    pub created_at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefreshTokenRecord {
    pub token_hash: String,
    pub family_id: String,
    pub account_id: String,
    pub expires_at: u64,
    pub rotated_at: Option<u64>,
    pub revoked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RefreshConsumeOutcome {
    Valid(RefreshTokenRecord),
    /// A previously rotated or revoked token was replayed; callers must revoke the entire family.
    Reused { family_id: String },
    InvalidOrExpired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssignmentState {
    Pending,
    Reserved,
    InMatch,
    Finalized,
    Cancelled,
    Unreported,
}

impl AssignmentState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Reserved => "reserved",
            Self::InMatch => "in_match",
            Self::Finalized => "finalized",
            Self::Cancelled => "cancelled",
            Self::Unreported => "unreported",
        }
    }

    pub fn from_str_opt(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "pending" => Some(Self::Pending),
            "reserved" => Some(Self::Reserved),
            "in_match" => Some(Self::InMatch),
            "finalized" => Some(Self::Finalized),
            "cancelled" => Some(Self::Cancelled),
            "unreported" => Some(Self::Unreported),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersistedAssignment {
    pub match_id: String,
    pub server_id: String,
    pub map_id: String,
    pub mode_id: u8,
    pub expected_accounts: Vec<String>,
    pub state: AssignmentState,
    pub created_at: u64,
    pub updated_at: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordResultOutcome {
    Recorded,
    AlreadyRecorded,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisteredServerRecord {
    pub server_id: String,
    pub token_hash: String,
    pub public_host: String,
    pub public_port: u16,
    pub registered_at: u64,
    pub last_seen_at: u64,
}

/// Pluggable account and refresh-token persistence trait.
pub trait AccountStore: Send + Sync {
    fn create_account(&self, new: NewAccount) -> Result<AccountRecord, StoreError>;
    fn find_by_username(&self, username_lower: &str) -> Result<Option<AccountRecord>, StoreError>;
    fn find_by_id(&self, account_id: &str) -> Result<Option<AccountRecord>, StoreError>;
    fn store_refresh_token(&self, token: RefreshTokenRecord) -> Result<(), StoreError>;
    fn consume_refresh_token(
        &self,
        token_hash: &str,
        now_unix: u64,
    ) -> Result<RefreshConsumeOutcome, StoreError>;
    fn revoke_refresh_token(&self, token_hash: &str, account_id: &str) -> Result<(), StoreError>;
    fn revoke_refresh_family(&self, family_id: &str) -> Result<(), StoreError>;
    fn revoke_refresh_tokens_for_account(&self, account_id: &str) -> Result<(), StoreError>;
}

/// Pluggable match assignment, registered-server token, and match statistics persistence trait.
pub trait StatsStore: Send + Sync {
    fn upsert_registered_server(&self, rec: &RegisteredServerRecord) -> Result<(), StoreError>;
    fn get_registered_server(
        &self,
        server_id: &str,
    ) -> Result<Option<RegisteredServerRecord>, StoreError>;
    fn touch_registered_server(&self, server_id: &str, now_unix: u64) -> Result<(), StoreError>;
    fn delete_registered_server(&self, server_id: &str) -> Result<(), StoreError>;
    fn create_match_assignment(&self, assignment: &PersistedAssignment) -> Result<(), StoreError>;
    fn update_assignment_state(
        &self,
        match_id: &str,
        state: AssignmentState,
        now_unix: u64,
    ) -> Result<(), StoreError>;
    /// Guarded heartbeat transition: only updates `pending`/`reserved` rows owned by `server_id`.
    fn transition_assignment_for_server(
        &self,
        match_id: &str,
        server_id: &str,
        state: AssignmentState,
        now_unix: u64,
    ) -> Result<(), StoreError>;
    fn get_assignment(&self, match_id: &str) -> Result<Option<PersistedAssignment>, StoreError>;
    fn mark_stale_in_match_unreported(
        &self,
        server_id: &str,
        now_unix: u64,
    ) -> Result<Vec<String>, StoreError>;
    fn record_match_result(
        &self,
        report: &MatchResultReport,
        now_unix: u64,
    ) -> Result<RecordResultOutcome, StoreError>;
    fn get_profile_stats(
        &self,
        account_id: &str,
        recent_limit: usize,
    ) -> Result<Option<PlayerProfileStats>, StoreError>;
    fn ping(&self) -> Result<(), StoreError>;
}

#[derive(Debug, Clone, Deserialize)]
pub struct RegisterRequest {
    pub username: String,
    pub password: String,
    #[serde(default)]
    pub display_name: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthSession {
    pub account_id: String,
    pub username: String,
    pub display_name: String,
    pub is_guest: bool,
    pub access_token: String,
    pub access_expires_at: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refresh_token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refresh_expires_at: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JwtClaims {
    pub sub: String,
    pub username: String,
    pub display_name: String,
    pub is_guest: bool,
    pub typ: String,
    pub iat: u64,
    pub exp: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthError {
    InvalidInput(String),
    UsernameTaken,
    InvalidCredentials,
    Unauthorized(String),
    Busy,
    Internal(String),
}

impl std::fmt::Display for AuthError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidInput(m) => f.write_str(m),
            Self::UsernameTaken => f.write_str("Username is already registered."),
            Self::InvalidCredentials => f.write_str("Invalid username or password."),
            Self::Unauthorized(m) => f.write_str(m),
            Self::Busy => f.write_str("Authentication service is busy; please retry shortly."),
            Self::Internal(m) => write!(f, "internal auth error: {m}"),
        }
    }
}

impl std::error::Error for AuthError {}

/// Pluggable authentication provider trait (default: `LocalAuthProvider` with Argon2id + HS256 JWT).
pub trait AuthProvider: Send + Sync {
    fn register(&self, req: RegisterRequest, now_unix: u64) -> Result<AuthSession, AuthError>;
    fn login(&self, req: LoginRequest, now_unix: u64) -> Result<AuthSession, AuthError>;
    fn refresh(&self, refresh_token: &str, now_unix: u64) -> Result<AuthSession, AuthError>;
    fn logout(
        &self,
        account_id: &str,
        refresh_token: Option<&str>,
        all_sessions: bool,
    ) -> Result<(), AuthError>;
    fn create_guest(
        &self,
        display_name: Option<&str>,
        now_unix: u64,
    ) -> Result<AuthSession, AuthError>;
    fn refresh_guest(
        &self,
        guest_refresh_token: &str,
        now_unix: u64,
    ) -> Result<AuthSession, AuthError>;
    fn verify_access_token(
        &self,
        bearer_token: &str,
        now_unix: u64,
    ) -> Result<JwtClaims, AuthError>;
}

#[derive(Debug, Clone, Deserialize)]
pub struct ServerRegisterRequest {
    pub server_id: String,
    pub server_name: String,
    #[serde(default)]
    pub region: String,
    #[serde(default)]
    pub public_host: Option<String>,
    pub public_port: u16,
    pub map_id: String,
    pub mode_id: u8,
    pub max_players: u8,
    pub protocol_version: u16,
    pub weapon_content_hash_hex: String,
    #[serde(default)]
    pub require_ticket: bool,
    #[serde(default)]
    pub public_lobby: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerRegisterResponse {
    pub server_id: String,
    pub server_token: String,
    pub public_host: String,
    pub public_port: u16,
    pub server_time_unix: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ServerHeartbeatRequest {
    pub server_id: String,
    pub status: String,
    pub map_id: String,
    pub mode_id: u8,
    pub player_count: u8,
    pub max_players: u8,
    pub protocol_version: u16,
    pub weapon_content_hash_hex: String,
    #[serde(default)]
    pub active_match_id: Option<String>,
    #[serde(default)]
    pub require_ticket: bool,
    #[serde(default)]
    pub public_lobby: bool,
    #[serde(default)]
    pub server_name: Option<String>,
    #[serde(default)]
    pub region: Option<String>,
    #[serde(default)]
    pub public_host: Option<String>,
    #[serde(default)]
    pub public_port: Option<u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchAssignmentDto {
    pub match_id: String,
    pub map_id: String,
    pub mode_id: u8,
    pub expected_accounts: Vec<String>,
    pub assigned_at_unix: u64,
}

impl From<&MatchAssignment> for MatchAssignmentDto {
    fn from(value: &MatchAssignment) -> Self {
        Self {
            match_id: value.match_id.clone(),
            map_id: value.map_id.clone(),
            mode_id: value.mode_id,
            expected_accounts: value.expected_accounts.clone(),
            assigned_at_unix: value.assigned_at_unix,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerHeartbeatResponse {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assignment: Option<MatchAssignmentDto>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cancel_match_id: Option<String>,
    pub server_time_unix: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingAllocation {
    pub match_id: String,
    pub server_id: String,
    pub public_host: String,
    pub public_port: u16,
    pub map_id: String,
    pub mode_id: u8,
    pub max_players: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AllocError {
    InvalidInput(String),
    Conflict(String),
    Unauthorized(String),
    NotFound(String),
    Internal(String),
}

impl std::fmt::Display for AllocError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidInput(m) => f.write_str(m),
            Self::Conflict(m) => f.write_str(m),
            Self::Unauthorized(m) => f.write_str(m),
            Self::NotFound(m) => f.write_str(m),
            Self::Internal(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for AllocError {}

/// Wire DTO for `GET /api/v1/servers` items.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicServerInfoDto {
    pub server_id: String,
    pub server_name: String,
    pub region: String,
    pub public_host: String,
    pub public_port: u16,
    pub status: String,
    pub map_id: String,
    pub mode_id: u8,
    pub player_count: u8,
    pub max_players: u8,
    pub protocol_version: u16,
    pub weapon_content_hash_hex: String,
    pub requires_ticket: bool,
}

impl From<PublicServerInfo> for PublicServerInfoDto {
    fn from(s: PublicServerInfo) -> Self {
        Self {
            server_id: s.server_id,
            server_name: s.server_name,
            region: s.region,
            public_host: s.public_host,
            public_port: s.public_port,
            status: s.status.as_str().to_string(),
            map_id: s.map_id,
            mode_id: s.mode_id,
            player_count: s.player_count,
            max_players: s.max_players,
            protocol_version: s.protocol_version,
            weapon_content_hash_hex: s.weapon_content_hash_hex,
            requires_ticket: s.requires_ticket,
        }
    }
}

/// Wire DTO for `GET /api/v1/matchmaking/status`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchmakingStatusDto {
    pub state: String,
    pub queued_count: usize,
    pub wait_sec: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub match_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub public_host: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub public_port: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub map_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode_id: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub team_hint: Option<TeamId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub join_ticket: Option<String>,
}

impl MatchmakingStatusDto {
    pub fn idle() -> Self {
        Self {
            state: QueueState::Idle.as_str().to_string(),
            queued_count: 0,
            wait_sec: 0,
            match_id: None,
            server_id: None,
            public_host: None,
            public_port: None,
            map_id: None,
            mode_id: None,
            team_hint: None,
            join_ticket: None,
        }
    }
}

/// Wire DTO for `POST /api/v1/matches/{match_id}/result`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchParticipantResultDto {
    pub account_id: String,
    pub display_name: String,
    #[serde(default)]
    pub is_guest: bool,
    pub team_id: TeamId,
    pub kills: u16,
    pub deaths: u16,
    pub score: i32,
    pub won: bool,
    #[serde(default)]
    pub abandoned: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchResultReportDto {
    pub match_id: String,
    pub server_id: String,
    pub map_id: String,
    pub mode_id: u8,
    #[serde(default)]
    pub winner_account_id: Option<String>,
    #[serde(default)]
    pub winner_team_id: TeamId,
    pub duration_sec: u32,
    pub end_reason: String,
    pub participants: Vec<MatchParticipantResultDto>,
}

impl TryFrom<MatchResultReportDto> for MatchResultReport {
    type Error = String;

    fn try_from(dto: MatchResultReportDto) -> Result<Self, Self::Error> {
        let end_reason = MatchEndReason::from_str_opt(&dto.end_reason)
            .ok_or_else(|| format!("invalid end_reason '{}'", dto.end_reason))?;
        Ok(Self {
            match_id: dto.match_id,
            server_id: dto.server_id,
            map_id: dto.map_id,
            mode_id: dto.mode_id,
            winner_account_id: dto.winner_account_id,
            winner_team_id: dto.winner_team_id,
            duration_sec: dto.duration_sec,
            end_reason,
            participants: dto
                .participants
                .into_iter()
                .map(|p| trigger_core::MatchParticipantResult {
                    account_id: p.account_id,
                    display_name: p.display_name,
                    is_guest: p.is_guest,
                    team_id: p.team_id,
                    kills: p.kills,
                    deaths: p.deaths,
                    score: p.score,
                    won: p.won,
                    abandoned: p.abandoned,
                })
                .collect(),
        })
    }
}

/// Wire DTO for `GET /api/v1/profile/me`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecentMatchSummaryDto {
    pub match_id: String,
    pub map_id: String,
    pub mode_id: u8,
    pub kills: u16,
    pub deaths: u16,
    pub score: i32,
    pub won: bool,
    pub abandoned: bool,
    pub end_reason: String,
    pub finished_at_unix: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerProfileStatsDto {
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
    pub recent_matches: Vec<RecentMatchSummaryDto>,
}

impl From<PlayerProfileStats> for PlayerProfileStatsDto {
    fn from(s: PlayerProfileStats) -> Self {
        Self {
            account_id: s.account_id,
            username: s.username,
            display_name: s.display_name,
            is_guest: s.is_guest,
            wins: s.wins,
            losses: s.losses,
            abandons: s.abandons,
            kills: s.kills,
            deaths: s.deaths,
            matches_played: s.matches_played,
            recent_matches: s
                .recent_matches
                .into_iter()
                .map(|m| RecentMatchSummaryDto {
                    match_id: m.match_id,
                    map_id: m.map_id,
                    mode_id: m.mode_id,
                    kills: m.kills,
                    deaths: m.deaths,
                    score: m.score,
                    won: m.won,
                    abandoned: m.abandoned,
                    end_reason: m.end_reason.as_str().to_string(),
                    finished_at_unix: m.finished_at_unix,
                })
                .collect(),
        }
    }
}

/// Pluggable dedicated-server pool and match-reservation allocator trait.
pub trait ServerAllocator: Send + Sync {
    fn register_server(
        &self,
        req: ServerRegisterRequest,
        peer_ip: &str,
        now_unix: u64,
    ) -> Result<ServerRegisterResponse, AllocError>;
    fn authenticate_server(&self, server_id: &str, server_token: &str) -> bool;
    fn heartbeat(
        &self,
        req: ServerHeartbeatRequest,
        peer_ip: &str,
        now_unix: u64,
    ) -> Result<(ServerHeartbeatResponse, Option<ConfirmedReservation>), AllocError>;
    fn list_public_servers(&self, now_unix: u64) -> Vec<PublicServerInfo>;
    fn get_public_server(&self, server_id: &str, now_unix: u64) -> Option<PublicServerInfo>;
    fn list_idle_compatible_servers(
        &self,
        region: &str,
        protocol_version: u16,
        weapon_content_hash_hex: &str,
        min_players: usize,
        now_unix: u64,
    ) -> Vec<PublicServerInfo>;
    #[allow(clippy::too_many_arguments)]
    fn reserve_idle_server(
        &self,
        match_id: String,
        map_id: String,
        mode_id: u8,
        region: &str,
        protocol_version: u16,
        weapon_content_hash_hex: &str,
        expected_accounts: Vec<String>,
        now_unix: u64,
    ) -> Result<Option<PendingAllocation>, AllocError>;
    fn queue_cancel_for_server(&self, server_id: &str, match_id: &str);
    fn reap_stale_servers(&self, now_unix: u64) -> Vec<String>;
    fn server_status(&self, server_id: &str, now_unix: u64) -> Option<ServerPoolStatus>;
}

/// Emitted by `ServerAllocator::heartbeat` when a server confirms Phase 2 (`Pending -> Reserved`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfirmedReservation {
    pub match_id: String,
    pub server_id: String,
    pub public_host: String,
    pub public_port: u16,
    pub map_id: String,
    pub mode_id: u8,
}
