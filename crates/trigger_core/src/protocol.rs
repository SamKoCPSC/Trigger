use crate::{
    DecodeError, MAX_JOIN_TICKET_BYTES, MAX_MAP_ID_BYTES, MAX_TEAMS, MatchOutcome, MatchPhase,
    MatchStateSnapshot, MovementConfig, PeerRole, PlayerInputCmd, ScoreboardEntry, SimConfig,
    Vec3, WeaponId, is_valid_map_id_token,
};

pub const PROTOCOL_VERSION: u16 = 12;
pub const MAX_PACKET_BYTES: usize = 4096;
pub const MAX_PLAYER_NAME_CHARS: usize = 16;
pub const MAX_PLAYER_NAME_BYTES: usize = MAX_PLAYER_NAME_CHARS * 4;
pub const MAX_TEXT_BYTES: usize = 160;
pub const MAX_ROSTER_ENTRIES: usize = 64;

const TAG_CLIENT_HELLO: u8 = 0x01;
const TAG_CLIENT_INPUT: u8 = 0x02;
const TAG_CLIENT_SET_READY: u8 = 0x03;
const TAG_CLIENT_SET_ROLE: u8 = 0x04;
const TAG_CLIENT_SNAPSHOT_ACK: u8 = 0x05;

const TAG_SERVER_WELCOME: u8 = 0x81;
const TAG_SERVER_KICK: u8 = 0x82;
const TAG_SERVER_SNAPSHOT: u8 = 0x83;
const TAG_SERVER_PLAYER_JOINED: u8 = 0x84;
const TAG_SERVER_PLAYER_LEFT: u8 = 0x85;
const TAG_SERVER_SHOT_FX: u8 = 0x86;
const TAG_SERVER_KILLFEED: u8 = 0x87;
const TAG_SERVER_MATCH_STATE: u8 = 0x88;
const TAG_SERVER_SCOREBOARD: u8 = 0x89;
const TAG_SERVER_MAP_CHANGE: u8 = 0x8A;
const TAG_SERVER_HIT_CONFIRM: u8 = 0x8B;
const TAG_SERVER_DAMAGE_TAKEN: u8 = 0x8C;

const SCORE_FLAG_READY: u8 = 1 << 0;
const SCORE_FLAG_ALIVE: u8 = 1 << 1;

const HIT_FLAG_HEADSHOT: u8 = 1 << 0;
const HIT_FLAG_KILL: u8 = 1 << 1;

