use std::collections::VecDeque;

use trigger_core::{
    InputBinding, KEY_ESCAPE, KeybindAction, MODE_TEAM_CONTROL_POINT, MatchOutcome, MatchPhase,
    MatchStateSnapshot, NetStats, PeerRole, RebindOutcome, ScoreboardEntry, SimConfig, TEAM_ALPHA,
    TEAM_BRAVO, TeamId, UiRouter, UiScreen, is_team_mode_id, team_name,
};
use godot::builtin::Side;
use godot::classes::control::{LayoutPreset, MouseFilter};
use godot::classes::input::MouseMode;
use godot::classes::{
    Button, CanvasLayer, CenterContainer, ColorRect, Control, GridContainer, HBoxContainer,
    ICanvasLayer, Input, InputEvent, InputEventKey, InputEventMouseButton, Label, MarginContainer,
    Node, PanelContainer, Time, VBoxContainer,
};
use godot::global::{Error, HorizontalAlignment};
use godot::prelude::*;
use serde_json::json;

use crate::client_control_plane::{ClientControlAction, ClientControlPlane};
use crate::game_world::GameWorld;
use crate::menu_shell::{CrosshairWidget, MenuShell, make_panel_style, parse_port_str};
use crate::network_manager::NetworkManager;
use crate::settings_store::SettingsStore;

#[derive(Default)]
pub struct HudStatsSnapshot {
    pub hp: i32,
    pub horiz_speed: f32,
    pub kills: i32,
    pub deaths: i32,
    pub server_tick: u32,
    pub player_count: usize,
    pub show_combat_hud: bool,
    pub weapon_name: String,
    pub is_melee: bool,
    pub ammo_in_mag: u8,
    pub ammo_reserve: u16,
    pub reload_progress: Option<f32>,
    pub is_swapping: bool,
    pub loadout_slots: Vec<(u8, String, bool)>,
    pub ability_short_name: &'static str,
    pub ability_charges: u8,
    pub ability_max_charges: u8,
    pub ability_cooldown_sec: f32,
    pub ability_is_active: bool,
    pub spread_deg: f32,
    pub ads_alpha: f32,
    pub stance_label: &'static str,
    pub lean_amount: f32,
}

pub struct DemoTransportSnapshot {
    pub server_name: String,
    pub playing: bool,
    pub speed: f32,
    pub current_tick: u32,
    pub start_tick: u32,
    pub end_tick: u32,
    pub tick_rate: u16,
    pub camera_label: String,
}

#[derive(PartialEq, Eq)]
struct ScoreboardRowKey {
    is_local: bool,
    team_id: TeamId,
    name: String,
    status: &'static str,
    score: String,
    kd: String,
    ping: String,
}

/// Center-screen 4-tick diagonal hitmarker (white body / gold headshot / crimson kill confirm).
struct HitmarkerWidget {
    root: Gd<Control>,
    arms: [Gd<ColorRect>; 4],
    remaining_sec: f32,
    duration_sec: f32,
    base_color: Color,
    arm_length: f32,
    arm_thick: f32,
    inner_gap: f32,
    trigger_count: i32,
    last_kind: &'static str,
}

impl HitmarkerWidget {
    fn build() -> Self {
        let mut root = Control::new_alloc();
        root.set_name("HitmarkerWidget");
        root.set_mouse_filter(MouseFilter::IGNORE);
        root.set_anchors_preset(LayoutPreset::CENTER);
        root.set_visible(false);

        let angles_deg = [45.0f32, 135.0, 225.0, 315.0];
        let mut arms_vec = Vec::with_capacity(4);
        for deg in angles_deg {
            let mut pivot = Control::new_alloc();
            pivot.set_mouse_filter(MouseFilter::IGNORE);
            pivot.set_rotation_degrees(deg);
            let mut tick = ColorRect::new_alloc();
            tick.set_mouse_filter(MouseFilter::IGNORE);
            pivot.add_child(&tick);
            root.add_child(&pivot);
            arms_vec.push(tick);
        }
        let arms: [Gd<ColorRect>; 4] = arms_vec.try_into().expect("4 hitmarker arms");
        Self {
            root,
            arms,
            remaining_sec: 0.0,
            duration_sec: 0.18,
            base_color: Color::from_rgb(1.0, 1.0, 1.0),
            arm_length: 10.0,
            arm_thick: 2.0,
            inner_gap: 7.0,
            trigger_count: 0,
            last_kind: "",
        }
    }

    fn trigger(&mut self, is_headshot: bool, is_kill: bool) {
        self.trigger_count = self.trigger_count.saturating_add(1);
        match (is_headshot, is_kill) {
            (true, true) => {
                self.last_kind = "headshot_kill";
                self.base_color = Color::from_rgb(1.0, 0.28, 0.22);
                self.duration_sec = 0.28;
                self.arm_length = 17.0;
                self.arm_thick = 3.5;
                self.inner_gap = 9.0;
            }
            (false, true) => {
                self.last_kind = "kill";
                self.base_color = Color::from_rgb(1.0, 0.22, 0.26);
                self.duration_sec = 0.26;
                self.arm_length = 15.0;
                self.arm_thick = 3.2;
                self.inner_gap = 8.5;
            }
            (true, false) => {
                self.last_kind = "headshot";
                self.base_color = Color::from_rgb(1.0, 0.84, 0.22);
                self.duration_sec = 0.22;
                self.arm_length = 13.0;
                self.arm_thick = 2.8;
                self.inner_gap = 8.0;
            }
            (false, false) => {
                self.last_kind = "body";
                self.base_color = Color::from_rgb(0.98, 0.98, 1.0);
                self.duration_sec = 0.16;
                self.arm_length = 10.0;
                self.arm_thick = 2.2;
                self.inner_gap = 7.0;
            }
        }
        self.remaining_sec = self.duration_sec;
        self.root.set_visible(true);
        self.apply_visual(1.0);
    }

    fn update(&mut self, dt: f32) {
        if self.remaining_sec <= 0.0 {
            return;
        }
        self.remaining_sec = (self.remaining_sec - dt).max(0.0);
        if self.remaining_sec <= 0.0 {
            self.root.set_visible(false);
            return;
        }
        let alpha = (self.remaining_sec / self.duration_sec.max(0.01)).clamp(0.0, 1.0);
        self.apply_visual(alpha);
    }

    fn reset(&mut self) {
        self.remaining_sec = 0.0;
        self.root.set_visible(false);
    }

    fn apply_visual(&mut self, alpha: f32) {
        let kick = (1.0 - alpha) * 4.5;
        let gap = self.inner_gap + kick;
        let half_t = self.arm_thick * 0.5;
        let col = Color::from_rgba(
            self.base_color.r,
            self.base_color.g,
            self.base_color.b,
            alpha,
        );
        for arm in &mut self.arms {
            arm.set_color(col);
            arm.set_offset(Side::LEFT, -half_t);
            arm.set_offset(Side::RIGHT, half_t);
            arm.set_offset(Side::TOP, -(gap + self.arm_length));
            arm.set_offset(Side::BOTTOM, -gap);
        }
    }
}

/// Radial directional incoming-damage arc around screen center pointing toward `attacker_pos`.
struct DamageIndicatorWidget {
    root: Gd<Control>,
    pivot: Gd<Control>,
    segments: [Gd<ColorRect>; 3],
    attacker_pos: Vector3,
    remaining_sec: f32,
    duration_sec: f32,
    base_color: Color,
    trigger_count: i32,
    last_angle_deg: f32,
}

impl DamageIndicatorWidget {
    fn build() -> Self {
        let mut root = Control::new_alloc();
        root.set_name("DamageIndicatorWidget");
        root.set_mouse_filter(MouseFilter::IGNORE);
        root.set_anchors_preset(LayoutPreset::CENTER);
        root.set_visible(false);

        let mut pivot = Control::new_alloc();
        pivot.set_mouse_filter(MouseFilter::IGNORE);
        root.add_child(&pivot);

        // 3 chevron/arc segments positioned along a 112 px radius ring at the top (-Y = straight ahead)
        let specs = [
            (-26.0f32, -108.0f32, 22.0f32, 7.0f32, -18.0f32),
            (0.0, -114.0, 28.0, 9.0, 0.0),
            (26.0, -108.0, 22.0, 7.0, 18.0),
        ];
        let mut segs_vec = Vec::with_capacity(3);
        for (x, y, w, h, rot_deg) in specs {
            let mut seg = ColorRect::new_alloc();
            seg.set_mouse_filter(MouseFilter::IGNORE);
            seg.set_offset(Side::LEFT, x - w * 0.5);
            seg.set_offset(Side::RIGHT, x + w * 0.5);
            seg.set_offset(Side::TOP, y - h * 0.5);
            seg.set_offset(Side::BOTTOM, y + h * 0.5);
            seg.set_pivot_offset(Vector2::new(w * 0.5, h * 0.5));
            seg.set_rotation_degrees(rot_deg);
            pivot.add_child(&seg);
            segs_vec.push(seg);
        }
        let segments: [Gd<ColorRect>; 3] = segs_vec.try_into().expect("3 damage arc segments");
        Self {
            root,
            pivot,
            segments,
            attacker_pos: Vector3::ZERO,
            remaining_sec: 0.0,
            duration_sec: 0.72,
            base_color: Color::from_rgb(0.98, 0.16, 0.20),
            trigger_count: 0,
            last_angle_deg: 0.0,
        }
    }

    fn trigger(
        &mut self,
        attacker_pos: Vector3,
        local_pos: Vector3,
        local_yaw: f32,
        is_headshot: bool,
    ) {
        self.trigger_count = self.trigger_count.saturating_add(1);
        self.attacker_pos = attacker_pos;
        self.duration_sec = if is_headshot { 0.85 } else { 0.70 };
        self.remaining_sec = self.duration_sec;
        self.base_color = if is_headshot {
            Color::from_rgb(1.0, 0.36, 0.14)
        } else {
            Color::from_rgb(0.98, 0.16, 0.20)
        };
        self.root.set_visible(true);
        self.update_orientation(local_pos, local_yaw, 1.0);
    }

