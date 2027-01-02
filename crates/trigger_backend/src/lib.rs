pub mod allocator;
pub mod auth;
pub mod config;
pub mod http_server;
pub mod matchmaker;
pub mod rate_limit;
pub mod sqlite_store;
pub mod traits;

pub use allocator::WarmPoolAllocator;
pub use auth::{
    ACCESS_TOKEN_TTL_SEC, Argon2Semaphore, GUEST_REFRESH_TOKEN_TTL_SEC, LocalAuthProvider,
    REFRESH_TOKEN_TTL_SEC, sign_hs256_jwt, verify_hs256_jwt,
};
pub use config::{
    BackendConfig, DEFAULT_BIND_ADDR, DEFAULT_DB_PATH, MAX_HTTP_BODY_BYTES,
    MAX_HTTP_HEADERS_BYTES, MIN_PRODUCTION_SECRET_BYTES,
};
pub use http_server::{BackendApp, RunningBackend, unix_now};
pub use matchmaker::{LobbyJoinTicketResponse, MatchmakerService};
pub use rate_limit::{
    IpRateLimiter, is_globally_routable_ip, is_valid_public_host, resolve_client_ip,
};
pub use sqlite_store::SqliteStore;
pub use traits::{
    AccountRecord, AccountStore, AllocError, AssignmentState, AuthError, AuthProvider, AuthSession,
    ConfirmedReservation, JwtClaims, LoginRequest, MatchAssignmentDto, MatchParticipantResultDto,
    MatchResultReportDto, MatchmakingStatusDto, NewAccount, PendingAllocation, PersistedAssignment,
    PlayerProfileStatsDto, PublicServerInfoDto, RecentMatchSummaryDto, RecordResultOutcome,
    RefreshConsumeOutcome, RefreshTokenRecord, RegisterRequest, RegisteredServerRecord,
    ServerAllocator, ServerHeartbeatRequest, ServerHeartbeatResponse, ServerRegisterRequest,
    ServerRegisterResponse, StatsStore, StoreError,
};
