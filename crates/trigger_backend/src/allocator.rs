use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};

use trigger_core::{
    MatchAssignment, PublicServerInfo, ServerPoolStatus, constant_time_eq, parse_content_hash_hex,
    sanitize_map_id, sha256_hex,
};

use crate::auth::random_hex;
use crate::rate_limit::{is_globally_routable_ip, is_valid_public_host};
use crate::traits::{
    AllocError, AssignmentState, ConfirmedReservation, MatchAssignmentDto, PendingAllocation,
    PersistedAssignment, RegisteredServerRecord, ServerAllocator, ServerHeartbeatRequest,
    ServerHeartbeatResponse, ServerRegisterRequest, ServerRegisterResponse, StatsStore,
};

#[derive(Debug, Clone)]
struct PoolServer {
    server_id: String,
    server_name: String,
    region: String,
    public_host: String,
    public_port: u16,
    status: ServerPoolStatus,
    map_id: String,
    mode_id: u8,
    player_count: u8,
    max_players: u8,
    protocol_version: u16,
    weapon_content_hash_hex: String,
    require_ticket: bool,
    public_lobby: bool,
    last_seen_unix: u64,
    active_match_id: Option<String>,
    pending_assignment: Option<MatchAssignment>,
    pending_cancel_match_id: Option<String>,
}

impl PoolServer {
    fn is_fresh(&self, now_unix: u64, timeout_sec: u64) -> bool {
        now_unix.saturating_sub(self.last_seen_unix) <= timeout_sec
    }

    fn is_idle_compatible(
        &self,
        target_region: &str,
        protocol_version: u16,
        target_hash: &str,
        min_players: usize,
        now_unix: u64,
        timeout_sec: u64,
    ) -> bool {
        self.is_fresh(now_unix, timeout_sec)
            && self.status == ServerPoolStatus::Idle
            && self.player_count == 0
            && usize::from(self.max_players) >= min_players
            && self.pending_assignment.is_none()
            && self.active_match_id.is_none()
            && self.protocol_version == protocol_version
            && self.weapon_content_hash_hex == target_hash
            && (target_region.is_empty() || target_region == "any" || self.region == target_region)
    }

    fn to_public_info(&self) -> PublicServerInfo {
        PublicServerInfo {
            server_id: self.server_id.clone(),
            server_name: self.server_name.clone(),
            region: self.region.clone(),
            public_host: self.public_host.clone(),
            public_port: self.public_port,
            status: self.status,
            map_id: self.map_id.clone(),
            mode_id: self.mode_id,
            player_count: self.player_count,
            max_players: self.max_players,
            protocol_version: self.protocol_version,
            weapon_content_hash_hex: self.weapon_content_hash_hex.clone(),
            requires_ticket: self.require_ticket,
        }
    }
}

/// Default warm-pool dedicated server allocator backed by SQLite assignment/token persistence.
pub struct WarmPoolAllocator<S: StatsStore> {
    store: Arc<S>,
    allow_loopback_hosts: bool,
    heartbeat_timeout_sec: u64,
    servers: Mutex<HashMap<String, PoolServer>>,
}

impl<S: StatsStore> WarmPoolAllocator<S> {
    pub fn new(store: Arc<S>, allow_loopback_hosts: bool, heartbeat_timeout_sec: u64) -> Self {
        Self {
            store,
            allow_loopback_hosts,
            heartbeat_timeout_sec: heartbeat_timeout_sec.max(3),
            servers: Mutex::new(HashMap::new()),
        }
    }

