use std::collections::HashMap;
use std::sync::Arc;

use trigger_content::{
    ContentError, WeaponContentBundle, load_movement_from_file, load_weapons_from_dir,
};
use trigger_core::{
    AdminCommand, BASE_MOUSE_SENS_RAD_PER_PX, CapsulePose, ClientMessage, ClockSyncController,
    ControlPointState, DEFAULT_MAP_ID, DEMO_PLAYBACK_SPEEDS, DeliveryChannel, DemoEvent,
    DemoPlaybackStep, DemoPlayer, DemoShotFx, FiredShot, GuardVerdict, HandshakeResult,
    InputButtons, LagCompensationHistory, MODE_TEAM_CONTROL_POINT, MatchConfig, MatchController,
    MatchEvent, MatchOutcome, MatchPhase, MatchStateSnapshot, MatchTransition, MovementConfig,
    NetSimConfig, NetStats, NetTelemetry, NetTransport, OpsLogEvent, PMove, PROTOCOL_VERSION,
    PacketDelayQueue, PeerGuard, PeerRole, PlayerInputCmd, PlayerSnapshot, ProtocolCodec,
    REGISTERED_MODES, ScoreboardEntry, ServerInputBuffer, ServerMessage, ServerRttTracker,
    SimConfig, SnapshotHistory, StanceKind, SubTickKillTracker, SubTickShot, TEAM_ALPHA,
    TEAM_BRAVO, TEAM_FFA, TeamId, Vec3, WeaponId, default_map, find_map, format_content_hash_hex,
    interpolate_subtick_eye, mode_slug, parse_movement_cli_args, parse_weapons_dir_cli_arg,
    sanitize_player_name, team_name, wrap_angle,
};
use godot::classes::base_material_3d::{BlendMode, ShadingMode, Transparency};
use godot::classes::input::MouseMode;
use godot::classes::multiplayer_peer::ConnectionStatus;
use godot::classes::{
    BoxMesh, Camera3D, CylinderMesh, DisplayServer, INode3D, Input, InputEvent, InputEventKey,
    InputEventMouseButton, InputEventMouseMotion, MeshInstance3D, Node, Node3D, OmniLight3D, Os,
    PackedScene, PhysicsRayQueryParameters3D, ResourceLoader, StandardMaterial3D, Time,
};
use godot::global::{Key, MouseButton};
use godot::prelude::*;

use crate::audio_router::{AudioRouter, SoundCue};
use crate::conv::{to_core, to_godot};
use crate::hud_controller::{DemoTransportSnapshot, HudController, HudStatsSnapshot};
use crate::network_manager::NetworkManager;
use crate::player_controller::{CombatStepOutcome, LifeState, PlayerController};
use crate::server_control_plane::{ControlPlaneAction, ServerControlPlane, unix_now_sec};
use crate::server_ops_runtime::{
    DemoFileRecorder, OpsLogWriter, StdinCommandPoller, generate_demo_path, load_demo_file,
    resolve_godot_path,
};
use crate::settings_store::SettingsStore;

const INBOUND_SIM_SEED_SALT: u64 = 0x9E37_79B9_7F4A_7C15;
/// Grace ticks (~125 ms at 64 Hz) after sending `Welcome(rejected)` / `Kick` before ENet teardown.
const DISCONNECT_GRACE_TICKS: u32 = 8;
const SPECTATOR_FLY_SPEED: f32 = 14.0;
const SPECTATOR_ACK_INTERVAL_TICKS: u32 = 8;
const READY_TOGGLE_COOLDOWN_MS: u64 = 500;
const ROLE_TOGGLE_COOLDOWN_MS: u64 = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SessionState {
    Idle,
    Server { is_dedicated: bool },
    ClientHandshaking,
    ClientActive,
    DemoPlayback,
}

#[derive(Debug, Clone, Copy)]
enum SpectatorView {
    FreeFly { pos: Vector3, yaw: f32, pitch: f32 },
    Follow { target_peer_id: i64 },
}

impl Default for SpectatorView {
    fn default() -> Self {
        Self::FreeFly {
            pos: Vector3::new(0.0, 9.0, 14.0),
            yaw: 0.0,
            pitch: -0.42,
        }
    }
}

struct PendingShot {
    peer_id: i64,
    client_view_tick: u32,
    shot: SubTickShot,
    fired: FiredShot,
    weapon_id: WeaponId,
    is_quick_melee: bool,
    prev_eye: Vec3,
    curr_eye: Vec3,
}

/// Authoritative 64 Hz simulation manager routed strictly through `NetTransport` + `ProtocolCodec`:
/// - Server: gates peers on `ClientMessage::Hello`, enforces `PeerGuard` rate limits/speedhack
///   budgets/strikes, runs `MatchController` lifecycle & mode rules, 64 Hz `PMove` + sub-tick
///   lag-compensated hitscan, server-computed RTT, quantized delta snapshots, ops logging,
///   admin console commands, dynamic map/mode switching, and `.afps` demo recording.
/// - Client: completes versioned handshake, loads server-selected maps into `MapSlot`, predicts at
///   fixed 1/64 s steps paced by a fractional tick accumulator, reconciles in `_physics_process`,
///   interpolates remote peers, and drives free-fly / follow spectator cameras.
/// - DemoPlayback: loads recorded map and replays `.afps` recordings deterministically.
#[derive(GodotClass)]
#[class(base = Node3D)]
pub struct GameWorld {
    #[export]
    pub player_scene: Option<Gd<PackedScene>>,
    /// Optional 3D menu backdrop scene mounted into `MapSlot` while idle.
    /// Left `None` by default so menus stay lightweight with a clean opaque 2D UI backdrop.
    #[export]
    pub menu_backdrop_scene: Option<Gd<PackedScene>>,

    settings: OnReady<Gd<SettingsStore>>,
    net: OnReady<Gd<NetworkManager>>,
    hud: OnReady<Gd<HudController>>,
    map_slot: OnReady<Gd<Node3D>>,
    players_root: OnReady<Gd<Node3D>>,
    fx_root: OnReady<Gd<Node3D>>,

    current_map_id: String,
    spawn_points: Vec<Vector3>,
    team1_spawns: Vec<Vector3>,
    team2_spawns: Vec<Vector3>,
    control_point_center: Vector3,
    control_point_radius: f32,
    control_point_height: f32,
    control_point_visual: Option<Gd<MeshInstance3D>>,
    last_objective_broadcast: (u8, u8, u8, bool),

    players: HashMap<i64, Gd<PlayerController>>,
    peer_names: HashMap<i64, String>,
    peer_guards: HashMap<i64, PeerGuard>,
    peer_acked_ticks: HashMap<i64, u32>,
    peer_last_ready_ms: HashMap<i64, u64>,
    peer_last_role_ms: HashMap<i64, u64>,
    peer_rejoin_ready_tick: HashMap<i64, u32>,
    pending_disconnects: HashMap<i64, u32>,
    server_input_buffers: HashMap<i64, ServerInputBuffer>,
    snapshot_history: SnapshotHistory,
    lag_comp: LagCompensationHistory,

    match_ctrl: MatchController,
    rtt_tracker: ServerRttTracker,
    client_match_state: MatchStateSnapshot,
    scoreboard_entries: Vec<ScoreboardEntry>,
    spectator_cam: Option<Gd<Camera3D>>,
    spectator_view: SpectatorView,
    local_role: PeerRole,
    spectator_ack_counter: u32,
    mouse_sens_rad: f32,
    invert_y: bool,
    fov_deg: f32,
    menu_backdrop_angle: f32,
    is_headless_display: bool,

    audio: AudioRouter,
    muzzle_flash_count: u64,
    server_movement_config: MovementConfig,
    movement_config: MovementConfig,
    weapon_content: Arc<WeaponContentBundle>,

    ops_log: Option<OpsLogWriter>,
    stdin_poller: Option<StdinCommandPoller>,
    control_plane: Option<ServerControlPlane>,
    demo_recorder: Option<DemoFileRecorder>,
    demo_player: Option<DemoPlayer>,
    demo_rmb_look: bool,
    pending_shutdown_ticks: Option<u32>,
    session_started_ms: u64,

    clock_sync: ClockSyncController,
    telemetry: NetTelemetry,
    outbound_sim: PacketDelayQueue<Vec<u8>>,
    inbound_sim: PacketDelayQueue<Vec<u8>>,

    pending_local_snapshot: Option<PlayerSnapshot>,
    session: SessionState,
    suppress_auto_hello: bool,
    server_tick: u32,
    client_tick: u32,
    latest_received_server_tick: u32,
    min_accepted_server_tick: u32,
    remote_render_tick: f64,
    spawn_cursor: usize,

    base: Base<Node3D>,
}

#[godot_api]
impl INode3D for GameWorld {
    fn init(base: Base<Node3D>) -> Self {
        Self {
            player_scene: None,
            menu_backdrop_scene: None,
            settings: OnReady::from_node("../SettingsStore"),
            net: OnReady::from_node("../NetworkManager"),
            hud: OnReady::from_node("../HudController"),
            map_slot: OnReady::from_node("MapSlot"),
            players_root: OnReady::from_node("Players"),
            fx_root: OnReady::from_node("Fx"),
            current_map_id: String::new(),
            spawn_points: Vec::new(),
            team1_spawns: Vec::new(),
            team2_spawns: Vec::new(),
            control_point_center: Vector3::ZERO,
            control_point_radius: 5.0,
            control_point_height: 3.2,
            control_point_visual: None,
            last_objective_broadcast: (0, 0, 0, false),
            players: HashMap::new(),
            peer_names: HashMap::new(),
            peer_guards: HashMap::new(),
            peer_acked_ticks: HashMap::new(),
            peer_last_ready_ms: HashMap::new(),
            peer_last_role_ms: HashMap::new(),
            peer_rejoin_ready_tick: HashMap::new(),
            pending_disconnects: HashMap::new(),
            server_input_buffers: HashMap::new(),
            snapshot_history: SnapshotHistory::new(SnapshotHistory::DEFAULT_CAPACITY),
            lag_comp: LagCompensationHistory::new(SimConfig::DEFAULT, 64),
            match_ctrl: MatchController::for_mode(
                MatchConfig::DEFAULT,
                SimConfig::DEFAULT.tick_rate,
            ),
            rtt_tracker: ServerRttTracker::new(),
            client_match_state: MatchStateSnapshot::default(),
            scoreboard_entries: Vec::new(),
            spectator_cam: None,
            spectator_view: SpectatorView::default(),
            local_role: PeerRole::Active,
            spectator_ack_counter: 0,
            mouse_sens_rad: BASE_MOUSE_SENS_RAD_PER_PX,
            invert_y: false,
            fov_deg: 103.0,
            menu_backdrop_angle: 0.45,
            is_headless_display: false,
            audio: AudioRouter::default(),
            muzzle_flash_count: 0,
            server_movement_config: MovementConfig::sandbox(),
            movement_config: MovementConfig::sandbox(),
            weapon_content: Arc::new(WeaponContentBundle::builtin_default()),
            ops_log: None,
            stdin_poller: None,
            control_plane: None,
            demo_recorder: None,
            demo_player: None,
            demo_rmb_look: false,
            pending_shutdown_ticks: None,
            session_started_ms: 0,
            clock_sync: ClockSyncController::new(SimConfig::DEFAULT),
            telemetry: NetTelemetry::new(),
            outbound_sim: PacketDelayQueue::new(NetSimConfig::DISABLED),
            inbound_sim: PacketDelayQueue::new(
                NetSimConfig::DISABLED.with_seed(1 ^ INBOUND_SIM_SEED_SALT),
            ),
            pending_local_snapshot: None,
            session: SessionState::Idle,
            suppress_auto_hello: false,
            server_tick: 0,
            client_tick: 0,
            latest_received_server_tick: 0,
            min_accepted_server_tick: 0,
            remote_render_tick: 0.0,
            spawn_cursor: 0,
            base,
        }
    }

    fn ready(&mut self) {
        self.is_headless_display = DisplayServer::singleton()
            .get_name()
            .to_string()
            .eq_ignore_ascii_case("headless");

        // Load declarative weapon hierarchy (`res://config/weapons` or `--weapons-dir`).
        self.weapon_content = Arc::new(Self::load_weapon_content_from_disk_and_cli());

        let mut self_node = self.base().clone().upcast::<Node>();
        self.audio.initialize(&mut self_node, self.is_headless_display);
        self.audio.load_weapon_cues(&self.weapon_content);

        // Load declarative movement profile (`res://config/movement.toml` < `--movement-config` < `--movement-preset`).
        let loaded_movement = Self::load_movement_config_from_disk_and_cli();
        self.server_movement_config = loaded_movement;
        self.movement_config = loaded_movement;

        // Decoupled startup: leave `MapSlot` empty (clean 2D menu backdrop) unless a fork sets
        // `menu_backdrop_scene`. Maps load dynamically on session start, Welcome, MapChange, or demo.
        self.unload_map();

        let (initial_sim, initial_match_cfg) = {
            let n = self.net.bind();
            (n.initial_net_sim(), n.initial_match_config())
        };
        self.set_net_sim_config(initial_sim);
        self.match_ctrl =
            MatchController::for_mode(initial_match_cfg, SimConfig::DEFAULT.tick_rate);

        let mut cam = Camera3D::new_alloc();
        cam.set_name("SpectatorCamera");
        cam.set_current(!self.is_headless_display);
        self.base_mut().add_child(&cam);
        self.spectator_cam = Some(cam);
        self.apply_settings_from_store();
        if !self.is_headless_display && self.menu_backdrop_scene.is_some() {
            self.update_menu_backdrop_camera(0.0);
        }

        let me = self.to_gd();
        let settings = self.settings.clone();
        settings
            .signals()
            .settings_changed()
            .connect_other(&me, Self::apply_settings_from_store);
        let net = self.net.clone();
        net.signals()
            .session_started()
            .connect_other(&me, Self::on_session_started);
        net.signals()
            .session_closed()
            .connect_other(&me, Self::on_session_closed);
        net.signals()
            .session_ended()
            .connect_other(&me, Self::on_session_ended);
        net.signals()
            .peer_joined()
            .connect_other(&me, Self::on_peer_joined);
        net.signals()
            .peer_left()
            .connect_other(&me, Self::on_peer_left);
        net.signals()
            .packet_received()
            .connect_other(&me, Self::on_packet_received);

        let play_demo_cli = self.net.bind().play_demo_cli_path().map(str::to_string);
        if let Some(path) = play_demo_cli {
            self.base_mut()
                .call_deferred("start_demo_playback", &[GString::from(path.as_str()).to_variant()]);
        }
    }

    fn unhandled_input(&mut self, event: Gd<InputEvent>) {
        if self.session == SessionState::DemoPlayback {
            self.handle_demo_playback_input(event);
            return;
        }
        if !self.is_interactive_local_session() {
            return;
        }
        if Input::singleton().get_mouse_mode() != MouseMode::CAPTURED {
            return;
        }

        if event.is_action_pressed("toggle_ready") && !event.is_echo() {
            self.toggle_local_ready();
            return;
        }
        if event.is_action_pressed("toggle_spectate") && !event.is_echo() {
            self.toggle_local_role();
            return;
        }

        if !self.should_use_spectator_camera() {
            return;
        }

        if let Ok(motion) = event.clone().try_cast::<InputEventMouseMotion>() {
            if let SpectatorView::FreeFly { yaw, pitch, .. } = &mut self.spectator_view {
                let rel = motion.get_relative();
                let pitch_sign = if self.invert_y { 1.0 } else { -1.0 };
                *yaw -= rel.x * self.mouse_sens_rad;
                *pitch = (*pitch + rel.y * self.mouse_sens_rad * pitch_sign)
                    .clamp(-SimConfig::DEFAULT.max_pitch_rad, SimConfig::DEFAULT.max_pitch_rad);
            }
            return;
        }

        if event.is_action_pressed("fire") && !event.is_echo() {
            self.cycle_spectator_target();
        } else if event.is_action_pressed("aim") && !event.is_echo() {
            self.enter_spectator_free_fly();
        }
    }

    fn process(&mut self, delta: f64) {
        if self.session == SessionState::DemoPlayback {
            self.step_demo_playback(delta);
            return;
        }

        if self.session == SessionState::ClientActive {
            if self.is_peer_connected() {
                self.flush_net_sim();
            }

            let interp_delay = self.clock_sync.interp_delay_ticks();
            let target_render_tick =
                (f64::from(self.latest_received_server_tick) - interp_delay).max(0.0);
            if (self.remote_render_tick - target_render_tick).abs() > 6.0 {
                self.remote_render_tick = target_render_tick;
            } else {
                self.remote_render_tick += delta * f64::from(SimConfig::DEFAULT.tick_rate);
                self.remote_render_tick +=
                    (target_render_tick - self.remote_render_tick) * (delta * 5.0).min(1.0);
            }

            let local_id = self.local_peer_id();
            let render_tick = self.remote_render_tick;
            for (&peer_id, player) in &mut self.players {
                let mut p = player.bind_mut();
                if peer_id == local_id {
                    p.set_latest_render_tick(render_tick);
                } else {
                    p.update_remote_interpolation(render_tick);
                }
            }
        }

        if self.is_interactive_local_session() {
            if self.sync_active_camera() {
                self.update_spectator_camera(delta as f32);
            }
            self.update_control_point_visual();

            let dt = (delta as f32).clamp(0.0, 0.05);
            let local_id = self.local_peer_id();
            let mut local_pose: Option<(Vector3, f32)> = None;
            let mut step_events: Vec<(bool, StanceKind, Vector3)> = Vec::new();
            for (&peer_id, player) in &mut self.players {
                let mut p = player.bind_mut();
                if peer_id == local_id {
                    local_pose = Some((p.base().get_global_position(), p.yaw));
                }
                if let Some((stance, pos)) = p.step_footstep(dt) {
                    step_events.push((peer_id == local_id, stance, pos));
                }
            }
            if let Some((pos, yaw)) = local_pose {
                self.hud.bind_mut().update_local_pose_for_hud(pos, yaw);
            }
            for (is_local, stance, pos) in step_events {
                let (cue, vol_db) = match stance {
                    StanceKind::Standing => (SoundCue::Footstep, -11.0),
                    StanceKind::Crouching => (SoundCue::Footstep, -17.0),
                    StanceKind::Prone | StanceKind::Supine => (SoundCue::Footstep, -20.0),
                    StanceKind::Sliding => (SoundCue::Footstep, -14.0),
                    StanceKind::WallRunning => (SoundCue::WallRunStep, -10.5),
                    StanceKind::Diving | StanceKind::Mantling => (SoundCue::Footstep, -16.0),
                };
                if is_local {
                    self.audio.play_2d(cue, vol_db, 0.09);
                } else {
                    self.audio.play_3d(cue, pos, vol_db + 1.5, 0.09);
                }
            }
        } else if matches!(
            self.session,
            SessionState::Idle | SessionState::ClientHandshaking
        ) && !self.is_headless_display
            && self.menu_backdrop_scene.is_some()
        {
            self.update_menu_backdrop_camera(delta as f32);
        }
    }

