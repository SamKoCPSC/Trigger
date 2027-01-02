use std::collections::{BTreeMap, HashMap};

use crate::map::ControlPointState;

pub type TeamId = u8;
pub const TEAM_FFA: TeamId = 0;
pub const TEAM_ALPHA: TeamId = 1;
pub const TEAM_BRAVO: TeamId = 2;
pub const MAX_TEAMS: usize = 2;
pub const MODE_FFA_DEATHMATCH: u8 = 0;
pub const MODE_TEAM_DEATHMATCH: u8 = 1;
pub const MODE_TEAM_CONTROL_POINT: u8 = 2;

pub const fn team_name(team_id: TeamId) -> &'static str {
    match team_id {
        TEAM_ALPHA => "ALPHA",
        TEAM_BRAVO => "BRAVO",
        _ => "FFA",
    }
}

pub const fn team_score_index(team_id: TeamId) -> Option<usize> {
    match team_id {
        TEAM_ALPHA => Some(0),
        TEAM_BRAVO => Some(1),
        _ => None,
    }
}

pub fn parse_mode_id(raw: &str) -> Option<u8> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "0" | "ffa" | "dm" | "deathmatch" => Some(MODE_FFA_DEATHMATCH),
        "1" | "tdm" | "team" | "team_deathmatch" => Some(MODE_TEAM_DEATHMATCH),
        "2" | "control" | "cp" | "koth" | "control_point" | "team_control_point" => {
            Some(MODE_TEAM_CONTROL_POINT)
        }
        _ => None,
    }
}

pub const fn mode_slug(mode_id: u8) -> &'static str {
    match mode_id {
        MODE_FFA_DEATHMATCH => "ffa",
        MODE_TEAM_DEATHMATCH => "tdm",
        MODE_TEAM_CONTROL_POINT => "control",
        _ => "ffa",
    }
}

pub const fn is_team_mode_id(mode_id: u8) -> bool {
    matches!(mode_id, MODE_TEAM_DEATHMATCH | MODE_TEAM_CONTROL_POINT)
}

/// Server-authoritative match lifecycle phase.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MatchPhase {
    #[default]
    Warmup = 0,
    Countdown = 1,
    Live = 2,
    PostMatch = 3,
}

impl MatchPhase {
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Warmup),
            1 => Some(Self::Countdown),
            2 => Some(Self::Live),
            3 => Some(Self::PostMatch),
            _ => None,
        }
    }

    #[inline]
    pub const fn allows_movement(self) -> bool {
        matches!(self, Self::Warmup | Self::Live)
    }

    #[inline]
    pub const fn allows_combat(self) -> bool {
        matches!(self, Self::Warmup | Self::Live)
    }

    #[inline]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Warmup => "WARMUP",
            Self::Countdown => "COUNTDOWN",
            Self::Live => "LIVE",
            Self::PostMatch => "POST-MATCH",
        }
    }
}

/// Whether a connected peer participates as a spawned combatant or observes as a spectator.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PeerRole {
    #[default]
    Active = 0,
    Spectator = 1,
}

impl PeerRole {
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Active),
            1 => Some(Self::Spectator),
            _ => None,
        }
    }
}

/// Mode-agnostic match outcome supporting individual (FFA), team-based, and draw endings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MatchOutcome {
    #[default]
    None,
    PlayerWin { peer_id: i64 },
    TeamWin { team_id: TeamId },
    Draw,
}

/// Mode-neutral match rule configuration (parseable from dedicated server CLI flags).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MatchConfig {
    pub mode_id: u8,
    pub score_limit: i32,
    pub match_duration_sec: u16,
    pub warmup_duration_sec: u16,
    pub countdown_duration_sec: u16,
    pub post_match_duration_sec: u16,
    pub min_players: u8,
}

impl MatchConfig {
    pub const DEFAULT: Self = Self {
        mode_id: MODE_FFA_DEATHMATCH,
        score_limit: 10,
        match_duration_sec: 300,
        warmup_duration_sec: 15,
        countdown_duration_sec: 3,
        post_match_duration_sec: 8,
        min_players: 2,
    };