    fn update(&mut self, dt: f32, local_pos: Vector3, local_yaw: f32) {
        if self.remaining_sec <= 0.0 {
            return;
        }
        self.remaining_sec = (self.remaining_sec - dt).max(0.0);
        if self.remaining_sec <= 0.0 {
            self.root.set_visible(false);
            return;
        }
        let alpha = (self.remaining_sec / self.duration_sec.max(0.01)).clamp(0.0, 1.0);
        self.update_orientation(local_pos, local_yaw, alpha);
    }

    fn reset(&mut self) {
        self.remaining_sec = 0.0;
        self.root.set_visible(false);
    }

    fn update_orientation(&mut self, local_pos: Vector3, local_yaw: f32, alpha: f32) {
        let dx = self.attacker_pos.x - local_pos.x;
        let dz = self.attacker_pos.z - local_pos.z;
        let (sin_y, cos_y) = local_yaw.sin_cos();
        // Godot forward = (-sin_y, 0, -cos_y); right = (cos_y, 0, -sin_y)
        let fwd_dot = -sin_y * dx - cos_y * dz;
        let right_dot = cos_y * dx - sin_y * dz;
        let angle_rad = if dx * dx + dz * dz > 1e-6 {
            right_dot.atan2(fwd_dot)
        } else {
            0.0
        };
        self.last_angle_deg = angle_rad.to_degrees();
        self.pivot.set_rotation(angle_rad);
        let col = Color::from_rgba(
            self.base_color.r,
            self.base_color.g,
            self.base_color.b,
            alpha * 0.92,
        );
        for seg in &mut self.segments {
            seg.set_color(col);
        }
    }
}

/// Programmatic Out-of-Game UI Shell (`Home`, `Play`, `Connecting`, `PauseMenu`, `Settings`)
/// and Competitive Arena HUD (dynamic crosshair, hitmarker, directional damage arc, HP,
/// speedometer, K/D, weapon/ammo/reload, arbitrary-length loadout strip, ability cooldown pill,
/// stance badge, tick, killfeed, Match Phase/Team header, Control Point status pill, Spectator
/// bar, Tab Scoreboard, F3 Netgraph, and ESC Net-Sim).
#[derive(GodotClass)]
#[class(base = CanvasLayer)]
pub struct HudController {
    settings: OnReady<Gd<SettingsStore>>,
    net: OnReady<Gd<NetworkManager>>,
    world: OnReady<Gd<GameWorld>>,

    router: UiRouter,
    menu_shell: Option<MenuShell>,
    control_plane: Option<ClientControlPlane>,
    local_weapon_hash_hex: String,

    hud_root: Option<Gd<Control>>,
    crosshair: Option<CrosshairWidget>,
    hitmarker: Option<HitmarkerWidget>,
    damage_indicator: Option<DamageIndicatorWidget>,
    local_hud_pos: Vector3,
    local_hud_yaw: f32,
    hp_label: Option<Gd<Label>>,
    speed_label: Option<Gd<Label>>,
    score_label: Option<Gd<Label>>,
    loadout_label: Option<Gd<Label>>,
    weapon_label: Option<Gd<Label>>,
    ammo_label: Option<Gd<Label>>,
    reload_label: Option<Gd<Label>>,
    ability_panel: Option<Gd<PanelContainer>>,
    ability_label: Option<Gd<Label>>,
    stance_panel: Option<Gd<PanelContainer>>,
    stance_label: Option<Gd<Label>>,
    ability_key_label: String,
    slot1_key_label: String,
    slot2_key_label: String,
    slot3_key_label: String,
    net_label: Option<Gd<Label>>,
    killfeed_label: Option<Gd<Label>>,

    match_header_label: Option<Gd<Label>>,
    objective_panel: Option<Gd<PanelContainer>>,
    objective_label: Option<Gd<Label>>,
    match_banner_panel: Option<Gd<PanelContainer>>,
    match_banner_label: Option<Gd<Label>>,
    spectator_bar_panel: Option<Gd<PanelContainer>>,
    spectator_bar_label: Option<Gd<Label>>,

    scoreboard_center: Option<Gd<CenterContainer>>,
    scoreboard_title_label: Option<Gd<Label>>,
    scoreboard_grid: Option<Gd<GridContainer>>,
    last_scoreboard_rows: Vec<ScoreboardRowKey>,
    forced_scoreboard_visible: bool,

    netgraph_panel: Option<Gd<PanelContainer>>,
    netgraph_label: Option<Gd<Label>>,
    net_sim_bar: Option<Gd<HBoxContainer>>,
    is_client_session: bool,
    has_3d_backdrop: bool,
    show_speedometer: bool,

    killfeed: VecDeque<String>,
    base: Base<CanvasLayer>,
}

#[godot_api]
impl ICanvasLayer for HudController {
    fn init(base: Base<CanvasLayer>) -> Self {
        Self {
            settings: OnReady::from_node("../SettingsStore"),
            net: OnReady::from_node("../NetworkManager"),
            world: OnReady::from_node("../GameWorld"),
            router: UiRouter::new(),
            menu_shell: None,
            control_plane: None,
            local_weapon_hash_hex: String::new(),
            hud_root: None,
            crosshair: None,
            hitmarker: None,
            damage_indicator: None,
            local_hud_pos: Vector3::ZERO,
            local_hud_yaw: 0.0,
            hp_label: None,
            speed_label: None,
            score_label: None,
            loadout_label: None,
            weapon_label: None,
            ammo_label: None,
            reload_label: None,
            ability_panel: None,
            ability_label: None,
            stance_panel: None,
            stance_label: None,
            ability_key_label: "E".to_string(),
            slot1_key_label: "1".to_string(),
            slot2_key_label: "2".to_string(),
            slot3_key_label: "3".to_string(),
            net_label: None,
            killfeed_label: None,
            match_header_label: None,
            objective_panel: None,
            objective_label: None,
            match_banner_panel: None,
            match_banner_label: None,
            spectator_bar_panel: None,
            spectator_bar_label: None,
            scoreboard_center: None,
            scoreboard_title_label: None,
            scoreboard_grid: None,
            last_scoreboard_rows: Vec::new(),
            forced_scoreboard_visible: false,
            netgraph_panel: None,
            netgraph_label: None,
            net_sim_bar: None,
            is_client_session: false,
            has_3d_backdrop: false,
            show_speedometer: true,
            killfeed: VecDeque::with_capacity(6),
            base,
        }
    }

    fn process(&mut self, delta: f64) {
        let dt = (delta as f32).clamp(0.0, 0.05);
        if let Some(hm) = &mut self.hitmarker {
            hm.update(dt);
        }
        if let Some(dmg) = &mut self.damage_indicator {
            dmg.update(dt, self.local_hud_pos, self.local_hud_yaw);
        }
        let now_ms = Time::singleton().get_ticks_msec();
        let actions = if let Some(cp) = &mut self.control_plane {
            cp.step(now_ms)
        } else {
            Vec::new()
        };
        if !actions.is_empty() {
            self.handle_control_plane_actions(actions);
        }
    }

    fn ready(&mut self) {
        {
            let world = self.world.bind();
            self.has_3d_backdrop = world.has_menu_backdrop_scene();
            self.local_weapon_hash_hex = world.get_weapon_content_hash_hex().to_string();
        }
        let (initial_map_id, initial_mode_id, is_dedicated) = {
            let net = self.net.bind();
            let srv = net.server_config();
            (
                srv.map_id.clone(),
                srv.match_config.mode_id,
                net.is_dedicated_server(),
            )
        };
        self.router.select_map(&initial_map_id);
        self.router.select_mode(initial_mode_id);
        self.build_in_game_hud();

        let mut menu_root = Control::new_alloc();
        menu_root.set_mouse_filter(MouseFilter::IGNORE);
        menu_root.set_anchors_preset(LayoutPreset::FULL_RECT);
        self.base_mut().add_child(&menu_root);

        let me = self.to_gd();
        let shell = MenuShell::build(
            &mut menu_root,
            me.clone(),
            self.net.clone(),
            self.world.clone(),
            self.settings.clone(),
        );
        self.menu_shell = Some(shell);

        if !is_dedicated {
            let (backend_url, ca_file, auth_cfg_path) = {
                let s = self.settings.bind();
                let cfg_path = s.get_config_path().to_string();
                let derived_auth = if cfg_path == "user://settings.cfg" {
                    None
                } else {
                    let p = std::path::Path::new(&cfg_path);
                    let sibling = p
                        .parent()
                        .unwrap_or_else(|| std::path::Path::new("."))
                        .join("auth.cfg");
                    Some(sibling.to_string_lossy().to_string())
                };
                (
                    s.effective_backend_url(),
                    s.backend_ca_file().map(str::to_string),
                    derived_auth,
                )
            };
            let mut node_self = me.clone().upcast::<Node>();
            self.control_plane = Some(ClientControlPlane::attach(
                &mut node_self,
                backend_url,
                ca_file.as_deref(),
                auth_cfg_path,
            ));
        }

        let store = self.settings.clone();
        store
            .signals()
            .settings_changed()
            .connect_other(&me, Self::apply_settings_to_hud);

        self.apply_settings_to_hud();
        self.sync_control_plane_ui();
        self.sync_router_views();
    }

