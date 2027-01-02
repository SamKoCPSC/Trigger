use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use godot::classes::http_client::Method as HttpMethod;
use godot::classes::Node;
use godot::prelude::*;
use trigger_core::{
    MatchEndReason, MatchOutcome, PROTOCOL_VERSION, ScoreboardEntry, ServerConfig,
    ServerPoolStatus, TeamId, TicketValidationContext, format_content_hash_hex,
    load_secret_env_or_file,
};

use crate::backend_http::{
    HttpSlot, MatchCancelPayload, MatchParticipantPayload, MatchResultPayload,
    ServerAssignmentPayload, ServerHeartbeatPayload, ServerHeartbeatReply, ServerRegisterPayload,
    ServerRegisterReply, extract_error_message,
};

const IDLE_HEARTBEAT_INTERVAL_MS: u64 = 1_000;
const BUSY_HEARTBEAT_INTERVAL_MS: u64 = 5_000;
const REGISTER_RETRY_INTERVAL_MS: u64 = 3_000;
const RESULT_DELIVERY_MAX_WINDOW_SEC: u64 = 120;

pub fn unix_now_sec() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[derive(Debug, Clone)]
pub enum ControlPlaneAction {
    ApplyAssignment {
        match_id: String,
        map_id: String,
        mode_id: u8,
    },
    CancelMatch {
        reason: String,
    },
    UpdatePendingReconnectSlots(usize),
    ShutdownAfterDrain,
}

#[derive(Debug, Clone)]
struct ActiveServerAssignment {
    match_id: String,
    map_id: String,
    mode_id: u8,
    expected_accounts: Vec<String>,
    reserved_at_unix: u64,
    live_started_at_unix: Option<u64>,
    entered_post_match: bool,
}

#[derive(Debug, Clone)]
struct AccountLedgerEntry {
    account_id: String,
    display_name: String,
    is_guest: bool,
    team_id: TeamId,
    kills: u16,
    deaths: u16,
    score: i32,
    active_peer_id: Option<i64>,
    disconnect_deadline_unix: Option<u64>,
    abandoned: bool,
}

#[derive(Debug, Clone)]
struct PendingResultDelivery {
    match_id: String,
    payload_json: String,
    first_attempt_unix: u64,
    next_retry_unix: u64,
    backoff_sec: u64,
}

/// Manages dedicated-server control-plane registration, heartbeats, two-phase assignment confirmation,
/// per-account match ledger + reconnect grace window, 60s start deadline, 2-minute result backoff,
/// and graceful `drain` teardown.
pub struct ServerControlPlane {
    backend_url: Option<String>,
    server_id: String,
    bootstrap_secret: String,
    ticket_secret: Vec<u8>,
    server_token: Option<String>,
    pool_status: ServerPoolStatus,
    draining_requested: bool,
    drain_shutdown_emitted: bool,
    reconnect_grace_sec: u64,
    match_start_deadline_sec: u64,
    active_assignment: Option<ActiveServerAssignment>,
    ledger: HashMap<String, AccountLedgerEntry>,
    peer_to_account: HashMap<i64, String>,
    connected_account_ids: Vec<String>,
    pending_result: Option<PendingResultDelivery>,
    awaiting_postmatch_teardown: bool,
    awaiting_cancel_teardown: bool,
    awaiting_map_switch: bool,
    heartbeat_slot: Option<HttpSlot>,
    result_slot: Option<HttpSlot>,
    cancel_slot: Option<HttpSlot>,
    next_heartbeat_ms: u64,
    next_register_ms: u64,
    force_heartbeat_now: bool,
}

