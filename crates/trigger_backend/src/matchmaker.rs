use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use trigger_core::{
    DEFAULT_MAP_ID, JoinTicketClaims, QueueState, ServerPoolStatus, TEAM_ALPHA, TEAM_BRAVO,
    TEAM_FFA, TeamId, TicketKind, is_team_mode_id, parse_content_hash_hex, sign_join_ticket,
};

use crate::allocator::WarmPoolAllocator;
use crate::auth::random_hex;
use crate::traits::{
    AllocError, AssignmentState, ConfirmedReservation, JwtClaims, MatchmakingStatusDto,
    ServerAllocator, StatsStore,
};

#[derive(Debug, Clone)]
struct QueueEntry {
    account_id: String,
    display_name: String,
    is_guest: bool,
    mode_id: u8,
    region: String,
    protocol_version: u16,
    weapon_content_hash_hex: String,
    queued_at_unix: u64,
    last_poll_unix: u64,
    priority: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveMatchPhase {
    Pending,
    Reserved,
    InMatch,
}

#[derive(Debug, Clone)]
struct ActivePlayerSlot {
    account_id: String,
    display_name: String,
    is_guest: bool,
    team_hint: TeamId,
    mode_id: u8,
    region: String,
    protocol_version: u16,
    weapon_content_hash_hex: String,
    last_poll_unix: u64,
    matched_delivered: bool,
}

impl ActivePlayerSlot {
    fn into_priority_entry(self, queued_at_unix: u64, last_poll_unix: u64) -> QueueEntry {
        QueueEntry {
            account_id: self.account_id,
            display_name: self.display_name,
            is_guest: self.is_guest,
            mode_id: self.mode_id,
            region: self.region,
            protocol_version: self.protocol_version,
            weapon_content_hash_hex: self.weapon_content_hash_hex,
            queued_at_unix,
            last_poll_unix,
            priority: true,
        }
    }
}

#[derive(Debug, Clone)]
struct ActiveMatch {
    match_id: String,
    server_id: String,
    public_host: String,
    public_port: u16,
    map_id: String,
    mode_id: u8,
    phase: ActiveMatchPhase,
    created_at_unix: u64,
    confirmed_at_unix: Option<u64>,
    players: Vec<ActivePlayerSlot>,
}

#[derive(Default)]
struct MatchmakerState {
    queue: Vec<QueueEntry>,
    matches: HashMap<String, ActiveMatch>,
    account_to_match: HashMap<String, String>,
}

/// Coordinates matchmaking queues, group sizing, two-phase server allocation, rejoin tickets,
/// no-show priority re-queueing, and open public-lobby ticket issuance.
pub struct MatchmakerService<S: StatsStore> {
    allocator: Arc<WarmPoolAllocator<S>>,
    store: Arc<S>,
    ticket_secret: Vec<u8>,
    mm_min_players: usize,
    mm_fill_wait_sec: u64,
    queue_poll_ttl_sec: u64,
    pending_timeout_sec: u64,
    reserved_timeout_sec: u64,
    ticket_ttl_sec: u64,
    state: Mutex<MatchmakerState>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct LobbyJoinTicketResponse {
    pub server_id: String,
    pub public_host: String,
    pub public_port: u16,
    pub map_id: String,
    pub mode_id: u8,
    pub join_ticket: String,
    pub expires_at_unix: u64,
}

impl<S: StatsStore> MatchmakerService<S> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        allocator: Arc<WarmPoolAllocator<S>>,
        store: Arc<S>,
        ticket_secret: impl Into<Vec<u8>>,
        mm_min_players: usize,
        mm_fill_wait_sec: u64,
        queue_poll_ttl_sec: u64,
        pending_timeout_sec: u64,
        reserved_timeout_sec: u64,
        ticket_ttl_sec: u64,
    ) -> Self {
        Self {
            allocator,
            store,
            ticket_secret: ticket_secret.into(),
            mm_min_players: mm_min_players.max(1),
            mm_fill_wait_sec,
            queue_poll_ttl_sec: queue_poll_ttl_sec.max(2),
            pending_timeout_sec: pending_timeout_sec.max(3),
            reserved_timeout_sec: reserved_timeout_sec.max(5),
            ticket_ttl_sec: ticket_ttl_sec.max(15),
            state: Mutex::new(MatchmakerState::default()),
        }
    }