    pub fn from_cli_args<I, S>(args: I) -> (Self, Vec<String>)
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut cfg = Self::DEFAULT;
        let warnings = cfg.apply_cli_args(args);
        (cfg, warnings)
    }

    pub fn apply_cli_args<I, S>(&mut self, args: I) -> Vec<String>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        fn parse_bounded<T>(
            arg: &str,
            val: &str,
            range: std::ops::RangeInclusive<T>,
            slot: &mut T,
            warnings: &mut Vec<String>,
        ) where
            T: std::str::FromStr + PartialOrd + std::fmt::Display,
        {
            match val.parse::<T>() {
                Ok(v) if range.contains(&v) => *slot = v,
                _ => warnings.push(format!(
                    "[Match] Invalid {arg}; expected {}..={}, keeping {}.",
                    range.start(),
                    range.end(),
                    *slot
                )),
            }
        }

        let mut warnings = Vec::new();
        for raw in args {
            let arg = raw.as_ref();
            let Some((flag, val)) = arg.split_once('=') else {
                continue;
            };
            match flag {
                "--mode" => match parse_mode_id(val) {
                    Some(m) => self.mode_id = m,
                    None => warnings.push(format!(
                        "[Match] Invalid {arg}; expected ffa|tdm|control (or 0|1|2), keeping {}.",
                        mode_slug(self.mode_id)
                    )),
                },
                "--score-limit" => {
                    parse_bounded(arg, val, 1..=9999, &mut self.score_limit, &mut warnings);
                }
                "--match-sec" => {
                    parse_bounded(
                        arg,
                        val,
                        5..=3600,
                        &mut self.match_duration_sec,
                        &mut warnings,
                    );
                }
                "--warmup-sec" => {
                    parse_bounded(
                        arg,
                        val,
                        1..=300,
                        &mut self.warmup_duration_sec,
                        &mut warnings,
                    );
                }
                "--countdown-sec" => {
                    parse_bounded(
                        arg,
                        val,
                        1..=15,
                        &mut self.countdown_duration_sec,
                        &mut warnings,
                    );
                }
                "--postmatch-sec" => {
                    parse_bounded(
                        arg,
                        val,
                        1..=60,
                        &mut self.post_match_duration_sec,
                        &mut warnings,
                    );
                }
                "--min-players" => {
                    parse_bounded(arg, val, 1..=16, &mut self.min_players, &mut warnings);
                }
                _ => {}
            }
        }
        warnings
    }
}

impl Default for MatchConfig {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Compact per-peer scoreboard row replicated over `ServerMessage::Scoreboard`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScoreboardEntry {
    pub peer_id: i64,
    pub role: PeerRole,
    pub team_id: TeamId,
    pub is_ready: bool,
    pub is_alive: bool,
    pub score: i32,
    pub kills: u16,
    pub deaths: u16,
    pub ping_ms: u16,
}

impl ScoreboardEntry {
    pub const WIRE_SIZE: usize = 21;
}

/// Replicated match-level state snapshot sent over `ServerMessage::MatchState`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MatchStateSnapshot {
    pub mode_id: u8,
    pub phase: MatchPhase,
    pub phase_ticks_remaining: u32,
    pub score_limit: i32,
    pub min_players: u8,
    pub outcome: MatchOutcome,
    pub team_scores: [i32; MAX_TEAMS],
    pub round_number: u16,
    pub objective_owner: TeamId,
    pub objective_capturing: TeamId,
    pub objective_progress: u8,
    pub objective_contested: bool,
}

/// Mode-agnostic gameplay events processed by `GameModeRules`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchEvent {
    Elimination {
        killer_id: i64,
        victim_id: i64,
        is_headshot: bool,
    },
    ObjectiveScored {
        peer_id: i64,
        team_id: TeamId,
        points: i32,
    },
    Tick,
}

/// Explicit cause for a match entering `PostMatch`, allowing matchmade servers to distinguish
/// legitimate score/time finishes from low-population forfeits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MatchEndReason {
    #[default]
    ScoreLimit,
    TimeLimit,
    Forfeit,
}

impl MatchEndReason {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ScoreLimit => "score_limit",
            Self::TimeLimit => "time_limit",
            Self::Forfeit => "forfeit",
        }
    }

    pub fn from_str_opt(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "score_limit" | "scorelimit" => Some(Self::ScoreLimit),
            "time_limit" | "timelimit" => Some(Self::TimeLimit),
            "forfeit" => Some(Self::Forfeit),
            _ => None,
        }
    }
}

/// Lifecycle transitions emitted by `MatchController` so the world layer can respawn/reset cleanly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchTransition {
    None,
    EnteredCountdown,
    EnteredLive,
    EnteredPostMatch {
        outcome: MatchOutcome,
        reason: MatchEndReason,
    },
    ReturnedToWarmup,
}

/// Pluggable game-mode scoring and win-condition ruleset decoupled from `MatchController`.
pub trait GameModeRules {
    fn mode_id(&self) -> u8;
    fn mode_name(&self) -> &'static str;

    fn is_team_mode(&self) -> bool {
        false
    }

    fn friendly_fire(&self) -> bool {
        true
    }

    fn uses_control_point(&self) -> bool {
        false
    }

    fn on_event(
        &self,
        event: MatchEvent,
        peers: &mut BTreeMap<i64, ScoreboardEntry>,
        team_scores: &mut [i32; MAX_TEAMS],
        config: &MatchConfig,
    );

    fn evaluate_winner(
        &self,
        peers: &BTreeMap<i64, ScoreboardEntry>,
        team_scores: &[i32; MAX_TEAMS],
        config: &MatchConfig,
        time_expired: bool,
    ) -> MatchOutcome;
}

/// Baseline Free-For-All Deathmatch ruleset (+1 score per elimination, first to `score_limit`).
#[derive(Debug, Clone, Copy, Default)]
pub struct FfaDeathmatchRules;

impl GameModeRules for FfaDeathmatchRules {
    fn mode_id(&self) -> u8 {
        MODE_FFA_DEATHMATCH
    }