impl ServerControlPlane {
    pub fn try_attach(parent: &mut Gd<Node>, cfg: &ServerConfig) -> Option<Self> {
        let ticket_secret = load_secret_env_or_file(
            "TRIGGER_TICKET_SECRET",
            "TRIGGER_TICKET_SECRET_FILE",
        )
        .unwrap_or_else(|e| {
            godot_warn!("[ControlPlane] {e}");
            None
        })
        .unwrap_or_default()
        .into_bytes();

        let bootstrap_secret = load_secret_env_or_file(
            "TRIGGER_BACKEND_SECRET",
            "TRIGGER_BACKEND_SECRET_FILE",
        )
        .unwrap_or_else(|e| {
            godot_warn!("[ControlPlane] {e}");
            None
        })
        .unwrap_or_default();

        if cfg.backend_url.is_none() && !cfg.require_ticket {
            return None;
        }

        let server_id = cfg
            .server_id
            .clone()
            .unwrap_or_else(|| format!("srv-{}", cfg.port));

        let (heartbeat_slot, result_slot, cancel_slot) = if cfg.backend_url.is_some() {
            let ca = cfg.backend_ca_file.as_deref();
            (
                Some(HttpSlot::attach(parent, "ServerControlHeartbeatHttp", ca)),
                Some(HttpSlot::attach(parent, "ServerControlResultHttp", ca)),
                Some(HttpSlot::attach(parent, "ServerControlCancelHttp", ca)),
            )
        } else {
            (None, None, None)
        };

        godot_print!(
            "[ControlPlane] Armed on server_id='{}' backend={} require_ticket={} public_lobby={} grace={}s start_deadline={}s",
            server_id,
            cfg.backend_url.as_deref().unwrap_or("<ticket-only>"),
            cfg.require_ticket,
            cfg.public_lobby,
            cfg.reconnect_grace_sec,
            cfg.match_start_deadline_sec,
        );

        Some(Self {
            backend_url: cfg.backend_url.clone(),
            server_id,
            bootstrap_secret,
            ticket_secret,
            server_token: None,
            pool_status: ServerPoolStatus::Idle,
            draining_requested: false,
            drain_shutdown_emitted: false,
            reconnect_grace_sec: u64::from(cfg.reconnect_grace_sec),
            match_start_deadline_sec: u64::from(cfg.match_start_deadline_sec),
            active_assignment: None,
            ledger: HashMap::new(),
            peer_to_account: HashMap::new(),
            connected_account_ids: Vec::new(),
            pending_result: None,
            awaiting_postmatch_teardown: false,
            awaiting_cancel_teardown: false,
            awaiting_map_switch: false,
            heartbeat_slot,
            result_slot,
            cancel_slot,
            next_heartbeat_ms: 0,
            next_register_ms: 0,
            force_heartbeat_now: true,
        })
    }

    pub fn pool_status(&self) -> ServerPoolStatus {
        self.pool_status
    }

    pub fn active_match_id(&self) -> Option<&str> {
        self.active_assignment.as_ref().map(|a| a.match_id.as_str())
    }

    pub fn is_tearing_down(&self) -> bool {
        self.awaiting_cancel_teardown || self.awaiting_postmatch_teardown
    }

    fn rebuild_connected_account_cache(&mut self) {
        self.connected_account_ids = self.peer_to_account.values().cloned().collect();
    }