    fn physics_process(&mut self, _delta: f64) {
        if matches!(
            self.session,
            SessionState::Idle | SessionState::DemoPlayback
        ) || !self.is_peer_connected()
        {
            return;
        }

        let dt = SimConfig::DEFAULT.tick_delta();
        match self.session {
            SessionState::Idle | SessionState::ClientHandshaking | SessionState::DemoPlayback => {
                return;
            }
            SessionState::Server { is_dedicated } => self.step_server_tick(dt, is_dedicated),
            SessionState::ClientActive => {
                self.flush_net_sim();
                let steps = self.clock_sync.advance_client_steps();
                if steps == 0 {
                    let local_id = self.local_peer_id();
                    if let Some(local_player) = self.players.get_mut(&local_id) {
                        local_player.bind_mut().clamp_pending_fire_to_tick_start();
                    }
                    self.apply_pending_client_reconciliation(dt);
                } else {
                    for _ in 0..steps {
                        self.step_client_tick(dt);
                    }
                }
            }
        }

        self.update_local_hud();
    }
}

#[godot_api]
impl GameWorld {
    #[func]
    pub fn get_remote_render_tick(&self) -> f64 {
        self.remote_render_tick
    }

    #[func]
    pub fn get_current_map_id(&self) -> GString {
        GString::from(self.current_map_id.as_str())
    }

    #[func]
    pub fn get_map_slot_child_count(&self) -> i32 {
        self.map_slot.get_child_count()
    }

    #[func]
    pub fn get_mode_id(&self) -> i32 {
        i32::from(self.current_match_state().mode_id)
    }

    #[func]
    pub fn has_menu_backdrop_scene(&self) -> bool {
        self.menu_backdrop_scene.is_some()
    }

    #[func]
    pub fn get_match_phase(&self) -> GString {
        GString::from(self.current_match_state().phase.label())
    }

    #[func]
    pub fn get_match_round(&self) -> i32 {
        i32::from(self.current_match_state().round_number)
    }

    #[func]
    pub fn get_match_score_limit(&self) -> i32 {
        self.current_match_state().score_limit
    }

    #[func]
    pub fn get_local_camera_fov(&self) -> f32 {
        let local_id = self.local_peer_id();
        if let Some(player) = self.players.get(&local_id) {
            return player.bind().camera_fov();
        }
        self.spectator_cam
            .as_ref()
            .map_or(self.fov_deg, |cam| cam.get_fov())
    }

    #[func]
    pub fn get_match_winner_id(&self) -> i64 {
        match self.current_match_state().outcome {
            MatchOutcome::PlayerWin { peer_id } => peer_id,
            MatchOutcome::TeamWin { team_id } => i64::from(team_id),
            MatchOutcome::None | MatchOutcome::Draw => 0,
        }
    }

    #[func]
    pub fn get_local_role(&self) -> GString {
        GString::from(match self.local_role {
            PeerRole::Active => "ACTIVE",
            PeerRole::Spectator => "SPECTATOR",
        })
    }

    #[func]
    pub fn is_spectator_camera_active(&self) -> bool {
        self.spectator_cam
            .as_ref()
            .is_some_and(|cam| cam.is_current())
    }

    #[func]
    pub fn get_spectator_mode(&self) -> GString {
        GString::from(match self.spectator_view {
            SpectatorView::FreeFly { .. } => "FREE-FLY",
            SpectatorView::Follow { .. } => "FOLLOW",
        })
    }

    #[func]
    pub fn toggle_local_ready(&mut self) {
        let local_id = self.local_peer_id();
        let currently_ready = self
            .current_scoreboard()
            .iter()
            .find(|e| e.peer_id == local_id)
            .is_some_and(|e| e.is_ready);
        self.set_local_ready(!currently_ready);
    }

    #[func]
    pub fn set_local_ready(&mut self, ready: bool) {
        match self.session {
            SessionState::Server {
                is_dedicated: false,
            } => {
                let now_ms = Time::singleton().get_ticks_msec();
                self.apply_server_peer_ready(1, ready, now_ms);
            }
            SessionState::ClientActive => {
                let wire = ProtocolCodec::encode_client(&ClientMessage::SetReady { ready });
                self.net
                    .bind_mut()
                    .send(1, DeliveryChannel::Reliable, &wire);
            }
            _ => {}
        }
    }

    #[func]
    pub fn toggle_local_role(&mut self) {
        let next_spectator = self.local_role == PeerRole::Active;
        self.set_local_role_spectator(next_spectator);
    }

    #[func]
    pub fn set_local_role_spectator(&mut self, spectator: bool) {
        let target_role = if spectator {
            PeerRole::Spectator
        } else {
            PeerRole::Active
        };
        match self.session {
            SessionState::Server {
                is_dedicated: false,
            } => {
                let now_ms = Time::singleton().get_ticks_msec();
                if self.apply_server_peer_role(1, target_role, now_ms) {
                    self.local_role = target_role;
                    self.sync_active_camera();
                }
            }
            SessionState::ClientActive => {
                let wire = ProtocolCodec::encode_client(&ClientMessage::SetRole {
                    role: target_role,
                });
                self.net
                    .bind_mut()
                    .send(1, DeliveryChannel::Reliable, &wire);
            }
            _ => {}
        }
    }

    #[func]
    pub fn cycle_spectator_target(&mut self) {
        let local_id = self.local_peer_id();
        let mut alive_ids: Vec<i64> = self
            .players
            .iter()
            .filter(|&(&id, p)| id != local_id && p.bind().is_alive())
            .map(|(&id, _)| id)
            .collect();
        alive_ids.sort_unstable();
        if alive_ids.is_empty() {
            self.enter_spectator_free_fly();
            return;
        }

        let next_id = match self.spectator_view {
            SpectatorView::Follow { target_peer_id } => {
                match alive_ids.iter().position(|&id| id == target_peer_id) {
                    Some(idx) => alive_ids[(idx + 1) % alive_ids.len()],
                    None => alive_ids[0],
                }
            }
            SpectatorView::FreeFly { .. } => alive_ids[0],
        };
        self.spectator_view = SpectatorView::Follow {
            target_peer_id: next_id,
        };
    }

    #[func]
    pub fn get_scoreboard_array(&self) -> Array<VarDictionary> {
        let mut out = Array::new();
        for entry in self.current_scoreboard() {
            let mut d = VarDictionary::new();
            d.set("peer_id", entry.peer_id);
            d.set("name", self.display_name_for(entry.peer_id));
            d.set(
                "role",
                match entry.role {
                    PeerRole::Active => "ACTIVE",
                    PeerRole::Spectator => "SPECTATOR",
                },
            );
            d.set("team_id", i64::from(entry.team_id));
            d.set("score", i64::from(entry.score));
            d.set("kills", i64::from(entry.kills));
            d.set("deaths", i64::from(entry.deaths));
            d.set("ping_ms", i64::from(entry.ping_ms));
            d.set("is_ready", entry.is_ready);
            d.set("is_alive", entry.is_alive);
            out.push(&d);
        }
        out
    }

    #[func]
    pub fn set_net_sim_preset(&mut self, preset: GString) {
        let cfg = match preset.to_string().to_ascii_lowercase().as_str() {
            "off" => NetSimConfig::DISABLED,
            "good" => NetSimConfig::PRESET_GOOD,
            "avg" => NetSimConfig::PRESET_AVG,
            "harsh" => NetSimConfig::PRESET_HARSH,
            other => {
                godot_warn!("[Net] Unknown network simulator preset '{other}'; ignoring.");
                return;
            }
        };
        self.set_net_sim_config(cfg);
        godot_print!("[Net] Network simulator set to {}", cfg.summary());
    }

    #[func]
    pub fn get_peer_starvation_count(&self, peer_id: i64) -> i64 {
        self.server_input_buffers
            .get(&peer_id)
            .map_or(0, |buf| i64::from(buf.starvation_count()))
    }

    #[func]
    pub fn get_player_display_name(&self, peer_id: i64) -> GString {
        GString::from(self.display_name_for(peer_id).as_str())
    }

    #[func]
    pub fn is_client_authenticated(&self) -> bool {
        self.session == SessionState::ClientActive
    }

    #[func]
    pub fn set_suppress_auto_hello(&mut self, suppress: bool) {
        self.suppress_auto_hello = suppress;
    }

    /// Sends a raw protocol payload directly to the server (peer 1) for protocol/anti-cheat E2E tests.
    #[func]
    pub fn send_raw_to_server(&mut self, payload: PackedByteArray, reliable: bool) {
        let channel = if reliable {
            DeliveryChannel::Reliable
        } else {
            DeliveryChannel::Unreliable
        };
        self.net
            .bind_mut()
            .send(1, channel, payload.as_slice());
    }

    #[func]
    pub fn get_net_stats_dict(&mut self) -> VarDictionary {
        let stats = self.current_net_stats();
        let mut dict = VarDictionary::new();
        dict.set("rtt_ms", stats.rtt_ms);
        dict.set("jitter_ms", stats.jitter_ms);
        dict.set("loss_pct", f64::from(stats.loss_pct));
        dict.set("tx_kbps", f64::from(stats.tx_kbps));
        dict.set("rx_kbps", f64::from(stats.rx_kbps));
        dict.set("server_buf_depth", i64::from(stats.server_buf_depth));
        dict.set("target_buf_ticks", i64::from(stats.target_buf_ticks));
        dict.set("time_scale", stats.time_scale);
        dict.set("interp_delay_ticks", stats.interp_delay_ticks);
        dict.set("mispredictions_total", stats.mispredictions_total as i64);
        dict.set("sim_summary", self.sim_summary());
        dict
    }

    #[func]
    pub fn exec_server_command(&mut self, command: GString) -> GString {
        let out = self.execute_admin_command_str(&command.to_string());
        GString::from(out.as_str())
    }

    #[func]
    pub fn get_weapon_content_hash_hex(&self) -> GString {
        GString::from(format_content_hash_hex(self.weapon_content.sim.content_hash()).as_str())
    }

    #[func]
    pub fn get_server_control_status(&self) -> GString {
        match &self.control_plane {
            Some(cp) => GString::from(
                format!(
                    "{}:{}",
                    cp.pool_status().as_str(),
                    cp.active_match_id().unwrap_or("")
                )
                .as_str(),
            ),
            None => GString::from("standalone"),
        }
    }

    #[func]
    pub fn get_movement_preset(&self) -> GString {
        GString::from(self.movement_config.preset.as_cfg_str())
    }

    #[func]
    pub fn get_movement_features_dict(&self) -> VarDictionary {
        let f = self.movement_config.features;
        let mut dict = VarDictionary::new();
        dict.set("preset", self.movement_config.preset.as_cfg_str());
        dict.set("allow_sprint", f.allow_sprint);
        dict.set("allow_omni_sprint", f.allow_omni_sprint);
        dict.set("allow_crouch", f.allow_crouch);
        dict.set("allow_slide", f.allow_slide);
        dict.set("allow_downhill_slide", f.allow_downhill_slide);
        dict.set("allow_dive", f.allow_dive);
        dict.set("allow_prone", f.allow_prone);
        dict.set("allow_supine", f.allow_supine);
        dict.set("allow_auto_supine", f.allow_auto_supine);
        dict.set("allow_lean", f.allow_lean);
        dict.set("allow_wall_jump", f.allow_wall_jump);
        dict.set("allow_wall_run", f.allow_wall_run);
        dict.set("allow_mantle", f.allow_mantle);
        dict.set("allow_coyote_time", f.allow_coyote_time);
        dict.set("allow_jump_buffer", f.allow_jump_buffer);
        dict.set("max_air_jumps", i32::from(f.max_air_jumps));
        dict
    }

    #[func]
    pub fn start_demo_recording(&mut self, path: GString) -> GString {
        let raw = path.to_string();
        let opt = (!raw.trim().is_empty()).then_some(raw);
        let msg = self.start_demo_recording_internal(opt, None);
        GString::from(msg.as_str())
    }

    #[func]
    pub fn stop_demo_recording(&mut self) -> GString {
        let msg = self.stop_demo_recording_internal();
        GString::from(msg.as_str())
    }

    #[func]
    pub fn is_recording_demo(&self) -> bool {
        self.demo_recorder.is_some()
    }

    /// Loads an `.afps` binary demo and starts deterministic replay playback.
    /// Returns an empty string on success or a human-readable error message on failure.
    #[func]
    pub fn start_demo_playback(&mut self, path: GString) -> GString {
        let raw_path = path.to_string();
        let recording = match load_demo_file(&raw_path, self.weapon_content.sim.content_hash()) {
            Ok(rec) => rec,
            Err(err) => {
                godot_warn!("[Demo] {err}");
                self.hud.bind_mut().set_replays_status(&err);
                return GString::from(err.as_str());
            }
        };

        self.net.bind_mut().close_session_quiet();
        self.clear_world();

        let truncated = recording.truncated_tail;
        let server_name = recording.header.server_name.clone();
        let demo_map_id = recording.header.map_id.clone();
        let mut player = DemoPlayer::new(recording);
        let initial_step = player.seek_to_tick(player.start_tick());

        self.load_map(&demo_map_id);
        self.session = SessionState::DemoPlayback;
        self.local_role = PeerRole::Spectator;
        self.spectator_view = SpectatorView::default();
        self.demo_player = Some(player);
        self.demo_rmb_look = false;

        if let Some(cam) = &mut self.spectator_cam
            && !self.is_headless_display
        {
            cam.set_current(true);
        }

        self.apply_demo_step(initial_step);
        self.hud.bind_mut().enter_demo_playback_ui();
        self.push_demo_transport_hud();
        self.update_local_hud();
        godot_print!(
            "[Demo] Playing '{}' from '{}' on map '{}' (truncated_tail={truncated})",
            raw_path,
            server_name,
            self.current_map_id
        );
        GString::new()
    }

    #[func]
    pub fn stop_demo_playback(&mut self) {
        if self.session != SessionState::DemoPlayback && self.demo_player.is_none() {
            return;
        }
        self.session = SessionState::Idle;
        self.demo_player = None;
        self.demo_rmb_look = false;
        self.clear_world();
        self.mount_menu_backdrop_if_configured();
        if !self.is_headless_display && self.menu_backdrop_scene.is_some() {
            self.update_menu_backdrop_camera(0.0);
        }
    }

    #[func]
    pub fn toggle_demo_pause(&mut self) -> bool {
        let Some(player) = &mut self.demo_player else {
            return false;
        };
        let playing = if !player.is_playing() && player.current_tick() >= player.end_tick() {
            let start = player.start_tick();
            let step = player.seek_to_tick(start);
            player.set_playing(true);
            self.apply_demo_step(step);
            true
        } else {
            player.toggle_pause()
        };
        self.push_demo_transport_hud();
        playing
    }

    #[func]
    pub fn set_demo_speed(&mut self, speed: f32) {
        if let Some(player) = &mut self.demo_player {
            player.set_speed(speed);
        }
        self.push_demo_transport_hud();
    }

    #[func]
    pub fn seek_demo_tick(&mut self, tick: i64) {
        let target = u32::try_from(tick.max(0)).unwrap_or(u32::MAX);
        let step = self
            .demo_player
            .as_mut()
            .map(|player| player.seek_to_tick(target));
        if let Some(step) = step {
            self.apply_demo_step(step);
            self.push_demo_transport_hud();
            self.update_local_hud();
        }
    }

    #[func]
    pub fn cycle_demo_camera(&mut self) {
        if self.session != SessionState::DemoPlayback {
            return;
        }
        let mut ids: Vec<i64> = self
            .players
            .iter()
            .filter_map(|(&id, p)| p.bind().is_alive().then_some(id))
            .collect();
        ids.sort_unstable();

        if ids.is_empty() {
            self.enter_spectator_free_fly();
        } else {
            match self.spectator_view {
                SpectatorView::FreeFly { .. } => {
                    self.spectator_view = SpectatorView::Follow {
                        target_peer_id: ids[0],
                    };
                }
                SpectatorView::Follow { target_peer_id } => {
                    if let Some(idx) = ids.iter().position(|&id| id == target_peer_id)
                        && idx + 1 < ids.len()
                    {
                        self.spectator_view = SpectatorView::Follow {
                            target_peer_id: ids[idx + 1],
                        };
                    } else {
                        self.enter_spectator_free_fly();
                    }
                }
            }
        }
        self.push_demo_transport_hud();
    }

    #[func]
    pub fn is_demo_playback(&self) -> bool {
        self.session == SessionState::DemoPlayback && self.demo_player.is_some()
    }

    #[func]
    pub fn get_demo_state_dict(&self) -> VarDictionary {
        let mut dict = VarDictionary::new();
        let active = self.is_demo_playback();
        dict.set("active", active);
        if let Some(player) = &self.demo_player {
            dict.set("playing", player.is_playing());
            dict.set("speed", f64::from(player.speed()));
            dict.set("current_tick", i64::from(player.current_tick()));
            dict.set("start_tick", i64::from(player.start_tick()));
            dict.set("end_tick", i64::from(player.end_tick()));
            dict.set("tick_rate", i64::from(player.header().tick_rate));
            dict.set("server_name", player.header().server_name.as_str());
            dict.set("map_id", player.header().map_id.as_str());
            dict.set("player_count", self.players.len() as i64);
            dict.set("camera_mode", self.demo_camera_label());
        }
        dict
    }

    #[func]
    pub fn get_audio_cue_count(&self) -> i32 {
        self.audio.cue_count() as i32
    }

    #[func]
    pub fn get_audio_played_count(&self) -> i64 {
        self.audio.played_count() as i64
    }

    #[func]
    pub fn get_last_audio_cue(&self) -> GString {
        GString::from(self.audio.last_cue())
    }

    #[func]
    pub fn get_muzzle_flash_count(&self) -> i64 {
        self.muzzle_flash_count as i64
    }

    #[func]
    pub fn play_ui_click(&mut self) {
        self.audio.play_2d(SoundCue::UiClick, -8.0, 0.03);
    }
}

impl GameWorld {
    pub fn set_net_sim_config(&mut self, config: NetSimConfig) {
        let sanitized = NetSimConfig::sanitized(
            config.rtt_ms,
            config.jitter_ms,
            config.loss_rate,
            config.seed,
        );
        self.outbound_sim.set_config(sanitized);
        self.inbound_sim
            .set_config(sanitized.with_seed(sanitized.seed ^ INBOUND_SIM_SEED_SALT));
    }

    pub fn current_net_stats(&mut self) -> NetStats {
        self.telemetry
            .snapshot_stats(Self::now_ms_u32(), &self.clock_sync)
    }

    fn sim_summary(&self) -> String {
        if matches!(self.session, SessionState::Server { .. }) {
            "N/A (Host)".to_string()
        } else {
            self.outbound_sim.config().summary()
        }
    }

    fn display_name_for(&self, peer_id: i64) -> String {
        self.peer_names
            .get(&peer_id)
            .cloned()
            .unwrap_or_else(|| sanitize_player_name("", peer_id))
    }

    #[inline]
    fn now_ms_u32() -> u32 {
        Time::singleton().get_ticks_msec() as u32
    }

    fn is_dedicated(&self) -> bool {
        matches!(self.session, SessionState::Server { is_dedicated: true })
    }