    fn mode_name(&self) -> &'static str {
        "FFA Deathmatch"
    }

    fn on_event(
        &self,
        event: MatchEvent,
        peers: &mut BTreeMap<i64, ScoreboardEntry>,
        _team_scores: &mut [i32; MAX_TEAMS],
        _config: &MatchConfig,
    ) {
        match event {
            MatchEvent::Elimination {
                killer_id,
                victim_id,
                ..
            } => {
                if let Some(victim) = peers.get_mut(&victim_id) {
                    victim.deaths = victim.deaths.saturating_add(1);
                }
                if killer_id != victim_id
                    && let Some(killer) = peers.get_mut(&killer_id)
                {
                    killer.kills = killer.kills.saturating_add(1);
                    killer.score = killer.score.saturating_add(1);
                }
            }
            MatchEvent::ObjectiveScored {
                peer_id, points, ..
            } => {
                if let Some(peer) = peers.get_mut(&peer_id) {
                    peer.score = peer.score.saturating_add(points);
                }
            }
            MatchEvent::Tick => {}
        }
    }

    fn evaluate_winner(
        &self,
        peers: &BTreeMap<i64, ScoreboardEntry>,
        _team_scores: &[i32; MAX_TEAMS],
        config: &MatchConfig,
        time_expired: bool,
    ) -> MatchOutcome {
        let mut active: Vec<ScoreboardEntry> = peers
            .values()
            .filter(|e| e.role == PeerRole::Active)
            .copied()
            .collect();
        if active.is_empty() {
            return if time_expired {
                MatchOutcome::Draw
            } else {
                MatchOutcome::None
            };
        }

        sort_scoreboard_entries(&mut active);

        let top = active[0];
        if !time_expired {
            return if top.score >= config.score_limit {
                MatchOutcome::PlayerWin {
                    peer_id: top.peer_id,
                }
            } else {
                MatchOutcome::None
            };
        }

        if active.len() >= 2 {
            let second = active[1];
            if top.score == second.score
                && top.kills == second.kills
                && top.deaths == second.deaths
            {
                return MatchOutcome::Draw;
            }
        }
        MatchOutcome::PlayerWin {
            peer_id: top.peer_id,
        }
    }
}

/// Helper shared by team-scored modes (`TeamDeathmatchRules`, `TeamControlPointRules`).
fn evaluate_team_winner(
    team_scores: &[i32; MAX_TEAMS],
    config: &MatchConfig,
    time_expired: bool,
) -> MatchOutcome {
    let alpha = team_scores[0];
    let bravo = team_scores[1];
    if !time_expired {
        if alpha >= config.score_limit && alpha > bravo {
            return MatchOutcome::TeamWin {
                team_id: TEAM_ALPHA,
            };
        }
        if bravo >= config.score_limit && bravo > alpha {
            return MatchOutcome::TeamWin {
                team_id: TEAM_BRAVO,
            };
        }
        return MatchOutcome::None;
    }

    if alpha > bravo {
        MatchOutcome::TeamWin {
            team_id: TEAM_ALPHA,
        }
    } else if bravo > alpha {
        MatchOutcome::TeamWin {
            team_id: TEAM_BRAVO,
        }
    } else {
        MatchOutcome::Draw
    }
}

/// Team Deathmatch ruleset (Alpha vs Bravo, +1 team point per opposing elimination, no friendly fire).
#[derive(Debug, Clone, Copy, Default)]
pub struct TeamDeathmatchRules;

impl GameModeRules for TeamDeathmatchRules {
    fn mode_id(&self) -> u8 {
        MODE_TEAM_DEATHMATCH
    }

    fn mode_name(&self) -> &'static str {
        "Team Deathmatch"
    }

    fn is_team_mode(&self) -> bool {
        true
    }

    fn friendly_fire(&self) -> bool {
        false
    }

    fn on_event(
        &self,
        event: MatchEvent,
        peers: &mut BTreeMap<i64, ScoreboardEntry>,
        team_scores: &mut [i32; MAX_TEAMS],
        _config: &MatchConfig,
    ) {
        match event {
            MatchEvent::Elimination {
                killer_id,
                victim_id,
                ..
            } => {
                let killer_team = peers.get(&killer_id).map(|p| p.team_id);
                let victim_team = peers.get(&victim_id).map(|p| p.team_id);
                if let Some(victim) = peers.get_mut(&victim_id) {
                    victim.deaths = victim.deaths.saturating_add(1);
                }
                if killer_id != victim_id
                    && let (Some(kt), Some(vt)) = (killer_team, victim_team)
                    && kt != vt
                    && let Some(idx) = team_score_index(kt)
                {
                    if let Some(killer) = peers.get_mut(&killer_id) {
                        killer.kills = killer.kills.saturating_add(1);
                        killer.score = killer.score.saturating_add(1);
                    }
                    team_scores[idx] = team_scores[idx].saturating_add(1);
                }
            }
            MatchEvent::ObjectiveScored {
                peer_id,
                team_id,
                points,
            } => {
                if let Some(peer) = peers.get_mut(&peer_id) {
                    peer.score = peer.score.saturating_add(points);
                }
                if let Some(idx) = team_score_index(team_id) {
                    team_scores[idx] = team_scores[idx].saturating_add(points);
                }
            }
            MatchEvent::Tick => {}
        }
    }

    fn evaluate_winner(
        &self,
        _peers: &BTreeMap<i64, ScoreboardEntry>,
        team_scores: &[i32; MAX_TEAMS],
        config: &MatchConfig,
        time_expired: bool,
    ) -> MatchOutcome {
        evaluate_team_winner(team_scores, config, time_expired)
    }
}