    pub fn ticket_validation_context(
        &self,
        now_unix: u64,
        require_ticket: bool,
        public_lobby: bool,
    ) -> Option<TicketValidationContext<'_>> {
        if self.active_assignment.is_none() && !require_ticket {
            return None;
        }
        if self.ticket_secret.is_empty() {
            godot_warn!(
                "[ControlPlane] Ticket enforcement active but TRIGGER_TICKET_SECRET is empty."
            );
        }
        let (expected_match_id, expected_accounts) = match &self.active_assignment {
            Some(a) => (Some(a.match_id.as_str()), Some(a.expected_accounts.as_slice())),
            None => (None, None),
        };
        Some(TicketValidationContext {
            ticket_secret: &self.ticket_secret,
            server_id: &self.server_id,
            expected_match_id,
            expected_accounts,
            connected_account_ids: &self.connected_account_ids,
            allow_lobby_tickets: public_lobby && self.active_assignment.is_none(),
            now_unix,
        })
    }

    /// M1: Called by `GameWorld` immediately after `switch_map_and_mode` runs for an accepted
    /// assignment so Phase 2 confirmation heartbeat carries the new map/mode and only confirms
    /// if preparation succeeded.
    pub fn on_assignment_prepared(&mut self, ok: bool) {
        self.awaiting_map_switch = false;
        if ok {
            self.force_heartbeat_now = true;
        } else {
            godot_warn!("[ControlPlane] Assignment preparation failed — returning server to Idle.");
            self.clear_active_match();
        }
    }

    /// Registers an authenticated peer in the active-peer & matchmade ledger, returning:
    /// `(stale_peer_to_kick, restored_stats_if_rejoining, current_pending_reconnect_slots)`.
    pub fn on_authenticated_peer(
        &mut self,
        peer_id: i64,
        account_id: Option<String>,
        display_name: &str,
        team_id: TeamId,
        is_guest: bool,
    ) -> (Option<i64>, Option<(u16, u16, i32)>, usize) {
        let Some(acc_id) = account_id else {
            return (None, None, self.pending_reconnect_count());
        };

        // Transition Reserved -> InMatch on the first authenticated ticketed connect.
        if self.active_assignment.is_some() && self.pool_status == ServerPoolStatus::Reserved {
            self.pool_status = if self.draining_requested {
                ServerPoolStatus::Draining
            } else {
                ServerPoolStatus::InMatch
            };
            self.force_heartbeat_now = true;
        }

        // M7: Enforce duplicate-account deduplication uniformly for BOTH matchmade matches AND
        // open ticketed public lobbies.
        let mut stale_peer = self
            .peer_to_account
            .iter()
            .find_map(|(&pid, id)| (pid != peer_id && id == &acc_id).then_some(pid));
        if let Some(old_pid) = stale_peer {
            self.peer_to_account.remove(&old_pid);
        }

        let mut restored = None;
        if let Some(entry) = self.ledger.get_mut(&acc_id) {
            if let Some(old_peer) = entry.active_peer_id
                && old_peer != peer_id
            {
                self.peer_to_account.remove(&old_peer);
                stale_peer = Some(old_peer);
            }
            entry.active_peer_id = Some(peer_id);
            entry.disconnect_deadline_unix = None;
            entry.display_name = display_name.to_string();
            entry.team_id = team_id;
            restored = Some((entry.kills, entry.deaths, entry.score));
        } else if self.active_assignment.is_some() {
            self.ledger.insert(
                acc_id.clone(),
                AccountLedgerEntry {
                    account_id: acc_id.clone(),
                    display_name: display_name.to_string(),
                    is_guest,
                    team_id,
                    kills: 0,
                    deaths: 0,
                    score: 0,
                    active_peer_id: Some(peer_id),
                    disconnect_deadline_unix: None,
                    abandoned: false,
                },
            );
        }

        self.peer_to_account.insert(peer_id, acc_id);
        self.rebuild_connected_account_cache();
        (stale_peer, restored, self.pending_reconnect_count())
    }

    /// Updates ledger & reconnect grace state when a peer disconnects.
    /// Returns `Some(pending_reconnect_slots)` to pass to `MatchController::set_pending_reconnect_slots`
    /// BEFORE calling `MatchController::remove_peer`.
    pub fn on_peer_disconnected(
        &mut self,
        peer_id: i64,
        in_live_match: bool,
        now_unix: u64,
    ) -> Option<usize> {
        let acc_id = self.peer_to_account.remove(&peer_id)?;
        self.rebuild_connected_account_cache();
        let entry = self.ledger.get_mut(&acc_id)?;
        if entry.active_peer_id == Some(peer_id) {
            entry.active_peer_id = None;
            if in_live_match && self.active_assignment.is_some() {
                if self.reconnect_grace_sec > 0 {
                    entry.disconnect_deadline_unix =
                        Some(now_unix.saturating_add(self.reconnect_grace_sec));
                } else {
                    entry.abandoned = true;
                }
            }
        }
        Some(self.pending_reconnect_count())
    }

    pub fn sync_ledger_from_scoreboard(&mut self, rows: &[ScoreboardEntry]) {
        if self.active_assignment.is_none() {
            return;
        }
        for row in rows {
            if let Some(acc_id) = self.peer_to_account.get(&row.peer_id)
                && let Some(entry) = self.ledger.get_mut(acc_id)
            {
                entry.kills = row.kills;
                entry.deaths = row.deaths;
                entry.score = row.score;
                entry.team_id = row.team_id;
            }
        }
    }

    pub fn on_entered_live(&mut self, now_unix: u64) {
        if let Some(assign) = &mut self.active_assignment {
            assign.live_started_at_unix = Some(now_unix);
        }
    }

    /// N6: Called immediately when `MatchTransition::EnteredPostMatch { outcome, reason }` fires
    /// so final results are frozen and submitted with 2-minute exponential backoff (N5).
    pub fn on_entered_post_match(
        &mut self,
        outcome: MatchOutcome,
        reason: MatchEndReason,
        scoreboard: &[ScoreboardEntry],
        now_unix: u64,
    ) {
        self.sync_ledger_from_scoreboard(scoreboard);
        let Some(assign) = &mut self.active_assignment else {
            return;
        };
        assign.entered_post_match = true;
        let match_id = assign.match_id.clone();
        let map_id = assign.map_id.clone();
        let mode_id = assign.mode_id;
        let started = assign.live_started_at_unix.unwrap_or(assign.reserved_at_unix);

        let (winner_account_id, winner_team_id) = match outcome {
            MatchOutcome::PlayerWin { peer_id } => {
                (self.peer_to_account.get(&peer_id).cloned(), 0u8)
            }
            MatchOutcome::TeamWin { team_id } => (None, team_id),
            MatchOutcome::Draw | MatchOutcome::None => (None, 0u8),
        };

        let mut participants = Vec::with_capacity(self.ledger.len());
        for entry in self.ledger.values() {
            // L2: Do not penalize a player briefly disconnected inside their 30s grace window
            // if the match ended cleanly via ScoreLimit or TimeLimit.
            let abandoned = entry.abandoned
                || (reason == MatchEndReason::Forfeit && entry.active_peer_id.is_none());
            let won = if reason == MatchEndReason::Forfeit || abandoned {
                false
            } else if let Some(ref w_acc) = winner_account_id {
                w_acc == &entry.account_id
            } else if winner_team_id != 0 {
                entry.team_id == winner_team_id
            } else {
                false
            };
            participants.push(MatchParticipantPayload {
                account_id: entry.account_id.clone(),
                display_name: entry.display_name.clone(),
                is_guest: entry.is_guest,
                team_id: entry.team_id,
                kills: entry.kills,
                deaths: entry.deaths,
                score: entry.score,
                won,
                abandoned,
            });
        }

        let duration_sec = now_unix.saturating_sub(started) as u32;
        let payload = MatchResultPayload {
            match_id: match_id.clone(),
            server_id: self.server_id.clone(),
            map_id,
            mode_id,
            winner_account_id,
            winner_team_id,
            duration_sec,
            end_reason: reason.as_str().to_string(),
            participants,
        };

        if let Ok(payload_json) = serde_json::to_string(&payload) {
            self.pending_result = Some(PendingResultDelivery {
                match_id,
                payload_json,
                first_attempt_unix: now_unix,
                next_retry_unix: now_unix,
                backoff_sec: 2,
            });
        }
    }

    /// N6 + H3: Invoked on `MatchTransition::ReturnedToWarmup`. Only triggers post-match teardown
    /// if the match actually reached `PostMatch` (never on a `Countdown -> Warmup` disconnect!).
    pub fn on_post_match_finished(&mut self) -> bool {
        if !self
            .active_assignment
            .as_ref()
            .is_some_and(|a| a.entered_post_match)
        {
            return false;
        }
        self.awaiting_postmatch_teardown = true;
        true
    }

    /// N9: Triggered via stdin admin command `drain`. Returns `true` if already idle & ready to exit now.
    pub fn request_drain(&mut self, player_count: usize) -> bool {
        self.draining_requested = true;
        self.pool_status = ServerPoolStatus::Draining;
        self.force_heartbeat_now = true;
        self.active_assignment.is_none() && player_count == 0 && self.pending_result.is_none()
    }

    /// Periodic tick driver called from `GameWorld::step_server_tick`.
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        now_ms: u64,
        now_unix: u64,
        cfg: &ServerConfig,
        active_map_id: &str,
        active_mode_id: u8,
        player_count: usize,
        weapon_content_hash: u64,
    ) -> Vec<ControlPlaneAction> {
        let mut actions = Vec::new();
        let hash_hex = format_content_hash_hex(weapon_content_hash);

        // 1. Drain completed HTTP responses.
        self.drain_http_responses(now_ms, now_unix, &mut actions);

        // 2. Check reconnect grace expirations (N1).
        let mut expired_any = false;
        for entry in self.ledger.values_mut() {
            if let Some(deadline) = entry.disconnect_deadline_unix
                && now_unix >= deadline
            {
                entry.disconnect_deadline_unix = None;
                entry.abandoned = true;
                expired_any = true;
            }
        }
        if expired_any {
            actions.push(ControlPlaneAction::UpdatePendingReconnectSlots(
                self.pending_reconnect_count(),
            ));
        }

        // 3. Check 60s match-start no-show deadline (N3 + H2).
        if let Some(assign) = &self.active_assignment
            && assign.live_started_at_unix.is_none()
            && !self.awaiting_postmatch_teardown
            && !self.awaiting_cancel_teardown
            && now_unix.saturating_sub(assign.reserved_at_unix) >= self.match_start_deadline_sec
        {
            let mid = assign.match_id.clone();
            let present_accounts: Vec<String> = self
                .ledger
                .values()
                .filter(|e| e.active_peer_id.is_some())
                .map(|e| e.account_id.clone())
                .collect();
            self.send_match_cancel(&mid, present_accounts);
            self.awaiting_cancel_teardown = true;
            actions.push(ControlPlaneAction::CancelMatch {
                reason: "Match cancelled — a matched player failed to connect in time.".to_string(),
            });
        }

        // 4. Drive 2-minute exponential backoff for pending match results (N5).
        if let Some(pending) = &self.pending_result {
            if now_unix.saturating_sub(pending.first_attempt_unix) >= RESULT_DELIVERY_MAX_WINDOW_SEC
            {
                godot_warn!(
                    "[ControlPlane] Giving up on match '{}' result delivery after {}s.",
                    pending.match_id,
                    RESULT_DELIVERY_MAX_WINDOW_SEC
                );
                self.pending_result = None;
            } else if now_unix >= pending.next_retry_unix
                && let (Some(base_url), Some(token), Some(slot)) = (
                    &self.backend_url,
                    &self.server_token,
                    &mut self.result_slot,
                )
                && !slot.is_busy()
            {
                let url = format!("{base_url}/api/v1/matches/{}/result", pending.match_id);
                let _ = slot.send(
                    "result",
                    HttpMethod::POST,
                    &url,
                    &[
                        ("X-Trigger-Server-Id", &self.server_id),
                        ("X-Trigger-Server-Token", token),
                    ],
                    &pending.payload_json,
                );
            }
        }

        // 5. Complete post-match or cancel teardown ONLY once player_count == 0 AND in-flight
        // result/cancel HTTP calls have completed (H2/N5/N6).
        let cancel_busy = self.cancel_slot.as_ref().is_some_and(HttpSlot::is_busy);
        if player_count == 0
            && ((self.awaiting_postmatch_teardown && self.pending_result.is_none())
                || (self.awaiting_cancel_teardown && !cancel_busy))
        {
            self.clear_active_match();
        }

        if self.draining_requested
            && !self.drain_shutdown_emitted
            && self.active_assignment.is_none()
            && player_count == 0
            && self.pending_result.is_none()
        {
            self.drain_shutdown_emitted = true;
            actions.push(ControlPlaneAction::ShutdownAfterDrain);
        }

        // 6. Send registration or periodic heartbeat (~1s Idle, ~5s Busy, immediate on state change).
        // M1/H2: Defer heartbeat while awaiting local map/mode switch or cancel HTTP completion.
        if !self.awaiting_map_switch && !self.awaiting_cancel_teardown {
            self.maybe_send_heartbeat(
                now_ms,
                cfg,
                active_map_id,
                active_mode_id,
                player_count,
                hash_hex,
            );
        }

        actions
    }

    fn drain_http_responses(
        &mut self,
        now_ms: u64,
        now_unix: u64,
        actions: &mut Vec<ControlPlaneAction>,
    ) {
        if let Some(slot) = &self.heartbeat_slot {
            for out in slot.drain() {
                if out.tag == "register" {
                    if out.is_ok() {
                        if let Ok(reply) = serde_json::from_str::<ServerRegisterReply>(&out.body) {
                            godot_print!(
                                "[ControlPlane] Registered server '{}' -> {}:{}",
                                reply.server_id,
                                reply.public_host,
                                reply.public_port
                            );
                            self.server_token = Some(reply.server_token);
                            self.force_heartbeat_now = true;
                        }
                    } else {
                        godot_warn!(
                            "[ControlPlane] Register failed: {}",
                            extract_error_message(&out)
                        );
                        self.next_register_ms = now_ms.saturating_add(REGISTER_RETRY_INTERVAL_MS);
                    }
                } else if out.tag == "heartbeat" {
                    if out.is_ok() {
                        if let Ok(reply) = serde_json::from_str::<ServerHeartbeatReply>(&out.body) {
                            self.handle_heartbeat_reply(reply, now_unix, actions);
                        }
                    } else if out.is_unauthorized() {
                        godot_warn!("[ControlPlane] Heartbeat 401 — re-registering server.");
                        self.server_token = None;
                        self.next_register_ms = now_ms;
                    }
                }
            }
        }

        if let Some(slot) = &self.result_slot {
            for out in slot.drain() {
                if out.is_ok() {
                    if let Some(ref pending) = self.pending_result {
                        godot_print!(
                            "[ControlPlane] Match result for '{}' acknowledged (HTTP {}).",
                            pending.match_id,
                            out.status_code
                        );
                    }
                    self.pending_result = None;
                    self.force_heartbeat_now = true;
                } else if let Some(pending) = &mut self.pending_result {
                    if out.transport_ok
                        && (400..500).contains(&out.status_code)
                        && out.status_code != 401
                        && out.status_code != 429
                    {
                        godot_warn!(
                            "[ControlPlane] Match result rejected permanently (HTTP {}): {}",
                            out.status_code,
                            extract_error_message(&out)
                        );
                        self.pending_result = None;
                    } else {
                        godot_warn!(
                            "[ControlPlane] Match result upload failed ({}); retrying in {}s.",
                            extract_error_message(&out),
                            pending.backoff_sec
                        );
                        pending.next_retry_unix = now_unix.saturating_add(pending.backoff_sec);
                        pending.backoff_sec = (pending.backoff_sec * 2).min(30);
                    }
                }
            }
        }

        if let Some(slot) = &self.cancel_slot {
            let _ = slot.drain();
        }
    }

    fn maybe_send_heartbeat(
        &mut self,
        now_ms: u64,
        cfg: &ServerConfig,
        active_map_id: &str,
        active_mode_id: u8,
        player_count: usize,
        hash_hex: String,
    ) {
        let (Some(base_url), Some(slot)) = (&self.backend_url, &mut self.heartbeat_slot) else {
            return;
        };
        if slot.is_busy() {
            return;
        }
        if self.server_token.is_none() {
            if now_ms >= self.next_register_ms {
                let payload = ServerRegisterPayload {
                    server_id: self.server_id.clone(),
                    server_name: cfg.server_name.clone(),
                    region: cfg.region.clone(),
                    public_host: cfg.public_host.clone(),
                    public_port: cfg.effective_public_port(),
                    map_id: active_map_id.to_string(),
                    mode_id: active_mode_id,
                    max_players: cfg.max_players,
                    protocol_version: PROTOCOL_VERSION,
                    weapon_content_hash_hex: hash_hex,
                    require_ticket: cfg.require_ticket,
                    public_lobby: cfg.public_lobby,
                };
                if let Ok(body) = serde_json::to_string(&payload) {
                    let url = format!("{base_url}/api/v1/servers/register");
                    let _ = slot.send(
                        "register",
                        HttpMethod::POST,
                        &url,
                        &[("X-Trigger-Server-Secret", &self.bootstrap_secret)],
                        &body,
                    );
                    self.next_register_ms = now_ms.saturating_add(REGISTER_RETRY_INTERVAL_MS);
                }
            }
        } else if self.force_heartbeat_now || now_ms >= self.next_heartbeat_ms {
            let token = self.server_token.as_deref().unwrap_or("");
            let payload = ServerHeartbeatPayload {
                server_id: self.server_id.clone(),
                status: self.pool_status.as_str().to_string(),
                map_id: active_map_id.to_string(),
                mode_id: active_mode_id,
                player_count: player_count.min(u8::MAX as usize) as u8,
                max_players: cfg.max_players,
                protocol_version: PROTOCOL_VERSION,
                weapon_content_hash_hex: hash_hex,
                active_match_id: self.active_assignment.as_ref().map(|a| a.match_id.clone()),
                require_ticket: cfg.require_ticket,
                public_lobby: cfg.public_lobby,
                server_name: cfg.server_name.clone(),
                region: cfg.region.clone(),
                public_host: cfg.public_host.clone(),
                public_port: cfg.effective_public_port(),
            };
            if let Ok(body) = serde_json::to_string(&payload) {
                let url = format!("{base_url}/api/v1/servers/heartbeat");
                let _ = slot.send(
                    "heartbeat",
                    HttpMethod::POST,
                    &url,
                    &[
                        ("X-Trigger-Server-Id", &self.server_id),
                        ("X-Trigger-Server-Token", token),
                    ],
                    &body,
                );
                let interval = if self.pool_status == ServerPoolStatus::Idle {
                    IDLE_HEARTBEAT_INTERVAL_MS
                } else {
                    BUSY_HEARTBEAT_INTERVAL_MS
                };
                self.next_heartbeat_ms = now_ms.saturating_add(interval);
                self.force_heartbeat_now = false;
            }
        }
    }

    fn handle_heartbeat_reply(
        &mut self,
        reply: ServerHeartbeatReply,
        now_unix: u64,
        actions: &mut Vec<ControlPlaneAction>,
    ) {
        if let Some(cancel_id) = reply.cancel_match_id
            && self
                .active_assignment
                .as_ref()
                .is_some_and(|a| a.match_id == cancel_id)
        {
            godot_print!("[ControlPlane] Backend cancelled reservation '{cancel_id}'.");
            // H2: Kick connected peers and wait for player_count == 0 before advertising Idle.
            self.awaiting_cancel_teardown = true;
            actions.push(ControlPlaneAction::CancelMatch {
                reason: "Match reservation expired — returning to lobby.".to_string(),
            });
            return;
        }

        if let Some(assign) = reply.assignment {
            self.accept_assignment(assign, now_unix, actions);
        }
    }

    fn accept_assignment(
        &mut self,
        assign: ServerAssignmentPayload,
        now_unix: u64,
        actions: &mut Vec<ControlPlaneAction>,
    ) {
        if self.draining_requested {
            return;
        }
        if self
            .active_assignment
            .as_ref()
            .is_some_and(|a| a.match_id == assign.match_id)
        {
            return;
        }
        godot_print!(
            "[ControlPlane] Accepted assignment match_id='{}' map='{}' mode={} expected={} players.",
            assign.match_id,
            assign.map_id,
            assign.mode_id,
            assign.expected_accounts.len()
        );
        self.ledger.clear();
        self.peer_to_account.clear();
        self.connected_account_ids.clear();
        self.awaiting_postmatch_teardown = false;
        self.awaiting_cancel_teardown = false;
        self.awaiting_map_switch = true;
        self.active_assignment = Some(ActiveServerAssignment {
            match_id: assign.match_id.clone(),
            map_id: assign.map_id.clone(),
            mode_id: assign.mode_id,
            expected_accounts: assign.expected_accounts,
            reserved_at_unix: now_unix,
            live_started_at_unix: None,
            entered_post_match: false,
        });
        self.pool_status = ServerPoolStatus::Reserved;
        actions.push(ControlPlaneAction::ApplyAssignment {
            match_id: assign.match_id,
            map_id: assign.map_id,
            mode_id: assign.mode_id,
        });
    }

    fn send_match_cancel(&mut self, match_id: &str, present_accounts: Vec<String>) {
        if let (Some(base_url), Some(token), Some(slot)) = (
            &self.backend_url,
            &self.server_token,
            &mut self.cancel_slot,
        ) && !slot.is_busy()
            && let Ok(body) = serde_json::to_string(&MatchCancelPayload { present_accounts })
        {
            let url = format!("{base_url}/api/v1/matches/{match_id}/cancel");
            let _ = slot.send(
                "cancel",
                HttpMethod::POST,
                &url,
                &[
                    ("X-Trigger-Server-Id", &self.server_id),
                    ("X-Trigger-Server-Token", token),
                ],
                &body,
            );
        }
    }

    fn clear_active_match(&mut self) {
        self.active_assignment = None;
        self.ledger.clear();
        self.peer_to_account.clear();
        self.connected_account_ids.clear();
        self.awaiting_postmatch_teardown = false;
        self.awaiting_cancel_teardown = false;
        self.awaiting_map_switch = false;
        self.pool_status = if self.draining_requested {
            ServerPoolStatus::Draining
        } else {
            ServerPoolStatus::Idle
        };
        self.force_heartbeat_now = true;
    }

    fn pending_reconnect_count(&self) -> usize {
        self.ledger
            .values()
            .filter(|e| e.disconnect_deadline_unix.is_some())
            .count()
    }
}