    fn input(&mut self, event: Gd<InputEvent>) {
        // Intercept keybind capture before GUI controls consume mouse buttons or Space/Enter/Tab.
        let Some(action) = self.menu_shell.as_ref().and_then(|s| s.capturing_bind) else {
            return;
        };
        if let Ok(key_ev) = event.clone().try_cast::<InputEventKey>() {
            if !key_ev.is_pressed() || key_ev.is_echo() {
                return;
            }
            let raw_code = key_ev.get_physical_keycode().ord() as u32;
            let code = if raw_code != 0 {
                raw_code
            } else {
                key_ev.get_keycode().ord() as u32
            };
            if code == KEY_ESCAPE {
                if let Some(shell) = &mut self.menu_shell {
                    shell.capturing_bind = None;
                    shell.set_settings_feedback("Keybind capture cancelled.");
                    shell.refresh_bind_labels();
                }
                self.mark_input_handled();
                return;
            }
            self.finish_keybind_capture(action, InputBinding::Key(code));
            self.mark_input_handled();
            return;
        }
        if let Ok(mouse_ev) = event.try_cast::<InputEventMouseButton>() {
            if !mouse_ev.is_pressed() {
                return;
            }
            let btn = mouse_ev.get_button_index().ord();
            if (1..=5).contains(&btn) {
                self.finish_keybind_capture(action, InputBinding::MouseButton(btn as u8));
                self.mark_input_handled();
            }
        }
    }

    fn unhandled_input(&mut self, event: Gd<InputEvent>) {
        if self
            .menu_shell
            .as_ref()
            .is_some_and(|s| s.capturing_bind.is_some())
        {
            return;
        }

        // Toggle Netgraph [F3] while in a match (both InGame and PauseMenu).
        if self.router.is_in_session() && event.is_action_pressed("toggle_netgraph") {
            let next_visible = !self.is_netgraph_visible();
            self.set_netgraph_visible(next_visible);
            return;
        }

        // ESC navigation across every screen.
        if !event.is_action_pressed("ui_cancel") {
            return;
        }
        let was_connecting = matches!(self.router.screen(), UiScreen::Connecting { .. });
        let was_demo_playback = self.router.is_in_demo_playback();
        if self.router.on_escape_pressed() {
            if was_connecting {
                // Defer ENet close so session_closed -> GameWorld::clear_world -> hud.clear_killfeed
                // cannot re-enter HudController while this &mut self borrow is active.
                self.net.clone().call_deferred("close_session", &[]);
            }
            if was_demo_playback {
                // Defer stop_demo_playback so clear_world -> hud.clear_killfeed never re-borrows HudController.
                self.world.clone().call_deferred("stop_demo_playback", &[]);
                self.refresh_replays_list();
            }
            self.sync_router_views();
        }
    }
}

#[godot_api]
impl HudController {
    #[func]
    pub fn set_netgraph_visible(&mut self, visible: bool) {
        if let Some(panel) = &mut self.netgraph_panel {
            panel.set_visible(visible);
        }
        let show_sim = !self.router.is_capturing_gameplay_input() && self.router.is_in_session();
        self.sync_net_sim_bar_visibility(show_sim);
    }

    #[func]
    pub fn set_net_sim_bar_visible(&mut self, visible: bool) {
        if let Some(bar) = &mut self.net_sim_bar {
            bar.set_visible(visible && self.is_client_session);
        }
    }

    #[func]
    pub fn set_scoreboard_visible(&mut self, visible: bool) {
        self.forced_scoreboard_visible = visible;
        if let Some(center) = &mut self.scoreboard_center {
            center.set_visible(visible);
        }
    }

    #[func]
    pub fn get_lobby_status(&self) -> GString {
        GString::from(self.router.status_banner())
    }

    #[func]
    pub fn get_active_screen(&self) -> GString {
        GString::from(self.router.screen_id())
    }

    #[func]
    pub fn navigate_home(&mut self) {
        self.router.go_home();
        self.sync_router_views();
    }

    #[func]
    pub fn navigate_play(&mut self) {
        self.router.open_play();
        self.sync_router_views();
    }

    #[func]
    pub fn navigate_replays(&mut self) {
        self.router.set_status_banner("");
        self.router.open_replays();
        self.refresh_replays_list();
        self.sync_router_views();
    }

    #[func]
    pub fn refresh_replays_list(&mut self) {
        let world = self.world.clone();
        if let Some(shell) = &mut self.menu_shell {
            shell.refresh_replays(world);
        }
    }

    #[func]
    pub fn navigate_settings(&mut self) {
        let saved = self.settings.bind().current().clone();
        if let Some(shell) = &mut self.menu_shell {
            shell.load_settings_draft(&saved);
        }
        self.router.open_settings();
        self.sync_router_views();
    }

    #[func]
    pub fn close_settings_screen(&mut self) {
        self.router.close_settings();
        self.sync_router_views();
    }

    #[func]
    pub fn select_settings_tab(&mut self, tab_idx: i32) {
        if let Some(shell) = &mut self.menu_shell {
            shell.select_settings_tab(tab_idx.max(0) as usize);
        }
    }

    #[func]
    pub fn select_play_mode(&mut self, mode_id: i32) {
        let Ok(m) = u8::try_from(mode_id) else {
            return;
        };
        if self.router.select_mode(m) {
            let default_score = self.router.selected_mode().default_config.score_limit;
            if let Some(shell) = &mut self.menu_shell {
                shell.set_host_score_limit(default_score);
            }
            self.sync_router_views();
        }
    }

    #[func]
    pub fn select_play_map(&mut self, map_id: GString) {
        if self.router.select_map(&map_id.to_string()) {
            self.sync_router_views();
        }
    }

    #[func]
    pub fn get_selected_map_id(&self) -> GString {
        GString::from(self.router.selected_map().id)
    }

    #[func]
    pub fn get_selected_mode_id(&self) -> i32 {
        i32::from(self.router.selected_mode().mode_id)
    }

    #[func]
    pub fn get_match_header_text(&self) -> GString {
        self.match_header_label
            .as_ref()
            .map(|l| l.get_text())
            .unwrap_or_default()
    }

    #[func]
    pub fn get_objective_hud_text(&self) -> GString {
        self.objective_label
            .as_ref()
            .map(|l| l.get_text())
            .unwrap_or_default()
    }

    #[func]
    pub fn get_ammo_hud_text(&self) -> GString {
        self.ammo_label
            .as_ref()
            .map(|l| l.get_text())
            .unwrap_or_default()
    }

    #[func]
    pub fn is_crosshair_visible(&self) -> bool {
        self.crosshair
            .as_ref()
            .is_some_and(|ch| ch.root.is_visible())
    }

    #[func]
    pub fn open_pause_menu(&mut self) {
        if *self.router.screen() == UiScreen::InGame {
            self.router.on_escape_pressed();
            self.sync_router_views();
        }
    }

    #[func]
    pub fn resume_from_pause(&mut self) {
        if *self.router.screen() == UiScreen::PauseMenu {
            self.router.on_escape_pressed();
            self.sync_router_views();
        }
    }

    #[func]
    pub fn cancel_connecting_ui(&mut self) {
        self.router.cancel_connecting();
        self.sync_router_views();
    }

    #[func]
    pub fn set_host_match_inputs(
        &mut self,
        score_limit: i32,
        match_sec: i32,
        warmup_sec: i32,
        min_players: i32,
    ) {
        if let Some(shell) = &mut self.menu_shell {
            shell.set_host_inputs(score_limit, match_sec, warmup_sec, min_players);
        }
    }

    /// Triggers Host & Play using the current Play screen fields (exposed for E2E verification).
    /// Defers `NetworkManager::start_server` so `session_started` never re-borrows `HudController`.
    #[func]
    pub fn trigger_host_from_play(&mut self) -> i32 {
        let Some(shell) = &self.menu_shell else {
            return Error::ERR_UNCONFIGURED.ord();
        };
        let (pname, port_str, score_limit, match_sec, warmup_sec, min_players) =
            shell.host_config_from_inputs();
        let Some(port) = parse_port_str(&port_str) else {
            self.set_lobby_status("Enter a port number between 1 and 65535.");
            return Error::ERR_INVALID_PARAMETER.ord();
        };
        let selected_map_id = self.get_selected_map_id();
        let selected_mode_id = self.get_selected_mode_id();
        {
            let mut net = self.net.bind_mut();
            net.set_player_name(GString::from(pname.as_str()));
            net.set_host_map_and_mode(selected_map_id, selected_mode_id);
            net.set_host_match_config(score_limit, match_sec, warmup_sec, min_players);
        }
        self.net
            .clone()
            .call_deferred("start_server", &[port.to_variant(), false.to_variant()]);
        Error::OK.ord()
    }

    #[func]
    pub fn get_loadout_hud_text(&self) -> GString {
        self.loadout_label
            .as_ref()
            .map(|l| l.get_text())
            .unwrap_or_default()
    }

    #[func]
    pub fn get_ability_hud_text(&self) -> GString {
        self.ability_label
            .as_ref()
            .map(|l| l.get_text())
            .unwrap_or_default()
    }

    #[func]
    pub fn get_hitmarker_count(&self) -> i32 {
        self.hitmarker.as_ref().map_or(0, |h| h.trigger_count)
    }

    #[func]
    pub fn get_last_hitmarker_kind(&self) -> GString {
        GString::from(self.hitmarker.as_ref().map_or("", |h| h.last_kind))
    }

    #[func]
    pub fn is_hitmarker_visible(&self) -> bool {
        self.hitmarker
            .as_ref()
            .is_some_and(|h| h.root.is_visible())
    }

    #[func]
    pub fn get_damage_indicator_count(&self) -> i32 {
        self.damage_indicator
            .as_ref()
            .map_or(0, |d| d.trigger_count)
    }

    #[func]
    pub fn get_last_damage_angle_deg(&self) -> f32 {
        self.damage_indicator
            .as_ref()
            .map_or(0.0, |d| d.last_angle_deg)
    }

    #[func]
    pub fn is_damage_indicator_visible(&self) -> bool {
        self.damage_indicator
            .as_ref()
            .is_some_and(|d| d.root.is_visible())
    }

    // --- Control Plane (Auth, Matchmaking, Rejoin, Server Browser) ---

    #[func]
    pub fn open_auth_modal(&mut self, register_mode: bool) {
        let backend_url = self
            .control_plane
            .as_ref()
            .map(|c| c.backend_url().to_string())
            .unwrap_or_else(|| self.settings.bind().effective_backend_url());
        if let Some(shell) = &mut self.menu_shell {
            shell.open_auth_modal(register_mode, &backend_url);
        }
    }