    fn is_peer_connected(&self) -> bool {
        self.base()
            .get_multiplayer()
            .and_then(|mp| mp.get_multiplayer_peer())
            .is_some_and(|peer| peer.get_connection_status() == ConnectionStatus::CONNECTED)
    }

    fn local_peer_id(&self) -> i64 {
        self.base()
            .get_multiplayer()
            .filter(|mp| mp.has_multiplayer_peer())
            .map(|mp| i64::from(mp.get_unique_id()))
            .unwrap_or(0)
    }

    fn on_packet_received(&mut self, sender_id: i64, payload: PackedByteArray) {
        match self.session {
            SessionState::Idle | SessionState::DemoPlayback => {}
            SessionState::Server { .. } => {
                self.handle_server_packet(sender_id, payload.as_slice());
            }
            SessionState::ClientHandshaking | SessionState::ClientActive => {
                if sender_id == 1 {
                    self.handle_client_packet(payload.as_slice());
                }
            }
        }
    }

    fn handle_server_packet(&mut self, sender_id: i64, payload: &[u8]) {
        if self.pending_disconnects.contains_key(&sender_id) {
            return;
        }
        let now_ms_u64 = Time::singleton().get_ticks_msec();
        let now_ms_u32 = now_ms_u64 as u32;

        // 1. Per-peer packet rate limit BEFORE decode.
        let Some(guard) = self.peer_guards.get_mut(&sender_id) else {
            return;
        };
        match guard.allow_packet(now_ms_u64) {
            GuardVerdict::Allow => {}
            GuardVerdict::Drop => return,
            GuardVerdict::Kick { reason } => {
                self.kick_peer(sender_id, reason);
                return;
            }
        }

        self.telemetry.record_rx(now_ms_u32, payload.len());

        // 2. Decode & validate versioned client envelope.
        let msg = match ProtocolCodec::try_decode_client(payload, &SimConfig::DEFAULT) {
            Ok(m) => m,
            Err(_) => {
                self.record_peer_violation(
                    sender_id,
                    now_ms_u64,
                    "Disconnected: too many malformed packets.",
                );
                return;
            }
        };

        // 3. Dispatch validated message.
        match msg {
            ClientMessage::Hello {
                protocol_version,
                sim_tick_rate,
                weapon_content_hash,
                player_name,
                join_ticket,
            } => {
                let active_players = self.peer_names.len();
                let (max_players, require_ticket, public_lobby) = {
                    let n = self.net.bind();
                    let cfg = n.server_config();
                    (
                        usize::from(cfg.max_players),
                        cfg.require_ticket,
                        cfg.public_lobby,
                    )
                };
                let res = if self
                    .control_plane
                    .as_ref()
                    .is_some_and(ServerControlPlane::is_tearing_down)
                {
                    HandshakeResult::Rejected {
                        reason: "Match is closing; returning to lobby.".to_string(),
                    }
                } else {
                    let expected_weapon_hash = self.weapon_content.sim.content_hash();
                    let now_unix = unix_now_sec();
                    let ticket_ctx = self.control_plane.as_ref().and_then(|cp| {
                        cp.ticket_validation_context(now_unix, require_ticket, public_lobby)
                    });
                    let Some(guard) = self.peer_guards.get_mut(&sender_id) else {
                        return;
                    };
                    guard.handle_hello(
                        sender_id,
                        protocol_version,
                        sim_tick_rate,
                        weapon_content_hash,
                        &player_name,
                        &join_ticket,
                        active_players,
                        max_players,
                        SimConfig::DEFAULT.tick_rate as u16,
                        expected_weapon_hash,
                        ticket_ctx.as_ref(),
                    )
                };

                match res {
                    HandshakeResult::Accepted {
                        display_name,
                        account_id,
                        team_hint,
                        is_guest,
                    } => {
                        self.peer_names.insert(sender_id, display_name.clone());
                        self.peer_acked_ticks.insert(sender_id, 0);
                        let team_id = match team_hint {
                            Some(hint)
                                if self.match_ctrl.is_team_mode()
                                    && (hint == TEAM_ALPHA || hint == TEAM_BRAVO) =>
                            {
                                self.match_ctrl
                                    .add_peer_with_team(sender_id, PeerRole::Active, hint);
                                hint
                            }
                            _ => self
                                .match_ctrl
                                .add_peer_auto_team(sender_id, PeerRole::Active),
                        };

                        if let Some(cp) = &mut self.control_plane {
                            let (stale_peer, restored, pending_slots) = cp.on_authenticated_peer(
                                sender_id,
                                account_id,
                                &display_name,
                                team_id,
                                is_guest,
                            );
                            if let Some((kills, deaths, score)) = restored {
                                self.match_ctrl
                                    .restore_peer_stats(sender_id, kills, deaths, score);
                                let tr = self.match_ctrl.set_pending_reconnect_slots(pending_slots);
                                self.handle_match_transition(tr);
                            }
                            if let Some(old_peer_id) = stale_peer {
                                self.kick_peer(old_peer_id, "Signed in from another connection.");
                            }
                        }

                        self.log_ops(OpsLogEvent::PeerJoined {
                            peer_id: sender_id,
                            name: display_name.clone(),
                        });
                        let roster = self.current_roster_sorted();
                        let map_id = self.active_map_id().to_string();
                        let welcome = ProtocolCodec::encode_server(&ServerMessage::Welcome {
                            accepted: true,
                            protocol_version: PROTOCOL_VERSION,
                            assigned_peer_id: sender_id,
                            server_tick: self.server_tick,
                            map_id,
                            reason: String::new(),
                            roster: roster.clone(),
                            movement: Box::new(self.movement_config),
                        });
                        let match_wire = ProtocolCodec::encode_server(&ServerMessage::MatchState(
                            self.match_ctrl.snapshot(),
                        ));
                        {
                            let mut net = self.net.bind_mut();
                            net.send(sender_id, DeliveryChannel::Reliable, &welcome);
                            net.send(sender_id, DeliveryChannel::Reliable, &match_wire);
                        }
                        self.record_demo_event(self.server_tick, || DemoEvent::Roster(roster));

                        let spawn = self.next_spawn_point_for_team(team_id);
                        self.spawn_player(sender_id, spawn);

                        let joined = ProtocolCodec::encode_server(&ServerMessage::PlayerJoined {
                            peer_id: sender_id,
                            name: display_name.clone(),
                        });
                        self.send_to_authenticated_remotes(
                            DeliveryChannel::Reliable,
                            &joined,
                            Some(sender_id),
                        );
                        self.broadcast_scoreboard();
                        self.send_killfeed(&format!("{display_name} joined the arena"));
                    }
                    HandshakeResult::Rejected { reason } => {
                        godot_print!("[Net] Rejected peer {sender_id}: {reason}");
                        self.log_ops(OpsLogEvent::PeerRejected {
                            peer_id: sender_id,
                            reason: reason.clone(),
                        });
                        let reject = ProtocolCodec::encode_server(&ServerMessage::Welcome {
                            accepted: false,
                            protocol_version: PROTOCOL_VERSION,
                            assigned_peer_id: 0,
                            server_tick: 0,
                            map_id: String::new(),
                            reason,
                            roster: Vec::new(),
                            movement: Box::new(self.movement_config),
                        });
                        self.net
                            .bind_mut()
                            .send(sender_id, DeliveryChannel::Reliable, &reject);
                        self.peer_guards.remove(&sender_id);
                        self.pending_disconnects
                            .insert(sender_id, DISCONNECT_GRACE_TICKS);
                    }
                    HandshakeResult::ProtocolViolation => {
                        self.record_peer_violation(
                            sender_id,
                            now_ms_u64,
                            "Disconnected: duplicate handshake.",
                        );
                    }
                }
            }
            ClientMessage::Input {
                client_send_time_ms,
                acked_server_tick,
                commands,
            } => {
                if !self.require_authenticated(sender_id, now_ms_u64) {
                    return;
                }
                self.record_peer_snapshot_ack(sender_id, acked_server_tick, now_ms_u64);

                if self.match_ctrl.peer_role(sender_id) != Some(PeerRole::Active) {
                    return;
                }
                let is_alive = self
                    .players
                    .get(&sender_id)
                    .is_some_and(|p| p.bind().is_alive());
                if !is_alive {
                    return;
                }

                let buf = self
                    .server_input_buffers
                    .entry(sender_id)
                    .or_insert_with(|| ServerInputBuffer::new(ServerInputBuffer::DEFAULT_MAX_QUEUED));
                let new_ticks = buf.count_new_ticks(&commands);
                let verdict = self
                    .peer_guards
                    .get_mut(&sender_id)
                    .map_or(GuardVerdict::Drop, |g| {
                        g.allow_input_ticks(now_ms_u64, new_ticks)
                    });
                match verdict {
                    GuardVerdict::Allow => buf.ingest_bundle(client_send_time_ms, &commands),
                    GuardVerdict::Drop => {}
                    GuardVerdict::Kick { reason } => self.kick_peer(sender_id, reason),
                }
            }
            ClientMessage::SetReady { ready } => {
                if !self.require_authenticated(sender_id, now_ms_u64) {
                    return;
                }
                self.apply_server_peer_ready(sender_id, ready, now_ms_u64);
            }
            ClientMessage::SetRole { role } => {
                if !self.require_authenticated(sender_id, now_ms_u64) {
                    return;
                }
                self.apply_server_peer_role(sender_id, role, now_ms_u64);
            }
            ClientMessage::SnapshotAck { acked_server_tick } => {
                if !self.require_authenticated(sender_id, now_ms_u64) {
                    return;
                }
                self.record_peer_snapshot_ack(sender_id, acked_server_tick, now_ms_u64);
            }
        }
    }

    fn handle_client_packet(&mut self, payload: &[u8]) {
        let now_ms_u64 = Time::singleton().get_ticks_msec();
        let now_ms_u32 = now_ms_u64 as u32;
        self.telemetry.record_rx(now_ms_u32, payload.len());

        let msg = match ProtocolCodec::try_decode_server(payload) {
            Ok(m) => m,
            Err(err) => {
                godot_warn!(
                    "[Net] Dropped malformed server packet ({} B): {err:?}",
                    payload.len()
                );
                return;
            }
        };

        match msg {
            ServerMessage::Welcome {
                accepted,
                reason,
                roster,
                server_tick,
                map_id,
                movement,
                ..
            } => {
                if self.session != SessionState::ClientHandshaking {
                    return;
                }
                if !accepted {
                    godot_print!("[Net] Handshake rejected: {reason}");
                    self.session = SessionState::Idle;
                    self.net.call_deferred(
                        "close_with_reason",
                        &[GString::from(reason.as_str()).to_variant()],
                    );
                    return;
                }

                self.movement_config = (*movement).sanitized();
                for player in self.players.values_mut() {
                    player.bind_mut().set_movement_config(self.movement_config);
                }
                godot_print!(
                    "[Movement] Synced authoritative movement profile '{}' from server.",
                    self.movement_config.preset.as_cfg_str()
                );

                self.load_map(&map_id);
                self.peer_names.clear();
                for (id, name) in roster {
                    self.peer_names.insert(id, name);
                }
                self.local_role = PeerRole::Active;
                self.session = SessionState::ClientActive;
                self.hud.bind_mut().show_in_game_hud(true);
                Input::singleton().set_mouse_mode(MouseMode::CAPTURED);

                let record_cli = self.net.bind().record_demo_cli_path().map(str::to_string);
                if let Some(path) = record_cli {
                    let msg = self
                        .start_demo_recording_internal(Some(path), Some(server_tick.max(1)));
                    godot_print!("[Demo] {msg}");
                }
            }
            ServerMessage::Kick { reason } => {
                godot_print!("[Net] Kicked by server: {reason}");
                self.session = SessionState::Idle;
                self.net.call_deferred(
                    "close_with_reason",
                    &[GString::from(reason.as_str()).to_variant()],
                );
            }
            ServerMessage::Snapshot(delta_bytes) => {
                if self.session != SessionState::ClientActive {
                    return;
                }
                if self.inbound_sim.config().is_disabled() {
                    self.process_world_snapshot_bytes(&delta_bytes, now_ms_u32);
                } else {
                    self.inbound_sim.enqueue(now_ms_u64, delta_bytes);
                }
            }
            ServerMessage::PlayerJoined { peer_id, name } => {
                self.peer_names.insert(peer_id, name);
                self.record_demo_roster(self.latest_received_server_tick.max(1));
            }
            ServerMessage::PlayerLeft { peer_id } => {
                self.peer_names.remove(&peer_id);
                self.despawn_player(peer_id);
                self.record_demo_roster(self.latest_received_server_tick.max(1));
            }
            ServerMessage::ShotFx {
                shooter_peer_id,
                weapon_id,
                start,
                end,
                hit_player,
            } => {
                if self.session == SessionState::ClientActive {
                    let start_g = to_godot(start);
                    let end_g = to_godot(end);
                    self.spawn_tracer_beam(start_g, end_g, hit_player);
                    if shooter_peer_id != self.local_peer_id() {
                        let flash_pos = self
                            .players
                            .get(&shooter_peer_id)
                            .and_then(|p| p.bind().muzzle_world_position())
                            .unwrap_or(start_g);
                        self.play_remote_shot_fx(weapon_id, flash_pos, -3.5);
                    }
                    self.record_demo_event(self.latest_received_server_tick.max(1), || {
                        DemoEvent::ShotFx(DemoShotFx {
                            shooter_peer_id,
                            weapon_id,
                            start,
                            end,
                            hit_player,
                        })
                    });
                }
            }
            ServerMessage::Killfeed { message } => {
                self.hud.bind_mut().add_killfeed_entry(&message);
                self.record_demo_event(self.latest_received_server_tick.max(1), || {
                    DemoEvent::Killfeed(message)
                });
            }
            ServerMessage::MatchState(ms) => {
                let prev_phase = self.client_match_state.phase;
                self.client_match_state = ms;
                self.record_demo_event(self.latest_received_server_tick.max(1), || {
                    DemoEvent::MatchState(ms)
                });
                if prev_phase != ms.phase
                    && matches!(ms.phase, MatchPhase::Countdown | MatchPhase::Warmup)
                {
                    let local_id = self.local_peer_id();
                    if let Some(p) = self.players.get_mut(&local_id) {
                        p.bind_mut().reset_client_for_round();
                    }
                }
                self.update_control_point_visual();
                self.sync_active_camera();
            }
            ServerMessage::Scoreboard { entries } => {
                let local_id = self.local_peer_id();
                if let Some(me) = entries.iter().find(|e| e.peer_id == local_id) {
                    self.local_role = me.role;
                }
                self.record_demo_event(self.latest_received_server_tick.max(1), || {
                    DemoEvent::Scoreboard(entries.clone())
                });
                self.scoreboard_entries = entries;
                self.sync_player_team_visuals();
                self.sync_active_camera();
            }
            ServerMessage::MapChange {
                map_id,
                mode_id,
                server_tick,
            } => {
                self.handle_client_map_change(&map_id, mode_id, server_tick);
            }
            ServerMessage::HitConfirm {
                is_headshot,
                is_kill,
                ..
            } => {
                if self.session == SessionState::ClientActive {
                    self.apply_local_hit_confirm(is_headshot, is_kill);
                }
            }
            ServerMessage::DamageTaken {
                attacker_pos,
                is_headshot,
                ..
            } => {
                if self.session == SessionState::ClientActive {
                    self.apply_local_damage_taken(to_godot(attacker_pos), is_headshot);
                }
            }
        }
    }

    fn flush_net_sim(&mut self) {
        let now_ms_u64 = Time::singleton().get_ticks_msec();
        let now_ms_u32 = now_ms_u64 as u32;

        for pkt in self.outbound_sim.drain_ready(now_ms_u64) {
            self.net
                .bind_mut()
                .send(1, DeliveryChannel::Unreliable, &pkt);
        }

        for pkt in self.inbound_sim.drain_ready(now_ms_u64) {
            self.process_world_snapshot_bytes(&pkt, now_ms_u32);
        }
    }

    fn process_world_snapshot_bytes(&mut self, bytes: &[u8], now_ms: u32) {
        let min_tick = self
            .latest_received_server_tick
            .max(self.min_accepted_server_tick);
        let world_snap = match self.snapshot_history.decode_and_apply_min_tick(bytes, min_tick) {
            Ok(Some(snap)) => snap,
            Ok(None) => return,
            Err(err) => {
                godot_warn!(
                    "[Net] Dropped malformed delta snapshot ({} B): {err:?}",
                    bytes.len()
                );
                return;
            }
        };

        self.latest_received_server_tick = world_snap.server_tick;
        self.telemetry.record_snapshot_tick(world_snap.server_tick);
        self.record_demo_snapshot(world_snap.server_tick, &world_snap.players);
        let local_id = self.local_peer_id();

        for &snap in &world_snap.players {
            if !self.players.contains_key(&snap.peer_id) {
                self.spawn_player(snap.peer_id, to_godot(snap.position));
            }

            if snap.peer_id == local_id {
                self.clock_sync.on_snapshot(
                    now_ms,
                    world_snap.server_tick,
                    snap.echoed_client_time_ms,
                    snap.server_input_buffer_depth,
                    snap.is_alive,
                );
                // Defer reconciliation to `_physics_process` so `move_and_slide()` uses the 64 Hz delta.
                self.pending_local_snapshot = Some(snap);
            } else if let Some(player) = self.players.get_mut(&snap.peer_id) {
                player.bind_mut().apply_remote_snapshot(snap);
            }
        }

        // Prune peers absent from the authoritative roster to prevent cross-channel ENet ghosts.
        let stale: Vec<i64> = self
            .players
            .keys()
            .copied()
            .filter(|&id| !world_snap.players.iter().any(|s| s.peer_id == id))
            .collect();
        for peer_id in stale {
            self.despawn_player(peer_id);
        }
    }

    fn record_peer_violation(&mut self, peer_id: i64, now_ms: u64, reason: &'static str) {
        let verdict = self
            .peer_guards
            .get_mut(&peer_id)
            .map_or(GuardVerdict::Drop, |g| g.record_violation(now_ms, reason));
        if let GuardVerdict::Kick { reason } = verdict {
            self.kick_peer(peer_id, reason);
        }
    }

    fn remove_peer(&mut self, peer_id: i64, killfeed_suffix: &str) {
        self.peer_guards.remove(&peer_id);
        self.peer_acked_ticks.remove(&peer_id);
        self.peer_last_ready_ms.remove(&peer_id);
        self.peer_last_role_ms.remove(&peer_id);
        self.peer_rejoin_ready_tick.remove(&peer_id);
        self.server_input_buffers.remove(&peer_id);
        self.rtt_tracker.remove_peer(peer_id);
        if let Some(cp) = &mut self.control_plane {
            let board = self.match_ctrl.sorted_scoreboard();
            cp.sync_ledger_from_scoreboard(&board);
            let in_live = self.match_ctrl.phase() == MatchPhase::Live;
            if let Some(pending_slots) = cp.on_peer_disconnected(peer_id, in_live, unix_now_sec())
            {
                let grace_tr = self.match_ctrl.set_pending_reconnect_slots(pending_slots);
                self.handle_match_transition(grace_tr);
            }
        }
        let transition = self.match_ctrl.remove_peer(peer_id);

        if let Some(name) = self.peer_names.remove(&peer_id) {
            self.despawn_player(peer_id);
            let left = ProtocolCodec::encode_server(&ServerMessage::PlayerLeft { peer_id });
            self.send_to_authenticated_remotes(DeliveryChannel::Reliable, &left, Some(peer_id));
            self.record_demo_roster(self.server_tick);
            self.send_killfeed(&format!("{name} {killfeed_suffix}"));
            self.broadcast_scoreboard();
            if killfeed_suffix == "left" {
                self.log_ops(OpsLogEvent::PeerLeft { peer_id, name });
            }
        }
        self.handle_match_transition(transition);
    }