    pub fn enqueue(
        &self,
        claims: &JwtClaims,
        mode_id: u8,
        region: &str,
        protocol_version: u16,
        weapon_content_hash_hex: &str,
        now_unix: u64,
    ) -> Result<MatchmakingStatusDto, AllocError> {
        if parse_content_hash_hex(weapon_content_hash_hex).is_none() {
            return Err(AllocError::InvalidInput(
                "weapon_content_hash_hex must be valid hex.".to_string(),
            ));
        }
        let region = if region.trim().is_empty() {
            "local".to_string()
        } else {
            region.trim().to_ascii_lowercase()
        };
        let hash_hex = weapon_content_hash_hex.trim().to_ascii_lowercase();

        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        self.housekeep_locked(&mut st, now_unix);

        if let Some(dto) = self.build_active_match_status(&mut st, &claims.sub, now_unix)? {
            return Ok(dto);
        }

        if let Some(existing) = st.queue.iter_mut().find(|q| q.account_id == claims.sub) {
            existing.display_name = claims.display_name.clone();
            existing.mode_id = mode_id;
            existing.region = region;
            existing.protocol_version = protocol_version;
            existing.weapon_content_hash_hex = hash_hex;
            existing.last_poll_unix = now_unix;
        } else {
            st.queue.push(QueueEntry {
                account_id: claims.sub.clone(),
                display_name: claims.display_name.clone(),
                is_guest: claims.is_guest,
                mode_id,
                region,
                protocol_version,
                weapon_content_hash_hex: hash_hex,
                queued_at_unix: now_unix,
                last_poll_unix: now_unix,
                priority: false,
            });
        }

        self.try_form_matches_locked(&mut st, now_unix)?;
        self.status_for_account_locked(&mut st, &claims.sub, now_unix)
    }

    pub fn poll_status(
        &self,
        claims: &JwtClaims,
        now_unix: u64,
    ) -> Result<MatchmakingStatusDto, AllocError> {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        self.housekeep_locked(&mut st, now_unix);

        if let Some(entry) = st.queue.iter_mut().find(|q| q.account_id == claims.sub) {
            entry.last_poll_unix = now_unix;
            self.try_form_matches_locked(&mut st, now_unix)?;
        }

        self.status_for_account_locked(&mut st, &claims.sub, now_unix)
    }

    pub fn leave_queue(&self, account_id: &str) -> bool {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let before = st.queue.len();
        st.queue.retain(|q| q.account_id != account_id);
        st.queue.len() != before
    }

    /// Invoked when a dedicated server heartbeat confirms Phase 2 (`Pending -> Reserved`).
    pub fn on_server_confirmed_reservation(&self, confirmed: ConfirmedReservation, now_unix: u64) {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(m) = st.matches.get_mut(&confirmed.match_id) {
            m.phase = ActiveMatchPhase::Reserved;
            m.confirmed_at_unix = Some(now_unix);
            m.public_host = confirmed.public_host;
            m.public_port = confirmed.public_port;
            m.map_id = confirmed.map_id;
            m.mode_id = confirmed.mode_id;
        }
    }

    /// Keeps in-memory match phases synced with server-authoritative heartbeats.
    pub fn on_server_heartbeat_status(
        &self,
        server_id: &str,
        status: ServerPoolStatus,
        active_match_id: Option<&str>,
    ) {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        match status {
            ServerPoolStatus::InMatch => {
                if let Some(mid) = active_match_id
                    && let Some(m) = st.matches.get_mut(mid)
                    && m.server_id == server_id
                {
                    m.phase = ActiveMatchPhase::InMatch;
                }
            }
            ServerPoolStatus::Idle if active_match_id.is_none() => {
                let finished_ids: Vec<String> = st
                    .matches
                    .values()
                    .filter(|m| m.server_id == server_id && m.phase != ActiveMatchPhase::Pending)
                    .map(|m| m.match_id.clone())
                    .collect();
                for mid in finished_ids {
                    Self::remove_match_locked(&mut st, &mid);
                }
            }
            _ => {}
        }
    }