/// Team Control Point (King of the Hill) ruleset: capture & hold the control zone for team points.
#[derive(Debug, Clone, Copy, Default)]
pub struct TeamControlPointRules;

impl GameModeRules for TeamControlPointRules {
    fn mode_id(&self) -> u8 {
        MODE_TEAM_CONTROL_POINT
    }

    fn mode_name(&self) -> &'static str {
        "Team Control Point"
    }

    fn is_team_mode(&self) -> bool {
        true
    }

    fn friendly_fire(&self) -> bool {
        false
    }

    fn uses_control_point(&self) -> bool {
        true
    }

    fn on_event(
        &self,
        event: MatchEvent,
        peers: &mut BTreeMap<i64, ScoreboardEntry>,
        team_scores: &mut [i32; MAX_TEAMS],
        _config: &MatchConfig,
    ) {
        match event {
            MatchEvent::Elimination {
                killer_id,
                victim_id,
                ..
            } => {
                let killer_team = peers.get(&killer_id).map(|p| p.team_id);
                let victim_team = peers.get(&victim_id).map(|p| p.team_id);
                if let Some(victim) = peers.get_mut(&victim_id) {
                    victim.deaths = victim.deaths.saturating_add(1);
                }
                if killer_id != victim_id
                    && let (Some(kt), Some(vt)) = (killer_team, victim_team)
                    && kt != vt
                    && let Some(killer) = peers.get_mut(&killer_id)
                {
                    killer.kills = killer.kills.saturating_add(1);
                }
            }
            MatchEvent::ObjectiveScored {
                peer_id,
                team_id,
                points,
            } => {
                if peer_id != 0
                    && let Some(peer) = peers.get_mut(&peer_id)
                {
                    peer.score = peer.score.saturating_add(points);
                }
                if let Some(idx) = team_score_index(team_id) {
                    team_scores[idx] = team_scores[idx].saturating_add(points);
                }
            }
            MatchEvent::Tick => {}
        }
    }

    fn evaluate_winner(
        &self,
        _peers: &BTreeMap<i64, ScoreboardEntry>,
        team_scores: &[i32; MAX_TEAMS],
        config: &MatchConfig,
        time_expired: bool,
    ) -> MatchOutcome {
        evaluate_team_winner(team_scores, config, time_expired)
    }
}

/// Zero-allocation dispatch enum for all built-in reference game modes.
#[derive(Debug, Clone, Copy)]
pub enum BuiltinRules {
    Ffa(FfaDeathmatchRules),
    Tdm(TeamDeathmatchRules),
    ControlPoint(TeamControlPointRules),
}

impl Default for BuiltinRules {
    fn default() -> Self {
        Self::Ffa(FfaDeathmatchRules)
    }
}

impl BuiltinRules {
    pub const fn from_mode_id(mode_id: u8) -> Option<Self> {
        match mode_id {
            MODE_FFA_DEATHMATCH => Some(Self::Ffa(FfaDeathmatchRules)),
            MODE_TEAM_DEATHMATCH => Some(Self::Tdm(TeamDeathmatchRules)),
            MODE_TEAM_CONTROL_POINT => Some(Self::ControlPoint(TeamControlPointRules)),
            _ => None,
        }
    }
}

impl GameModeRules for BuiltinRules {
    fn mode_id(&self) -> u8 {
        match self {
            Self::Ffa(r) => r.mode_id(),
            Self::Tdm(r) => r.mode_id(),
            Self::ControlPoint(r) => r.mode_id(),
        }
    }

    fn mode_name(&self) -> &'static str {
        match self {
            Self::Ffa(r) => r.mode_name(),
            Self::Tdm(r) => r.mode_name(),
            Self::ControlPoint(r) => r.mode_name(),
        }
    }

    fn is_team_mode(&self) -> bool {
        match self {
            Self::Ffa(r) => r.is_team_mode(),
            Self::Tdm(r) => r.is_team_mode(),
            Self::ControlPoint(r) => r.is_team_mode(),
        }
    }

    fn friendly_fire(&self) -> bool {
        match self {
            Self::Ffa(r) => r.friendly_fire(),
            Self::Tdm(r) => r.friendly_fire(),
            Self::ControlPoint(r) => r.friendly_fire(),
        }
    }

    fn uses_control_point(&self) -> bool {
        match self {
            Self::Ffa(r) => r.uses_control_point(),
            Self::Tdm(r) => r.uses_control_point(),
            Self::ControlPoint(r) => r.uses_control_point(),
        }
    }

    fn on_event(
        &self,
        event: MatchEvent,
        peers: &mut BTreeMap<i64, ScoreboardEntry>,
        team_scores: &mut [i32; MAX_TEAMS],
        config: &MatchConfig,
    ) {
        match self {
            Self::Ffa(r) => r.on_event(event, peers, team_scores, config),
            Self::Tdm(r) => r.on_event(event, peers, team_scores, config),
            Self::ControlPoint(r) => r.on_event(event, peers, team_scores, config),
        }
    }

    fn evaluate_winner(
        &self,
        peers: &BTreeMap<i64, ScoreboardEntry>,
        team_scores: &[i32; MAX_TEAMS],
        config: &MatchConfig,
        time_expired: bool,
    ) -> MatchOutcome {
        match self {
            Self::Ffa(r) => r.evaluate_winner(peers, team_scores, config, time_expired),
            Self::Tdm(r) => r.evaluate_winner(peers, team_scores, config, time_expired),
            Self::ControlPoint(r) => r.evaluate_winner(peers, team_scores, config, time_expired),
        }
    }
}