    #[func]
    pub fn close_auth_modal(&mut self) {
        if let Some(shell) = &mut self.menu_shell {
            shell.close_auth_modal();
        }
    }

    #[func]
    pub fn submit_auth_modal(&mut self) {
        let Some((is_register, username, password, display_name, allow_insecure)) =
            self.menu_shell.as_ref().map(MenuShell::auth_modal_inputs)
        else {
            return;
        };
        if is_register {
            self.auth_register(
                GString::from(username.as_str()),
                GString::from(password.as_str()),
                GString::from(display_name.as_str()),
                allow_insecure,
            );
        } else {
            self.auth_login(
                GString::from(username.as_str()),
                GString::from(password.as_str()),
                allow_insecure,
            );
        }
    }

    #[func]
    pub fn auth_register(
        &mut self,
        username: GString,
        password: GString,
        display_name: GString,
        allow_insecure_http: bool,
    ) {
        if let Some(cp) = &mut self.control_plane {
            let _ = cp.register(
                &username.to_string(),
                &password.to_string(),
                &display_name.to_string(),
                allow_insecure_http,
            );
        }
        self.sync_control_plane_ui();
    }

    #[func]
    pub fn auth_login(
        &mut self,
        username: GString,
        password: GString,
        allow_insecure_http: bool,
    ) {
        if let Some(cp) = &mut self.control_plane {
            let _ = cp.login(
                &username.to_string(),
                &password.to_string(),
                allow_insecure_http,
            );
        }
        self.sync_control_plane_ui();
    }

    #[func]
    pub fn auth_play_guest(&mut self, display_name: GString) {
        let mut name = display_name.to_string();
        if name.trim().is_empty() {
            name = self.settings.bind().get_player_name().to_string();
        }
        if let Some(cp) = &mut self.control_plane {
            let _ = cp.play_as_guest(&name);
        }
        self.sync_control_plane_ui();
    }

    #[func]
    pub fn auth_sign_out(&mut self, all_sessions: bool) {
        if let Some(cp) = &mut self.control_plane {
            cp.sign_out(all_sessions);
        }
        self.sync_control_plane_ui();
    }

    #[func]
    pub fn auth_refresh_profile(&mut self) {
        if let Some(cp) = &mut self.control_plane {
            cp.refresh_profile();
            cp.poll_matchmaking_once();
        }
        self.sync_control_plane_ui();
    }

    #[func]
    pub fn mm_toggle_search(&mut self) {
        let searching = self
            .control_plane
            .as_ref()
            .is_some_and(ClientControlPlane::is_searching);
        if searching {
            self.mm_cancel_search();
        } else {
            let mode_id = self.get_selected_mode_id();
            let region = self
                .menu_shell
                .as_ref()
                .map(MenuShell::mm_region_text)
                .unwrap_or_else(|| "local".to_string());
            self.mm_find_match(mode_id, GString::from(region.as_str()));
        }
    }

    #[func]
    pub fn mm_find_match(&mut self, mode_id: i32, region: GString) {
        let Ok(mode_u8) = u8::try_from(mode_id) else {
            return;
        };
        let weapon_hash_hex = self.local_weapon_hash_hex.clone();
        let fallback_name = self.settings.bind().get_player_name().to_string();
        let reg_str = region.to_string();
        let reg_clean = if reg_str.trim().is_empty() {
            "local"
        } else {
            reg_str.trim()
        };
        if let Some(cp) = &mut self.control_plane {
            cp.find_match(mode_u8, reg_clean, &weapon_hash_hex, &fallback_name);
        }
        self.sync_control_plane_ui();
    }

    #[func]
    pub fn mm_cancel_search(&mut self) {
        if let Some(cp) = &mut self.control_plane {
            cp.cancel_matchmaking();
        }
        self.sync_control_plane_ui();
    }

    #[func]
    pub fn mm_rejoin_match(&mut self) {
        let action = self
            .control_plane
            .as_mut()
            .and_then(ClientControlPlane::trigger_rejoin);
        if let Some(act) = action {
            self.handle_control_plane_actions(vec![act]);
        }
        self.sync_control_plane_ui();
    }

    #[func]
    pub fn servers_refresh(&mut self) {
        if let Some(cp) = &mut self.control_plane {
            cp.refresh_servers();
        }
        self.sync_control_plane_ui();
    }

    #[func]
    pub fn servers_join(&mut self, server_id: GString) {
        let fallback_name = self.settings.bind().get_player_name().to_string();
        let action = self
            .control_plane
            .as_mut()
            .and_then(|cp| cp.join_browser_server(&server_id.to_string(), &fallback_name));
        if let Some(act) = action {
            self.handle_control_plane_actions(vec![act]);
        }
        self.sync_control_plane_ui();
    }

    #[func]
    pub fn get_control_plane_state(&self) -> GString {
        let Some(cp) = &self.control_plane else {
            return GString::from("{}");
        };
        let state = json!({
            "backend_url": cp.backend_url(),
            "signed_in": cp.session().is_some(),
            "account_id": cp.session().map(|s| s.account_id.as_str()).unwrap_or(""),
            "username": cp.session().map(|s| s.username.as_str()).unwrap_or(""),
            "display_name": cp.session().map(|s| s.display_name.as_str()).unwrap_or(""),
            "is_guest": cp.session().is_some_and(|s| s.is_guest),
            "profile": cp.profile().map(|p| json!({
                "wins": p.wins,
                "losses": p.losses,
                "abandons": p.abandons,
                "kills": p.kills,
                "deaths": p.deaths,
                "matches_played": p.matches_played,
            })),
            "queue_state": cp.queue_state(),
            "queue_status": cp.queue_status_text(),
            "auth_feedback": cp.auth_feedback(),
            "rejoin_available": cp.rejoin_offer().is_some(),
            "rejoin_match_id": cp.rejoin_offer().map(|r| r.match_id.as_str()).unwrap_or(""),
            "server_count": cp.servers().len(),
            "server_browser_status": cp.server_browser_status(),
        });
        GString::from(state.to_string().as_str())
    }
}

impl HudController {
    fn handle_control_plane_actions(&mut self, actions: Vec<ClientControlAction>) {
        let mut need_ui_sync = false;
        for action in actions {
            match action {
                ClientControlAction::ConnectWithTicket {
                    host,
                    port,
                    join_ticket,
                    target_label,
                } => {
                    if let Some(sess) = self.control_plane.as_ref().and_then(|c| c.session()) {
                        self.net
                            .bind_mut()
                            .set_player_name(GString::from(sess.display_name.as_str()));
                    }
                    self.begin_connecting(
                        &target_label,
                        &format!("Connecting to {target_label}..."),
                    );
                    self.net.clone().call_deferred(
                        "join_server_with_ticket",
                        &[
                            GString::from(host.as_str()).to_variant(),
                            i32::from(port).to_variant(),
                            GString::from(join_ticket.as_str()).to_variant(),
                        ],
                    );
                    need_ui_sync = true;
                }
                ClientControlAction::StatusNotice(msg) => {
                    self.set_lobby_status(&msg);
                    need_ui_sync = true;
                }
                ClientControlAction::UiDirty => {
                    need_ui_sync = true;
                }
            }
        }
        if need_ui_sync {
            self.sync_control_plane_ui();
        }
    }

    fn sync_control_plane_ui(&mut self) {
        let me = self.to_gd();
        if let (Some(cp), Some(shell)) = (&self.control_plane, &mut self.menu_shell) {
            shell.sync_control_plane(cp, &self.local_weapon_hash_hex, me);
        }
    }

    pub fn trigger_hitmarker(&mut self, is_headshot: bool, is_kill: bool) {
        if let Some(hm) = &mut self.hitmarker {
            hm.trigger(is_headshot, is_kill);
        }
    }

    pub fn trigger_damage_indicator(
        &mut self,
        attacker_pos: Vector3,
        local_pos: Vector3,
        local_yaw: f32,
        is_headshot: bool,
    ) {
        self.local_hud_pos = local_pos;
        self.local_hud_yaw = local_yaw;
        if let Some(dmg) = &mut self.damage_indicator {
            dmg.trigger(attacker_pos, local_pos, local_yaw, is_headshot);
        }
    }

    pub fn update_local_pose_for_hud(&mut self, local_pos: Vector3, local_yaw: f32) {
        self.local_hud_pos = local_pos;
        self.local_hud_yaw = local_yaw;
    }

    pub fn is_netgraph_visible(&self) -> bool {
        self.netgraph_panel
            .as_ref()
            .is_some_and(|p| p.is_visible())
    }

    pub fn show_lobby(&mut self, status: &str) {
        self.is_client_session = false;
        self.reset_match_hud_state();
        self.router.on_session_ended(status);
        if let Some(cp) = &mut self.control_plane {
            cp.on_returned_to_menu();
        }
        self.sync_control_plane_ui();
        self.sync_router_views();
    }

    pub fn set_lobby_status(&mut self, status: &str) {
        if matches!(self.router.screen(), UiScreen::Connecting { .. }) {
            self.router.update_connecting_status(status);
        } else {
            self.router.set_status_banner(status);
        }
        if let Some(shell) = &mut self.menu_shell {
            shell.sync_screen(&self.router, self.has_3d_backdrop);
        }
    }

    pub fn begin_connecting(&mut self, target: &str, status: &str) {
        self.router.begin_connecting(target, status);
        self.sync_router_views();
    }

    pub fn show_in_game_hud(&mut self, is_client: bool) {
        self.is_client_session = is_client;
        self.reset_match_hud_state();
        self.router.on_session_active();
        let show_ng = self.settings.bind().current().show_netgraph_on_join;
        if let Some(panel) = &mut self.netgraph_panel {
            panel.set_visible(show_ng);
        }
        self.sync_router_views();
    }