    /// Removes finalized match tracking once `POST /api/v1/matches/{id}/result` succeeds.
    pub fn on_match_finalized(&self, match_id: &str) {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        Self::remove_match_locked(&mut st, match_id);
    }

    /// Handles N3 (`POST /api/v1/matches/{id}/cancel`): cancels a match whose 60s start deadline
    /// expired due to no-shows, records no stats, and priority-requeues present players.
    pub fn cancel_match_no_show(
        &self,
        match_id: &str,
        server_id: &str,
        present_accounts: &[String],
        now_unix: u64,
    ) -> Result<(), AllocError> {
        let assignment = self
            .store
            .get_assignment(match_id)
            .map_err(|e| AllocError::Internal(e.to_string()))?
            .ok_or_else(|| AllocError::NotFound(format!("unknown match_id '{match_id}'")))?;
        if assignment.server_id != server_id {
            return Err(AllocError::Unauthorized(
                "match_id belongs to a different server.".to_string(),
            ));
        }
        if matches!(
            assignment.state,
            AssignmentState::Finalized | AssignmentState::Cancelled | AssignmentState::Unreported
        ) {
            return Ok(());
        }

        self.store
            .update_assignment_state(match_id, AssignmentState::Cancelled, now_unix)
            .map_err(|e| AllocError::Internal(e.to_string()))?;

        let no_show_accounts: Vec<String> = assignment
            .expected_accounts
            .iter()
            .filter(|acc| !present_accounts.iter().any(|p| p == *acc))
            .cloned()
            .collect();
        eprintln!(
            "{}",
            serde_json::json!({
                "event": "match_cancelled_no_show",
                "match_id": match_id,
                "server_id": server_id,
                "present_accounts": present_accounts,
                "no_show_accounts": no_show_accounts,
                "ts": now_unix,
            })
        );

        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(m) = Self::remove_match_locked(&mut st, match_id) {
            for slot in m.players {
                if present_accounts.iter().any(|id| id == &slot.account_id)
                    && !st.queue.iter().any(|q| q.account_id == slot.account_id)
                {
                    st.queue
                        .insert(0, slot.into_priority_entry(now_unix, now_unix));
                }
            }
        }
        Ok(())
    }

    /// Mints a short-lived `TicketKind::Lobby` join ticket (`match_id = ""`) for an open public server.
    pub fn issue_lobby_ticket(
        &self,
        server_id: &str,
        claims: &JwtClaims,
        now_unix: u64,
    ) -> Result<LobbyJoinTicketResponse, AllocError> {
        let srv = self
            .allocator
            .is_open_public_lobby(server_id, now_unix)
            .ok_or_else(|| {
                AllocError::NotFound(
                    "Server is unavailable, full, or currently assigned to a matchmade game."
                        .to_string(),
                )
            })?;

        let ticket_id = format!(
            "ltkt_{}",
            random_hex(8).map_err(|e| AllocError::Internal(e.to_string()))?
        );
        let exp_unix = now_unix.saturating_add(self.ticket_ttl_sec);
        let ticket_claims = JoinTicketClaims {
            ticket_id,
            kind: TicketKind::Lobby,
            account_id: claims.sub.clone(),
            display_name: claims.display_name.clone(),
            server_id: srv.server_id.clone(),
            match_id: String::new(),
            map_id: srv.map_id.clone(),
            mode_id: srv.mode_id,
            team_hint: TEAM_FFA,
            is_guest: claims.is_guest,
            iat_unix: now_unix,
            exp_unix,
        };
        let join_ticket = sign_join_ticket(&ticket_claims, &self.ticket_secret)
            .map_err(|e| AllocError::Internal(e.to_string()))?;

        Ok(LobbyJoinTicketResponse {
            server_id: srv.server_id,
            public_host: srv.public_host,
            public_port: srv.public_port,
            map_id: srv.map_id,
            mode_id: srv.mode_id,
            join_ticket,
            expires_at_unix: exp_unix,
        })
    }