#[derive(Debug, Clone, PartialEq)]
pub enum ClientMessage {
    Hello {
        protocol_version: u16,
        sim_tick_rate: u16,
        weapon_content_hash: u64,
        player_name: String,
        join_ticket: String,
    },
    Input {
        client_send_time_ms: u32,
        acked_server_tick: u32,
        commands: Vec<PlayerInputCmd>,
    },
    SetReady {
        ready: bool,
    },
    SetRole {
        role: PeerRole,
    },
    SnapshotAck {
        acked_server_tick: u32,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum ServerMessage {
    Welcome {
        accepted: bool,
        protocol_version: u16,
        assigned_peer_id: i64,
        server_tick: u32,
        map_id: String,
        reason: String,
        roster: Vec<(i64, String)>,
        movement: Box<MovementConfig>,
    },
    Kick {
        reason: String,
    },
    /// Raw encoded delta-snapshot payload bytes (forwarded through client inbound simulator).
    Snapshot(Vec<u8>),
    PlayerJoined {
        peer_id: i64,
        name: String,
    },
    PlayerLeft {
        peer_id: i64,
    },
    ShotFx {
        shooter_peer_id: i64,
        weapon_id: WeaponId,
        start: Vec3,
        end: Vec3,
        hit_player: bool,
    },
    Killfeed {
        message: String,
    },
    MatchState(MatchStateSnapshot),
    Scoreboard {
        entries: Vec<ScoreboardEntry>,
    },
    MapChange {
        map_id: String,
        mode_id: u8,
        server_tick: u32,
    },
    /// Server-authoritative hit confirmation sent exclusively to the shooter.
    HitConfirm {
        is_headshot: bool,
        is_kill: bool,
        damage: u16,
    },
    /// Server-authoritative incoming damage event sent exclusively to the victim.
    DamageTaken {
        attacker_pos: Vec3,
        damage: u16,
        is_headshot: bool,
    },
}

/// Strips control characters, trims whitespace, and caps length to `MAX_PLAYER_NAME_CHARS`,
/// preserving an empty string so the server can assign a per-peer fallback ID.
pub fn clean_player_name(raw: &str) -> String {
    let cleaned: String = raw.chars().filter(|c| !c.is_control()).collect();
    cleaned.trim().chars().take(MAX_PLAYER_NAME_CHARS).collect()
}

/// Sanitizes an untrusted player display name: removes control chars, trims whitespace,
/// truncates safely to `MAX_PLAYER_NAME_CHARS`, and falls back to `Player_<short_id>` if empty.
pub fn sanitize_player_name(raw: &str, fallback_peer_id: i64) -> String {
    let truncated = clean_player_name(raw);
    if truncated.is_empty() {
        format!("Player_{}", fallback_peer_id.unsigned_abs() % 10_000)
    } else {
        truncated
    }
}

/// Extracts `--name=<value>` from CLI arguments, returning `None` if omitted or blank.
pub fn parse_player_name_cli_arg<I, S>(args: I) -> Option<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut found = None;
    for raw in args {
        if let Some(val) = raw.as_ref().strip_prefix("--name=") {
            let trimmed = clean_player_name(val);
            found = (!trimmed.is_empty()).then_some(trimmed);
        }
    }
    found
}

pub struct ProtocolCodec;

impl ProtocolCodec {
    pub const MAX_INPUT_COMMANDS: usize = 4;

    pub fn encode_client(msg: &ClientMessage) -> Vec<u8> {
        let mut out = Vec::new();
        match msg {
            ClientMessage::Hello {
                protocol_version,
                sim_tick_rate,
                weapon_content_hash,
                player_name,
                join_ticket,
            } => {
                out.push(TAG_CLIENT_HELLO);
                out.extend_from_slice(&protocol_version.to_le_bytes());
                out.extend_from_slice(&sim_tick_rate.to_le_bytes());
                out.extend_from_slice(&weapon_content_hash.to_le_bytes());
                write_str(&mut out, player_name, MAX_PLAYER_NAME_BYTES);
                write_str(&mut out, join_ticket, MAX_JOIN_TICKET_BYTES);
            }
            ClientMessage::Input {
                client_send_time_ms,
                acked_server_tick,
                commands,
            } => {
                let count = commands.len().min(Self::MAX_INPUT_COMMANDS);
                out.reserve(10 + count * PlayerInputCmd::BASE_WIRE_SIZE);
                out.push(TAG_CLIENT_INPUT);
                out.extend_from_slice(&client_send_time_ms.to_le_bytes());
                out.extend_from_slice(&acked_server_tick.to_le_bytes());
                out.push(count as u8);
                for cmd in &commands[commands.len().saturating_sub(count)..] {
                    cmd.write_to(&mut out);
                }
            }
            ClientMessage::SetReady { ready } => {
                out.push(TAG_CLIENT_SET_READY);
                out.push(u8::from(*ready));
            }
            ClientMessage::SetRole { role } => {
                out.push(TAG_CLIENT_SET_ROLE);
                out.push(*role as u8);
            }
            ClientMessage::SnapshotAck { acked_server_tick } => {
                out.reserve(5);
                out.push(TAG_CLIENT_SNAPSHOT_ACK);
                out.extend_from_slice(&acked_server_tick.to_le_bytes());
            }
        }
        out
    }