    pub fn set_replays_status(&mut self, status: &str) {
        self.router.set_status_banner(status);
        if let Some(shell) = &mut self.menu_shell {
            shell.sync_screen(&self.router, self.has_3d_backdrop);
        }
    }

    pub fn enter_demo_playback_ui(&mut self) {
        self.is_client_session = false;
        self.reset_match_hud_state();
        self.router.begin_demo_playback();
        if let Some(panel) = &mut self.netgraph_panel {
            panel.set_visible(false);
        }
        self.sync_router_views();
    }

    pub fn exit_demo_playback_ui(&mut self, reason: &str) {
        self.reset_match_hud_state();
        self.router.exit_demo_playback(reason);
        self.refresh_replays_list();
        self.sync_router_views();
    }

    pub fn update_demo_transport_hud(&mut self, snap: DemoTransportSnapshot) {
        if let Some(shell) = &mut self.menu_shell {
            shell.update_demo_transport(&snap);
        }
    }

    pub(crate) fn with_menu_shell<R>(&mut self, f: impl FnOnce(&mut MenuShell) -> R) -> Option<R> {
        self.menu_shell.as_mut().map(f)
    }

    fn finish_keybind_capture(&mut self, action: KeybindAction, binding: InputBinding) {
        let Some(shell) = &mut self.menu_shell else {
            return;
        };
        let msg = match shell.settings_draft.keybinds.rebind(action, binding) {
            RebindOutcome::Bound => format!(
                "Bound '{}' to {} (click Apply & Save to persist).",
                action.display_name(),
                binding.display_label()
            ),
            RebindOutcome::SwappedWith(other) => format!(
                "Bound '{}' to {} (swapped with '{}').",
                action.display_name(),
                binding.display_label(),
                other.display_name()
            ),
            RebindOutcome::RejectedReserved => "ESC is reserved for pause/back.".to_string(),
            RebindOutcome::RejectedInvalid => "Unsupported key or button.".to_string(),
        };
        shell.capturing_bind = None;
        shell.set_settings_feedback(&msg);
        shell.refresh_bind_labels();
    }

    fn mark_input_handled(&self) {
        if let Some(mut vp) = self.base().get_viewport() {
            vp.set_input_as_handled();
        }
    }

    fn apply_settings_to_hud(&mut self) {
        let (cfg, effective_backend_url) = {
            let s = self.settings.bind();
            (s.current().clone(), s.effective_backend_url())
        };
        let active_name = self.net.bind().local_player_name().to_string();
        self.show_speedometer = cfg.show_speedometer;
        self.ability_key_label = cfg
            .keybinds
            .get(KeybindAction::AbilityPrimary)
            .display_label();
        self.slot1_key_label = cfg
            .keybinds
            .get(KeybindAction::WeaponSlot1)
            .display_label();
        self.slot2_key_label = cfg
            .keybinds
            .get(KeybindAction::WeaponSlot2)
            .display_label();
        self.slot3_key_label = cfg
            .keybinds
            .get(KeybindAction::WeaponSlot3)
            .display_label();
        if let Some(ch) = &mut self.crosshair {
            ch.apply(cfg.crosshair);
        }
        if let Some(lbl) = &mut self.speed_label
            && !self.show_speedometer
        {
            lbl.set_visible(false);
        }
        if let Some(cp) = &mut self.control_plane {
            cp.set_backend_url(effective_backend_url);
        }
        if let Some(shell) = &mut self.menu_shell {
            shell.sync_from_saved_settings(&cfg, &active_name);
        }
        self.sync_control_plane_ui();
    }

    pub fn is_capturing_gameplay_input(&self) -> bool {
        self.router.is_capturing_gameplay_input()
    }

    fn sync_router_views(&mut self) {
        let in_session = self.router.is_in_session();
        let in_demo = self.router.is_in_demo_playback();
        let capturing = self.router.is_capturing_gameplay_input();

        if let Some(hud) = &mut self.hud_root {
            hud.set_visible(in_session || in_demo);
        }
        if !capturing
            && let Some(ch) = &mut self.crosshair
        {
            ch.set_visible(false);
        }
        if matches!(self.router.screen(), UiScreen::PauseMenu) {
            let recording = self.world.bind().is_recording_demo();
            if let Some(shell) = &mut self.menu_shell {
                shell.set_pause_recording_state(recording);
            }
        }
        if let Some(shell) = &mut self.menu_shell {
            shell.sync_screen(&self.router, self.has_3d_backdrop);
        }
        self.sync_net_sim_bar_visibility(in_session && !capturing);

        Input::singleton().set_mouse_mode(if capturing {
            MouseMode::CAPTURED
        } else {
            MouseMode::VISIBLE
        });
    }

    fn reset_match_hud_state(&mut self) {
        self.forced_scoreboard_visible = false;
        self.last_scoreboard_rows.clear();
        if let Some(grid) = &mut self.scoreboard_grid {
            for mut child in grid.get_children().iter_shared() {
                grid.remove_child(&child);
                child.queue_free();
            }
        }
        if let Some(center) = &mut self.scoreboard_center {
            center.set_visible(false);
        }
        if let Some(panel) = &mut self.match_banner_panel {
            panel.set_visible(false);
        }
        if let Some(panel) = &mut self.objective_panel {
            panel.set_visible(false);
        }
        if let Some(panel) = &mut self.spectator_bar_panel {
            panel.set_visible(false);
        }
        if let Some(lbl) = &mut self.match_header_label {
            lbl.set_text("WARMUP");
        }
        if let Some(ch) = &mut self.crosshair {
            ch.set_visible(true);
        }
        if let Some(hm) = &mut self.hitmarker {
            hm.reset();
        }
        if let Some(dmg) = &mut self.damage_indicator {
            dmg.reset();
        }
        if let Some(lbl) = &mut self.hp_label {
            lbl.set_visible(true);
        }
        if let Some(lbl) = &mut self.speed_label {
            lbl.set_visible(self.show_speedometer);
        }
        if let Some(lbl) = &mut self.score_label {
            lbl.set_visible(true);
        }
        if let Some(lbl) = &mut self.loadout_label {
            lbl.set_visible(true);
        }
        if let Some(lbl) = &mut self.weapon_label {
            lbl.set_visible(true);
        }
        if let Some(lbl) = &mut self.ammo_label {
            lbl.set_visible(true);
        }
        if let Some(lbl) = &mut self.reload_label {
            lbl.set_visible(false);
        }
        if let Some(panel) = &mut self.ability_panel {
            panel.set_visible(true);
        }
    }

