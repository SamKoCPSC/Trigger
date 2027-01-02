use std::collections::VecDeque;

use crate::{
    PROTOCOL_VERSION, TeamId, TicketError, TicketKind, sanitize_player_name, verify_join_ticket,
};

/// Policy configuration for per-peer handshake gating, rate limiting, anti-speedhack budgeting,
/// and strike-based auto-disconnect.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PeerGuardConfig {
    pub handshake_timeout_ms: u64,
    pub max_packets_per_sec: f64,
    pub packet_burst_capacity: f64,
    pub max_ticks_per_sec: f64,
    pub tick_burst_capacity: f64,
    pub strike_window_ms: u64,
    pub max_strikes_before_kick: usize,
}

impl PeerGuardConfig {
    pub const DEFAULT: Self = Self {
        handshake_timeout_ms: 5_000,
        max_packets_per_sec: 110.0,
        packet_burst_capacity: 24.0,
        max_ticks_per_sec: 64.0 * 1.08,
        tick_burst_capacity: 24.0,
        strike_window_ms: 10_000,
        max_strikes_before_kick: 20,
    };
}

impl Default for PeerGuardConfig {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Optional ticket enforcement context supplied to `PeerGuard::handle_hello` when a server
/// requires signed join tickets (`--require-ticket` or an active control-plane `MatchAssignment`).
#[derive(Debug, Clone, Copy)]
pub struct TicketValidationContext<'a> {
    pub ticket_secret: &'a [u8],
    pub server_id: &'a str,
    pub expected_match_id: Option<&'a str>,
    pub expected_accounts: Option<&'a [String]>,
    pub connected_account_ids: &'a [String],
    pub allow_lobby_tickets: bool,
    pub now_unix: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HandshakeResult {
    Accepted {
        display_name: String,
        account_id: Option<String>,
        team_hint: Option<TeamId>,
        is_guest: bool,
    },
    Rejected {
        reason: String,
    },
    ProtocolViolation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuardVerdict {
    Allow,
    Drop,
    Kick { reason: &'static str },
}

enum HandshakeState {
    Pending { connected_at_ms: u64 },
    Authenticated { display_name: String },
}

struct TokenBucket {
    tokens: f64,
    capacity: f64,
    refill_per_sec: f64,
    last_refill_ms: u64,
}

impl TokenBucket {
    fn new(now_ms: u64, capacity: f64, refill_per_sec: f64) -> Self {
        Self {
            tokens: capacity,
            capacity,
            refill_per_sec,
            last_refill_ms: now_ms,
        }
    }

    fn try_consume(&mut self, now_ms: u64, cost: f64) -> bool {
        if now_ms > self.last_refill_ms {
            let elapsed_sec = (now_ms - self.last_refill_ms) as f64 / 1000.0;
            self.tokens = (self.tokens + elapsed_sec * self.refill_per_sec).min(self.capacity);
            self.last_refill_ms = now_ms;
        }
        if self.tokens + 1e-9 >= cost {
            self.tokens = (self.tokens - cost).max(0.0);
            true
        } else {
            false
        }
    }
}

/// Per-peer server boundary guard enforcing handshake completion, packet rate limits,
/// anti-speedhack tick-rate budgets, and rolling strike-window kicks.
pub struct PeerGuard {
    config: PeerGuardConfig,
    handshake: HandshakeState,
    packet_bucket: TokenBucket,
    tick_bucket: TokenBucket,
    strikes: VecDeque<u64>,
}

impl PeerGuard {
    pub fn new(now_ms: u64, config: PeerGuardConfig) -> Self {
        Self {
            handshake: HandshakeState::Pending {
                connected_at_ms: now_ms,
            },
            packet_bucket: TokenBucket::new(
                now_ms,
                config.packet_burst_capacity,
                config.max_packets_per_sec,
            ),
            tick_bucket: TokenBucket::new(
                now_ms,
                config.tick_burst_capacity,
                config.max_ticks_per_sec,
            ),
            strikes: VecDeque::with_capacity(config.max_strikes_before_kick + 1),
            config,
        }
    }

    pub fn is_authenticated(&self) -> bool {
        matches!(self.handshake, HandshakeState::Authenticated { .. })
    }

    pub fn display_name(&self) -> Option<&str> {
        match &self.handshake {
            HandshakeState::Authenticated { display_name } => Some(display_name.as_str()),
            HandshakeState::Pending { .. } => None,
        }
    }

    pub fn check_handshake_timeout(&self, now_ms: u64) -> Option<&'static str> {
        match self.handshake {
            HandshakeState::Pending { connected_at_ms }
                if now_ms.saturating_sub(connected_at_ms) > self.config.handshake_timeout_ms =>
            {
                Some("Handshake timed out. Please try reconnecting.")
            }
            _ => None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn handle_hello(
        &mut self,
        peer_id: i64,
        protocol_version: u16,
        sim_tick_rate: u16,
        weapon_content_hash: u64,
        raw_name: &str,
        join_ticket: &str,
        active_players: usize,
        max_players: usize,
        expected_tick_rate: u16,
        expected_weapon_content_hash: u64,
        ticket_ctx: Option<&TicketValidationContext<'_>>,
    ) -> HandshakeResult {
        if self.is_authenticated() {
            return HandshakeResult::ProtocolViolation;
        }
        if protocol_version != PROTOCOL_VERSION {
            return HandshakeResult::Rejected {
                reason: format!(
                    "Protocol version mismatch (server v{PROTOCOL_VERSION}, client v{protocol_version})."
                ),
            };
        }
        if sim_tick_rate != expected_tick_rate {
            return HandshakeResult::Rejected {
                reason: format!(
                    "Simulation tick rate mismatch (server {expected_tick_rate} Hz, client {sim_tick_rate} Hz)."
                ),
            };
        }
        if weapon_content_hash != expected_weapon_content_hash {
            return HandshakeResult::Rejected {
                reason: format!(
                    "Weapon config mismatch (server 0x{expected_weapon_content_hash:016x}, client 0x{weapon_content_hash:016x}). Update your client build or config/weapons files."
                ),
            };
        }
        let (display_name, account_id, team_hint, is_guest, is_duplicate_reconnect) =
            if let Some(ctx) = ticket_ctx {
                if join_ticket.is_empty() {
                    return HandshakeResult::Rejected {
                        reason: "This server requires a signed join ticket from matchmaking or the server browser.".to_string(),
                    };
                }
                let claims = match verify_join_ticket(join_ticket, ctx.ticket_secret, ctx.now_unix) {
                    Ok(c) => c,
                    Err(TicketError::Expired) => {
                        return HandshakeResult::Rejected {
                            reason: "Join ticket expired. Request a new ticket from matchmaking or the server browser.".to_string(),
                        };
                    }
                    Err(TicketError::NotYetValid) => {
                        return HandshakeResult::Rejected {
                            reason: "Join ticket timestamp is ahead of server clock (check NTP sync).".to_string(),
                        };
                    }
                    Err(_) => {
                        return HandshakeResult::Rejected {
                            reason: "Invalid join ticket signature or payload.".to_string(),
                        };
                    }
                };

                if claims.server_id != ctx.server_id {
                    return HandshakeResult::Rejected {
                        reason: "Join ticket was issued for a different game server.".to_string(),
                    };
                }

                if let Some(expected_match_id) = ctx.expected_match_id {
                    if claims.kind != TicketKind::Matchmade || claims.match_id != expected_match_id {
                        return HandshakeResult::Rejected {
                            reason: "Join ticket does not match this server's active match assignment.".to_string(),
                        };
                    }
                    if let Some(expected_accounts) = ctx.expected_accounts
                        && !expected_accounts.iter().any(|id| id == &claims.account_id)
                    {
                        return HandshakeResult::Rejected {
                            reason: "Account is not assigned to this match.".to_string(),
                        };
                    }
                } else if !ctx.allow_lobby_tickets
                    || claims.kind != TicketKind::Lobby
                    || !claims.match_id.is_empty()
                {
                    return HandshakeResult::Rejected {
                        reason: "Server is not currently accepting lobby join tickets.".to_string(),
                    };
                }

                let already_connected = ctx
                    .connected_account_ids
                    .iter()
                    .any(|id| id == &claims.account_id);
                let name = sanitize_player_name(&claims.display_name, peer_id);
                (
                    name,
                    Some(claims.account_id),
                    Some(claims.team_hint),
                    claims.is_guest,
                    already_connected,
                )
            } else {
                (
                    sanitize_player_name(raw_name, peer_id),
                    None,
                    None,
                    false,
                    false,
                )
            };

        if active_players >= max_players && !is_duplicate_reconnect {
            return HandshakeResult::Rejected {
                reason: format!("Server is full ({max_players}/{max_players} players)."),
            };
        }

        self.handshake = HandshakeState::Authenticated {
            display_name: display_name.clone(),
        };
        HandshakeResult::Accepted {
            display_name,
            account_id,
            team_hint,
            is_guest,
        }
    }

    pub fn allow_packet(&mut self, now_ms: u64) -> GuardVerdict {
        if self.packet_bucket.try_consume(now_ms, 1.0) {
            GuardVerdict::Allow
        } else {
            self.record_violation(now_ms, "Disconnected: packet rate limit exceeded.")
        }
    }

    pub fn allow_input_ticks(&mut self, now_ms: u64, new_tick_count: usize) -> GuardVerdict {
        if new_tick_count == 0 {
            return GuardVerdict::Allow;
        }
        if self.tick_bucket.try_consume(now_ms, new_tick_count as f64) {
            GuardVerdict::Allow
        } else {
            self.record_violation(now_ms, "Disconnected: abnormal input tick rate detected.")
        }
    }

    pub fn record_violation(&mut self, now_ms: u64, reason: &'static str) -> GuardVerdict {
        self.prune_strikes(now_ms);
        self.strikes.push_back(now_ms);
        if self.strikes.len() >= self.config.max_strikes_before_kick {
            GuardVerdict::Kick { reason }
        } else {
            GuardVerdict::Drop
        }
    }

    pub fn strike_count(&mut self, now_ms: u64) -> usize {
        self.prune_strikes(now_ms);
        self.strikes.len()
    }

    fn prune_strikes(&mut self, now_ms: u64) {
        let cutoff = now_ms.saturating_sub(self.config.strike_window_ms);
        while self.strikes.front().is_some_and(|&ts| ts < cutoff) {
            self.strikes.pop_front();
        }
    }
}