    fn resolve_public_host(
        &self,
        explicit: Option<&str>,
        peer_ip: &str,
    ) -> Result<String, AllocError> {
        if let Some(raw) = explicit.map(str::trim).filter(|s| !s.is_empty()) {
            if is_valid_public_host(raw, self.allow_loopback_hosts) {
                return Ok(raw.to_string());
            }
            return Err(AllocError::InvalidInput(format!(
                "public_host '{raw}' is not a valid globally routable host; configure --public-host with a public IP or DNS name."
            )));
        }

        if let Ok(ip) = peer_ip.trim().parse::<IpAddr>()
            && (is_globally_routable_ip(ip) || (self.allow_loopback_hosts && ip.is_loopback()))
        {
            return Ok(ip.to_string());
        }

        Err(AllocError::InvalidInput(format!(
            "public_host was omitted and peer source IP '{peer_ip}' is not globally routable. Pass --public-host=<public_ip_or_dns> when starting the dedicated server."
        )))
    }

    pub fn is_open_public_lobby(&self, server_id: &str, now_unix: u64) -> Option<PublicServerInfo> {
        let map = self.servers.lock().unwrap_or_else(|e| e.into_inner());
        let srv = map.get(server_id)?;
        if !srv.is_fresh(now_unix, self.heartbeat_timeout_sec) {
            return None;
        }
        if !srv.public_lobby
            || srv.status != ServerPoolStatus::Idle
            || srv.pending_assignment.is_some()
            || srv.active_match_id.is_some()
        {
            return None;
        }
        Some(srv.to_public_info())
    }
}

impl<S: StatsStore> ServerAllocator for WarmPoolAllocator<S> {
    fn register_server(
        &self,
        req: ServerRegisterRequest,
        peer_ip: &str,
        now_unix: u64,
    ) -> Result<ServerRegisterResponse, AllocError> {
        let server_id = req.server_id.trim();
        if server_id.is_empty()
            || server_id.len() > 64
            || !server_id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Err(AllocError::InvalidInput(
                "server_id must be 1-64 ASCII alphanumeric/'-'/'_' chars.".to_string(),
            ));
        }
        if req.public_port == 0 {
            return Err(AllocError::InvalidInput(
                "public_port must be in 1..=65535.".to_string(),
            ));
        }
        if req.max_players == 0 || req.max_players > 32 {
            return Err(AllocError::InvalidInput(
                "max_players must be in 1..=32.".to_string(),
            ));
        }
        if parse_content_hash_hex(&req.weapon_content_hash_hex).is_none() {
            return Err(AllocError::InvalidInput(
                "weapon_content_hash_hex must be valid 16-char hex.".to_string(),
            ));
        }

        let public_host = self.resolve_public_host(req.public_host.as_deref(), peer_ip)?;

        let mut map = self.servers.lock().unwrap_or_else(|e| e.into_inner());
        let active_in_memory = map
            .get(server_id)
            .is_some_and(|existing| existing.is_fresh(now_unix, self.heartbeat_timeout_sec));
        // M6: Also check SQLite registered_servers after a backend restart so a live server's
        // token_hash cannot be hijacked before its next heartbeat arrives.
        let active_in_store = !active_in_memory
            && self
                .store
                .get_registered_server(server_id)
                .map_err(|e| AllocError::Internal(e.to_string()))?
                .is_some_and(|rec| {
                    now_unix.saturating_sub(rec.last_seen_at) <= self.heartbeat_timeout_sec
                });
        if active_in_memory || active_in_store {
            return Err(AllocError::Conflict(format!(
                "server_id '{server_id}' is currently active and cannot be re-registered until its heartbeat expires."
            )));
        }

        let server_token = format!(
            "srvt_{}",
            random_hex(32).map_err(|e| AllocError::Internal(e.to_string()))?
        );
        let token_hash = sha256_hex(server_token.as_bytes());
        self.store
            .upsert_registered_server(&RegisteredServerRecord {
                server_id: server_id.to_string(),
                token_hash,
                public_host: public_host.clone(),
                public_port: req.public_port,
                registered_at: now_unix,
                last_seen_at: now_unix,
            })
            .map_err(|e| AllocError::Internal(e.to_string()))?;

        let region = if req.region.trim().is_empty() {
            "local".to_string()
        } else {
            req.region.trim().to_ascii_lowercase()
        };
        let server_name = if req.server_name.trim().is_empty() {
            server_id.to_string()
        } else {
            req.server_name.trim().chars().take(48).collect()
        };