    /// Runs periodic housekeeping (stale server reaping, queue TTL eviction, reservation timeouts).
    pub fn tick_housekeeping(&self, now_unix: u64) {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        self.housekeep_locked(&mut st, now_unix);
    }

    fn housekeep_locked(&self, st: &mut MatchmakerState, now_unix: u64) {
        // 1. Reap dead servers and cancel any Pending/Reserved/InMatch entries bound to them.
        let reaped_servers = self.allocator.reap_stale_servers(now_unix);
        if !reaped_servers.is_empty() {
            let dead_matches: Vec<(String, ActiveMatchPhase)> = st
                .matches
                .values()
                .filter(|m| reaped_servers.iter().any(|sid| sid == &m.server_id))
                .map(|m| (m.match_id.clone(), m.phase))
                .collect();
            for (mid, phase) in dead_matches {
                let target_state = if phase == ActiveMatchPhase::InMatch {
                    AssignmentState::Unreported
                } else {
                    AssignmentState::Cancelled
                };
                let _ = self
                    .store
                    .update_assignment_state(&mid, target_state, now_unix);
                if let Some(m) = Self::remove_match_locked(st, &mid)
                    && phase != ActiveMatchPhase::InMatch
                {
                    self.requeue_live_pollers(st, m.players, now_unix);
                }
            }
        }

        // 2. Evict queued clients whose status poll went silent past queue_poll_ttl_sec (H6).
        st.queue
            .retain(|q| now_unix.saturating_sub(q.last_poll_unix) <= self.queue_poll_ttl_sec);

        // 3. Expire unconfirmed Pending (>10s) or unjoined Reserved (>45s) assignments.
        let expired: Vec<(String, String)> = st
            .matches
            .values()
            .filter_map(|m| match m.phase {
                ActiveMatchPhase::Pending
                    if now_unix.saturating_sub(m.created_at_unix) > self.pending_timeout_sec =>
                {
                    Some((m.match_id.clone(), m.server_id.clone()))
                }
                ActiveMatchPhase::Reserved
                    if now_unix.saturating_sub(m.confirmed_at_unix.unwrap_or(m.created_at_unix))
                        > self.reserved_timeout_sec =>
                {
                    Some((m.match_id.clone(), m.server_id.clone()))
                }
                _ => None,
            })
            .collect();

        for (mid, sid) in expired {
            self.allocator.queue_cancel_for_server(&sid, &mid);
            let _ = self
                .store
                .update_assignment_state(&mid, AssignmentState::Cancelled, now_unix);
            if let Some(m) = Self::remove_match_locked(st, &mid) {
                self.requeue_live_pollers(st, m.players, now_unix);
            }
        }
    }

    fn requeue_live_pollers(
        &self,
        st: &mut MatchmakerState,
        players: Vec<ActivePlayerSlot>,
        now_unix: u64,
    ) {
        for slot in players {
            if now_unix.saturating_sub(slot.last_poll_unix) <= self.queue_poll_ttl_sec
                && !st.queue.iter().any(|q| q.account_id == slot.account_id)
            {
                let last_poll = slot.last_poll_unix;
                st.queue.insert(0, slot.into_priority_entry(now_unix, last_poll));
            }
        }
    }