    pub fn try_decode_client(data: &[u8], config: &SimConfig) -> Result<ClientMessage, DecodeError> {
        validate_packet_bounds(data)?;
        let mut cur = Cursor::new(data);
        let tag = cur.read_u8()?;
        let msg = match tag {
            TAG_CLIENT_HELLO => {
                let protocol_version = cur.read_u16()?;
                let sim_tick_rate = cur.read_u16()?;
                let weapon_content_hash = cur.read_u64()?;
                let player_name = cur.read_str(MAX_PLAYER_NAME_BYTES)?;
                let join_ticket = cur.read_str(MAX_JOIN_TICKET_BYTES)?;
                if !join_ticket.bytes().all(|b| b.is_ascii_graphic()) {
                    return Err(DecodeError::InvalidUtf8);
                }
                ClientMessage::Hello {
                    protocol_version,
                    sim_tick_rate,
                    weapon_content_hash,
                    player_name,
                    join_ticket,
                }
            }
            TAG_CLIENT_INPUT => {
                let client_send_time_ms = cur.read_u32()?;
                let acked_server_tick = cur.read_u32()?;
                let count = cur.read_u8()?;
                if count == 0 || usize::from(count) > Self::MAX_INPUT_COMMANDS {
                    return Err(DecodeError::InvalidCommandCount { count });
                }
                let mut commands = Vec::with_capacity(usize::from(count));
                for _ in 0..count {
                    commands.push(PlayerInputCmd::try_read_from(&mut cur, config)?);
                }
                ClientMessage::Input {
                    client_send_time_ms,
                    acked_server_tick,
                    commands,
                }
            }
            TAG_CLIENT_SET_READY => {
                let raw = cur.read_u8()?;
                if raw > 1 {
                    return Err(DecodeError::InvalidEnumValue(raw));
                }
                ClientMessage::SetReady { ready: raw != 0 }
            }
            TAG_CLIENT_SET_ROLE => {
                let raw = cur.read_u8()?;
                let role = PeerRole::from_u8(raw).ok_or(DecodeError::InvalidEnumValue(raw))?;
                ClientMessage::SetRole { role }
            }
            TAG_CLIENT_SNAPSHOT_ACK => {
                let acked_server_tick = cur.read_u32()?;
                ClientMessage::SnapshotAck { acked_server_tick }
            }
            other => return Err(DecodeError::UnknownMessageTag(other)),
        };
        cur.finish()?;
        Ok(msg)
    }