/// Authoritative match state machine coordinating phases, ready-up, roles, scores, and resets.
pub struct MatchController<R: GameModeRules = BuiltinRules> {
    config: MatchConfig,
    rules: R,
    tick_rate: u32,
    phase: MatchPhase,
    phase_ticks_remaining: u32,
    outcome: MatchOutcome,
    team_scores: [i32; MAX_TEAMS],
    control_point: ControlPointState,
    round_number: u16,
    forced_min_players: bool,
    pending_reconnect_slots: usize,
    peers: BTreeMap<i64, ScoreboardEntry>,
}

impl MatchController<FfaDeathmatchRules> {
    pub fn new_ffa(config: MatchConfig, tick_rate: u32) -> Self {
        Self::with_rules(config, FfaDeathmatchRules, tick_rate)
    }
}

impl MatchController<BuiltinRules> {
    pub fn for_mode(config: MatchConfig, tick_rate: u32) -> Self {
        let rules = BuiltinRules::from_mode_id(config.mode_id).unwrap_or_default();
        Self::with_rules(config, rules, tick_rate)
    }

    /// Switches to another built-in mode while preserving connected peers (re-balancing teams cleanly).
    pub fn switch_mode(&mut self, mode_id: u8, score_limit_override: Option<i32>) -> bool {
        let Some(rules) = BuiltinRules::from_mode_id(mode_id) else {
            return false;
        };
        self.rules = rules;
        self.config.mode_id = rules.mode_id();
        if let Some(limit) = score_limit_override {
            self.config.score_limit = limit.clamp(1, 9999);
        }
        let peer_ids: Vec<(i64, PeerRole)> =
            self.peers.iter().map(|(&id, e)| (id, e.role)).collect();
        self.peers.clear();
        for (id, role) in peer_ids {
            self.add_peer_auto_team(id, role);
        }
        self.enter_warmup();
        true
    }
}

impl<R: GameModeRules> MatchController<R> {
    pub fn with_rules(mut config: MatchConfig, rules: R, tick_rate: u32) -> Self {
        config.mode_id = rules.mode_id();
        config.min_players = config.min_players.max(1);
        let tick_rate = tick_rate.max(1);
        let warmup_ticks = u32::from(config.warmup_duration_sec) * tick_rate;
        Self {
            config,
            rules,
            tick_rate,
            phase: MatchPhase::Warmup,
            phase_ticks_remaining: warmup_ticks,
            outcome: MatchOutcome::None,
            team_scores: [0; MAX_TEAMS],
            control_point: ControlPointState::default(),
            round_number: 0,
            forced_min_players: false,
            pending_reconnect_slots: 0,
            peers: BTreeMap::new(),
        }
    }

    pub fn config(&self) -> MatchConfig {
        self.config
    }

    pub fn phase(&self) -> MatchPhase {
        self.phase
    }