    fn kick_peer(&mut self, peer_id: i64, reason: &str) {
        godot_print!("[Net] Kicking peer {peer_id}: {reason}");
        self.log_ops(OpsLogEvent::PeerKicked {
            peer_id,
            reason: reason.to_string(),
        });
        let kick_bytes = ProtocolCodec::encode_server(&ServerMessage::Kick {
            reason: reason.to_string(),
        });
        self.net
            .bind_mut()
            .send(peer_id, DeliveryChannel::Reliable, &kick_bytes);

        self.remove_peer(peer_id, "was kicked");
        self.pending_disconnects
            .insert(peer_id, DISCONNECT_GRACE_TICKS);
    }

    fn send_to_authenticated_remotes(
        &mut self,
        channel: DeliveryChannel,
        payload: &[u8],
        exclude_peer: Option<i64>,
    ) {
        let targets: Vec<i64> = self
            .peer_guards
            .iter()
            .filter(|&(&id, g)| g.is_authenticated() && exclude_peer != Some(id))
            .map(|(&id, _)| id)
            .collect();
        let mut net = self.net.bind_mut();
        for peer_id in targets {
            net.send(peer_id, channel, payload);
        }
    }

    fn on_session_started(&mut self, is_server: bool, is_dedicated: bool) {
        self.clear_world();
        self.server_tick = 0;
        self.client_tick = 0;
        self.latest_received_server_tick = 0;
        self.min_accepted_server_tick = 0;
        self.remote_render_tick = 0.0;
        self.session_started_ms = Time::singleton().get_ticks_msec();

        if is_server {
            self.movement_config = self.server_movement_config;
            let (srv_cfg, record_cli) = {
                let n = self.net.bind();
                (
                    n.server_config().clone(),
                    n.record_demo_cli_path().map(str::to_string),
                )
            };
            self.match_ctrl =
                MatchController::for_mode(srv_cfg.match_config, SimConfig::DEFAULT.tick_rate);
            self.session = SessionState::Server { is_dedicated };
            self.load_map(&srv_cfg.map_id);

            if let Some(log_path) = &srv_cfg.ops_log_path {
                match OpsLogWriter::open(log_path) {
                    Ok(writer) => self.ops_log = Some(writer),
                    Err(e) => godot_warn!("[OpsLog] {e}"),
                }
            }
            if is_dedicated {
                self.stdin_poller = Some(StdinCommandPoller::spawn());
                let mut parent = self.base().clone().upcast::<Node>();
                self.control_plane = ServerControlPlane::try_attach(&mut parent, &srv_cfg);
            }
            self.log_ops(OpsLogEvent::ServerStarted {
                server_name: srv_cfg.server_name.clone(),
                port: srv_cfg.port,
                max_players: srv_cfg.max_players,
                dedicated: is_dedicated,
            });

            if !is_dedicated {
                let host_name = sanitize_player_name(self.net.bind().local_player_name(), 1);
                self.peer_names.insert(1, host_name);
                let host_team = self.match_ctrl.add_peer_auto_team(1, PeerRole::Active);
                self.local_role = PeerRole::Active;
                let spawn = self.next_spawn_point_for_team(host_team);
                self.spawn_player(1, spawn);
                self.hud.bind_mut().show_in_game_hud(false);
                Input::singleton().set_mouse_mode(MouseMode::CAPTURED);
            }

            if let Some(path) = record_cli {
                let msg = self.start_demo_recording_internal(Some(path), None);
                godot_print!("[Demo] {msg}");
            } else if srv_cfg.auto_record_demos {
                let msg = self.start_demo_recording_internal(None, None);
                godot_print!("[Demo] {msg}");
            }
            return;
        }

        // Client connected via ENet -> enter handshaking state until `ServerMessage::Welcome`.
        self.session = SessionState::ClientHandshaking;
        self.hud.bind_mut().set_lobby_status("Handshaking...");
        if !self.suppress_auto_hello {
            let (player_name, join_ticket) = {
                let mut net = self.net.bind_mut();
                (
                    net.local_player_name().to_string(),
                    net.take_pending_join_ticket(),
                )
            };
            let hello = ProtocolCodec::encode_client(&ClientMessage::Hello {
                protocol_version: PROTOCOL_VERSION,
                sim_tick_rate: SimConfig::DEFAULT.tick_rate as u16,
                weapon_content_hash: self.weapon_content.sim.content_hash(),
                player_name,
                join_ticket,
            });
            self.net
                .bind_mut()
                .send(1, DeliveryChannel::Reliable, &hello);
        }
    }

    fn on_session_closed(&mut self) {
        self.session = SessionState::Idle;
        self.clear_world();
        self.mount_menu_backdrop_if_configured();
    }

    fn on_session_ended(&mut self, reason: GString) {
        self.session = SessionState::Idle;
        self.clear_world();
        self.mount_menu_backdrop_if_configured();
        Input::singleton().set_mouse_mode(MouseMode::VISIBLE);
        self.hud.bind_mut().show_lobby(&reason.to_string());
    }

    fn on_peer_joined(&mut self, peer_id: i64) {
        if !matches!(self.session, SessionState::Server { .. }) {
            return;
        }
        let now_ms = Time::singleton().get_ticks_msec();
        let guard_cfg = self.net.bind().server_config().guard_config;
        self.peer_guards
            .insert(peer_id, PeerGuard::new(now_ms, guard_cfg));
    }

    fn on_peer_left(&mut self, peer_id: i64) {
        if !matches!(self.session, SessionState::Server { .. }) {
            return;
        }
        self.pending_disconnects.remove(&peer_id);
        self.remove_peer(peer_id, "left");
    }