        map.insert(
            server_id.to_string(),
            PoolServer {
                server_id: server_id.to_string(),
                server_name,
                region,
                public_host: public_host.clone(),
                public_port: req.public_port,
                status: ServerPoolStatus::Idle,
                map_id: sanitize_map_id(&req.map_id).to_string(),
                mode_id: req.mode_id,
                player_count: 0,
                max_players: req.max_players,
                protocol_version: req.protocol_version,
                weapon_content_hash_hex: req.weapon_content_hash_hex.to_ascii_lowercase(),
                require_ticket: req.require_ticket,
                public_lobby: req.public_lobby,
                last_seen_unix: now_unix,
                active_match_id: None,
                pending_assignment: None,
                pending_cancel_match_id: None,
            },
        );

        Ok(ServerRegisterResponse {
            server_id: server_id.to_string(),
            server_token,
            public_host,
            public_port: req.public_port,
            server_time_unix: now_unix,
        })
    }

    fn authenticate_server(&self, server_id: &str, server_token: &str) -> bool {
        if server_id.is_empty() || server_token.is_empty() {
            return false;
        }
        let Ok(Some(rec)) = self.store.get_registered_server(server_id) else {
            return false;
        };
        let presented_hash = sha256_hex(server_token.as_bytes());
        constant_time_eq(presented_hash.as_bytes(), rec.token_hash.as_bytes())
    }

    fn heartbeat(
        &self,
        req: ServerHeartbeatRequest,
        peer_ip: &str,
        now_unix: u64,
    ) -> Result<(ServerHeartbeatResponse, Option<ConfirmedReservation>), AllocError> {
        let status = ServerPoolStatus::from_str_opt(&req.status)
            .ok_or_else(|| AllocError::InvalidInput(format!("invalid status '{}'", req.status)))?;
        if parse_content_hash_hex(&req.weapon_content_hash_hex).is_none() {
            return Err(AllocError::InvalidInput(
                "invalid weapon_content_hash_hex".to_string(),
            ));
        }

        let _ = self.store.touch_registered_server(&req.server_id, now_unix);

        let mut map = self.servers.lock().unwrap_or_else(|e| e.into_inner());
        if !map.contains_key(&req.server_id) {
            // H5: Rehydrate transparently after backend restart using either a validated request
            // public_host or the validated endpoint persisted in SQLite (never unvalidated peer_ip).
            let persisted = self
                .store
                .get_registered_server(&req.server_id)
                .map_err(|e| AllocError::Internal(e.to_string()))?;
            let host_override = req
                .public_host
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .or_else(|| {
                    persisted
                        .as_ref()
                        .map(|r| r.public_host.as_str())
                        .filter(|s| !s.is_empty())
                });
            let public_host = self.resolve_public_host(host_override, peer_ip)?;
            let public_port = req
                .public_port
                .filter(|&p| p != 0)
                .or_else(|| persisted.as_ref().map(|r| r.public_port).filter(|&p| p != 0))
                .unwrap_or(7777);
            map.insert(
                req.server_id.clone(),
                PoolServer {
                    server_id: req.server_id.clone(),
                    server_name: req
                        .server_name
                        .clone()
                        .unwrap_or_else(|| req.server_id.clone()),
                    region: req
                        .region
                        .clone()
                        .unwrap_or_else(|| "local".to_string())
                        .to_ascii_lowercase(),
                    public_host,
                    public_port,
                    status,
                    map_id: String::new(),
                    mode_id: 0,
                    player_count: 0,
                    max_players: 1,
                    protocol_version: 0,
                    weapon_content_hash_hex: String::new(),
                    require_ticket: false,
                    public_lobby: false,
                    last_seen_unix: now_unix,
                    active_match_id: None,
                    pending_assignment: None,
                    pending_cancel_match_id: None,
                },
            );
        }
        let srv = map.get_mut(&req.server_id).expect("server inserted above");

        // Server is authoritative for its own status & live state.
        srv.status = status;
        srv.map_id = sanitize_map_id(&req.map_id).to_string();
        srv.mode_id = req.mode_id;
        srv.player_count = req.player_count;
        srv.max_players = req.max_players.clamp(1, 32);
        srv.protocol_version = req.protocol_version;
        srv.weapon_content_hash_hex = req.weapon_content_hash_hex.to_ascii_lowercase();
        srv.require_ticket = req.require_ticket;
        srv.public_lobby = req.public_lobby;
        srv.active_match_id = req.active_match_id.clone();
        srv.last_seen_unix = now_unix;

        let mut confirmed = None;

        // Phase 2 confirmation: server acknowledged our pending assignment and transitioned to Reserved/InMatch.
        if let Some(pending) = srv.pending_assignment.as_ref()
            && matches!(status, ServerPoolStatus::Reserved | ServerPoolStatus::InMatch)
            && req.active_match_id.as_deref() == Some(pending.match_id.as_str())
        {
            let target_state = if status == ServerPoolStatus::InMatch {
                AssignmentState::InMatch
            } else {
                AssignmentState::Reserved
            };
            let _ = self.store.transition_assignment_for_server(
                &pending.match_id,
                &srv.server_id,
                target_state,
                now_unix,
            );
            confirmed = Some(ConfirmedReservation {
                match_id: pending.match_id.clone(),
                server_id: srv.server_id.clone(),
                public_host: srv.public_host.clone(),
                public_port: srv.public_port,
                map_id: pending.map_id.clone(),
                mode_id: pending.mode_id,
            });
            srv.pending_assignment = None;
        } else if status == ServerPoolStatus::InMatch
            && let Some(ref mid) = req.active_match_id
        {
            // H1: Guarded transition prevents late heartbeats from reopening finalized/cancelled
            // matches or mutating another server's assignment row.
            let _ = self.store.transition_assignment_for_server(
                mid,
                &srv.server_id,
                AssignmentState::InMatch,
                now_unix,
            );
        } else if status == ServerPoolStatus::Idle && req.active_match_id.is_none() {
            // N5 cleanup: if server returned to Idle without finalizing an InMatch assignment, mark Unreported.
            if let Ok(unreported) = self
                .store
                .mark_stale_in_match_unreported(&srv.server_id, now_unix)
            {
                for mid in unreported {
                    eprintln!(
                        "{{\"event\":\"match_unreported\",\"server_id\":\"{}\",\"match_id\":\"{}\",\"ts\":{}}}",
                        srv.server_id, mid, now_unix
                    );
                }
            }
        }

        let assignment_dto = srv.pending_assignment.as_ref().map(MatchAssignmentDto::from);
        let cancel_match_id = srv.pending_cancel_match_id.take();

        Ok((
            ServerHeartbeatResponse {
                ok: true,
                assignment: assignment_dto,
                cancel_match_id,
                server_time_unix: now_unix,
            },
            confirmed,
        ))
    }

    fn list_public_servers(&self, now_unix: u64) -> Vec<PublicServerInfo> {
        let map = self.servers.lock().unwrap_or_else(|e| e.into_inner());
        let mut out: Vec<PublicServerInfo> = map
            .values()
            .filter(|s| {
                s.is_fresh(now_unix, self.heartbeat_timeout_sec)
                    && s.status != ServerPoolStatus::Draining
                    && s.public_lobby
            })
            .map(PoolServer::to_public_info)
            .collect();
        out.sort_by(|a, b| a.server_id.cmp(&b.server_id));
        out
    }

    fn get_public_server(&self, server_id: &str, now_unix: u64) -> Option<PublicServerInfo> {
        let map = self.servers.lock().unwrap_or_else(|e| e.into_inner());
        let s = map.get(server_id)?;
        if !s.is_fresh(now_unix, self.heartbeat_timeout_sec) {
            return None;
        }
        Some(s.to_public_info())
    }

    fn list_idle_compatible_servers(
        &self,
        region: &str,
        protocol_version: u16,
        weapon_content_hash_hex: &str,
        min_players: usize,
        now_unix: u64,
    ) -> Vec<PublicServerInfo> {
        let target_region = region.trim().to_ascii_lowercase();
        let target_hash = weapon_content_hash_hex.trim().to_ascii_lowercase();
        let map = self.servers.lock().unwrap_or_else(|e| e.into_inner());
        let mut out: Vec<PublicServerInfo> = map
            .values()
            .filter(|s| {
                s.is_idle_compatible(
                    &target_region,
                    protocol_version,
                    &target_hash,
                    min_players,
                    now_unix,
                    self.heartbeat_timeout_sec,
                )
            })
            .map(PoolServer::to_public_info)
            .collect();
        out.sort_by(|a, b| a.server_id.cmp(&b.server_id));
        out
    }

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
    ) -> Result<Option<PendingAllocation>, AllocError> {
        let target_region = region.trim().to_ascii_lowercase();
        let target_hash = weapon_content_hash_hex.trim().to_ascii_lowercase();
        let needed_players = expected_accounts.len();

        let mut map = self.servers.lock().unwrap_or_else(|e| e.into_inner());
        let chosen_id = map
            .values()
            .filter(|s| {
                s.is_idle_compatible(
                    &target_region,
                    protocol_version,
                    &target_hash,
                    needed_players,
                    now_unix,
                    self.heartbeat_timeout_sec,
                )
            })
            .map(|s| s.server_id.clone())
            .min();

        let Some(server_id) = chosen_id else {
            return Ok(None);
        };

        // Persist Pending assignment to SQLite BEFORE exposing it to the server heartbeat.
        self.store
            .create_match_assignment(&PersistedAssignment {
                match_id: match_id.clone(),
                server_id: server_id.clone(),
                map_id: map_id.clone(),
                mode_id,
                expected_accounts: expected_accounts.clone(),
                state: AssignmentState::Pending,
                created_at: now_unix,
                updated_at: now_unix,
            })
            .map_err(|e| AllocError::Internal(e.to_string()))?;

        let srv = map.get_mut(&server_id).unwrap();
        srv.pending_assignment = Some(MatchAssignment {
            match_id: match_id.clone(),
            map_id: map_id.clone(),
            mode_id,
            expected_accounts,
            assigned_at_unix: now_unix,
        });

        Ok(Some(PendingAllocation {
            match_id,
            server_id,
            public_host: srv.public_host.clone(),
            public_port: srv.public_port,
            map_id,
            mode_id,
            max_players: srv.max_players,
        }))
    }

    fn queue_cancel_for_server(&self, server_id: &str, match_id: &str) {
        let mut map = self.servers.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(srv) = map.get_mut(server_id) {
            if srv
                .pending_assignment
                .as_ref()
                .is_some_and(|a| a.match_id == match_id)
            {
                srv.pending_assignment = None;
            }
            srv.pending_cancel_match_id = Some(match_id.to_string());
        }
    }

    fn reap_stale_servers(&self, now_unix: u64) -> Vec<String> {
        let mut map = self.servers.lock().unwrap_or_else(|e| e.into_inner());
        let stale: Vec<String> = map
            .iter()
            .filter(|(_, s)| now_unix.saturating_sub(s.last_seen_unix) > self.heartbeat_timeout_sec)
            .map(|(id, _)| id.clone())
            .collect();
        for id in &stale {
            map.remove(id);
            let _ = self.store.delete_registered_server(id);
        }
        stale
    }

    fn server_status(&self, server_id: &str, now_unix: u64) -> Option<ServerPoolStatus> {
        let map = self.servers.lock().unwrap_or_else(|e| e.into_inner());
        let s = map.get(server_id)?;
        if now_unix.saturating_sub(s.last_seen_unix) > self.heartbeat_timeout_sec {
            return None;
        }
        Some(s.status)
    }
}