    pub fn mode_name(&self) -> &'static str {
        self.rules.mode_name()
    }

    pub fn is_team_mode(&self) -> bool {
        self.rules.is_team_mode()
    }

    pub fn uses_control_point(&self) -> bool {
        self.rules.uses_control_point()
    }

    pub fn control_point(&self) -> ControlPointState {
        self.control_point
    }

    pub fn active_peer_count(&self) -> usize {
        self.peers
            .values()
            .filter(|e| e.role == PeerRole::Active)
            .count()
    }

    pub fn ready_peer_count(&self) -> usize {
        self.peers
            .values()
            .filter(|e| e.role == PeerRole::Active && e.is_ready)
            .count()
    }

    pub fn peer(&self, peer_id: i64) -> Option<&ScoreboardEntry> {
        self.peers.get(&peer_id)
    }

    pub fn peer_role(&self, peer_id: i64) -> Option<PeerRole> {
        self.peers.get(&peer_id).map(|p| p.role)
    }

    pub fn peer_team(&self, peer_id: i64) -> TeamId {
        self.peers.get(&peer_id).map_or(TEAM_FFA, |p| p.team_id)
    }

    pub fn can_damage(&self, attacker_id: i64, victim_id: i64) -> bool {
        if attacker_id == victim_id {
            return false;
        }
        if !self.rules.is_team_mode() || self.rules.friendly_fire() {
            return true;
        }
        let Some(attacker) = self.peers.get(&attacker_id) else {
            return false;
        };
        let Some(victim) = self.peers.get(&victim_id) else {
            return false;
        };
        attacker.team_id != victim.team_id
    }

    pub fn assign_balanced_team(&self) -> TeamId {
        if !self.rules.is_team_mode() {
            return TEAM_FFA;
        }
        let alpha = self
            .peers
            .values()
            .filter(|e| e.role == PeerRole::Active && e.team_id == TEAM_ALPHA)
            .count();
        let bravo = self
            .peers
            .values()
            .filter(|e| e.role == PeerRole::Active && e.team_id == TEAM_BRAVO)
            .count();
        if alpha <= bravo {
            TEAM_ALPHA
        } else {
            TEAM_BRAVO
        }
    }

    pub fn add_peer(&mut self, peer_id: i64, role: PeerRole) {
        self.add_peer_with_team(peer_id, role, TEAM_FFA);
    }

    pub fn add_peer_auto_team(&mut self, peer_id: i64, role: PeerRole) -> TeamId {
        let team = if role == PeerRole::Active {
            self.assign_balanced_team()
        } else {
            TEAM_FFA
        };
        self.add_peer_with_team(peer_id, role, team);
        team
    }

    pub fn add_peer_with_team(&mut self, peer_id: i64, role: PeerRole, team_id: TeamId) {
        self.peers.insert(
            peer_id,
            ScoreboardEntry {
                peer_id,
                role,
                team_id,
                is_ready: false,
                is_alive: role == PeerRole::Active,
                score: 0,
                kills: 0,
                deaths: 0,
                ping_ms: 0,
            },
        );
    }

    /// Restores a rejoining peer's kills, deaths, and score from the matchmade per-account ledger
    /// so the replicated scoreboard and `score_limit` checks reflect their prior progress.
    pub fn restore_peer_stats(
        &mut self,
        peer_id: i64,
        kills: u16,
        deaths: u16,
        score: i32,
    ) -> bool {
        let Some(entry) = self.peers.get_mut(&peer_id) else {
            return false;
        };
        entry.kills = kills;
        entry.deaths = deaths;
        entry.score = score;
        true
    }

    pub fn pending_reconnect_slots(&self) -> usize {
        self.pending_reconnect_slots
    }

    /// Updates how many disconnected accounts are currently held inside a reconnect grace window.
    /// Immediately re-evaluates population transitions so expiring a grace slot can end a forfeit.
    pub fn set_pending_reconnect_slots(&mut self, count: usize) -> MatchTransition {
        self.pending_reconnect_slots = count;
        self.check_population_transition()
    }

    pub fn remove_peer(&mut self, peer_id: i64) -> MatchTransition {
        self.peers.remove(&peer_id);
        self.check_population_transition()
    }

    pub fn set_peer_role(&mut self, peer_id: i64, role: PeerRole) -> (bool, MatchTransition) {
        let Some(current_role) = self.peers.get(&peer_id).map(|e| e.role) else {
            return (false, MatchTransition::None);
        };
        if current_role == role {
            return (false, MatchTransition::None);
        }
        let next_team = if role == PeerRole::Spectator {
            TEAM_FFA
        } else if self.rules.is_team_mode() {
            self.assign_balanced_team()
        } else {
            TEAM_FFA
        };
        if let Some(entry) = self.peers.get_mut(&peer_id) {
            entry.role = role;
            entry.is_ready = false;
            entry.is_alive = role == PeerRole::Active;
            entry.team_id = next_team;
        }
        let transition = self.check_population_transition();
        (true, transition)
    }

    pub fn set_peer_ready(&mut self, peer_id: i64, ready: bool) -> bool {
        if self.phase != MatchPhase::Warmup {
            return false;
        }
        let Some(entry) = self.peers.get_mut(&peer_id) else {
            return false;
        };
        if entry.role != PeerRole::Active || entry.is_ready == ready {
            return false;
        }
        entry.is_ready = ready;
        true
    }

    pub fn set_peer_alive(&mut self, peer_id: i64, alive: bool) {
        if let Some(entry) = self.peers.get_mut(&peer_id) {
            entry.is_alive = entry.role == PeerRole::Active && alive;
        }
    }

    pub fn set_peer_ping(&mut self, peer_id: i64, ping_ms: u16) {
        if let Some(entry) = self.peers.get_mut(&peer_id) {
            entry.ping_ms = ping_ms;
        }
    }

    pub fn step_control_point(
        &mut self,
        alpha_on: usize,
        bravo_on: usize,
        scorer_peer_id: i64,
    ) -> MatchTransition {
        if self.phase != MatchPhase::Live || !self.rules.uses_control_point() {
            return MatchTransition::None;
        }
        if let Some(team_id) = self
            .control_point
            .step_tick(alpha_on, bravo_on, self.tick_rate)
        {
            return self.record_event(MatchEvent::ObjectiveScored {
                peer_id: scorer_peer_id,
                team_id,
                points: 1,
            });
        }
        MatchTransition::None
    }

    pub fn record_event(&mut self, event: MatchEvent) -> MatchTransition {
        if self.phase != MatchPhase::Live {
            return MatchTransition::None;
        }
        self.rules
            .on_event(event, &mut self.peers, &mut self.team_scores, &self.config);
        let outcome =
            self.rules
                .evaluate_winner(&self.peers, &self.team_scores, &self.config, false);
        if outcome != MatchOutcome::None {
            return self.enter_post_match(outcome, MatchEndReason::ScoreLimit);
        }
        MatchTransition::None
    }

    pub fn step_tick(&mut self) -> MatchTransition {
        let min_players = usize::from(self.config.min_players);
        let active = self.active_peer_count();

        match self.phase {
            MatchPhase::Warmup => {
                if active < min_players {
                    self.phase_ticks_remaining = self.phase_ticks(self.config.warmup_duration_sec);
                    return MatchTransition::None;
                }
                let all_ready = self.ready_peer_count() == active;
                if all_ready || self.phase_ticks_remaining <= 1 {
                    return self.enter_countdown();
                }
                self.phase_ticks_remaining -= 1;
                MatchTransition::None
            }
            MatchPhase::Countdown => {
                if active < self.effective_min_players() {
                    return self.enter_warmup();
                }
                if self.phase_ticks_remaining <= 1 {
                    self.phase = MatchPhase::Live;
                    self.phase_ticks_remaining = self.phase_ticks(self.config.match_duration_sec);
                    self.outcome = MatchOutcome::None;
                    return MatchTransition::EnteredLive;
                }
                self.phase_ticks_remaining -= 1;
                MatchTransition::None
            }
            MatchPhase::Live => {
                let pop = self.check_population_transition();
                if pop != MatchTransition::None {
                    return pop;
                }
                let tick_res = self.record_event(MatchEvent::Tick);
                if tick_res != MatchTransition::None {
                    return tick_res;
                }
                if self.phase_ticks_remaining <= 1 {
                    let outcome = self.rules.evaluate_winner(
                        &self.peers,
                        &self.team_scores,
                        &self.config,
                        true,
                    );
                    return self.enter_post_match(outcome, MatchEndReason::TimeLimit);
                }
                self.phase_ticks_remaining -= 1;
                MatchTransition::None
            }
            MatchPhase::PostMatch => {
                if self.phase_ticks_remaining <= 1 {
                    return self.enter_warmup();
                }
                self.phase_ticks_remaining -= 1;
                MatchTransition::None
            }
        }
    }

    pub fn snapshot(&self) -> MatchStateSnapshot {
        MatchStateSnapshot {
            mode_id: self.config.mode_id,
            phase: self.phase,
            phase_ticks_remaining: self.phase_ticks_remaining,
            score_limit: self.config.score_limit,
            min_players: self.config.min_players,
            outcome: self.outcome,
            team_scores: self.team_scores,
            round_number: self.round_number,
            objective_owner: self.control_point.owner_team,
            objective_capturing: self.control_point.capturing_team,
            objective_progress: self.control_point.progress_pct,
            objective_contested: self.control_point.contested,
        }
    }

    pub fn sorted_scoreboard(&self) -> Vec<ScoreboardEntry> {
        let mut rows: Vec<ScoreboardEntry> = self.peers.values().copied().collect();
        sort_scoreboard_entries(&mut rows);
        rows
    }

    pub fn reset_all(&mut self) {
        self.peers.clear();
        self.phase = MatchPhase::Warmup;
        self.phase_ticks_remaining = self.phase_ticks(self.config.warmup_duration_sec);
        self.outcome = MatchOutcome::None;
        self.team_scores = [0; MAX_TEAMS];
        self.control_point.reset();
        self.round_number = 0;
        self.forced_min_players = false;
        self.pending_reconnect_slots = 0;
    }

    fn effective_min_players(&self) -> usize {
        if self.forced_min_players {
            1
        } else {
            usize::from(self.config.min_players)
        }
    }

    fn check_population_transition(&mut self) -> MatchTransition {
        let min_players = self.effective_min_players();
        let active = self.active_peer_count();
        let effective_live = active.saturating_add(self.pending_reconnect_slots);
        match self.phase {
            MatchPhase::Countdown if active < min_players => self.enter_warmup(),
            MatchPhase::Live if min_players >= 2 && effective_live < min_players => {
                let outcome = if active == 0 {
                    MatchOutcome::Draw
                } else {
                    self.rules
                        .evaluate_winner(&self.peers, &self.team_scores, &self.config, true)
                };
                self.enter_post_match(outcome, MatchEndReason::Forfeit)
            }
            MatchPhase::Live if effective_live == 0 => self.enter_warmup(),
            _ => MatchTransition::None,
        }
    }

    fn enter_countdown(&mut self) -> MatchTransition {
        self.reset_peer_scores();
        self.team_scores = [0; MAX_TEAMS];
        self.control_point.reset();
        self.outcome = MatchOutcome::None;
        self.pending_reconnect_slots = 0;
        self.round_number = self.round_number.wrapping_add(1).max(1);
        self.phase = MatchPhase::Countdown;
        self.phase_ticks_remaining = self.phase_ticks(self.config.countdown_duration_sec);
        MatchTransition::EnteredCountdown
    }

    fn enter_post_match(
        &mut self,
        outcome: MatchOutcome,
        reason: MatchEndReason,
    ) -> MatchTransition {
        self.phase = MatchPhase::PostMatch;
        self.phase_ticks_remaining = self.phase_ticks(self.config.post_match_duration_sec);
        self.outcome = outcome;
        self.pending_reconnect_slots = 0;
        MatchTransition::EnteredPostMatch { outcome, reason }
    }

    fn enter_warmup(&mut self) -> MatchTransition {
        self.reset_peer_scores();
        self.team_scores = [0; MAX_TEAMS];
        self.control_point.reset();
        self.outcome = MatchOutcome::None;
        self.forced_min_players = false;
        self.pending_reconnect_slots = 0;
        self.phase = MatchPhase::Warmup;
        self.phase_ticks_remaining = self.phase_ticks(self.config.warmup_duration_sec);
        MatchTransition::ReturnedToWarmup
    }

    fn reset_peer_scores(&mut self) {
        for entry in self.peers.values_mut() {
            entry.score = 0;
            entry.kills = 0;
            entry.deaths = 0;
            entry.is_ready = false;
            entry.is_alive = entry.role == PeerRole::Active;
        }
    }

    fn phase_ticks(&self, secs: u16) -> u32 {
        u32::from(secs) * self.tick_rate
    }

    pub fn force_start(&mut self) -> MatchTransition {
        if self.active_peer_count() == 0 {
            return MatchTransition::None;
        }
        self.forced_min_players = true;
        self.enter_countdown()
    }

    pub fn force_restart(&mut self) -> MatchTransition {
        self.enter_warmup()
    }

    pub fn update_config(&mut self, mut cfg: MatchConfig) {
        cfg.mode_id = self.rules.mode_id();
        cfg.min_players = cfg.min_players.max(1);
        self.config = cfg;
    }
}