    pub fn encode_server(msg: &ServerMessage) -> Vec<u8> {
        let mut out = Vec::new();
        match msg {
            ServerMessage::Welcome {
                accepted,
                protocol_version,
                assigned_peer_id,
                server_tick,
                map_id,
                reason,
                roster,
                movement,
            } => {
                out.push(TAG_SERVER_WELCOME);
                out.push(u8::from(*accepted));
                out.extend_from_slice(&protocol_version.to_le_bytes());
                out.extend_from_slice(&assigned_peer_id.to_le_bytes());
                out.extend_from_slice(&server_tick.to_le_bytes());
                write_str(&mut out, map_id, MAX_MAP_ID_BYTES);
                write_str(&mut out, reason, MAX_TEXT_BYTES);
                let count = roster.len().min(MAX_ROSTER_ENTRIES);
                out.push(count as u8);
                for (peer_id, name) in roster.iter().take(count) {
                    out.extend_from_slice(&peer_id.to_le_bytes());
                    write_str(&mut out, name, MAX_PLAYER_NAME_BYTES);
                }
                movement.write_to(&mut out);
            }
            ServerMessage::Kick { reason } => {
                out.push(TAG_SERVER_KICK);
                write_str(&mut out, reason, MAX_TEXT_BYTES);
            }
            ServerMessage::Snapshot(payload) => {
                out.reserve(1 + payload.len());
                out.push(TAG_SERVER_SNAPSHOT);
                out.extend_from_slice(payload);
            }
            ServerMessage::PlayerJoined { peer_id, name } => {
                out.push(TAG_SERVER_PLAYER_JOINED);
                out.extend_from_slice(&peer_id.to_le_bytes());
                write_str(&mut out, name, MAX_PLAYER_NAME_BYTES);
            }
            ServerMessage::PlayerLeft { peer_id } => {
                out.push(TAG_SERVER_PLAYER_LEFT);
                out.extend_from_slice(&peer_id.to_le_bytes());
            }
            ServerMessage::ShotFx {
                shooter_peer_id,
                weapon_id,
                start,
                end,
                hit_player,
            } => {
                out.reserve(35);
                out.push(TAG_SERVER_SHOT_FX);
                out.extend_from_slice(&shooter_peer_id.to_le_bytes());
                out.push(weapon_id.as_u8());
                write_vec3(&mut out, *start);
                write_vec3(&mut out, *end);
                out.push(u8::from(*hit_player));
            }
            ServerMessage::Killfeed { message } => {
                out.push(TAG_SERVER_KILLFEED);
                write_str(&mut out, message, MAX_TEXT_BYTES);
            }
            ServerMessage::MatchState(ms) => {
                out.reserve(36);
                out.push(TAG_SERVER_MATCH_STATE);
                out.push(ms.mode_id);
                out.push(ms.phase as u8);
                out.extend_from_slice(&ms.phase_ticks_remaining.to_le_bytes());
                out.extend_from_slice(&ms.score_limit.to_le_bytes());
                out.push(ms.min_players);
                match ms.outcome {
                    MatchOutcome::None => out.push(0),
                    MatchOutcome::PlayerWin { peer_id } => {
                        out.push(1);
                        out.extend_from_slice(&peer_id.to_le_bytes());
                    }
                    MatchOutcome::TeamWin { team_id } => {
                        out.push(2);
                        out.push(team_id);
                    }
                    MatchOutcome::Draw => out.push(3),
                }
                for score in ms.team_scores {
                    out.extend_from_slice(&score.to_le_bytes());
                }
                out.extend_from_slice(&ms.round_number.to_le_bytes());
                out.push(ms.objective_owner);
                out.push(ms.objective_capturing);
                out.push(ms.objective_progress.min(100));
                out.push(u8::from(ms.objective_contested));
            }
            ServerMessage::Scoreboard { entries } => {
                let count = entries.len().min(MAX_ROSTER_ENTRIES);
                out.reserve(2 + count * ScoreboardEntry::WIRE_SIZE);
                out.push(TAG_SERVER_SCOREBOARD);
                out.push(count as u8);
                for entry in entries.iter().take(count) {
                    let flags = (u8::from(entry.is_ready) * SCORE_FLAG_READY)
                        | (u8::from(entry.is_alive) * SCORE_FLAG_ALIVE);
                    out.extend_from_slice(&entry.peer_id.to_le_bytes());
                    out.push(entry.role as u8);
                    out.push(entry.team_id);
                    out.push(flags);
                    out.extend_from_slice(&entry.score.to_le_bytes());
                    out.extend_from_slice(&entry.kills.to_le_bytes());
                    out.extend_from_slice(&entry.deaths.to_le_bytes());
                    out.extend_from_slice(&entry.ping_ms.to_le_bytes());
                }
            }
            ServerMessage::MapChange {
                map_id,
                mode_id,
                server_tick,
            } => {
                out.push(TAG_SERVER_MAP_CHANGE);
                write_str(&mut out, map_id, MAX_MAP_ID_BYTES);
                out.push(*mode_id);
                out.extend_from_slice(&server_tick.to_le_bytes());
            }
            ServerMessage::HitConfirm {
                is_headshot,
                is_kill,
                damage,
            } => {
                let flags = (u8::from(*is_headshot) * HIT_FLAG_HEADSHOT)
                    | (u8::from(*is_kill) * HIT_FLAG_KILL);
                out.reserve(4);
                out.push(TAG_SERVER_HIT_CONFIRM);
                out.push(flags);
                out.extend_from_slice(&damage.to_le_bytes());
            }
            ServerMessage::DamageTaken {
                attacker_pos,
                damage,
                is_headshot,
            } => {
                out.reserve(16);
                out.push(TAG_SERVER_DAMAGE_TAKEN);
                write_vec3(&mut out, *attacker_pos);
                out.extend_from_slice(&damage.to_le_bytes());
                out.push(u8::from(*is_headshot));
            }
        }
        out
    }