    pub fn update_stats(&mut self, s: HudStatsSnapshot) {
        let capturing = self.router.is_capturing_gameplay_input();
        if let Some(ch) = &mut self.crosshair {
            ch.apply_dynamic_spread(s.spread_deg, s.ads_alpha);
            ch.set_visible(s.show_combat_hud && capturing && s.ads_alpha < 0.72);
        }
        if let Some(lbl) = &mut self.hp_label {
            lbl.set_visible(s.show_combat_hud);
            lbl.set_text(&format!("HP  {}", s.hp));
        }
        if let Some(lbl) = &mut self.speed_label {
            lbl.set_visible(s.show_combat_hud && self.show_speedometer);
            lbl.set_text(&format!("{:.1} m/s", s.horiz_speed));
        }
        if let Some(lbl) = &mut self.score_label {
            lbl.set_visible(s.show_combat_hud);
            lbl.set_text(&format!("K {} / D {}", s.kills, s.deaths));
        }
        if let Some(lbl) = &mut self.loadout_label {
            let show_strip = s.show_combat_hud && !s.loadout_slots.is_empty();
            lbl.set_visible(show_strip);
            if show_strip {
                let formatted = s
                    .loadout_slots
                    .iter()
                    .map(|(num, name, active)| {
                        let key_lbl = match *num {
                            1 => self.slot1_key_label.as_str(),
                            2 => self.slot2_key_label.as_str(),
                            3 => self.slot3_key_label.as_str(),
                            _ => "",
                        };
                        let upper = name.to_ascii_uppercase();
                        let tag = if key_lbl.is_empty() {
                            format!("[{num}]")
                        } else {
                            format!("[{key_lbl}]")
                        };
                        if *active {
                            format!("▶ {tag} {upper}")
                        } else {
                            format!("{tag} {upper}")
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("   ");
                lbl.set_text(&formatted);
            }
        }
        if let Some(lbl) = &mut self.weapon_label {
            lbl.set_visible(s.show_combat_hud);
            lbl.set_text(&s.weapon_name);
        }
        if let Some(lbl) = &mut self.ammo_label {
            lbl.set_visible(s.show_combat_hud);
            if s.is_melee {
                lbl.set_text("MELEE");
                lbl.add_theme_color_override("font_color", Color::from_rgb(0.65, 0.94, 1.0));
            } else {
                lbl.set_text(&format!("{} / {}", s.ammo_in_mag, s.ammo_reserve));
                let color = if s.ammo_in_mag == 0 {
                    Color::from_rgb(1.0, 0.35, 0.35)
                } else if s.ammo_in_mag <= 8 {
                    Color::from_rgb(1.0, 0.80, 0.30)
                } else {
                    Color::from_rgb(0.95, 0.98, 1.0)
                };
                lbl.add_theme_color_override("font_color", color);
            }
        }
        if let Some(lbl) = &mut self.reload_label {
            if s.show_combat_hud
                && let Some(prog) = s.reload_progress
            {
                let pct = (prog.clamp(0.0, 1.0) * 100.0).round() as u32;
                lbl.set_text(&format!("RELOADING  {pct}%"));
                lbl.add_theme_color_override("font_color", Color::from_rgb(1.0, 0.85, 0.30));
                lbl.set_visible(true);
            } else if s.show_combat_hud && s.is_swapping {
                lbl.set_text("SWAPPING");
                lbl.add_theme_color_override("font_color", Color::from_rgb(0.55, 0.92, 1.0));
                lbl.set_visible(true);
            } else {
                lbl.set_visible(false);
            }
        }
        if let (Some(panel), Some(lbl)) = (&mut self.ability_panel, &mut self.ability_label) {
            let show_ab = s.show_combat_hud && !s.ability_short_name.is_empty();
            panel.set_visible(show_ab);
            if show_ab {
                let key = &self.ability_key_label;
                let (status, color) = if s.ability_is_active {
                    ("ACTIVE".to_string(), Color::from_rgb(1.0, 0.88, 0.35))
                } else if s.ability_charges >= s.ability_max_charges {
                    (
                        format!("{}/{} READY", s.ability_charges, s.ability_max_charges),
                        Color::from_rgb(0.45, 0.95, 1.0),
                    )
                } else {
                    let color = if s.ability_charges > 0 {
                        Color::from_rgb(0.75, 0.92, 1.0)
                    } else {
                        Color::from_rgb(1.0, 0.52, 0.42)
                    };
                    (
                        format!(
                            "{}/{} ({:.1}s)",
                            s.ability_charges,
                            s.ability_max_charges,
                            s.ability_cooldown_sec.max(0.1)
                        ),
                        color,
                    )
                };
                lbl.set_text(&format!("[{key}] {}  •  {status}", s.ability_short_name));
                lbl.add_theme_color_override("font_color", color);
            }
        }
        if let (Some(panel), Some(lbl)) = (&mut self.stance_panel, &mut self.stance_label) {
            let show_stance = s.show_combat_hud && !s.stance_label.is_empty();
            panel.set_visible(show_stance);
            if show_stance {
                let (base_text, color) = match s.stance_label {
                    "SLIDE" => ("STANCE  •  SLIDE", Color::from_rgb(1.0, 0.88, 0.35)),
                    "CROUCH" => ("STANCE  •  CROUCH", Color::from_rgb(0.45, 0.92, 1.0)),
                    "PRONE" => ("STANCE  •  PRONE", Color::from_rgb(1.0, 0.66, 0.34)),
                    "SUPINE" => ("STANCE  •  SUPINE", Color::from_rgb(0.96, 0.56, 0.88)),
                    "DIVE" => ("STANCE  •  DIVE", Color::from_rgb(1.0, 0.52, 0.28)),
                    "WALLRUN" => ("STANCE  •  WALLRUN", Color::from_rgb(0.36, 0.96, 0.76)),
                    "MANTLE" => ("STANCE  •  MANTLE", Color::from_rgb(0.70, 0.82, 1.0)),
                    _ => ("STANCE  •  STAND", Color::from_rgb(0.84, 0.90, 0.96)),
                };
                if s.lean_amount <= -0.15 {
                    lbl.set_text(&format!("{base_text}  |  LEAN L"));
                } else if s.lean_amount >= 0.15 {
                    lbl.set_text(&format!("{base_text}  |  LEAN R"));
                } else {
                    lbl.set_text(base_text);
                }
                lbl.add_theme_color_override("font_color", color);
            }
        }
        if let Some(lbl) = &mut self.net_label {
            lbl.set_text(&format!(
                "TICK {}  |  PLAYERS {}  |  64 Hz",
                s.server_tick, s.player_count
            ));
        }
    }

    pub fn update_match_hud(
        &mut self,
        state: MatchStateSnapshot,
        winner_name: Option<&str>,
        active_count: usize,
        ready_count: usize,
        spectator_hint: Option<&str>,
    ) {
        let secs_rem = state.phase_ticks_remaining.div_ceil(SimConfig::DEFAULT.tick_rate);
        let mins = secs_rem / 60;
        let secs = secs_rem % 60;
        let is_team = is_team_mode_id(state.mode_id);
        let alpha_score = state.team_scores[0];
        let bravo_score = state.team_scores[1];

        if let Some(lbl) = &mut self.match_header_label {
            let text = if is_team {
                match state.phase {
                    MatchPhase::Warmup => {
                        if active_count < usize::from(state.min_players) {
                            format!(
                                "ALPHA {alpha_score}  |  WARMUP ({active_count}/{})  |  {bravo_score} BRAVO",
                                state.min_players
                            )
                        } else {
                            format!(
                                "ALPHA {alpha_score}  |  WARMUP {mins:02}:{secs:02} ({ready_count}/{active_count} RDY)  |  {bravo_score} BRAVO"
                            )
                        }
                    }
                    MatchPhase::Countdown => {
                        format!(
                            "ALPHA {alpha_score}  |  COUNTDOWN {mins:02}:{secs:02}  |  {bravo_score} BRAVO"
                        )
                    }
                    MatchPhase::Live => {
                        format!(
                            "ALPHA {alpha_score}  |  LIVE {mins:02}:{secs:02} (GOAL {})  |  {bravo_score} BRAVO",
                            state.score_limit
                        )
                    }
                    MatchPhase::PostMatch => {
                        format!(
                            "ALPHA {alpha_score}  |  POST-MATCH {mins:02}:{secs:02}  |  {bravo_score} BRAVO"
                        )
                    }
                }
            } else {
                match state.phase {
                    MatchPhase::Warmup => {
                        if active_count < usize::from(state.min_players) {
                            format!(
                                "WARMUP  |  WAITING ({active_count}/{} PLAYERS)",
                                state.min_players
                            )
                        } else {
                            format!(
                                "WARMUP  {mins:02}:{secs:02}  |  {ready_count}/{active_count} READY [F4]"
                            )
                        }
                    }
                    MatchPhase::Countdown => {
                        format!(
                            "COUNTDOWN  {mins:02}:{secs:02}  |  ROUND #{}",
                            state.round_number
                        )
                    }
                    MatchPhase::Live => {
                        format!("LIVE  {mins:02}:{secs:02}  |  GOAL {}", state.score_limit)
                    }
                    MatchPhase::PostMatch => {
                        format!(
                            "POST-MATCH  {mins:02}:{secs:02}  |  ROUND #{}",
                            state.round_number
                        )
                    }
                }
            };
            lbl.set_text(&text);
        }

        if let (Some(panel), Some(lbl)) = (&mut self.objective_panel, &mut self.objective_label) {
            if state.mode_id == MODE_TEAM_CONTROL_POINT {
                let (obj_text, text_color) = if state.objective_contested {
                    (
                        format!("POINT: CONTESTED  ({}%)", state.objective_progress),
                        Color::from_rgb(1.0, 0.88, 0.30),
                    )
                } else if state.objective_owner != 0 && state.objective_capturing != 0 {
                    (
                        format!(
                            "POINT: {} HELD  •  {} CAP {}%",
                            team_name(state.objective_owner),
                            team_name(state.objective_capturing),
                            state.objective_progress
                        ),
                        Color::from_rgb(1.0, 0.82, 0.42),
                    )
                } else if state.objective_owner == TEAM_ALPHA {
                    (
                        "POINT: ALPHA HOLDING  (+1/s)".to_string(),
                        Color::from_rgb(0.40, 0.86, 1.0),
                    )
                } else if state.objective_owner == TEAM_BRAVO {
                    (
                        "POINT: BRAVO HOLDING  (+1/s)".to_string(),
                        Color::from_rgb(1.0, 0.64, 0.34),
                    )
                } else if state.objective_capturing != 0 {
                    let c = if state.objective_capturing == TEAM_ALPHA {
                        Color::from_rgb(0.45, 0.88, 1.0)
                    } else {
                        Color::from_rgb(1.0, 0.68, 0.38)
                    };
                    (
                        format!(
                            "POINT: {} CAPTURING  {}%",
                            team_name(state.objective_capturing),
                            state.objective_progress
                        ),
                        c,
                    )
                } else {
                    (
                        "POINT: NEUTRAL  —  CAPTURE CENTER".to_string(),
                        Color::from_rgb(0.84, 0.89, 0.96),
                    )
                };
                lbl.set_text(&obj_text);
                lbl.add_theme_color_override("font_color", text_color);
                panel.set_visible(true);
            } else {
                panel.set_visible(false);
            }
        }

        let banner_text = match state.phase {
            MatchPhase::Countdown => Some(format!("MATCH STARTS IN {}", secs_rem.max(1))),
            MatchPhase::PostMatch => Some(match state.outcome {
                MatchOutcome::PlayerWin { .. } => format!(
                    "MATCH COMPLETE — {} WINS!",
                    winner_name.unwrap_or("PLAYER").to_uppercase()
                ),
                MatchOutcome::TeamWin { team_id } => {
                    format!("MATCH COMPLETE — TEAM {} WINS!", team_name(team_id))
                }
                MatchOutcome::Draw | MatchOutcome::None => "MATCH COMPLETE — DRAW".to_string(),
            }),
            _ => None,
        };
        if let (Some(panel), Some(lbl)) = (&mut self.match_banner_panel, &mut self.match_banner_label)
        {
            if let Some(text) = banner_text {
                lbl.set_text(&text);
                panel.set_visible(true);
            } else {
                panel.set_visible(false);
            }
        }

        if let (Some(panel), Some(lbl)) =
            (&mut self.spectator_bar_panel, &mut self.spectator_bar_label)
        {
            if let Some(hint) = spectator_hint {
                lbl.set_text(hint);
                panel.set_visible(true);
            } else {
                panel.set_visible(false);
            }
        }
    }

    pub fn update_scoreboard(
        &mut self,
        state: MatchStateSnapshot,
        rows: &[(ScoreboardEntry, String)],
        local_peer_id: i64,
    ) {
        let allow_scoreboard =
            self.router.is_capturing_gameplay_input() || self.router.is_in_demo_playback();
        let held = allow_scoreboard && Input::singleton().is_action_pressed("scoreboard");
        let should_show = allow_scoreboard
            && (self.forced_scoreboard_visible || held || state.phase == MatchPhase::PostMatch);
        if let Some(center) = &mut self.scoreboard_center {
            center.set_visible(should_show);
        }
        if !should_show {
            return;
        }

        let is_team = is_team_mode_id(state.mode_id);
        if let Some(title) = &mut self.scoreboard_title_label {
            if is_team {
                title.set_text(&format!(
                    "SCOREBOARD — {}  |  ALPHA {} - {} BRAVO  |  GOAL {}  |  ROUND #{}",
                    state.phase.label(),
                    state.team_scores[0],
                    state.team_scores[1],
                    state.score_limit,
                    state.round_number
                ));
            } else {
                title.set_text(&format!(
                    "SCOREBOARD — {}  |  GOAL {}  |  ROUND #{}",
                    state.phase.label(),
                    state.score_limit,
                    state.round_number
                ));
            }
        }

        let next_rows: Vec<ScoreboardRowKey> = rows
            .iter()
            .map(|(entry, name)| {
                let team_badge = if is_team && entry.role == PeerRole::Active {
                    match entry.team_id {
                        TEAM_ALPHA => "[ALPHA] ",
                        TEAM_BRAVO => "[BRAVO] ",
                        _ => "",
                    }
                } else {
                    ""
                };
                let display = if entry.peer_id == local_peer_id {
                    format!("> {team_badge}{name}")
                } else {
                    format!("{team_badge}{name}")
                };
                let status = if entry.role == PeerRole::Spectator {
                    "SPECTATOR"
                } else if state.phase == MatchPhase::Warmup {
                    if entry.is_ready { "READY" } else { "WAITING" }
                } else if entry.is_alive {
                    "ALIVE"
                } else {
                    "DEAD"
                };
                let (score, kd) = if entry.role == PeerRole::Spectator {
                    ("-".to_string(), "-".to_string())
                } else {
                    (
                        entry.score.to_string(),
                        format!("{} / {}", entry.kills, entry.deaths),
                    )
                };
                ScoreboardRowKey {
                    is_local: entry.peer_id == local_peer_id,
                    team_id: entry.team_id,
                    name: display,
                    status,
                    score,
                    kd,
                    ping: format!("{} ms", entry.ping_ms),
                }
            })
            .collect();

        if next_rows == self.last_scoreboard_rows {
            return;
        }
        self.last_scoreboard_rows = next_rows;

        let Some(grid) = &mut self.scoreboard_grid else {
            return;
        };
        for mut child in grid.get_children().iter_shared() {
            grid.remove_child(&child);
            child.queue_free();
        }

        const COLS: [(f32, HorizontalAlignment); 5] = [
            (220.0, HorizontalAlignment::LEFT),
            (110.0, HorizontalAlignment::CENTER),
            (80.0, HorizontalAlignment::RIGHT),
            (90.0, HorizontalAlignment::RIGHT),
            (80.0, HorizontalAlignment::RIGHT),
        ];
        let mut add_row = |texts: [&str; 5], font_size: i32, color: Color| {
            for (text, (width, align)) in texts.into_iter().zip(COLS) {
                let mut lbl = Label::new_alloc();
                lbl.set_mouse_filter(MouseFilter::IGNORE);
                lbl.set_text(text);
                lbl.set_horizontal_alignment(align);
                lbl.set_custom_minimum_size(Vector2::new(width, 0.0));
                lbl.add_theme_font_size_override("font_size", font_size);
                lbl.add_theme_color_override("font_color", color);
                grid.add_child(&lbl);
            }
        };

        add_row(
            ["PLAYER", "STATUS", "SCORE", "K / D", "PING"],
            13,
            Color::from_rgb(0.45, 0.9, 1.0),
        );

        for row in &self.last_scoreboard_rows {
            let tint = if row.status == "SPECTATOR" {
                Color::from_rgb(0.65, 0.72, 0.80)
            } else if row.is_local {
                Color::from_rgb(0.45, 1.0, 0.75)
            } else if is_team && row.team_id == TEAM_ALPHA {
                Color::from_rgb(0.55, 0.86, 1.0)
            } else if is_team && row.team_id == TEAM_BRAVO {
                Color::from_rgb(1.0, 0.70, 0.42)
            } else {
                Color::from_rgb(0.93, 0.95, 0.98)
            };
            add_row(
                [
                    row.name.as_str(),
                    row.status,
                    row.score.as_str(),
                    row.kd.as_str(),
                    row.ping.as_str(),
                ],
                14,
                tint,
            );
        }
    }

    pub fn update_netgraph(&mut self, stats: NetStats, sim_summary: &str) {
        let Some(lbl) = &mut self.netgraph_label else {
            return;
        };
        let interp_ms = stats.interp_delay_ticks * (1000.0 / f64::from(SimConfig::DEFAULT.tick_rate));
        lbl.set_text(&format!(
            "NETGRAPH [F3]  |  SIM: {sim_summary}\n\
             RTT: {:>5.1} ms  |  Jitter: {:>4.1} ms  |  Loss: {:>4.1}%\n\
             TX:  {:>5.1} KB/s  |  RX: {:>5.1} KB/s\n\
             Buf: {} / {} tk  |  Scale: {:.3}x  |  Interp: {:.1} tk ({:.0} ms)\n\
             Mispred: {}",
            stats.rtt_ms,
            stats.jitter_ms,
            stats.loss_pct,
            stats.tx_kbps,
            stats.rx_kbps,
            stats.server_buf_depth,
            stats.target_buf_ticks,
            stats.time_scale,
            stats.interp_delay_ticks,
            interp_ms,
            stats.mispredictions_total,
        ));
    }

    pub fn add_killfeed_entry(&mut self, text: &str) {
        self.killfeed.push_back(text.to_string());
        while self.killfeed.len() > 5 {
            self.killfeed.pop_front();
        }
        if let Some(lbl) = &mut self.killfeed_label {
            lbl.set_text(&self.killfeed.make_contiguous().join("\n"));
        }
    }

    pub fn clear_killfeed(&mut self) {
        self.killfeed.clear();
        if let Some(lbl) = &mut self.killfeed_label {
            lbl.set_text("");
        }
    }

    fn sync_net_sim_bar_visibility(&mut self, cursor_unlocked: bool) {
        self.set_net_sim_bar_visible(cursor_unlocked && self.is_netgraph_visible());
    }

    fn build_in_game_hud(&mut self) {
        let mut hud_root = Control::new_alloc();
        hud_root.set_mouse_filter(MouseFilter::IGNORE);
        hud_root.set_anchors_preset(LayoutPreset::FULL_RECT);
        hud_root.set_visible(false);
        self.base_mut().add_child(&hud_root);

        let crosshair = CrosshairWidget::build();
        hud_root.add_child(&crosshair.root);
        self.crosshair = Some(crosshair);

        let hitmarker = HitmarkerWidget::build();
        hud_root.add_child(&hitmarker.root);
        self.hitmarker = Some(hitmarker);

        let damage_indicator = DamageIndicatorWidget::build();
        hud_root.add_child(&damage_indicator.root);
        self.damage_indicator = Some(damage_indicator);

        self.net_label = Some(add_hud_label(
            &mut hud_root,
            LayoutPreset::TOP_LEFT,
            Vector2::new(16.0, 12.0),
            14,
            0.0,
            HorizontalAlignment::LEFT,
        ));
        self.killfeed_label = Some(add_hud_label(
            &mut hud_root,
            LayoutPreset::TOP_RIGHT,
            Vector2::new(-416.0, 12.0),
            14,
            400.0,
            HorizontalAlignment::RIGHT,
        ));
        self.hp_label = Some(add_hud_label(
            &mut hud_root,
            LayoutPreset::BOTTOM_LEFT,
            Vector2::new(24.0, -56.0),
            28,
            0.0,
            HorizontalAlignment::LEFT,
        ));
        let (ability_panel, mut ability_lbl) = make_hud_panel_label(
            LayoutPreset::BOTTOM_LEFT,
            Vector2::new(24.0, -104.0),
            224.0,
            13,
            Color::from_rgba(0.32, 0.85, 0.98, 0.55),
        );
        ability_lbl.set_text("[E] DASH  •  2/2 READY");
        hud_root.add_child(&ability_panel);
        self.ability_panel = Some(ability_panel);
        self.ability_label = Some(ability_lbl);

        let (stance_panel, mut stance_lbl) = make_hud_panel_label(
            LayoutPreset::BOTTOM_LEFT,
            Vector2::new(24.0, -142.0),
            164.0,
            12,
            Color::from_rgba(0.55, 0.72, 0.86, 0.48),
        );
        stance_lbl.set_text("STANCE  •  STAND");
        hud_root.add_child(&stance_panel);
        self.stance_panel = Some(stance_panel);
        self.stance_label = Some(stance_lbl);

        self.speed_label = Some(add_hud_label(
            &mut hud_root,
            LayoutPreset::CENTER_BOTTOM,
            Vector2::new(-80.0, -56.0),
            22,
            160.0,
            HorizontalAlignment::CENTER,
        ));
        self.score_label = Some(add_hud_label(
            &mut hud_root,
            LayoutPreset::BOTTOM_RIGHT,
            Vector2::new(-220.0, -38.0),
            16,
            196.0,
            HorizontalAlignment::RIGHT,
        ));
        let mut loadout_label = add_hud_label(
            &mut hud_root,
            LayoutPreset::BOTTOM_RIGHT,
            Vector2::new(-744.0, -132.0),
            13,
            720.0,
            HorizontalAlignment::RIGHT,
        );
        loadout_label.add_theme_color_override("font_color", Color::from_rgb(0.76, 0.86, 0.95));
        self.loadout_label = Some(loadout_label);

        let mut weapon_label = add_hud_label(
            &mut hud_root,
            LayoutPreset::BOTTOM_RIGHT,
            Vector2::new(-220.0, -104.0),
            14,
            196.0,
            HorizontalAlignment::RIGHT,
        );
        weapon_label.add_theme_color_override("font_color", Color::from_rgb(0.45, 0.90, 1.0));
        self.weapon_label = Some(weapon_label);

        self.ammo_label = Some(add_hud_label(
            &mut hud_root,
            LayoutPreset::BOTTOM_RIGHT,
            Vector2::new(-220.0, -82.0),
            28,
            196.0,
            HorizontalAlignment::RIGHT,
        ));

        let mut reload_label = add_hud_label(
            &mut hud_root,
            LayoutPreset::CENTER_BOTTOM,
            Vector2::new(-120.0, -96.0),
            15,
            240.0,
            HorizontalAlignment::CENTER,
        );
        reload_label.add_theme_color_override("font_color", Color::from_rgb(1.0, 0.85, 0.30));
        reload_label.set_visible(false);
        self.reload_label = Some(reload_label);

        self.build_match_hud(&mut hud_root);
        self.build_scoreboard_overlay(&mut hud_root);
        self.build_netgraph_panel(&mut hud_root);

        self.hud_root = Some(hud_root);
    }

    fn build_match_hud(&mut self, hud_root: &mut Gd<Control>) {
        // Top-Center Match / Team Score Header (x = 410..870 at 1280px, clear of TOP_LEFT & TOP_RIGHT killfeed)
        let (header_panel, mut header_lbl) = make_hud_panel_label(
            LayoutPreset::CENTER_TOP,
            Vector2::new(-230.0, 8.0),
            460.0,
            15,
            Color::from_rgba(0.25, 0.85, 0.95, 0.45),
        );
        header_lbl.set_text("WARMUP");
        hud_root.add_child(&header_panel);
        self.match_header_label = Some(header_lbl);

        // Top-Center Control Point Objective Status Pill (visible only in Team Control Point mode)
        let (mut obj_panel, obj_lbl) = make_hud_panel_label(
            LayoutPreset::CENTER_TOP,
            Vector2::new(-170.0, 44.0),
            340.0,
            13,
            Color::from_rgba(0.45, 0.88, 1.0, 0.55),
        );
        obj_panel.set_visible(false);
        hud_root.add_child(&obj_panel);
        self.objective_panel = Some(obj_panel);
        self.objective_label = Some(obj_lbl);

        // Center-Top Countdown / Post-Match Banner (hidden during regular play; clears objective pill)
        let (mut banner_panel, banner_lbl) = make_hud_panel_label(
            LayoutPreset::CENTER_TOP,
            Vector2::new(-260.0, 84.0),
            520.0,
            22,
            Color::from_rgba(1.0, 0.8, 0.25, 0.65),
        );
        banner_panel.set_visible(false);
        hud_root.add_child(&banner_panel);
        self.match_banner_panel = Some(banner_panel);
        self.match_banner_label = Some(banner_lbl);

        // Bottom-Center Spectator Bar (replaces combat HUD when spectating or respawning)
        let (mut spec_panel, spec_lbl) = make_hud_panel_label(
            LayoutPreset::CENTER_BOTTOM,
            Vector2::new(-320.0, -56.0),
            640.0,
            14,
            Color::from_rgba(0.4, 0.8, 1.0, 0.55),
        );
        spec_panel.set_visible(false);
        hud_root.add_child(&spec_panel);
        self.spectator_bar_panel = Some(spec_panel);
        self.spectator_bar_label = Some(spec_lbl);
    }

    fn build_scoreboard_overlay(&mut self, hud_root: &mut Gd<Control>) {
        let mut center = CenterContainer::new_alloc();
        center.set_mouse_filter(MouseFilter::IGNORE);
        center.set_anchors_preset(LayoutPreset::FULL_RECT);
        center.set_visible(false);

        let mut panel = PanelContainer::new_alloc();
        panel.set_mouse_filter(MouseFilter::IGNORE);
        panel.set_custom_minimum_size(Vector2::new(600.0, 0.0));
        panel.add_theme_stylebox_override(
            "panel",
            &make_panel_style(Color::from_rgba(0.25, 0.85, 0.95, 0.55)),
        );
        center.add_child(&panel);

        let mut margin = MarginContainer::new_alloc();
        margin.set_mouse_filter(MouseFilter::IGNORE);
        for side in ["margin_left", "margin_right", "margin_top", "margin_bottom"] {
            margin.add_theme_constant_override(side, 18);
        }
        panel.add_child(&margin);

        let mut vbox = VBoxContainer::new_alloc();
        vbox.set_mouse_filter(MouseFilter::IGNORE);
        vbox.add_theme_constant_override("separation", 10);
        margin.add_child(&vbox);

        let mut title = Label::new_alloc();
        title.set_mouse_filter(MouseFilter::IGNORE);
        title.set_horizontal_alignment(HorizontalAlignment::CENTER);
        title.add_theme_font_size_override("font_size", 16);
        title.set_text("SCOREBOARD");
        vbox.add_child(&title);

        let mut grid = GridContainer::new_alloc();
        grid.set_mouse_filter(MouseFilter::IGNORE);
        grid.set_columns(5);
        grid.add_theme_constant_override("h_separation", 8);
        grid.add_theme_constant_override("v_separation", 6);
        vbox.add_child(&grid);

        hud_root.add_child(&center);
        self.scoreboard_center = Some(center);
        self.scoreboard_title_label = Some(title);
        self.scoreboard_grid = Some(grid);
    }

    fn build_netgraph_panel(&mut self, hud_root: &mut Gd<Control>) {
        let mut panel = PanelContainer::new_alloc();
        panel.set_mouse_filter(MouseFilter::IGNORE);
        panel.set_anchors_preset(LayoutPreset::TOP_LEFT);
        panel.set_offset(Side::LEFT, 16.0);
        panel.set_offset(Side::TOP, 40.0);
        panel.set_custom_minimum_size(Vector2::new(410.0, 0.0));
        panel.set_visible(false);
        panel.add_theme_stylebox_override(
            "panel",
            &make_panel_style(Color::from_rgba(0.25, 0.85, 0.95, 0.45)),
        );

        let mut margin = MarginContainer::new_alloc();
        margin.set_mouse_filter(MouseFilter::IGNORE);
        for side in ["margin_left", "margin_right", "margin_top", "margin_bottom"] {
            margin.add_theme_constant_override(side, 10);
        }
        panel.add_child(&margin);

        let mut vbox = VBoxContainer::new_alloc();
        vbox.set_mouse_filter(MouseFilter::IGNORE);
        vbox.add_theme_constant_override("separation", 8);
        margin.add_child(&vbox);

        let mut ng_label = Label::new_alloc();
        ng_label.set_mouse_filter(MouseFilter::IGNORE);
        ng_label.add_theme_font_size_override("font_size", 13);
        ng_label.set_text("NETGRAPH [F3]  |  Waiting for snapshots...");
        vbox.add_child(&ng_label);

        let mut sim_bar = HBoxContainer::new_alloc();
        sim_bar.add_theme_constant_override("separation", 6);
        sim_bar.set_visible(false);

        let mut sim_prefix = Label::new_alloc();
        sim_prefix.set_text("Net-Sim:");
        sim_prefix.add_theme_font_size_override("font_size", 12);
        sim_bar.add_child(&sim_prefix);

        for (label, preset) in [
            ("Off", "off"),
            ("40ms", "good"),
            ("80ms/2%", "avg"),
            ("120ms/5%", "harsh"),
        ] {
            let mut btn = Button::new_alloc();
            btn.set_text(label);
            btn.add_theme_font_size_override("font_size", 12);
            let mut world = self.world.clone();
            btn.signals().pressed().connect(move || {
                world.bind_mut().set_net_sim_preset(preset.into());
            });
            sim_bar.add_child(&btn);
        }

        vbox.add_child(&sim_bar);
        hud_root.add_child(&panel);

        self.netgraph_panel = Some(panel);
        self.netgraph_label = Some(ng_label);
        self.net_sim_bar = Some(sim_bar);
    }
}

fn make_hud_panel_label(
    preset: LayoutPreset,
    offset: Vector2,
    width: f32,
    font_size: i32,
    border_color: Color,
) -> (Gd<PanelContainer>, Gd<Label>) {
    let mut panel = PanelContainer::new_alloc();
    panel.set_mouse_filter(MouseFilter::IGNORE);
    panel.set_anchors_preset(preset);
    panel.set_offset(Side::LEFT, offset.x);
    panel.set_offset(Side::TOP, offset.y);
    panel.set_offset(Side::RIGHT, offset.x + width);
    if offset.y < 0.0 {
        panel.set_offset(Side::BOTTOM, offset.y + 34.0);
    }
    panel.set_custom_minimum_size(Vector2::new(width, 0.0));
    panel.add_theme_stylebox_override("panel", &make_panel_style(border_color));

    let mut margin = MarginContainer::new_alloc();
    margin.set_mouse_filter(MouseFilter::IGNORE);
    for side in ["margin_left", "margin_right"] {
        margin.add_theme_constant_override(side, 12);
    }
    for side in ["margin_top", "margin_bottom"] {
        margin.add_theme_constant_override(side, 6);
    }
    panel.add_child(&margin);

    let mut lbl = Label::new_alloc();
    lbl.set_mouse_filter(MouseFilter::IGNORE);
    lbl.set_horizontal_alignment(HorizontalAlignment::CENTER);
    lbl.add_theme_font_size_override("font_size", font_size);
    margin.add_child(&lbl);

    (panel, lbl)
}

fn add_hud_label(
    hud_root: &mut Gd<Control>,
    preset: LayoutPreset,
    offset: Vector2,
    font_size: i32,
    min_width: f32,
    align: HorizontalAlignment,
) -> Gd<Label> {
    let mut label = Label::new_alloc();
    label.set_mouse_filter(MouseFilter::IGNORE);
    label.set_horizontal_alignment(align);
    label.set_custom_minimum_size(Vector2::new(min_width, 0.0));
    label.set_anchors_preset(preset);
    label.set_offset(Side::LEFT, offset.x);
    label.set_offset(Side::TOP, offset.y);
    if min_width > 0.0 {
        label.set_offset(Side::RIGHT, offset.x + min_width);
    }
    label.add_theme_font_size_override("font_size", font_size);
    hud_root.add_child(&label);
    label
}