/// Canonical scoreboard sort: Active players first (`score desc`, `kills desc`, `deaths asc`,
/// `peer_id asc`), followed by Spectators (`peer_id asc`).
pub fn sort_scoreboard_entries(entries: &mut [ScoreboardEntry]) {
    entries.sort_by(|a, b| {
        (a.role as u8)
            .cmp(&(b.role as u8))
            .then_with(|| b.score.cmp(&a.score))
            .then_with(|| b.kills.cmp(&a.kills))
            .then_with(|| a.deaths.cmp(&b.deaths))
            .then_with(|| a.peer_id.cmp(&b.peer_id))
    });
}

/// Server-authoritative smoothed RTT tracker derived from snapshot `server_tick` send timestamps
/// and each peer's advancing `acked_server_tick` (un-spoofable, zero extra wire fields).
pub struct ServerRttTracker {
    sent_ring: [(u32, u64); 256],
    peer_last_acked: HashMap<i64, u32>,
    peer_rtt_ms: HashMap<i64, f64>,
}

impl ServerRttTracker {
    pub fn new() -> Self {
        Self {
            sent_ring: [(0, 0); 256],
            peer_last_acked: HashMap::new(),
            peer_rtt_ms: HashMap::new(),
        }
    }

    pub fn record_snapshot_sent(&mut self, server_tick: u32, now_ms: u64) {
        if server_tick == 0 {
            return;
        }
        let slot = (server_tick as usize) % self.sent_ring.len();
        self.sent_ring[slot] = (server_tick, now_ms);
    }