    pub fn try_decode_server(data: &[u8]) -> Result<ServerMessage, DecodeError> {
        validate_packet_bounds(data)?;
        let mut cur = Cursor::new(data);
        let tag = cur.read_u8()?;
        let msg = match tag {
            TAG_SERVER_WELCOME => {
                let accepted = cur.read_u8()? != 0;
                let protocol_version = cur.read_u16()?;
                let assigned_peer_id = cur.read_i64()?;
                let server_tick = cur.read_u32()?;
                let map_id = cur.read_str(MAX_MAP_ID_BYTES)?;
                if (!map_id.is_empty() || accepted) && !is_valid_map_id_token(&map_id) {
                    return Err(DecodeError::InvalidEnumValue(0));
                }
                let reason = cur.read_str(MAX_TEXT_BYTES)?;
                let roster_count = usize::from(cur.read_u8()?);
                if roster_count > MAX_ROSTER_ENTRIES {
                    return Err(DecodeError::InvalidCommandCount {
                        count: roster_count as u8,
                    });
                }
                let mut roster = Vec::with_capacity(roster_count);
                for _ in 0..roster_count {
                    let peer_id = cur.read_i64()?;
                    let name = cur.read_str(MAX_PLAYER_NAME_BYTES)?;
                    roster.push((peer_id, name));
                }
                let movement = Box::new(MovementConfig::try_read_from(&mut cur)?);
                ServerMessage::Welcome {
                    accepted,
                    protocol_version,
                    assigned_peer_id,
                    server_tick,
                    map_id,
                    reason,
                    roster,
                    movement,
                }
            }
            TAG_SERVER_KICK => {
                let reason = cur.read_str(MAX_TEXT_BYTES)?;
                ServerMessage::Kick { reason }
            }
            TAG_SERVER_SNAPSHOT => {
                let rest = cur.read_rest().to_vec();
                ServerMessage::Snapshot(rest)
            }
            TAG_SERVER_PLAYER_JOINED => {
                let peer_id = cur.read_i64()?;
                let name = cur.read_str(MAX_PLAYER_NAME_BYTES)?;
                ServerMessage::PlayerJoined { peer_id, name }
            }
            TAG_SERVER_PLAYER_LEFT => {
                let peer_id = cur.read_i64()?;
                ServerMessage::PlayerLeft { peer_id }
            }
            TAG_SERVER_SHOT_FX => {
                let shooter_peer_id = cur.read_i64()?;
                let weapon_id = WeaponId::from_u8(cur.read_u8()?);
                let start = cur.read_vec3()?;
                let end = cur.read_vec3()?;
                let raw_hit = cur.read_u8()?;
                if raw_hit > 1 {
                    return Err(DecodeError::InvalidEnumValue(raw_hit));
                }
                let hit_player = raw_hit != 0;
                if !start.is_finite() || !end.is_finite() {
                    return Err(DecodeError::NonFiniteFloat);
                }
                ServerMessage::ShotFx {
                    shooter_peer_id,
                    weapon_id,
                    start,
                    end,
                    hit_player,
                }
            }
            TAG_SERVER_KILLFEED => {
                let message = cur.read_str(MAX_TEXT_BYTES)?;
                ServerMessage::Killfeed { message }
            }
            TAG_SERVER_MATCH_STATE => {
                let mode_id = cur.read_u8()?;
                let raw_phase = cur.read_u8()?;
                let phase =
                    MatchPhase::from_u8(raw_phase).ok_or(DecodeError::InvalidEnumValue(raw_phase))?;
                let phase_ticks_remaining = cur.read_u32()?;
                let score_limit = cur.read_i32()?;
                let min_players = cur.read_u8()?;
                let outcome_tag = cur.read_u8()?;
                let outcome = match outcome_tag {
                    0 => MatchOutcome::None,
                    1 => MatchOutcome::PlayerWin {
                        peer_id: cur.read_i64()?,
                    },
                    2 => MatchOutcome::TeamWin {
                        team_id: cur.read_u8()?,
                    },
                    3 => MatchOutcome::Draw,
                    other => return Err(DecodeError::InvalidEnumValue(other)),
                };
                let mut team_scores = [0i32; MAX_TEAMS];
                for slot in &mut team_scores {
                    *slot = cur.read_i32()?;
                }
                let round_number = cur.read_u16()?;
                let objective_owner = cur.read_u8()?;
                let objective_capturing = cur.read_u8()?;
                let objective_progress = cur.read_u8()?;
                if objective_progress > 100 {
                    return Err(DecodeError::InvalidEnumValue(objective_progress));
                }
                let objective_contested = cur.read_u8()? != 0;
                ServerMessage::MatchState(MatchStateSnapshot {
                    mode_id,
                    phase,
                    phase_ticks_remaining,
                    score_limit,
                    min_players,
                    outcome,
                    team_scores,
                    round_number,
                    objective_owner,
                    objective_capturing,
                    objective_progress,
                    objective_contested,
                })
            }
            TAG_SERVER_SCOREBOARD => {
                let count = usize::from(cur.read_u8()?);
                if count > MAX_ROSTER_ENTRIES {
                    return Err(DecodeError::InvalidCommandCount { count: count as u8 });
                }
                let mut entries = Vec::with_capacity(count);
                for _ in 0..count {
                    let peer_id = cur.read_i64()?;
                    let raw_role = cur.read_u8()?;
                    let role = PeerRole::from_u8(raw_role)
                        .ok_or(DecodeError::InvalidEnumValue(raw_role))?;
                    let team_id = cur.read_u8()?;
                    let flags = cur.read_u8()?;
                    if (flags & !(SCORE_FLAG_READY | SCORE_FLAG_ALIVE)) != 0 {
                        return Err(DecodeError::InvalidEnumValue(flags));
                    }
                    let score = cur.read_i32()?;
                    let kills = cur.read_u16()?;
                    let deaths = cur.read_u16()?;
                    let ping_ms = cur.read_u16()?;
                    entries.push(ScoreboardEntry {
                        peer_id,
                        role,
                        team_id,
                        is_ready: (flags & SCORE_FLAG_READY) != 0,
                        is_alive: (flags & SCORE_FLAG_ALIVE) != 0,
                        score,
                        kills,
                        deaths,
                        ping_ms,
                    });
                }
                ServerMessage::Scoreboard { entries }
            }
            TAG_SERVER_MAP_CHANGE => {
                let map_id = cur.read_str(MAX_MAP_ID_BYTES)?;
                if !is_valid_map_id_token(&map_id) {
                    return Err(DecodeError::InvalidEnumValue(0));
                }
                let mode_id = cur.read_u8()?;
                let server_tick = cur.read_u32()?;
                ServerMessage::MapChange {
                    map_id,
                    mode_id,
                    server_tick,
                }
            }
            TAG_SERVER_HIT_CONFIRM => {
                let flags = cur.read_u8()?;
                if (flags & !(HIT_FLAG_HEADSHOT | HIT_FLAG_KILL)) != 0 {
                    return Err(DecodeError::InvalidEnumValue(flags));
                }
                let damage = cur.read_u16()?;
                ServerMessage::HitConfirm {
                    is_headshot: (flags & HIT_FLAG_HEADSHOT) != 0,
                    is_kill: (flags & HIT_FLAG_KILL) != 0,
                    damage,
                }
            }
            TAG_SERVER_DAMAGE_TAKEN => {
                let attacker_pos = cur.read_vec3()?;
                if !attacker_pos.is_finite() {
                    return Err(DecodeError::NonFiniteFloat);
                }
                let damage = cur.read_u16()?;
                let raw_headshot = cur.read_u8()?;
                if raw_headshot > 1 {
                    return Err(DecodeError::InvalidEnumValue(raw_headshot));
                }
                ServerMessage::DamageTaken {
                    attacker_pos,
                    damage,
                    is_headshot: raw_headshot != 0,
                }
            }
            other => return Err(DecodeError::UnknownMessageTag(other)),
        };
        cur.finish()?;
        Ok(msg)
    }
}

fn validate_packet_bounds(data: &[u8]) -> Result<(), DecodeError> {
    if data.is_empty() {
        return Err(DecodeError::InvalidLength {
            expected: 1,
            actual: 0,
        });
    }
    if data.len() > MAX_PACKET_BYTES {
        return Err(DecodeError::PacketTooLarge {
            max: MAX_PACKET_BYTES,
            actual: data.len(),
        });
    }
    Ok(())
}

pub(crate) fn write_str(out: &mut Vec<u8>, s: &str, max_bytes: usize) {
    let mut end = s.len().min(max_bytes);
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    let slice = &s.as_bytes()[..end];
    out.extend_from_slice(&(slice.len() as u16).to_le_bytes());
    out.extend_from_slice(slice);
}

fn write_vec3(out: &mut Vec<u8>, v: Vec3) {
    out.extend_from_slice(&v.x.to_le_bytes());
    out.extend_from_slice(&v.y.to_le_bytes());
    out.extend_from_slice(&v.z.to_le_bytes());
}

pub(crate) struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    pub(crate) fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    pub(crate) fn read_slice(&mut self, len: usize) -> Result<&'a [u8], DecodeError> {
        let end = self.pos.saturating_add(len);
        if end > self.data.len() {
            return Err(DecodeError::InvalidLength {
                expected: end,
                actual: self.data.len(),
            });
        }
        let slice = &self.data[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    pub(crate) fn read_rest(&mut self) -> &'a [u8] {
        let slice = &self.data[self.pos..];
        self.pos = self.data.len();
        slice
    }