    fn try_form_matches_locked(
        &self,
        st: &mut MatchmakerState,
        now_unix: u64,
    ) -> Result<(), AllocError> {
        // Group queued entries by compatible (mode_id, region, protocol_version, weapon_content_hash_hex).
        let mut buckets: HashMap<(u8, String, u16, String), Vec<usize>> = HashMap::new();
        for (idx, entry) in st.queue.iter().enumerate() {
            buckets
                .entry((
                    entry.mode_id,
                    entry.region.clone(),
                    entry.protocol_version,
                    entry.weapon_content_hash_hex.clone(),
                ))
                .or_default()
                .push(idx);
        }

        let mut consumed_accounts = Vec::new();

        for ((mode_id, region, protocol_version, hash_hex), mut indices) in buckets {
            if indices.len() < self.mm_min_players {
                continue;
            }
            // Prioritize players returned from cancelled matches, then earliest queued_at.
            indices.sort_by_key(|&i| (!st.queue[i].priority, st.queue[i].queued_at_unix));

            let idle_servers = self.allocator.list_idle_compatible_servers(
                &region,
                protocol_version,
                &hash_hex,
                self.mm_min_players,
                now_unix,
            );
            let Some(first_server) = idle_servers.first() else {
                continue;
            };

            let mode_max: usize = 16;
            let cap = mode_max.min(usize::from(first_server.max_players));
            let oldest_wait = now_unix.saturating_sub(st.queue[indices[0]].queued_at_unix);
            // Wait up to mm_fill_wait_sec unless we already filled the lobby cap.
            if indices.len() < cap && oldest_wait < self.mm_fill_wait_sec {
                continue;
            }

            let take_count = indices.len().min(cap);
            let chosen_indices = &indices[..take_count];
            let expected_accounts: Vec<String> = chosen_indices
                .iter()
                .map(|&i| st.queue[i].account_id.clone())
                .collect();

            let match_id = format!(
                "match_{}",
                random_hex(10).map_err(|e| AllocError::Internal(e.to_string()))?
            );
            let map_id = if first_server.map_id.is_empty() {
                DEFAULT_MAP_ID.to_string()
            } else {
                first_server.map_id.clone()
            };

            let Some(alloc) = self.allocator.reserve_idle_server(
                match_id.clone(),
                map_id,
                mode_id,
                &region,
                protocol_version,
                &hash_hex,
                expected_accounts,
                now_unix,
            )?
            else {
                continue;
            };

            let team_mode = is_team_mode_id(mode_id);
            let mut players = Vec::with_capacity(take_count);
            for (slot_idx, &q_idx) in chosen_indices.iter().enumerate() {
                let q = &st.queue[q_idx];
                let team_hint = if team_mode {
                    if slot_idx % 2 == 0 {
                        TEAM_ALPHA
                    } else {
                        TEAM_BRAVO
                    }
                } else {
                    TEAM_FFA
                };
                players.push(ActivePlayerSlot {
                    account_id: q.account_id.clone(),
                    display_name: q.display_name.clone(),
                    is_guest: q.is_guest,
                    team_hint,
                    mode_id: q.mode_id,
                    region: q.region.clone(),
                    protocol_version: q.protocol_version,
                    weapon_content_hash_hex: q.weapon_content_hash_hex.clone(),
                    last_poll_unix: q.last_poll_unix,
                    matched_delivered: false,
                });
                consumed_accounts.push(q.account_id.clone());
                st.account_to_match
                    .insert(q.account_id.clone(), match_id.clone());
            }

            st.matches.insert(
                match_id.clone(),
                ActiveMatch {
                    match_id,
                    server_id: alloc.server_id,
                    public_host: alloc.public_host,
                    public_port: alloc.public_port,
                    map_id: alloc.map_id,
                    mode_id: alloc.mode_id,
                    phase: ActiveMatchPhase::Pending,
                    created_at_unix: now_unix,
                    confirmed_at_unix: None,
                    players,
                },
            );
        }

        if !consumed_accounts.is_empty() {
            st.queue
                .retain(|q| !consumed_accounts.iter().any(|id| id == &q.account_id));
        }
        Ok(())
    }