    pub fn observe_ack(&mut self, peer_id: i64, acked_server_tick: u32, now_ms: u64) -> Option<u16> {
        if acked_server_tick == 0 {
            return None;
        }
        if self
            .peer_last_acked
            .get(&peer_id)
            .is_some_and(|&last| acked_server_tick <= last)
        {
            return None;
        }

        let slot = (acked_server_tick as usize) % self.sent_ring.len();
        let (recorded_tick, sent_ms) = self.sent_ring[slot];
        if recorded_tick != acked_server_tick || now_ms < sent_ms {
            return None;
        }
        self.peer_last_acked.insert(peer_id, acked_server_tick);

        let sample = now_ms.saturating_sub(sent_ms).min(9999) as f64;
        let smoothed = match self.peer_rtt_ms.get_mut(&peer_id) {
            Some(prev) => {
                *prev = *prev * 0.85 + sample * 0.15;
                *prev
            }
            None => {
                self.peer_rtt_ms.insert(peer_id, sample);
                sample
            }
        };
        Some(smoothed.round().clamp(0.0, 9999.0) as u16)
    }

    pub fn ping_ms(&self, peer_id: i64) -> u16 {
        self.peer_rtt_ms
            .get(&peer_id)
            .map_or(0, |&v| v.round().clamp(0.0, 9999.0) as u16)
    }

    pub fn remove_peer(&mut self, peer_id: i64) {
        self.peer_last_acked.remove(&peer_id);
        self.peer_rtt_ms.remove(&peer_id);
    }

    pub fn clear(&mut self) {
        self.sent_ring.fill((0, 0));
        self.peer_last_acked.clear();
        self.peer_rtt_ms.clear();
    }
}

impl Default for ServerRttTracker {
    fn default() -> Self {
        Self::new()
    }
}