    fn step_server_tick(&mut self, dt: f32, is_dedicated: bool) {
        self.server_tick = self.server_tick.wrapping_add(1);
        let now_ms_u64 = Time::singleton().get_ticks_msec();

        // 0. Drain dedicated-server stdin admin console commands.
        if let Some(poller) = &self.stdin_poller {
            let lines = poller.drain_lines();
            for line in lines {
                if !line.trim().is_empty() {
                    let output = self.execute_admin_command_str(&line);
                    godot_print!("[Admin] {output}");
                }
            }
        }

        // 0a. Drive dedicated-server control-plane heartbeats, assignments, grace expirations, and result retries.
        if self.control_plane.is_some() {
            let srv_cfg = self.net.bind().server_config().clone();
            let active_map = self.active_map_id().to_string();
            let active_mode = self.match_ctrl.config().mode_id;
            let player_count = self.peer_names.len();
            let weapon_hash = self.weapon_content.sim.content_hash();
            let board = self.match_ctrl.sorted_scoreboard();
            let actions = if let Some(cp) = &mut self.control_plane {
                cp.sync_ledger_from_scoreboard(&board);
                cp.step(
                    now_ms_u64,
                    unix_now_sec(),
                    &srv_cfg,
                    &active_map,
                    active_mode,
                    player_count,
                    weapon_hash,
                )
            } else {
                Vec::new()
            };
            for action in actions {
                match action {
                    ControlPlaneAction::ApplyAssignment {
                        match_id,
                        map_id,
                        mode_id,
                    } => {
                        let msg = self.switch_map_and_mode(&map_id, mode_id);
                        let prepared_ok = self.active_map_id().eq_ignore_ascii_case(&map_id)
                            && self.match_ctrl.config().mode_id == mode_id;
                        godot_print!(
                            "[ControlPlane] Prepared assignment '{match_id}' (ok={prepared_ok}): {msg}"
                        );
                        if let Some(cp) = &mut self.control_plane {
                            cp.on_assignment_prepared(prepared_ok);
                        }
                    }
                    ControlPlaneAction::CancelMatch { reason } => {
                        let remote_ids: Vec<i64> = self.peer_guards.keys().copied().collect();
                        for pid in remote_ids {
                            self.kick_peer(pid, &reason);
                        }
                        self.match_ctrl.reset_all();
                        self.broadcast_match_state();
                        self.broadcast_scoreboard();
                    }
                    ControlPlaneAction::UpdatePendingReconnectSlots(count) => {
                        let tr = self.match_ctrl.set_pending_reconnect_slots(count);
                        self.handle_match_transition(tr);
                    }
                    ControlPlaneAction::ShutdownAfterDrain => {
                        if self.pending_shutdown_ticks.is_none() {
                            godot_print!("[ControlPlane] Drain complete — shutting down cleanly.");
                            self.pending_shutdown_ticks = Some(DISCONNECT_GRACE_TICKS);
                        }
                    }
                }
            }
        }

        // 0a. Complete pending graceful disconnects after reliable Kick/Welcome(rejected) flushes.
        let mut ready_disconnects = Vec::new();
        for (&peer_id, ticks_left) in &mut self.pending_disconnects {
            *ticks_left = ticks_left.saturating_sub(1);
            if *ticks_left == 0 {
                ready_disconnects.push(peer_id);
            }
        }
        for peer_id in ready_disconnects {
            self.pending_disconnects.remove(&peer_id);
            self.net.bind_mut().disconnect_peer(peer_id);
        }

        if let Some(ticks_left) = &mut self.pending_shutdown_ticks {
            *ticks_left = ticks_left.saturating_sub(1);
            if *ticks_left == 0 {
                self.pending_shutdown_ticks = None;
                self.stop_demo_recording_internal();
                self.log_ops(OpsLogEvent::ServerShutdown {
                    reason: "Admin shutdown complete.".to_string(),
                });
                self.net.bind_mut().close_session_quiet();
                self.session = SessionState::Idle;
                self.base().get_tree().quit();
                return;
            }
        }

        // 0b. Enforce 5-second handshake timeout on pending peers.
        let timed_out: Vec<(i64, &'static str)> = self
            .peer_guards
            .iter()
            .filter_map(|(&id, g)| g.check_handshake_timeout(now_ms_u64).map(|r| (id, r)))
            .collect();
        for (peer_id, reason) in timed_out {
            self.kick_peer(peer_id, reason);
        }

        let phase = self.match_ctrl.phase();
        let allow_movement = phase.allows_movement();
        let allow_combat = phase.allows_combat();

        // If listen server, sample host's local input directly while alive & active
        if !is_dedicated && self.local_role == PeerRole::Active {
            let allow_local_input = self.hud.bind().is_capturing_gameplay_input();
            let host_tick = f64::from(self.server_tick);
            let host_cmd = self.players.get_mut(&1).and_then(|host| {
                let mut b = host.bind_mut();
                b.is_alive().then(|| {
                    let next_tick = b.last_processed_input_tick.wrapping_add(1);
                    let mut cmd = b.sample_local_input(next_tick, host_tick, allow_local_input);
                    strip_disallowed_input(&mut cmd, allow_movement, allow_combat);
                    cmd
                })
            });
            if let Some(cmd) = host_cmd {
                self.server_input_buffers
                    .entry(1)
                    .or_insert_with(|| ServerInputBuffer::new(ServerInputBuffer::DEFAULT_MAX_QUEUED))
                    .ingest_bundle(0, &[cmd]);
            }
        }

        // 1. Advance weapon state, movement & respawns for all players and collect shots fired this tick
        let mut pending_shots = Vec::new();
        let mut respawned_peers = Vec::new();
        let mut host_local_feedback: Option<(CombatStepOutcome, Option<Vector3>)> = None;
        for (&peer_id, player) in &mut self.players {
            let mut p = player.bind_mut();
            if let LifeState::Dead { respawn_ticks } = &mut p.life {
                *respawn_ticks -= 1;
                if let Some(buf) = self.server_input_buffers.get_mut(&peer_id) {
                    buf.advance_dead_tick();
                }
                if *respawn_ticks <= 0 {
                    let team_id = self.match_ctrl.peer_team(peer_id);
                    let pool = match team_id {
                        TEAM_ALPHA if !self.team1_spawns.is_empty() => &self.team1_spawns,
                        TEAM_BRAVO if !self.team2_spawns.is_empty() => &self.team2_spawns,
                        _ => &self.spawn_points,
                    };
                    let spawn = pool[self.spawn_cursor % pool.len()];
                    self.spawn_cursor = self.spawn_cursor.wrapping_add(1);
                    p.respawn_at(spawn);
                    respawned_peers.push(peer_id);
                }
                if !is_dedicated {
                    p.sync_server_tp_visual();
                }
                continue;
            }

            let popped = self
                .server_input_buffers
                .get_mut(&peer_id)
                .and_then(ServerInputBuffer::pop_next);
            let is_starved = popped.is_none();
            let mut cmd = popped.unwrap_or(PlayerInputCmd {
                tick: p.last_processed_input_tick,
                client_view_tick: self.server_tick,
                move_right: 0.0,
                move_forward: 0.0,
                yaw: p.yaw,
                pitch: p.pitch,
                buttons: InputButtons::NONE,
                subtick_shot: None,
                weapon_switch_slot: None,
            });
            strip_disallowed_input(&mut cmd, allow_movement, allow_combat);
            let prev_eye = to_core(p.eye_position());
            let combat_out = if is_starved {
                p.step_combat_and_ability_tick_starved(cmd, allow_combat, None)
            } else {
                p.step_combat_and_ability_tick(cmd, allow_combat, None)
            };
            if allow_movement {
                p.simulate_movement_tick(cmd, dt, None);
            } else {
                p.apply_frozen_look(cmd);
            }
            if !is_dedicated {
                if peer_id == 1 {
                    if !combat_out.triggered_quick_melee && combat_out.loadout.fired.is_some() {
                        p.trigger_fp_muzzle_flash();
                    }
                    host_local_feedback = Some((combat_out, p.muzzle_world_position()));
                } else {
                    p.sync_server_tp_visual();
                }
            }
            let curr_eye = to_core(p.eye_position());
            p.last_processed_input_tick = cmd.tick;
            let fallback_shot = SubTickShot {
                fire_frac: 0,
                view_frac: 0,
                aim_yaw: cmd.yaw,
                aim_pitch: cmd.pitch,
            };
            let shot_entry = if combat_out.triggered_quick_melee {
                Some((
                    SubTickShot {
                        fire_frac: u8::MAX,
                        ..fallback_shot
                    },
                    FiredShot {
                        spread_yaw_rad: 0.0,
                        spread_pitch_rad: 0.0,
                        recoil_pitch_rad: 0.0,
                        recoil_yaw_rad: 0.0,
                        kick_pitch_rad: 0.0,
                        kick_yaw_rad: 0.0,
                        shot_seq: 0,
                    },
                    true,
                    curr_eye,
                ))
            } else {
                combat_out.loadout.fired.map(|f| {
                    (
                        cmd.subtick_shot.unwrap_or(fallback_shot),
                        f,
                        false,
                        prev_eye,
                    )
                })
            };
            if let Some((shot, fired, is_quick_melee, shot_prev_eye)) = shot_entry {
                pending_shots.push(PendingShot {
                    peer_id,
                    client_view_tick: cmd.client_view_tick,
                    shot,
                    fired,
                    weapon_id: combat_out.loadout.active_weapon_id,
                    is_quick_melee,
                    prev_eye: shot_prev_eye,
                    curr_eye,
                });
            }
        }
        if let Some((combat_out, muzzle_pos)) = host_local_feedback {
            self.trigger_local_combat_feedback(combat_out, muzzle_pos);
        }
        for peer_id in respawned_peers {
            self.match_ctrl.set_peer_alive(peer_id, true);
        }

        // 2. Record authoritative pre-damage poses (using live stance capsule height & radius)
        let mut poses = Vec::with_capacity(self.players.len());
        for player in self.players.values() {
            let p = player.bind();
            poses.push(CapsulePose {
                peer_id: p.peer_id,
                feet_position: to_core(player.get_global_position()),
                radius: p.stance.capsule_radius(),
                height: p.stance.capsule_height(),
                is_alive: p.is_alive(),
            });
        }
        self.lag_comp.record_tick(self.server_tick, poses);

        // 3. Resolve shots in ascending sub-tick order; strictly later shots by a killed peer are negated
        pending_shots.sort_by_key(|s| (s.shot.fire_frac, s.peer_id));
        let mut kill_tracker = SubTickKillTracker::default();
        for pending in pending_shots {
            if !self.match_ctrl.phase().allows_combat() {
                break;
            }
            if kill_tracker.was_killed_before(pending.peer_id, pending.shot.fire_frac) {
                continue;
            }
            self.handle_server_shot(pending, &mut kill_tracker);
        }

        // 3b. Advance authoritative match state machine, Control Point objective, & periodic sync
        let transition = self.match_ctrl.step_tick();
        self.handle_match_transition(transition);
        self.step_server_control_point();
        if self.server_tick.is_multiple_of(SimConfig::DEFAULT.tick_rate) {
            self.broadcast_match_state();
        }
        if self
            .server_tick
            .is_multiple_of(SimConfig::DEFAULT.tick_rate / 2)
        {
            self.broadcast_scoreboard();
        }

        // 4. Record quantized baseline and send per-peer delta snapshots to authenticated clients
        let mut snapshots = Vec::with_capacity(self.players.len());
        for player in self.players.values() {
            let p = player.bind();
            let (buf_depth, echoed_time) = self
                .server_input_buffers
                .get(&p.peer_id)
                .map_or((0, 0), |b| (b.buffered_len(), b.last_client_time_ms()));
            snapshots.push(PlayerSnapshot {
                peer_id: p.peer_id,
                server_tick: self.server_tick,
                last_processed_input_tick: p.last_processed_input_tick,
                position: to_core(player.get_global_position()),
                velocity: to_core(player.get_velocity()),
                yaw: p.yaw,
                pitch: p.pitch,
                is_grounded: player.is_on_floor(),
                health: p.health(),
                is_alive: p.is_alive(),
                kills: p.kills,
                deaths: p.deaths,
                server_input_buffer_depth: buf_depth,
                echoed_client_time_ms: echoed_time,
                weapon: p.loadout.to_snapshot_state(),
                ability: p.ability.to_snapshot_state(),
                stance: p.stance.to_snapshot_state(),
            });
        }
        self.snapshot_history
            .record_server_snapshot(self.server_tick, &snapshots);
        self.record_demo_snapshot(self.server_tick, &snapshots);
        self.rtt_tracker
            .record_snapshot_sent(self.server_tick, now_ms_u64);

        let now_ms_u32 = now_ms_u64 as u32;
        let recipients: Vec<(i64, u32)> = self
            .peer_guards
            .iter()
            .filter(|(_, g)| g.is_authenticated())
            .map(|(&id, _)| (id, self.peer_acked_ticks.get(&id).copied().unwrap_or(0)))
            .collect();

        let mut net = self.net.bind_mut();
        for (peer_id, acked_tick) in recipients {
            let delta = self
                .snapshot_history
                .encode_for_peer(self.server_tick, acked_tick);
            let wire = ProtocolCodec::encode_server(&ServerMessage::Snapshot(delta));
            self.telemetry.record_tx(now_ms_u32, wire.len());
            net.send(peer_id, DeliveryChannel::UnreliableOrdered, &wire);
        }
    }

    fn apply_pending_client_reconciliation(&mut self, dt: f32) {
        let local_id = self.local_peer_id();
        let Some(local_snap) = self.pending_local_snapshot.take() else {
            return;
        };
        let allow_movement = self.client_match_state.phase.allows_movement();
        let allow_combat = self.client_match_state.phase.allows_combat();
        if let Some(local_player) = self.players.get_mut(&local_id)
            && local_player.bind_mut().apply_server_reconciliation(
                local_snap,
                dt,
                allow_movement,
                allow_combat,
            )
        {
            self.telemetry.record_misprediction();
        }
    }

    fn send_client_unreliable(&mut self, payload: Vec<u8>, now_ms_u64: u64) {
        self.telemetry.record_tx(now_ms_u64 as u32, payload.len());
        if self.outbound_sim.config().is_disabled() {
            self.net
                .bind_mut()
                .send(1, DeliveryChannel::Unreliable, &payload);
        } else {
            self.outbound_sim.enqueue(now_ms_u64, payload);
        }
    }

    fn step_client_tick(&mut self, dt: f32) {
        self.apply_pending_client_reconciliation(dt);

        let local_id = self.local_peer_id();
        let is_active_and_alive = self.local_role == PeerRole::Active
            && self
                .players
                .get(&local_id)
                .is_some_and(|p| p.bind().is_alive());
        if !is_active_and_alive {
            // Keep delta baselines & server-computed RTT fresh while dead or spectating.
            self.spectator_ack_counter = self.spectator_ack_counter.wrapping_add(1);
            if self
                .spectator_ack_counter
                .is_multiple_of(SPECTATOR_ACK_INTERVAL_TICKS)
                && self.latest_received_server_tick > 0
            {
                let ack = ProtocolCodec::encode_client(&ClientMessage::SnapshotAck {
                    acked_server_tick: self.latest_received_server_tick,
                });
                let now_ms_u64 = Time::singleton().get_ticks_msec();
                self.send_client_unreliable(ack, now_ms_u64);
            }
            return;
        }

        let phase = self.client_match_state.phase;
        let allow_movement = phase.allows_movement();
        let allow_combat = phase.allows_combat();

        let allow_local_input = self.hud.bind().is_capturing_gameplay_input();
        let Some(local_player) = self.players.get_mut(&local_id) else {
            return;
        };

        let mut p = local_player.bind_mut();
        self.client_tick = self.client_tick.wrapping_add(1);
        let mut cmd = p.sample_local_input(
            self.client_tick,
            self.remote_render_tick,
            allow_local_input,
        );
        strip_disallowed_input(&mut cmd, allow_movement, allow_combat);

        // Local client-side prediction (stance + ability + loadout first, then movement — identical to server order)
        let combat_out = p.step_combat_and_ability_tick(cmd, allow_combat, None);
        if allow_movement {
            p.simulate_movement_tick(cmd, dt, None);
        } else {
            p.apply_frozen_look(cmd);
        }
        if !combat_out.triggered_quick_melee && combat_out.loadout.fired.is_some() {
            p.trigger_fp_muzzle_flash();
        }
        let local_muzzle = p.muzzle_world_position();
        let pos = to_core(p.base().get_global_position());
        let vel = to_core(p.base().get_velocity());
        let loadout = p.loadout.clone();
        let ability = p.ability;
        let stance = p.stance;
        p.prediction
            .record_with_full_state(cmd, pos, vel, loadout, ability, stance);
        let bundle = p
            .prediction
            .recent_inputs(SimConfig::DEFAULT.max_redundant_inputs);
        drop(p);

        self.trigger_local_combat_feedback(combat_out, local_muzzle);

        let now_ms_u64 = Time::singleton().get_ticks_msec();
        let encoded = ProtocolCodec::encode_client(&ClientMessage::Input {
            client_send_time_ms: now_ms_u64 as u32,
            acked_server_tick: self.latest_received_server_tick,
            commands: bundle,
        });
        self.send_client_unreliable(encoded, now_ms_u64);
    }

    fn handle_server_shot(&mut self, pending: PendingShot, kill_tracker: &mut SubTickKillTracker) {
        if !self.players.contains_key(&pending.peer_id) {
            return;
        }
        let (ballistics, is_melee) = {
            let spec = self.weapon_content.sim.spec_or_default(pending.weapon_id);
            (spec.ballistics, spec.is_melee())
        };
        let max_range = if pending.is_quick_melee {
            self.movement_config.stance.melee_reach_m
        } else {
            ballistics.max_range()
        };

        // Listen-server host renders statically at `server_tick - 1` (physics_interpolation is off),
        // while remote clients interpolate smoothly; keep `fire_frac` for same-tick duel ordering.
        let eye_frac = if pending.peer_id == 1 && self.server_tick > 1 {
            0
        } else {
            pending.shot.fire_frac
        };
        let eye_core = interpolate_subtick_eye(pending.prev_eye, pending.curr_eye, eye_frac);
        let eye_origin = to_godot(eye_core);

        let final_yaw = wrap_angle(
            pending.shot.aim_yaw + pending.fired.recoil_yaw_rad + pending.fired.spread_yaw_rad,
        );
        let final_pitch = (pending.shot.aim_pitch
            + pending.fired.recoil_pitch_rad
            + pending.fired.spread_pitch_rad)
            .clamp(
                -SimConfig::DEFAULT.max_pitch_rad,
                SimConfig::DEFAULT.max_pitch_rad,
            );
        let look_dir_core = PMove::compute_look_direction(final_yaw, final_pitch);
        let look_dir = to_godot(look_dir_core);
        let ray_end = eye_origin + look_dir * max_range;

        // First clip shot against static world geometry (layer 1)
        let mut max_player_dist = max_range;
        let mut final_hit_point = ray_end;

        if let Some(mut space_state) = self
            .base()
            .get_world_3d()
            .and_then(|w| w.get_direct_space_state())
            && let Some(mut query) = PhysicsRayQueryParameters3D::create(eye_origin, ray_end)
        {
            query.set_collision_mask(1);
            let world_hit = space_state.intersect_ray(&query);
            if let Some(pos_var) = world_hit.get("position")
                && let Ok(wall_point) = pos_var.try_to::<Vector3>()
            {
                max_player_dist = eye_origin.distance_to(wall_point);
                final_hit_point = wall_point;
            }
        }

        // Rewind enemy hitboxes to shooter's exact fractional view tick (clamped to `max_rewind_ticks`)
        let (rewind_tick, rewind_frac) = if pending.peer_id == 1 {
            (self.server_tick.saturating_sub(1).max(1), 0)
        } else {
            (pending.client_view_tick, pending.shot.view_frac)
        };

        let mut confirmed_hit = false;

        if let Some(hit) = self.lag_comp.rewind_and_raycast_subtick(
            rewind_tick,
            rewind_frac,
            pending.peer_id,
            eye_core,
            look_dir_core,
            max_player_dist,
        ) {
            let mut killed = false;
            let mut applied_dmg: u16 = 0;
            let is_dedicated = self.is_dedicated();
            if self.match_ctrl.can_damage(pending.peer_id, hit.hit_peer_id)
                && let Some(victim) = self.players.get_mut(&hit.hit_peer_id)
            {
                let mut v = victim.bind_mut();
                if v.is_alive() {
                    confirmed_hit = true;
                    final_hit_point = to_godot(hit.hit_point);
                    let dmg = if pending.is_quick_melee {
                        self.movement_config
                            .stance
                            .melee_damage_for_hit(hit.is_headshot)
                    } else {
                        ballistics.compute_damage(hit.distance, hit.is_headshot)
                    };
                    applied_dmg = dmg.clamp(0, i32::from(u16::MAX)) as u16;
                    killed = v.apply_damage(dmg);
                    if killed && !is_dedicated {
                        v.sync_server_tp_visual();
                    }
                }
            }

            if confirmed_hit {
                self.send_hit_confirm(pending.peer_id, hit.is_headshot, killed, applied_dmg);
                self.send_damage_taken(hit.hit_peer_id, eye_core, applied_dmg, hit.is_headshot);
            }

            if killed {
                kill_tracker.record_kill(hit.hit_peer_id, pending.shot.fire_frac);
                self.match_ctrl.set_peer_alive(hit.hit_peer_id, false);
                if let Some(buf) = self.server_input_buffers.get_mut(&hit.hit_peer_id) {
                    buf.clear_pending();
                }
                if let Some(shooter) = self.players.get_mut(&pending.peer_id) {
                    shooter.bind_mut().kills += 1;
                }
                let shooter_name = self.display_name_for(pending.peer_id);
                let victim_name = self.display_name_for(hit.hit_peer_id);
                let melee_tag = if pending.is_quick_melee { " [MELEE]" } else { "" };
                let hs_tag = if hit.is_headshot { " [HEADSHOT]" } else { "" };
                self.log_ops(OpsLogEvent::Elimination {
                    killer_id: pending.peer_id,
                    killer_name: shooter_name.clone(),
                    victim_id: hit.hit_peer_id,
                    victim_name: victim_name.clone(),
                    headshot: hit.is_headshot,
                });
                self.send_killfeed(&format!(
                    "{shooter_name} fragged {victim_name}{melee_tag}{hs_tag}"
                ));

                let transition = self.match_ctrl.record_event(MatchEvent::Elimination {
                    killer_id: pending.peer_id,
                    victim_id: hit.hit_peer_id,
                    is_headshot: hit.is_headshot,
                });
                self.broadcast_scoreboard();
                self.handle_match_transition(transition);
            }
        }

        if !pending.is_quick_melee && !is_melee {
            let tracer_start = self
                .players
                .get(&pending.peer_id)
                .and_then(|p| p.bind().muzzle_world_position())
                .unwrap_or(eye_origin);
            self.send_shot_fx(
                pending.peer_id,
                pending.weapon_id,
                tracer_start,
                final_hit_point,
                confirmed_hit,
            );
        }
    }

    fn send_to_authenticated_peer(&mut self, peer_id: i64, msg: &ServerMessage) {
        if peer_id != 1
            && self
                .peer_guards
                .get(&peer_id)
                .is_some_and(PeerGuard::is_authenticated)
        {
            let wire = ProtocolCodec::encode_server(msg);
            self.net
                .bind_mut()
                .send(peer_id, DeliveryChannel::Reliable, &wire);
        }
    }

    fn send_hit_confirm(&mut self, shooter_peer_id: i64, is_headshot: bool, is_kill: bool, damage: u16) {
        if !self.is_dedicated() && shooter_peer_id == 1 {
            self.apply_local_hit_confirm(is_headshot, is_kill);
            return;
        }
        self.send_to_authenticated_peer(
            shooter_peer_id,
            &ServerMessage::HitConfirm {
                is_headshot,
                is_kill,
                damage,
            },
        );
    }

    fn send_damage_taken(
        &mut self,
        victim_peer_id: i64,
        attacker_pos: Vec3,
        damage: u16,
        is_headshot: bool,
    ) {
        if !self.is_dedicated() && victim_peer_id == 1 {
            self.apply_local_damage_taken(to_godot(attacker_pos), is_headshot);
            return;
        }
        self.send_to_authenticated_peer(
            victim_peer_id,
            &ServerMessage::DamageTaken {
                attacker_pos,
                damage,
                is_headshot,
            },
        );
    }

    fn apply_local_hit_confirm(&mut self, is_headshot: bool, is_kill: bool) {
        self.hud.bind_mut().trigger_hitmarker(is_headshot, is_kill);
        if is_headshot {
            self.audio.play_2d(SoundCue::HitHeadshot, -3.0, 0.03);
        } else {
            self.audio.play_2d(SoundCue::HitBody, -4.5, 0.04);
        }
        if is_kill {
            self.audio.play_2d(SoundCue::KillConfirm, -2.5, 0.02);
        }
    }

    fn apply_local_damage_taken(&mut self, attacker_pos: Vector3, is_headshot: bool) {
        let local_id = self.local_peer_id();
        let (local_pos, local_yaw) = self
            .players
            .get(&local_id)
            .map(|p| {
                let pb = p.bind();
                (pb.base().get_global_position(), pb.yaw)
            })
            .unwrap_or((Vector3::ZERO, 0.0));
        self.hud
            .bind_mut()
            .trigger_damage_indicator(attacker_pos, local_pos, local_yaw, is_headshot);
        self.audio.play_2d(
            SoundCue::DamageTaken,
            if is_headshot { -1.5 } else { -3.5 },
            0.05,
        );
    }

    fn trigger_local_combat_feedback(
        &mut self,
        outcome: CombatStepOutcome,
        muzzle_pos: Option<Vector3>,
    ) {
        if outcome.triggered_quick_melee {
            self.audio.play_2d(SoundCue::WeaponBash, -3.0, 0.06);
        } else if outcome.loadout.fired.is_some() {
            let wid = outcome.loadout.active_weapon_id;
            self.audio.play_weapon_shot_2d(wid, -4.0, 0.05);
            if !self.weapon_content.sim.spec_or_default(wid).is_melee() {
                self.muzzle_flash_count = self.muzzle_flash_count.saturating_add(1);
                if let Some(pos) = muzzle_pos {
                    self.spawn_muzzle_light(pos);
                }
            }
        }
        if outcome.loadout.dry_fire {
            self.audio.play_2d(SoundCue::DryFire, -6.0, 0.04);
        }
        if outcome.loadout.started_reload {
            self.audio.play_2d(SoundCue::ReloadStart, -5.0, 0.03);
        }
        if outcome.started_slide {
            self.audio.play_2d(SoundCue::SlideWhoosh, -4.5, 0.05);
        }
        if outcome.started_dive {
            self.audio.play_2d(SoundCue::DiveLaunch, -3.5, 0.05);
        }
        if outcome.landed_from_dive {
            self.audio.play_2d(SoundCue::DiveLand, -4.0, 0.05);
        }
        if outcome.started_wall_run {
            self.audio.play_2d(SoundCue::WallRunStep, -8.5, 0.05);
        }
        if outcome.triggered_wall_jump {
            self.audio.play_2d(SoundCue::WallJump, -3.5, 0.06);
        } else if outcome.triggered_air_jump {
            self.audio.play_2d(SoundCue::WallJump, -6.0, 0.08);
        }
        if outcome.started_mantle {
            self.audio.play_2d(SoundCue::MantleClimb, -4.5, 0.05);
        }
        if outcome.triggered_dash {
            self.audio.play_2d(SoundCue::DashWhoosh, -3.5, 0.05);
        }
    }

    fn play_remote_shot_fx(&mut self, weapon_id: WeaponId, pos: Vector3, volume_db: f32) {
        if !self.weapon_content.sim.spec_or_default(weapon_id).is_melee() {
            self.spawn_muzzle_flash(pos);
        }
        self.audio
            .play_weapon_shot_3d(weapon_id, pos, volume_db, 0.05);
    }

    pub fn play_jump_pad_sfx(&mut self, is_local: bool, world_pos: Vector3) {
        if is_local {
            self.audio.play_2d(SoundCue::JumpPad, -3.0, 0.04);
        } else {
            self.audio.play_3d(SoundCue::JumpPad, world_pos, -4.0, 0.04);
        }
    }

    fn send_shot_fx(
        &mut self,
        shooter_peer_id: i64,
        weapon_id: WeaponId,
        start: Vector3,
        end: Vector3,
        hit_player: bool,
    ) {
        if !self.is_dedicated() {
            self.spawn_tracer_beam(start, end, hit_player);
            if shooter_peer_id != 1 {
                self.play_remote_shot_fx(weapon_id, start, -3.5);
            }
        }
        let start_core = to_core(start);
        let end_core = to_core(end);
        self.record_demo_event(self.server_tick, || {
            DemoEvent::ShotFx(DemoShotFx {
                shooter_peer_id,
                weapon_id,
                start: start_core,
                end: end_core,
                hit_player,
            })
        });
        let wire = ProtocolCodec::encode_server(&ServerMessage::ShotFx {
            shooter_peer_id,
            weapon_id,
            start: start_core,
            end: end_core,
            hit_player,
        });
        self.send_to_authenticated_remotes(DeliveryChannel::Reliable, &wire, None);
    }

    fn send_killfeed(&mut self, message: &str) {
        if !self.is_dedicated() {
            self.hud.bind_mut().add_killfeed_entry(message);
        }
        self.record_demo_event(self.server_tick, || DemoEvent::Killfeed(message.to_string()));
        let wire = ProtocolCodec::encode_server(&ServerMessage::Killfeed {
            message: message.to_string(),
        });
        self.send_to_authenticated_remotes(DeliveryChannel::Reliable, &wire, None);
    }

    fn spawn_muzzle_light(&mut self, pos: Vector3) {
        if self.is_headless_display {
            return;
        }
        let mut light = OmniLight3D::new_alloc();
        light.set_name("FpMuzzleLight");
        light.set_color(Color::from_rgb(1.0, 0.74, 0.32));
        light.set_param(godot::classes::light_3d::Param::ENERGY, 2.4);
        light.set_param(godot::classes::light_3d::Param::RANGE, 4.5);
        self.fx_root.add_child(&light);
        light.set_global_position(pos);
        if let Some(timer) = self.base().get_tree().create_timer(0.065) {
            timer.signals().timeout().connect(move || {
                if light.is_instance_valid() {
                    light.queue_free();
                }
            });
        }
    }

    fn spawn_muzzle_flash(&mut self, pos: Vector3) {
        self.muzzle_flash_count = self.muzzle_flash_count.saturating_add(1);
        if self.is_headless_display {
            return;
        }

        let mut flash_root = Node3D::new_alloc();
        flash_root.set_name("MuzzleFlash");
        let scale = 1.15_f32;

        let mut mat = StandardMaterial3D::new_gd();
        mat.set_shading_mode(ShadingMode::UNSHADED);
        mat.set_transparency(Transparency::ALPHA);
        mat.set_blend_mode(BlendMode::ADD);
        mat.set_albedo(Color::from_rgba(1.0, 0.78, 0.30, 0.92));

        for fin_size in [
            Vector3::new(0.16 * scale, 0.036 * scale, 0.036 * scale),
            Vector3::new(0.036 * scale, 0.16 * scale, 0.036 * scale),
            Vector3::new(0.036 * scale, 0.036 * scale, 0.16 * scale),
        ] {
            let mut fin = BoxMesh::new_gd();
            fin.set_size(fin_size);
            let mut mesh = MeshInstance3D::new_alloc();
            mesh.set_mesh(&fin);
            mesh.set_material_override(&mat);
            flash_root.add_child(&mesh);
        }

        let mut light = OmniLight3D::new_alloc();
        light.set_color(Color::from_rgb(1.0, 0.74, 0.32));
        light.set_param(godot::classes::light_3d::Param::ENERGY, 2.4);
        light.set_param(godot::classes::light_3d::Param::RANGE, 4.5);
        flash_root.add_child(&light);

        self.fx_root.add_child(&flash_root);
        flash_root.set_global_position(pos);
        let spin = ((self.muzzle_flash_count * 73) % 360) as f32;
        flash_root.set_rotation_degrees(Vector3::new(0.0, spin * 0.5, spin));

        if let Some(timer) = self.base().get_tree().create_timer(0.065) {
            timer.signals().timeout().connect(move || {
                if flash_root.is_instance_valid() {
                    flash_root.queue_free();
                }
            });
        }
    }

    fn spawn_tracer_beam(&mut self, start: Vector3, end: Vector3, hit_player: bool) {
        if self.is_headless_display {
            return;
        }
        let delta = end - start;
        let length = delta.length();
        if !length.is_finite() || length < 0.05 {
            return;
        }

        let mut mesh = BoxMesh::new_gd();
        mesh.set_size(Vector3::new(0.024, 0.024, length));

        let mut mat = StandardMaterial3D::new_gd();
        mat.set_shading_mode(ShadingMode::UNSHADED);
        mat.set_transparency(Transparency::ALPHA);
        mat.set_blend_mode(BlendMode::ADD);
        mat.set_albedo(if hit_player {
            Color::from_rgba(1.0, 0.35, 0.25, 0.92)
        } else {
            Color::from_rgba(0.95, 0.85, 0.45, 0.78)
        });

        let mut beam = MeshInstance3D::new_alloc();
        beam.set_mesh(&mesh);
        beam.set_material_override(&mat);

        self.fx_root.add_child(&beam);
        beam.set_global_position(start + delta * 0.5);
        let dir = delta / length;
        let up = if dir.dot(Vector3::UP).abs() > 0.99 {
            Vector3::RIGHT
        } else {
            Vector3::UP
        };
        beam.look_at_ex(end).up(up).done();

        if let Some(timer) = self.base().get_tree().create_timer(0.09) {
            timer.signals().timeout().connect(move || {
                if beam.is_instance_valid() {
                    beam.queue_free();
                }
            });
        }
    }

    fn spawn_player(&mut self, peer_id: i64, spawn_pos: Vector3) {
        if self.players.contains_key(&peer_id) {
            return;
        }
        let Some(scene) = &self.player_scene else {
            godot_error!("[World] `player_scene` is not assigned on GameWorld.");
            return;
        };
        let mut player = scene.instantiate_as::<PlayerController>();
        let is_server = matches!(self.session, SessionState::Server { .. });
        let is_local = !self.is_dedicated() && peer_id == self.local_peer_id();
        let local_settings = is_local.then(|| self.settings.bind().current().clone());
        let team_id = if is_server {
            self.match_ctrl.peer_team(peer_id)
        } else {
            self.scoreboard_entries
                .iter()
                .find(|e| e.peer_id == peer_id)
                .map_or(TEAM_FFA, |e| e.team_id)
        };
        {
            let mut p = player.bind_mut();
            p.configure(peer_id, is_local, is_server);
            p.set_movement_config(self.movement_config);
            p.set_weapon_content(Arc::clone(&self.weapon_content));
            p.set_team_visual(team_id);
            if let Some(cfg) = &local_settings {
                p.apply_user_settings(cfg);
            }
            if is_server && let Some(entry) = self.match_ctrl.peer(peer_id) {
                p.kills = i32::from(entry.kills);
                p.deaths = i32::from(entry.deaths);
            }
        }
        self.players_root.add_child(&player);
        player.set_global_position(spawn_pos);
        self.players.insert(peer_id, player);
    }

    fn despawn_player(&mut self, peer_id: i64) {
        if let Some(mut player) = self.players.remove(&peer_id) {
            if player.bind().is_local_player {
                self.pending_local_snapshot = None;
            }
            if player.get_parent().is_some() {
                self.players_root.remove_child(&player);
            }
            player.queue_free();
        }
        self.server_input_buffers.remove(&peer_id);
    }

    fn clear_world(&mut self) {
        self.stop_demo_recording_internal();
        self.demo_player = None;
        self.demo_rmb_look = false;
        self.stdin_poller = None;
        self.control_plane = None;
        self.pending_shutdown_ticks = None;
        self.ops_log = None;
        for (_, mut player) in self.players.drain() {
            if player.get_parent().is_some() {
                self.players_root.remove_child(&player);
            }
            player.queue_free();
        }
        let fx_children = self.fx_root.get_children();
        for mut child in fx_children.iter_shared() {
            self.fx_root.remove_child(&child);
            child.queue_free();
        }
        self.clear_map_slot();
        self.current_map_id.clear();
        self.peer_names.clear();
        self.peer_guards.clear();
        self.peer_acked_ticks.clear();
        self.peer_last_ready_ms.clear();
        self.peer_last_role_ms.clear();
        self.peer_rejoin_ready_tick.clear();
        self.pending_disconnects.clear();
        self.server_input_buffers.clear();
        self.snapshot_history.clear();
        self.pending_local_snapshot = None;
        self.lag_comp.clear();
        self.match_ctrl.reset_all();
        self.rtt_tracker.clear();
        self.client_match_state = MatchStateSnapshot::default();
        self.scoreboard_entries.clear();
        self.last_objective_broadcast = (0, 0, 0, false);
        self.min_accepted_server_tick = 0;
        self.local_role = PeerRole::Active;
        self.spectator_view = SpectatorView::default();
        self.spectator_ack_counter = 0;
        if let Some(cam) = &mut self.spectator_cam {
            cam.set_current(
                !self.is_headless_display
                    && matches!(
                        self.session,
                        SessionState::Idle | SessionState::ClientHandshaking
                    ),
            );
        }
        self.clock_sync.reset();
        self.telemetry.reset();
        self.outbound_sim.clear();
        self.inbound_sim.clear();
        self.hud.bind_mut().clear_killfeed();
    }

    fn require_authenticated(&mut self, sender_id: i64, now_ms: u64) -> bool {
        let is_auth = self
            .peer_guards
            .get(&sender_id)
            .is_some_and(PeerGuard::is_authenticated);
        if !is_auth {
            self.record_peer_violation(
                sender_id,
                now_ms,
                "Disconnected: gameplay packet before handshake.",
            );
        }
        is_auth
    }

    fn record_peer_snapshot_ack(&mut self, sender_id: i64, acked_server_tick: u32, now_ms: u64) {
        if acked_server_tick <= self.server_tick {
            let entry = self.peer_acked_ticks.entry(sender_id).or_insert(0);
            if acked_server_tick > *entry {
                *entry = acked_server_tick;
            }
            if let Some(ping_ms) = self
                .rtt_tracker
                .observe_ack(sender_id, acked_server_tick, now_ms)
            {
                self.match_ctrl.set_peer_ping(sender_id, ping_ms);
            }
        }
    }

    fn apply_server_peer_ready(&mut self, peer_id: i64, ready: bool, now_ms: u64) {
        if self
            .peer_last_ready_ms
            .get(&peer_id)
            .is_some_and(|&last| now_ms.saturating_sub(last) < READY_TOGGLE_COOLDOWN_MS)
        {
            return;
        }
        if self.match_ctrl.set_peer_ready(peer_id, ready) {
            self.peer_last_ready_ms.insert(peer_id, now_ms);
            let name = self.display_name_for(peer_id);
            let verb = if ready { "is ready" } else { "is not ready" };
            self.send_killfeed(&format!("{name} {verb}"));
            self.broadcast_scoreboard();
        }
    }

    fn apply_server_peer_role(&mut self, peer_id: i64, role: PeerRole, now_ms: u64) -> bool {
        if self
            .peer_last_role_ms
            .get(&peer_id)
            .is_some_and(|&last| now_ms.saturating_sub(last) < ROLE_TOGGLE_COOLDOWN_MS)
        {
            return false;
        }
        let (changed, transition) = self.match_ctrl.set_peer_role(peer_id, role);
        if !changed {
            return false;
        }
        self.peer_last_role_ms.insert(peer_id, now_ms);
        let name = self.display_name_for(peer_id);
        match role {
            PeerRole::Spectator => {
                if let Some(player) = self.players.get(&peer_id) {
                    let p = player.bind();
                    let delay_ticks: u32 = match p.life {
                        LifeState::Dead { respawn_ticks } if respawn_ticks > 0 => {
                            respawn_ticks as u32
                        }
                        LifeState::Alive { health }
                            if health < SimConfig::DEFAULT.max_health
                                || p.loadout.active().firing_window_ticks > 0
                                || p.loadout.active().fire_cooldown_milli > 0
                                || p.stance.melee_cooldown_ticks > 0 =>
                        {
                            SimConfig::DEFAULT.respawn_delay_ticks as u32
                        }
                        _ => 0,
                    };
                    if delay_ticks > 0 {
                        let ready_tick = self.server_tick.saturating_add(delay_ticks);
                        self.peer_rejoin_ready_tick
                            .entry(peer_id)
                            .and_modify(|prev| *prev = (*prev).max(ready_tick))
                            .or_insert(ready_tick);
                    }
                }
                self.despawn_player(peer_id);
                self.send_killfeed(&format!("{name} is now spectating"));
            }
            PeerRole::Active => {
                let team_id = self.match_ctrl.peer_team(peer_id);
                let spawn = self.next_spawn_point_for_team(team_id);
                self.spawn_player(peer_id, spawn);
                if let Some(ready_tick) = self.peer_rejoin_ready_tick.remove(&peer_id)
                    && ready_tick > self.server_tick
                {
                    let remaining = (ready_tick - self.server_tick).min(i32::MAX as u32) as i32;
                    if let Some(player) = self.players.get_mut(&peer_id) {
                        player
                            .bind_mut()
                            .set_life_state(LifeState::Dead { respawn_ticks: remaining });
                    }
                    self.match_ctrl.set_peer_alive(peer_id, false);
                }
                self.send_killfeed(&format!("{name} joined the match"));
            }
        }
        self.broadcast_scoreboard();
        self.handle_match_transition(transition);
        true
    }

    fn handle_match_transition(&mut self, transition: MatchTransition) {
        match transition {
            MatchTransition::None => {}
            MatchTransition::EnteredCountdown => {
                self.reset_active_players_for_round();
                let round = self.match_ctrl.snapshot().round_number;
                self.log_ops(OpsLogEvent::MatchPhaseChanged {
                    phase: "COUNTDOWN".to_string(),
                    outcome: format!("round_{round}"),
                });
                self.send_killfeed(&format!("Match starting — Round #{round}"));
                self.broadcast_match_state();
                self.broadcast_scoreboard();
            }
            MatchTransition::EnteredLive => {
                if let Some(cp) = &mut self.control_plane {
                    cp.on_entered_live(unix_now_sec());
                }
                self.log_ops(OpsLogEvent::MatchPhaseChanged {
                    phase: "LIVE".to_string(),
                    outcome: "none".to_string(),
                });
                self.send_killfeed("Match is LIVE!");
                self.broadcast_match_state();
            }
            MatchTransition::EnteredPostMatch { outcome, reason } => {
                if let Some(cp) = &mut self.control_plane {
                    let board = self.match_ctrl.sorted_scoreboard();
                    cp.on_entered_post_match(outcome, reason, &board, unix_now_sec());
                }
                let summary = match outcome {
                    MatchOutcome::PlayerWin { peer_id } => {
                        format!("MATCH OVER — {} WINS!", self.display_name_for(peer_id))
                    }
                    MatchOutcome::TeamWin { team_id } => {
                        format!("MATCH OVER — {} WINS!", team_name(team_id))
                    }
                    MatchOutcome::Draw | MatchOutcome::None => "MATCH OVER — DRAW!".to_string(),
                };
                self.log_ops(OpsLogEvent::MatchPhaseChanged {
                    phase: "POST-MATCH".to_string(),
                    outcome: summary.clone(),
                });
                self.send_killfeed(&summary);
                self.broadcast_match_state();
                self.broadcast_scoreboard();
            }
            MatchTransition::ReturnedToWarmup => {
                // N6/H1: On a matchmade server, kick all remaining peers immediately at the end of
                // PostMatch so players never flash into a new Warmup and the server returns to Idle
                // only once player_count == 0 and result delivery finishes.
                if let Some(cp) = &mut self.control_plane
                    && cp.on_post_match_finished()
                {
                    let remote_ids: Vec<i64> = self.peer_guards.keys().copied().collect();
                    for pid in remote_ids {
                        self.kick_peer(pid, "Match finished — returning to lobby.");
                    }
                    return;
                }
                self.reset_active_players_for_round();
                self.log_ops(OpsLogEvent::MatchPhaseChanged {
                    phase: "WARMUP".to_string(),
                    outcome: "none".to_string(),
                });
                self.send_killfeed("Warmup — press F4 to ready up");
                self.broadcast_match_state();
                self.broadcast_scoreboard();
            }
        }
    }

    fn reset_active_players_for_round(&mut self) {
        self.lag_comp.clear();
        self.peer_rejoin_ready_tick.clear();
        for buf in self.server_input_buffers.values_mut() {
            buf.clear_pending();
        }
        let mut peer_ids: Vec<i64> = self.players.keys().copied().collect();
        peer_ids.sort_unstable();
        for peer_id in peer_ids {
            let team_id = self.match_ctrl.peer_team(peer_id);
            let spawn = self.next_spawn_point_for_team(team_id);
            if let Some(player) = self.players.get_mut(&peer_id) {
                let mut p = player.bind_mut();
                p.set_team_visual(team_id);
                p.reset_for_match(spawn);
            }
            self.match_ctrl.set_peer_alive(peer_id, true);
        }
    }

    fn broadcast_match_state(&mut self) {
        let snap = self.match_ctrl.snapshot();
        self.record_demo_event(self.server_tick, || DemoEvent::MatchState(snap));
        let wire = ProtocolCodec::encode_server(&ServerMessage::MatchState(snap));
        self.send_to_authenticated_remotes(DeliveryChannel::Reliable, &wire, None);
    }

    fn broadcast_scoreboard(&mut self) {
        let entries = self.match_ctrl.sorted_scoreboard();
        self.record_demo_event(self.server_tick, || DemoEvent::Scoreboard(entries.clone()));
        let wire = ProtocolCodec::encode_server(&ServerMessage::Scoreboard { entries });
        self.send_to_authenticated_remotes(DeliveryChannel::Reliable, &wire, None);
    }

    fn current_roster_sorted(&self) -> Vec<(i64, String)> {
        let mut roster: Vec<(i64, String)> = self
            .peer_names
            .iter()
            .map(|(&id, name)| (id, name.clone()))
            .collect();
        roster.sort_by_key(|(id, _)| *id);
        roster
    }

    fn log_ops(&mut self, event: OpsLogEvent) {
        if let Some(writer) = &mut self.ops_log {
            let now_ms = Time::singleton().get_ticks_msec();
            let uptime_ms = now_ms.saturating_sub(self.session_started_ms);
            writer.record(uptime_ms, self.server_tick, &event);
        }
    }

    fn record_demo_event(&mut self, tick: u32, make_event: impl FnOnce() -> DemoEvent) {
        if let Some(rec) = &mut self.demo_recorder {
            rec.record_event(tick.max(1), make_event());
        }
    }

    fn record_demo_roster(&mut self, tick: u32) {
        if self.demo_recorder.is_some() {
            let roster = self.current_roster_sorted();
            self.record_demo_event(tick, || DemoEvent::Roster(roster));
        }
    }

    fn record_demo_snapshot(&mut self, tick: u32, players: &[PlayerSnapshot]) {
        if let Some(rec) = &mut self.demo_recorder {
            let peer_names = &self.peer_names;
            rec.record_world_snapshot(tick, players, || {
                let mut roster: Vec<(i64, String)> = peer_names
                    .iter()
                    .map(|(&id, name)| (id, name.clone()))
                    .collect();
                roster.sort_by_key(|(id, _)| *id);
                roster
            });
        }
    }

    fn start_demo_recording_internal(
        &mut self,
        custom_path: Option<String>,
        initial_tick: Option<u32>,
    ) -> String {
        if let Some(rec) = &self.demo_recorder {
            return format!("Already recording demo to '{}'.", rec.path_display());
        }
        if !matches!(
            self.session,
            SessionState::Server { .. } | SessionState::ClientActive
        ) {
            return "Cannot record demo outside an active match.".to_string();
        }
        let srv_cfg = self.net.bind().server_config().clone();
        let path = match custom_path {
            Some(p) => resolve_godot_path(&p),
            None => generate_demo_path(&srv_cfg.demo_dir),
        };
        let match_cfg = match self.session {
            SessionState::Server { .. } => self.match_ctrl.config(),
            _ => srv_cfg.match_config,
        };
        let active_map = self.active_map_id().to_string();
        let weapon_hash = self.weapon_content.sim.content_hash();
        match DemoFileRecorder::start(
            path,
            srv_cfg.server_name,
            active_map,
            match_cfg,
            weapon_hash,
        ) {
            Ok(mut rec) => {
                let tick = initial_tick
                    .unwrap_or(match self.session {
                        SessionState::Server { .. } => self.server_tick,
                        _ => self.latest_received_server_tick,
                    })
                    .max(1);
                let roster = self.current_roster_sorted();
                if !roster.is_empty() {
                    rec.record_event(tick, DemoEvent::Roster(roster));
                }
                rec.record_event(tick, DemoEvent::MatchState(self.current_match_state()));
                let sb = self.current_scoreboard();
                if !sb.is_empty() {
                    rec.record_event(tick, DemoEvent::Scoreboard(sb));
                }
                let path_str = rec.path_display();
                self.demo_recorder = Some(rec);
                self.log_ops(OpsLogEvent::DemoStarted {
                    path: path_str.clone(),
                });
                format!("Recording demo to '{path_str}'.")
            }
            Err(err) => format!("Failed to start demo recording: {err}"),
        }
    }

    fn stop_demo_recording_internal(&mut self) -> String {
        let Some(rec) = self.demo_recorder.take() else {
            return "No active demo recording.".to_string();
        };
        match rec.finish() {
            Ok((path, frames, bytes)) => {
                self.log_ops(OpsLogEvent::DemoStopped {
                    path: path.clone(),
                    frames,
                    bytes,
                });
                format!("Saved demo '{path}' ({frames} frames, {bytes} bytes).")
            }
            Err(err) => err,
        }
    }

    fn execute_admin_command_str(&mut self, raw_line: &str) -> String {
        if !matches!(self.session, SessionState::Server { .. }) {
            return "Admin commands require an active server session.".to_string();
        }
        let parsed = match AdminCommand::parse(raw_line) {
            Ok(cmd) => cmd,
            Err(err) => {
                self.log_ops(OpsLogEvent::AdminCommand {
                    command: raw_line.trim().to_string(),
                    result: err.clone(),
                });
                return err;
            }
        };

        let result = match parsed {
            AdminCommand::Help => AdminCommand::help_text().to_string(),
            AdminCommand::Status => {
                let srv = self.net.bind().server_config().clone();
                let uptime_sec = Time::singleton()
                    .get_ticks_msec()
                    .saturating_sub(self.session_started_ms)
                    / 1000;
                let phase = self.match_ctrl.phase().label();
                let demo = self.demo_recorder.as_ref().map_or_else(
                    || "idle".to_string(),
                    |r| format!("recording '{}' ({} frames)", r.path_display(), r.frame_count()),
                );
                let mut lines = vec![format!(
                    "server='{}' port={} map='{}' mode='{}' uptime={}s tick={} phase={} players={}/{} score_limit={} demo={}",
                    srv.server_name,
                    srv.port,
                    self.active_map_id(),
                    mode_slug(self.match_ctrl.config().mode_id),
                    uptime_sec,
                    self.server_tick,
                    phase,
                    self.peer_names.len(),
                    srv.max_players,
                    self.match_ctrl.config().score_limit,
                    demo
                )];
                for entry in self.match_ctrl.sorted_scoreboard() {
                    let name = self.display_name_for(entry.peer_id);
                    let role = match entry.role {
                        PeerRole::Active => "ACTIVE",
                        PeerRole::Spectator => "SPEC",
                    };
                    lines.push(format!(
                        "  peer={} name='{}' team={} role={} score={} K/D={}/{} ping={}ms",
                        entry.peer_id,
                        name,
                        team_name(entry.team_id),
                        role,
                        entry.score,
                        entry.kills,
                        entry.deaths,
                        entry.ping_ms
                    ));
                }
                lines.join("\n")
            }
            AdminCommand::Kick { peer_id, reason } => {
                if !self.peer_names.contains_key(&peer_id) && !self.peer_guards.contains_key(&peer_id) {
                    format!("Peer {peer_id} is not connected.")
                } else {
                    self.kick_peer(peer_id, &reason);
                    format!("Kicked peer {peer_id}: {reason}")
                }
            }
            AdminCommand::Start => {
                let transition = self.match_ctrl.force_start();
                if transition == MatchTransition::None {
                    "Cannot force start with 0 active players.".to_string()
                } else {
                    self.handle_match_transition(transition);
                    "Forced match start -> COUNTDOWN.".to_string()
                }
            }
            AdminCommand::Restart => {
                let transition = self.match_ctrl.force_restart();
                self.handle_match_transition(transition);
                "Match restarted -> WARMUP.".to_string()
            }
            AdminCommand::SetRule(patch) => {
                let desc = patch.describe();
                let mut cfg = self.match_ctrl.config();
                patch.apply(&mut cfg);
                self.match_ctrl.update_config(cfg);
                self.broadcast_match_state();
                format!("Updated match rule: {desc}.")
            }
            AdminCommand::Map { map_id } => {
                let mode_id = self.match_ctrl.config().mode_id;
                self.switch_map_and_mode(&map_id, mode_id)
            }
            AdminCommand::Mode { mode_id } => {
                let map_id = self.active_map_id().to_string();
                self.switch_map_and_mode(&map_id, mode_id)
            }
            AdminCommand::DemoStart { path } => self.start_demo_recording_internal(path, None),
            AdminCommand::DemoStop => self.stop_demo_recording_internal(),
            AdminCommand::DemoStatus => match &self.demo_recorder {
                Some(r) => format!(
                    "Recording '{}' ({} frames, {} bytes).",
                    r.path_display(),
                    r.frame_count(),
                    r.bytes_written()
                ),
                None => "Demo recorder is idle.".to_string(),
            },
            AdminCommand::Drain => {
                if let Some(cp) = &mut self.control_plane {
                    let ready_now = cp.request_drain(self.peer_names.len());
                    if ready_now {
                        self.pending_shutdown_ticks = Some(DISCONNECT_GRACE_TICKS);
                        "Server is idle; draining complete — shutting down cleanly.".to_string()
                    } else {
                        "Server draining — will exit once current match and result upload complete.".to_string()
                    }
                } else {
                    self.pending_shutdown_ticks = Some(DISCONNECT_GRACE_TICKS);
                    "Standalone server drain requested — initiating shutdown.".to_string()
                }
            }
            AdminCommand::Quit => {
                let remote_ids: Vec<i64> = self.peer_guards.keys().copied().collect();
                for peer_id in remote_ids {
                    self.kick_peer(peer_id, "Server shutting down.");
                }
                self.pending_shutdown_ticks = Some(DISCONNECT_GRACE_TICKS);
                "Initiated graceful server shutdown.".to_string()
            }
        };

        self.log_ops(OpsLogEvent::AdminCommand {
            command: raw_line.trim().to_string(),
            result: result.clone(),
        });
        result
    }

    fn current_match_state(&self) -> MatchStateSnapshot {
        match self.session {
            SessionState::Server { .. } => self.match_ctrl.snapshot(),
            _ => self.client_match_state,
        }
    }

    fn current_scoreboard(&self) -> Vec<ScoreboardEntry> {
        match self.session {
            SessionState::Server { .. } => self.match_ctrl.sorted_scoreboard(),
            _ => self.scoreboard_entries.clone(),
        }
    }

    fn is_interactive_local_session(&self) -> bool {
        matches!(
            self.session,
            SessionState::ClientActive | SessionState::Server { is_dedicated: false }
        )
    }

    fn should_use_spectator_camera(&self) -> bool {
        if !self.is_interactive_local_session() {
            return false;
        }
        if self.local_role == PeerRole::Spectator
            || self.current_match_state().phase == MatchPhase::PostMatch
        {
            return true;
        }
        let local_id = self.local_peer_id();
        !self
            .players
            .get(&local_id)
            .is_some_and(|p| p.bind().is_alive())
    }

    fn sync_active_camera(&mut self) -> bool {
        if !self.is_interactive_local_session() {
            return false;
        }
        let use_spec = self.should_use_spectator_camera();
        let local_id = self.local_peer_id();
        if let Some(local) = self.players.get_mut(&local_id) {
            local.bind_mut().set_camera_current(!use_spec);
        }
        if let Some(cam) = &mut self.spectator_cam {
            cam.set_current(use_spec);
        }
        use_spec
    }

    fn enter_spectator_free_fly(&mut self) {
        if let Some(cam) = &self.spectator_cam {
            let pos = cam.get_global_position();
            let rot = cam.get_rotation();
            self.spectator_view = SpectatorView::FreeFly {
                pos,
                yaw: rot.y,
                pitch: rot
                    .x
                    .clamp(-SimConfig::DEFAULT.max_pitch_rad, SimConfig::DEFAULT.max_pitch_rad),
            };
        } else {
            self.spectator_view = SpectatorView::default();
        }
    }

    fn update_spectator_camera(&mut self, dt: f32) {
        match self.spectator_view {
            SpectatorView::FreeFly {
                mut pos,
                yaw,
                pitch,
            } => {
                let input = Input::singleton();
                let allow_fly = input.get_mouse_mode() == MouseMode::CAPTURED
                    || (self.session == SessionState::DemoPlayback && self.demo_rmb_look);
                if allow_fly {
                    let right_axis = input.get_axis("move_left", "move_right");
                    let forward_axis = input.get_axis("move_back", "move_forward");
                    let up_axis = f32::from(input.is_action_pressed("jump"))
                        - f32::from(input.is_action_pressed("sprint"));
                    let look = to_godot(PMove::compute_look_direction(yaw, pitch));
                    let right = Vector3::new(yaw.cos(), 0.0, -yaw.sin());
                    let mut move_dir = look * forward_axis + right * right_axis + Vector3::UP * up_axis;
                    if move_dir.length_squared() > 1e-4 {
                        move_dir = move_dir.normalized();
                        pos += move_dir * (SPECTATOR_FLY_SPEED * dt);
                        pos.x = pos.x.clamp(-45.0, 45.0);
                        pos.y = pos.y.clamp(1.0, 30.0);
                        pos.z = pos.z.clamp(-45.0, 45.0);
                    }
                }
                self.spectator_view = SpectatorView::FreeFly { pos, yaw, pitch };
                self.apply_spectator_camera_transform();
            }
            SpectatorView::Follow { target_peer_id } => {
                let target_pose = self.players.get(&target_peer_id).and_then(|p| {
                    let b = p.bind();
                    b.is_alive().then(|| (b.eye_position(), b.yaw, b.pitch))
                });
                let Some((eye, yaw, pitch)) = target_pose else {
                    self.cycle_spectator_target();
                    self.apply_spectator_camera_transform();
                    return;
                };
                let look = to_godot(PMove::compute_look_direction(yaw, pitch));
                let cam_pos = eye - look * 3.5 + Vector3::new(0.0, 0.75, 0.0);
                if let Some(cam) = &mut self.spectator_cam {
                    cam.set_global_position(cam_pos);
                    cam.look_at_ex(eye + look * 8.0).up(Vector3::UP).done();
                }
            }
        }
    }

    fn apply_spectator_camera_transform(&mut self) {
        let SpectatorView::FreeFly { pos, yaw, pitch } = self.spectator_view else {
            return;
        };
        if let Some(cam) = &mut self.spectator_cam {
            cam.set_global_position(pos);
            cam.set_rotation(Vector3::new(pitch, yaw, 0.0));
        }
    }

    fn apply_settings_from_store(&mut self) {
        let cfg = self.settings.bind().current().clone();
        self.mouse_sens_rad = cfg.effective_mouse_rad_per_px();
        self.invert_y = cfg.invert_y;
        self.fov_deg = cfg.fov_deg;
        if let Some(cam) = &mut self.spectator_cam {
            cam.set_fov(self.fov_deg);
        }
        let local_id = self.local_peer_id();
        if let Some(player) = self.players.get_mut(&local_id) {
            player.bind_mut().apply_user_settings(&cfg);
        }
    }

    fn update_menu_backdrop_camera(&mut self, dt: f32) {
        let Some(cam) = &mut self.spectator_cam else {
            return;
        };
        if !cam.is_current() {
            cam.set_current(true);
        }
        self.menu_backdrop_angle = (self.menu_backdrop_angle + dt * 0.14) % std::f32::consts::TAU;
        let radius = 19.5;
        let pos = Vector3::new(
            self.menu_backdrop_angle.cos() * radius,
            10.5,
            self.menu_backdrop_angle.sin() * radius,
        );
        cam.set_global_position(pos);
        cam.look_at_ex(Vector3::new(0.0, 2.2, 0.0))
            .up(Vector3::UP)
            .done();
    }

    fn active_map_id(&self) -> &str {
        if self.current_map_id.is_empty() {
            DEFAULT_MAP_ID
        } else {
            &self.current_map_id
        }
    }

    fn clear_map_slot(&mut self) {
        self.control_point_visual = None;
        let children: Vec<Gd<godot::classes::Node>> =
            self.map_slot.get_children().iter_shared().collect();
        for mut child in children {
            self.map_slot.remove_child(&child);
            child.queue_free();
        }
        self.spawn_points.clear();
        self.team1_spawns.clear();
        self.team2_spawns.clear();
        self.control_point_center = Vector3::ZERO;
    }

    fn mount_menu_backdrop_if_configured(&mut self) {
        if self.is_headless_display || self.map_slot.get_child_count() > 0 {
            return;
        }
        if let Some(scene) = self.menu_backdrop_scene.clone()
            && let Some(node) = scene.instantiate()
        {
            self.map_slot.add_child(&node);
        }
    }

    fn unload_map(&mut self) {
        self.clear_map_slot();
        self.current_map_id.clear();
        self.mount_menu_backdrop_if_configured();
    }

    fn collect_spawn_markers(map_root: &Gd<Node3D>, node_name: &str) -> Vec<Vector3> {
        let mut pts = Vec::new();
        if let Some(group) = map_root.try_get_node_as::<Node3D>(node_name) {
            for child in group.get_children().iter_shared() {
                if let Ok(marker) = child.try_cast::<Node3D>() {
                    pts.push(marker.get_global_position());
                }
            }
        }
        pts
    }

    fn load_map(&mut self, raw_map_id: &str) {
        let spec = find_map(raw_map_id).unwrap_or_else(default_map);

        self.clear_map_slot();

        let loaded_scene = ResourceLoader::singleton()
            .load(spec.scene_path)
            .and_then(|res| res.try_cast::<PackedScene>().ok());
        let Some(packed) = loaded_scene else {
            godot_error!(
                "[World] Failed to load map scene '{}' for map '{}'.",
                spec.scene_path,
                spec.id
            );
            self.spawn_points.push(Vector3::new(0.0, 1.5, 0.0));
            self.current_map_id = spec.id.to_string();
            return;
        };

        let map_root = packed.instantiate_as::<Node3D>();
        self.map_slot.add_child(&map_root);

        self.spawn_points = Self::collect_spawn_markers(&map_root, "SpawnPoints");
        if self.spawn_points.is_empty() {
            self.spawn_points.push(Vector3::new(0.0, 1.5, 0.0));
        }
        self.team1_spawns = Self::collect_spawn_markers(&map_root, "Team1Spawns");
        self.team2_spawns = Self::collect_spawn_markers(&map_root, "Team2Spawns");
        self.control_point_radius = spec.control_point_radius;
        self.control_point_height = spec.control_point_height;
        self.control_point_center = map_root
            .try_get_node_as::<Node3D>("ControlPoint")
            .map_or(to_godot(spec.control_point_center), |m| {
                m.get_global_position()
            });
        self.spawn_cursor = 0;
        self.current_map_id = spec.id.to_string();

        if !self.is_headless_display {
            let mut cyl = CylinderMesh::new_gd();
            cyl.set_top_radius(self.control_point_radius);
            cyl.set_bottom_radius(self.control_point_radius);
            cyl.set_height(0.18);
            cyl.set_radial_segments(36);

            let mut mat = StandardMaterial3D::new_gd();
            mat.set_transparency(Transparency::ALPHA);
            mat.set_shading_mode(ShadingMode::UNSHADED);
            mat.set_albedo(Color::from_rgba(0.75, 0.82, 0.90, 0.22));

            let mut mesh_inst = MeshInstance3D::new_alloc();
            mesh_inst.set_name("ControlPointZoneVisual");
            mesh_inst.set_mesh(&cyl);
            mesh_inst.set_material_override(&mat);
            mesh_inst.set_visible(false);
            self.map_slot.add_child(&mesh_inst);
            mesh_inst.set_global_position(self.control_point_center + Vector3::new(0.0, 0.1, 0.0));
            self.control_point_visual = Some(mesh_inst);
        }

        self.update_control_point_visual();
        godot_print!(
            "[World] Loaded map '{}' ({}) — spawns={} team1={} team2={} cp=({:.1},{:.1},{:.1})",
            spec.id,
            spec.display_name,
            self.spawn_points.len(),
            self.team1_spawns.len(),
            self.team2_spawns.len(),
            self.control_point_center.x,
            self.control_point_center.y,
            self.control_point_center.z
        );
    }

    fn update_control_point_visual(&mut self) {
        let ms = self.current_match_state();
        let show = ms.mode_id == MODE_TEAM_CONTROL_POINT && !self.current_map_id.is_empty();
        let Some(vis) = &mut self.control_point_visual else {
            return;
        };
        vis.set_visible(show);
        if !show {
            return;
        }
        let color = if ms.objective_contested {
            Color::from_rgba(0.96, 0.84, 0.20, 0.36)
        } else if ms.objective_owner == TEAM_ALPHA {
            Color::from_rgba(0.16, 0.66, 0.98, 0.32)
        } else if ms.objective_owner == TEAM_BRAVO {
            Color::from_rgba(0.96, 0.46, 0.16, 0.32)
        } else if ms.objective_capturing == TEAM_ALPHA {
            Color::from_rgba(0.32, 0.78, 0.96, 0.28)
        } else if ms.objective_capturing == TEAM_BRAVO {
            Color::from_rgba(0.96, 0.60, 0.28, 0.28)
        } else {
            Color::from_rgba(0.75, 0.82, 0.90, 0.22)
        };
        if let Some(mat_res) = vis.get_material_override()
            && let Ok(mut mat) = mat_res.try_cast::<StandardMaterial3D>()
        {
            mat.set_albedo(color);
        }
    }

    fn step_server_control_point(&mut self) {
        if !self.match_ctrl.uses_control_point() || self.match_ctrl.phase() != MatchPhase::Live {
            return;
        }
        let center_core = to_core(self.control_point_center);
        let radius = self.control_point_radius;
        let max_h = self.control_point_height;

        let mut alpha_count: usize = 0;
        let mut bravo_count: usize = 0;
        let mut alpha_peer: i64 = 0;
        let mut bravo_peer: i64 = 0;

        for (&peer_id, player) in &self.players {
            if !player.bind().is_alive() {
                continue;
            }
            if ControlPointState::is_inside_zone(
                to_core(player.get_global_position()),
                center_core,
                radius,
                max_h,
            ) {
                let team = self.match_ctrl.peer_team(peer_id);
                if team == TEAM_ALPHA {
                    alpha_count += 1;
                    if alpha_peer == 0 || peer_id < alpha_peer {
                        alpha_peer = peer_id;
                    }
                } else if team == TEAM_BRAVO {
                    bravo_count += 1;
                    if bravo_peer == 0 || peer_id < bravo_peer {
                        bravo_peer = peer_id;
                    }
                }
            }
        }

        let scoring_peer_id = if alpha_count > 0 && bravo_count == 0 {
            alpha_peer
        } else if bravo_count > 0 && alpha_count == 0 {
            bravo_peer
        } else {
            0
        };

        let transition = self
            .match_ctrl
            .step_control_point(alpha_count, bravo_count, scoring_peer_id);
        self.handle_match_transition(transition);

        let ms = self.match_ctrl.snapshot();
        let cur = (
            ms.objective_owner,
            ms.objective_capturing,
            ms.objective_progress,
            ms.objective_contested,
        );
        let state_flipped = cur.0 != self.last_objective_broadcast.0
            || cur.1 != self.last_objective_broadcast.1
            || cur.3 != self.last_objective_broadcast.3;
        let progress_moved = cur.2.abs_diff(self.last_objective_broadcast.2) >= 5;
        if state_flipped || progress_moved {
            let owner_changed = cur.0 != self.last_objective_broadcast.0;
            self.last_objective_broadcast = cur;
            self.broadcast_match_state();
            if owner_changed {
                if cur.0 != 0 {
                    self.send_killfeed(&format!("{} captured the Control Point!", team_name(cur.0)));
                }
                self.broadcast_scoreboard();
            }
        }
        self.update_control_point_visual();
    }

    fn sync_player_team_visuals(&mut self) {
        let entries = self.current_scoreboard();
        for entry in entries {
            if let Some(player) = self.players.get_mut(&entry.peer_id) {
                player.bind_mut().set_team_visual(entry.team_id);
            }
        }
    }

    fn next_spawn_point_for_team(&mut self, team_id: TeamId) -> Vector3 {
        let pool = match team_id {
            TEAM_ALPHA if !self.team1_spawns.is_empty() => &self.team1_spawns,
            TEAM_BRAVO if !self.team2_spawns.is_empty() => &self.team2_spawns,
            _ => &self.spawn_points,
        };
        if pool.is_empty() {
            return Vector3::new(0.0, 1.5, 0.0);
        }
        let pt = pool[self.spawn_cursor % pool.len()];
        self.spawn_cursor = self.spawn_cursor.wrapping_add(1);
        pt
    }

    fn switch_map_and_mode(&mut self, raw_map_id: &str, mode_id: u8) -> String {
        let Some(spec) = find_map(raw_map_id) else {
            return format!("Unknown map '{raw_map_id}'.");
        };
        if !spec.supports_mode(mode_id) {
            return format!(
                "Map '{}' does not support mode id '{mode_id}'.",
                spec.id
            );
        }

        if self.demo_recorder.is_some() && !self.current_map_id.eq_ignore_ascii_case(spec.id) {
            let stop_msg = self.stop_demo_recording_internal();
            godot_print!("[Demo] Stopped active recording before map switch: {stop_msg}");
        }

        let prev_mode = self.match_ctrl.config().mode_id;
        let score_override = (mode_id != prev_mode)
            .then(|| {
                REGISTERED_MODES
                    .iter()
                    .find(|m| m.mode_id == mode_id)
                    .map(|m| m.default_config.score_limit)
            })
            .flatten();

        self.load_map(spec.id);
        self.net
            .bind_mut()
            .set_active_server_map_and_mode(spec.id, mode_id);
        self.match_ctrl.switch_mode(mode_id, score_override);
        self.snapshot_history.clear();
        for ack in self.peer_acked_ticks.values_mut() {
            *ack = 0;
        }
        self.last_objective_broadcast = (0, 0, 0, false);
        self.reset_active_players_for_round();

        let map_change_wire = ProtocolCodec::encode_server(&ServerMessage::MapChange {
            map_id: spec.id.to_string(),
            mode_id,
            server_tick: self.server_tick,
        });
        self.send_to_authenticated_remotes(DeliveryChannel::Reliable, &map_change_wire, None);
        self.broadcast_match_state();
        self.broadcast_scoreboard();
        self.update_control_point_visual();

        self.log_ops(OpsLogEvent::MapChanged {
            map_id: spec.id.to_string(),
            mode_id,
        });
        let announcement = format!(
            "Switched map to '{}' ({}) [mode: {}].",
            spec.id,
            spec.display_name,
            mode_slug(mode_id)
        );
        self.send_killfeed(&announcement);
        announcement
    }

    fn handle_client_map_change(&mut self, map_id: &str, mode_id: u8, server_tick: u32) {
        if self.session != SessionState::ClientActive {
            return;
        }
        let target_id = find_map(map_id).unwrap_or_else(default_map).id;
        if self.demo_recorder.is_some() && !self.current_map_id.eq_ignore_ascii_case(target_id) {
            let stop_msg = self.stop_demo_recording_internal();
            godot_print!("[Demo] Stopped active client recording before map switch: {stop_msg}");
        }
        self.load_map(map_id);
        self.snapshot_history.clear();
        self.pending_local_snapshot = None;
        self.outbound_sim.clear();
        self.inbound_sim.clear();
        self.min_accepted_server_tick = server_tick;
        self.latest_received_server_tick = 0;
        self.remote_render_tick = 0.0;
        self.clock_sync.reset();

        let local_id = self.local_peer_id();
        let remote_ids: Vec<i64> = self
            .players
            .keys()
            .copied()
            .filter(|&id| id != local_id)
            .collect();
        for id in remote_ids {
            self.despawn_player(id);
        }
        if let Some(local) = self.players.get_mut(&local_id) {
            local.bind_mut().reset_client_for_round();
        }
        self.client_match_state.mode_id = mode_id;
        self.update_control_point_visual();
        let label = find_map(&self.current_map_id)
            .map_or(self.current_map_id.as_str(), |m| m.display_name);
        self.hud
            .bind_mut()
            .add_killfeed_entry(&format!("Map changed to {label} ({})", mode_slug(mode_id)));
        godot_print!(
            "[Net] Switched client map to '{}' (mode={}, server_tick={server_tick}).",
            self.current_map_id,
            mode_slug(mode_id)
        );
    }

    fn handle_demo_playback_input(&mut self, event: Gd<InputEvent>) {
        if let Ok(mouse_btn) = event.clone().try_cast::<InputEventMouseButton>() {
            if mouse_btn.get_button_index() == MouseButton::RIGHT {
                self.demo_rmb_look = mouse_btn.is_pressed();
            }
            return;
        }
        if let Ok(motion) = event.clone().try_cast::<InputEventMouseMotion>() {
            if self.demo_rmb_look
                && let SpectatorView::FreeFly { yaw, pitch, .. } = &mut self.spectator_view
            {
                let rel = motion.get_relative();
                let pitch_sign = if self.invert_y { 1.0 } else { -1.0 };
                *yaw -= rel.x * self.mouse_sens_rad;
                *pitch = (*pitch + rel.y * self.mouse_sens_rad * pitch_sign)
                    .clamp(-SimConfig::DEFAULT.max_pitch_rad, SimConfig::DEFAULT.max_pitch_rad);
            }
            return;
        }
        if let Ok(key_ev) = event.try_cast::<InputEventKey>() {
            if !key_ev.is_pressed() || key_ev.is_echo() {
                return;
            }
            match key_ev.get_physical_keycode() {
                Key::SPACE => {
                    self.toggle_demo_pause();
                }
                Key::F => {
                    self.cycle_demo_camera();
                }
                Key::BRACKETLEFT => {
                    let cur = self.demo_player.as_ref().map_or(1.0, DemoPlayer::speed);
                    let prev = DEMO_PLAYBACK_SPEEDS
                        .iter()
                        .copied()
                        .rev()
                        .find(|&s| s < cur - 0.01)
                        .unwrap_or(DEMO_PLAYBACK_SPEEDS[0]);
                    self.set_demo_speed(prev);
                }
                Key::BRACKETRIGHT => {
                    let cur = self.demo_player.as_ref().map_or(1.0, DemoPlayer::speed);
                    let next = DEMO_PLAYBACK_SPEEDS
                        .iter()
                        .copied()
                        .find(|&s| s > cur + 0.01)
                        .unwrap_or(*DEMO_PLAYBACK_SPEEDS.last().unwrap_or(&2.0));
                    self.set_demo_speed(next);
                }
                _ => {}
            }
        }
    }

    fn step_demo_playback(&mut self, delta: f64) {
        let step = self
            .demo_player
            .as_mut()
            .map(|player| player.advance(delta));
        if let Some(step) = step {
            self.apply_demo_step(step);
        }

        if let Some(player) = &self.demo_player {
            let render_tick = player.current_render_tick();
            self.latest_received_server_tick = player.current_tick();
            for ctrl in self.players.values_mut() {
                ctrl.bind_mut().update_remote_interpolation(render_tick);
            }
        }

        if let Some(cam) = &mut self.spectator_cam
            && !self.is_headless_display
            && !cam.is_current()
        {
            cam.set_current(true);
        }
        self.update_control_point_visual();
        self.update_spectator_camera(delta as f32);
        self.push_demo_transport_hud();
        self.update_local_hud();
    }

    fn apply_demo_step(&mut self, step: DemoPlaybackStep) {
        if step.reset_world {
            for (_, mut player) in self.players.drain() {
                if player.get_parent().is_some() {
                    self.players_root.remove_child(&player);
                }
                player.queue_free();
            }
            self.peer_names.clear();
            self.scoreboard_entries.clear();
            self.hud.bind_mut().clear_killfeed();
        }
        if let Some(roster) = step.roster {
            self.peer_names.clear();
            for (id, name) in roster {
                self.peer_names.insert(id, name);
            }
        }
        if let Some(ms) = step.match_state {
            self.client_match_state = ms;
            self.update_control_point_visual();
        }
        if let Some(sb) = step.scoreboard {
            self.scoreboard_entries = sb;
            self.sync_player_team_visuals();
        }
        for world_snap in step.snapshots {
            self.latest_received_server_tick = world_snap.server_tick;
            for &snap in &world_snap.players {
                if !self.players.contains_key(&snap.peer_id) {
                    self.spawn_replay_player(snap.peer_id, to_godot(snap.position));
                }
                if let Some(player) = self.players.get_mut(&snap.peer_id) {
                    player.bind_mut().apply_remote_snapshot(snap);
                }
            }
            let stale: Vec<i64> = self
                .players
                .keys()
                .copied()
                .filter(|&id| !world_snap.players.iter().any(|s| s.peer_id == id))
                .collect();
            for peer_id in stale {
                self.despawn_player(peer_id);
            }
        }
        for fx in step.shot_fx {
            let start_g = to_godot(fx.start);
            let end_g = to_godot(fx.end);
            self.spawn_tracer_beam(start_g, end_g, fx.hit_player);
            self.play_remote_shot_fx(fx.weapon_id, start_g, -4.0);
        }
        for msg in step.killfeed {
            self.hud.bind_mut().add_killfeed_entry(&msg);
        }
    }

    fn spawn_replay_player(&mut self, peer_id: i64, spawn_pos: Vector3) {
        if self.players.contains_key(&peer_id) {
            return;
        }
        let Some(scene) = &self.player_scene else {
            return;
        };
        let team_id = self
            .scoreboard_entries
            .iter()
            .find(|e| e.peer_id == peer_id)
            .map_or(TEAM_FFA, |e| e.team_id);
        let mut player = scene.instantiate_as::<PlayerController>();
        {
            let mut p = player.bind_mut();
            p.configure(peer_id, false, false);
            p.set_movement_config(self.movement_config);
            p.set_weapon_content(Arc::clone(&self.weapon_content));
            p.set_team_visual(team_id);
        }
        self.players_root.add_child(&player);
        player.set_global_position(spawn_pos);
        self.players.insert(peer_id, player);
    }

    fn demo_camera_label(&self) -> String {
        match self.spectator_view {
            SpectatorView::FreeFly { .. } => "FREE-FLY".to_string(),
            SpectatorView::Follow { target_peer_id } => {
                format!("FOLLOW: {}", self.display_name_for(target_peer_id))
            }
        }
    }

    fn push_demo_transport_hud(&mut self) {
        let Some(player) = &self.demo_player else {
            return;
        };
        let snap = DemoTransportSnapshot {
            server_name: player.header().server_name.clone(),
            playing: player.is_playing(),
            speed: player.speed(),
            current_tick: player.current_tick(),
            start_tick: player.start_tick(),
            end_tick: player.end_tick(),
            tick_rate: player.header().tick_rate.max(1),
            camera_label: self.demo_camera_label(),
        };
        self.hud.bind_mut().update_demo_transport_hud(snap);
    }

    fn update_local_hud(&mut self) {
        if self.is_dedicated() {
            return;
        }
        let is_demo = self.session == SessionState::DemoPlayback;
        let local_id = if is_demo { 0 } else { self.local_peer_id() };
        let tick = match self.session {
            SessionState::Server { .. } => self.server_tick,
            _ => self.latest_received_server_tick,
        };
        let (mut hud_stats, is_alive) = self
            .players
            .get(&local_id)
            .map(|local| {
                let p = local.bind();
                let active = p.loadout.active();
                let active_spec = self.weapon_content.sim.spec_or_default(active.weapon_id);
                let active_slot = p.loadout.active_slot();
                let loadout_slots = p
                    .loadout
                    .slots()
                    .iter()
                    .enumerate()
                    .map(|(idx, w)| {
                        let slot_num = (idx + 1).min(usize::from(u8::MAX)) as u8;
                        let name = self
                            .weapon_content
                            .sim
                            .spec_or_default(w.weapon_id)
                            .name
                            .clone();
                        (slot_num, name, idx == usize::from(active_slot))
                    })
                    .collect();
                let ab_spec = p.ability.spec();
                let stats = HudStatsSnapshot {
                    hp: p.health(),
                    horiz_speed: PMove::horizontal_speed(to_core(local.get_velocity())),
                    kills: p.kills,
                    deaths: p.deaths,
                    weapon_name: active_spec.name.clone(),
                    is_melee: active_spec.is_melee(),
                    ammo_in_mag: active.ammo_in_mag,
                    ammo_reserve: active.ammo_reserve,
                    reload_progress: active.reload_progress(),
                    is_swapping: p.loadout.is_swapping(),
                    loadout_slots,
                    ability_short_name: ab_spec.short_name,
                    ability_charges: p.ability.charges,
                    ability_max_charges: ab_spec.max_charges,
                    ability_cooldown_sec: p
                        .ability
                        .cooldown_sec_remaining(SimConfig::DEFAULT.tick_rate),
                    ability_is_active: p.ability.is_active(),
                    spread_deg: p.get_spread_deg(),
                    ads_alpha: active.ads_alpha,
                    stance_label: p.stance.stance().hud_label(),
                    lean_amount: p.stance.lean_amount,
                    ..HudStatsSnapshot::default()
                };
                (stats, p.is_alive())
            })
            .unwrap_or_else(|| (HudStatsSnapshot::default(), false));

        let match_state = self.current_match_state();
        let scoreboard = self.current_scoreboard();
        let active_count = scoreboard
            .iter()
            .filter(|e| e.role == PeerRole::Active)
            .count();
        let ready_count = scoreboard
            .iter()
            .filter(|e| e.role == PeerRole::Active && e.is_ready)
            .count();
        let winner_name = match match_state.outcome {
            MatchOutcome::PlayerWin { peer_id } => Some(self.display_name_for(peer_id)),
            _ => None,
        };

        hud_stats.server_tick = tick;
        hud_stats.player_count = active_count.max(self.players.len());
        hud_stats.show_combat_hud = !is_demo
            && self.local_role == PeerRole::Active
            && is_alive
            && match_state.phase != MatchPhase::PostMatch;
        let spectator_hint = if is_demo {
            None
        } else if self.local_role == PeerRole::Spectator {
            Some(match self.spectator_view {
                SpectatorView::FreeFly { .. } => {
                    "SPECTATING [FREE-FLY]  |  LMB: Follow  |  M: Join Match  |  TAB: Scoreboard"
                        .to_string()
                }
                SpectatorView::Follow { target_peer_id } => format!(
                    "SPECTATING [FOLLOW: {}]  |  LMB: Next  |  RMB: Free-Fly  |  M: Join",
                    self.display_name_for(target_peer_id)
                ),
            })
        } else if !is_alive && match_state.phase != MatchPhase::PostMatch {
            Some("RESPAWNING...  |  TAB: Scoreboard".to_string())
        } else {
            None
        };

        let rows: Vec<(ScoreboardEntry, String)> = scoreboard
            .into_iter()
            .map(|e| {
                let name = self.display_name_for(e.peer_id);
                (e, name)
            })
            .collect();

        {
            let mut hud = self.hud.bind_mut();
            hud.update_stats(hud_stats);
            hud.update_match_hud(
                match_state,
                winner_name.as_deref(),
                active_count,
                ready_count,
                spectator_hint.as_deref(),
            );
            hud.update_scoreboard(match_state, &rows, local_id);
        }

        if !is_demo && self.hud.bind().is_netgraph_visible() {
            let stats = self.current_net_stats();
            let sim_summary = self.sim_summary();
            self.hud.bind_mut().update_netgraph(stats, &sim_summary);
        }
    }

    fn collect_cmdline_args() -> Vec<String> {
        let os = Os::singleton();
        let (engine_args, user_args) = (os.get_cmdline_args(), os.get_cmdline_user_args());
        engine_args
            .as_slice()
            .iter()
            .chain(user_args.as_slice())
            .map(ToString::to_string)
            .collect()
    }

    /// Loads `MovementConfig` with precedence: built-in `sandbox` < `res://config/movement.toml`
    /// (or `--movement-config=<path>` / `--movement-cfg=<path>`) < `--movement-preset=<sandbox|tactical|arena|classic>`.
    fn load_movement_config_from_disk_and_cli() -> MovementConfig {
        let all_args = Self::collect_cmdline_args();
        let (cli, cli_warnings) = parse_movement_cli_args(&all_args);
        for warning in cli_warnings {
            godot_warn!("[Movement] {warning}");
        }

        let explicit_path = cli.config_path.is_some();
        let raw_path = cli
            .config_path
            .as_deref()
            .unwrap_or("res://config/movement.toml");
        let resolved_path = resolve_godot_path(raw_path);

        let mut cfg = match load_movement_from_file(&resolved_path) {
            Ok(parsed) => {
                godot_print!(
                    "[Movement] Loaded profile '{}' from '{}'.",
                    parsed.preset.as_cfg_str(),
                    resolved_path.display()
                );
                parsed
            }
            Err(ContentError::Io { source, .. })
                if !explicit_path && source.kind() == std::io::ErrorKind::NotFound =>
            {
                MovementConfig::sandbox()
            }
            Err(err) => {
                godot_error!(
                    "[Movement] Failed to load '{}': {err}; falling back to sandbox defaults.",
                    resolved_path.display()
                );
                MovementConfig::sandbox()
            }
        };

        if let Some(preset) = cli.preset {
            cfg = MovementConfig::from_preset(preset);
            godot_print!(
                "[Movement] Applied CLI --movement-preset='{}'.",
                preset.as_cfg_str()
            );
        }

        cfg.sanitized()
    }

    /// Loads the TOML weapon hierarchy from `res://config/weapons` (or `--weapons-dir=<path>`).
    fn load_weapon_content_from_disk_and_cli() -> WeaponContentBundle {
        let all_args = Self::collect_cmdline_args();
        let cli_dir = parse_weapons_dir_cli_arg(&all_args);
        let raw_dir = cli_dir.as_deref().unwrap_or("res://config/weapons");
        let resolved_dir = resolve_godot_path(raw_dir);

        match load_weapons_from_dir(&resolved_dir) {
            Ok(bundle) => {
                godot_print!(
                    "[Weapons] Loaded {} weapons (hash 0x{:016x}) from '{}'.",
                    bundle.sim.len(),
                    bundle.sim.content_hash(),
                    resolved_dir.display()
                );
                bundle
            }
            Err(err) => {
                godot_error!(
                    "[Weapons] Failed to load weapon configs from '{}': {err}; falling back to built-in defaults.",
                    resolved_dir.display()
                );
                WeaponContentBundle::builtin_default()
            }
        }
    }
}

fn strip_disallowed_input(cmd: &mut PlayerInputCmd, allow_movement: bool, allow_combat: bool) {
    if !allow_combat {
        cmd.buttons = InputButtons::from_bits_truncate(
            cmd.buttons.bits()
                & !(InputButtons::FIRE.bits()
                    | InputButtons::RELOAD.bits()
                    | InputButtons::ABILITY_PRIMARY.bits()
                    | InputButtons::MELEE.bits()),
        );
        cmd.subtick_shot = None;
    }
    if !allow_movement {
        cmd.move_right = 0.0;
        cmd.move_forward = 0.0;
        cmd.buttons = InputButtons::from_bits_truncate(
            cmd.buttons.bits()
                & !(InputButtons::JUMP.bits()
                    | InputButtons::SPRINT.bits()
                    | InputButtons::CROUCH.bits()
                    | InputButtons::PRONE.bits()
                    | InputButtons::DIVE.bits()
                    | InputButtons::LEAN_LEFT.bits()
                    | InputButtons::LEAN_RIGHT.bits()
                    | InputButtons::ABILITY_PRIMARY.bits()),
        );
    }
}