    pub(crate) fn read_u8(&mut self) -> Result<u8, DecodeError> {
        Ok(self.read_slice(1)?[0])
    }

    pub(crate) fn read_u16(&mut self) -> Result<u16, DecodeError> {
        let s = self.read_slice(2)?;
        Ok(u16::from_le_bytes([s[0], s[1]]))
    }

    pub(crate) fn read_i16(&mut self) -> Result<i16, DecodeError> {
        let s = self.read_slice(2)?;
        Ok(i16::from_le_bytes([s[0], s[1]]))
    }

    pub(crate) fn read_u32(&mut self) -> Result<u32, DecodeError> {
        let s = self.read_slice(4)?;
        Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }

    pub(crate) fn read_i32(&mut self) -> Result<i32, DecodeError> {
        let s = self.read_slice(4)?;
        Ok(i32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }

    pub(crate) fn read_u64(&mut self) -> Result<u64, DecodeError> {
        let s = self.read_slice(8)?;
        Ok(u64::from_le_bytes([
            s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7],
        ]))
    }

    pub(crate) fn read_i64(&mut self) -> Result<i64, DecodeError> {
        let s = self.read_slice(8)?;
        Ok(i64::from_le_bytes([
            s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7],
        ]))
    }

    pub(crate) fn read_f32(&mut self) -> Result<f32, DecodeError> {
        let s = self.read_slice(4)?;
        Ok(f32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }

    fn read_vec3(&mut self) -> Result<Vec3, DecodeError> {
        Ok(Vec3::new(self.read_f32()?, self.read_f32()?, self.read_f32()?))
    }

    pub(crate) fn read_str(&mut self, max_bytes: usize) -> Result<String, DecodeError> {
        let len = usize::from(self.read_u16()?);
        if len > max_bytes {
            return Err(DecodeError::StringTooLong {
                max: max_bytes,
                actual: len,
            });
        }
        let bytes = self.read_slice(len)?;
        std::str::from_utf8(bytes)
            .map(ToString::to_string)
            .map_err(|_| DecodeError::InvalidUtf8)
    }

    pub(crate) fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    pub(crate) fn finish(&self) -> Result<(), DecodeError> {
        if self.pos != self.data.len() {
            return Err(DecodeError::InvalidLength {
                expected: self.pos,
                actual: self.data.len(),
            });
        }
        Ok(())
    }
}