    fn status_for_account_locked(
        &self,
        st: &mut MatchmakerState,
        account_id: &str,
        now_unix: u64,
    ) -> Result<MatchmakingStatusDto, AllocError> {
        if let Some(dto) = self.build_active_match_status(st, account_id, now_unix)? {
            return Ok(dto);
        }
        if let Some(entry) = st.queue.iter().find(|q| q.account_id == account_id) {
            let bucket_count = st
                .queue
                .iter()
                .filter(|q| {
                    q.mode_id == entry.mode_id
                        && q.region == entry.region
                        && q.protocol_version == entry.protocol_version
                        && q.weapon_content_hash_hex == entry.weapon_content_hash_hex
                })
                .count();
            return Ok(MatchmakingStatusDto {
                state: QueueState::Queued.as_str().to_string(),
                queued_count: bucket_count,
                wait_sec: now_unix.saturating_sub(entry.queued_at_unix),
                match_id: None,
                server_id: None,
                public_host: None,
                public_port: None,
                map_id: None,
                mode_id: Some(entry.mode_id),
                team_hint: None,
                join_ticket: None,
            });
        }
        Ok(MatchmakingStatusDto::idle())
    }

    fn build_active_match_status(
        &self,
        st: &mut MatchmakerState,
        account_id: &str,
        now_unix: u64,
    ) -> Result<Option<MatchmakingStatusDto>, AllocError> {
        let Some(match_id) = st.account_to_match.get(account_id).cloned() else {
            return Ok(None);
        };
        let Some(m) = st.matches.get_mut(&match_id) else {
            st.account_to_match.remove(account_id);
            return Ok(None);
        };
        let player_count = m.players.len();
        let Some(slot) = m.players.iter_mut().find(|p| p.account_id == account_id) else {
            return Ok(None);
        };
        slot.last_poll_unix = now_unix;

        match m.phase {
            ActiveMatchPhase::Pending => Ok(Some(MatchmakingStatusDto {
                state: QueueState::Preparing.as_str().to_string(),
                queued_count: player_count,
                wait_sec: now_unix.saturating_sub(m.created_at_unix),
                match_id: Some(m.match_id.clone()),
                server_id: Some(m.server_id.clone()),
                public_host: None,
                public_port: None,
                map_id: Some(m.map_id.clone()),
                mode_id: Some(m.mode_id),
                team_hint: Some(slot.team_hint),
                join_ticket: None,
            })),
            ActiveMatchPhase::Reserved | ActiveMatchPhase::InMatch => {
                let state = if m.phase == ActiveMatchPhase::InMatch && slot.matched_delivered {
                    QueueState::InMatchRejoin
                } else {
                    slot.matched_delivered = true;
                    QueueState::Matched
                };
                let ticket_id = format!(
                    "mtkt_{}",
                    random_hex(8).map_err(|e| AllocError::Internal(e.to_string()))?
                );
                let claims = JoinTicketClaims {
                    ticket_id,
                    kind: TicketKind::Matchmade,
                    account_id: slot.account_id.clone(),
                    display_name: slot.display_name.clone(),
                    server_id: m.server_id.clone(),
                    match_id: m.match_id.clone(),
                    map_id: m.map_id.clone(),
                    mode_id: m.mode_id,
                    team_hint: slot.team_hint,
                    is_guest: slot.is_guest,
                    iat_unix: now_unix,
                    exp_unix: now_unix.saturating_add(self.ticket_ttl_sec),
                };
                let join_ticket = sign_join_ticket(&claims, &self.ticket_secret)
                    .map_err(|e| AllocError::Internal(e.to_string()))?;
                Ok(Some(MatchmakingStatusDto {
                    state: state.as_str().to_string(),
                    queued_count: player_count,
                    wait_sec: now_unix.saturating_sub(m.created_at_unix),
                    match_id: Some(m.match_id.clone()),
                    server_id: Some(m.server_id.clone()),
                    public_host: Some(m.public_host.clone()),
                    public_port: Some(m.public_port),
                    map_id: Some(m.map_id.clone()),
                    mode_id: Some(m.mode_id),
                    team_hint: Some(slot.team_hint),
                    join_ticket: Some(join_ticket),
                }))
            }
        }
    }

    fn remove_match_locked(st: &mut MatchmakerState, match_id: &str) -> Option<ActiveMatch> {
        let removed = st.matches.remove(match_id)?;
        for p in &removed.players {
            if st.account_to_match.get(&p.account_id).map(String::as_str) == Some(match_id) {
                st.account_to_match.remove(&p.account_id);
            }
        }
        Some(removed)
    }
}
