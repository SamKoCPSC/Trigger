use trigger_core::{
    AdsMode, CrosshairColor, CrosshairConfig, CrouchMode, DEMO_PLAYBACK_SPEEDS, DisplayResolution,
    KeybindAction, LeanMode, MAX_ADS_SENS_SCALE, MAX_CAP_FPS, MAX_FOV_DEG, MAX_MOUSE_SENS,
    MAX_PLAYER_NAME_CHARS, MAX_RENDER_SCALE, MIN_ADS_SENS_SCALE, MIN_CAP_FPS, MIN_FOV_DEG,
    MIN_MOUSE_SENS, MIN_RENDER_SCALE, MatchConfig, MsaaQuality, PROTOCOL_VERSION, REGISTERED_MAPS,
    REGISTERED_MODES, UiRouter, UiScreen, UserSettings, WindowModePref, find_map,
    is_insecure_non_loopback_http, mode_slug,
};
use godot::builtin::Side;
use godot::classes::control::{LayoutPreset, MouseFilter, SizeFlags};
use godot::classes::text_server::AutowrapMode;
use godot::classes::{
    Button, CenterContainer, CheckButton, ColorRect, Control, GridContainer, HBoxContainer,
    HSlider, Label, LineEdit, MarginContainer, PanelContainer, ScrollContainer, SpinBox,
    StyleBoxFlat, VBoxContainer,
};
use godot::global::{Error, HorizontalAlignment};
use godot::prelude::*;

use crate::client_control_plane::ClientControlPlane;
use crate::game_world::GameWorld;
use crate::hud_controller::{DemoTransportSnapshot, HudController};
use crate::network_manager::NetworkManager;
use crate::server_ops_runtime::{list_demo_files, resolve_godot_path};
use crate::settings_store::SettingsStore;

/// Reusable 4-arm + optional center-dot dynamic crosshair used in both live HUD and Settings preview.
pub struct CrosshairWidget {
    pub root: Gd<Control>,
    cfg: CrosshairConfig,
    top: Gd<ColorRect>,
    bottom: Gd<ColorRect>,
    left: Gd<ColorRect>,
    right: Gd<ColorRect>,
    dot: Gd<ColorRect>,
}

impl CrosshairWidget {
    pub fn build() -> Self {
        let mut root = Control::new_alloc();
        root.set_mouse_filter(MouseFilter::IGNORE);
        root.set_anchors_preset(LayoutPreset::CENTER);

        let make_bar = || {
            let mut rect = ColorRect::new_alloc();
            rect.set_mouse_filter(MouseFilter::IGNORE);
            rect
        };
        let top = make_bar();
        let bottom = make_bar();
        let left = make_bar();
        let right = make_bar();
        let dot = make_bar();

        root.add_child(&top);
        root.add_child(&bottom);
        root.add_child(&left);
        root.add_child(&right);
        root.add_child(&dot);

        let mut widget = Self {
            root,
            cfg: CrosshairConfig::default(),
            top,
            bottom,
            left,
            right,
            dot,
        };
        widget.apply(CrosshairConfig::default());
        widget
    }

    pub fn apply(&mut self, cfg: CrosshairConfig) {
        self.cfg = cfg.sanitized();
        self.render_with_dynamic(0.0, 0.0);
    }

    /// Expands crosshair gap proportionally to live weapon spread (degrees) and fades it out
    /// smoothly as the player enters ADS so iron sights stay completely unobstructed.
    pub fn apply_dynamic_spread(&mut self, spread_deg: f32, ads_alpha: f32) {
        let bloom_px = if spread_deg.is_finite() {
            (spread_deg.max(0.0) * 4.5).clamp(0.0, 44.0)
        } else {
            0.0
        };
        self.render_with_dynamic(bloom_px, ads_alpha.clamp(0.0, 1.0));
    }

    fn render_with_dynamic(&mut self, extra_gap_px: f32, ads_alpha: f32) {
        let cfg = self.cfg;
        let (r, g, b, base_a) = cfg.color.rgba();
        let fade = (1.0 - ads_alpha * 1.4).clamp(0.0, 1.0);
        let color = Color::from_rgba(r, g, b, base_a * fade);
        let len = f32::from(cfg.length);
        let thick = f32::from(cfg.thickness);
        let half_t = thick * 0.5;
        let gap = f32::from(cfg.gap) + extra_gap_px;

        set_rect(&mut self.top, -half_t, -(gap + len), half_t, -gap, color);
        set_rect(&mut self.bottom, -half_t, gap, half_t, gap + len, color);
        set_rect(&mut self.left, -(gap + len), -half_t, -gap, half_t, color);
        set_rect(&mut self.right, gap, -half_t, gap + len, half_t, color);

        let dot_half = (thick * 0.5).max(1.0);
        set_rect(
            &mut self.dot,
            -dot_half,
            -dot_half,
            dot_half,
            dot_half,
            color,
        );
        self.dot.set_visible(cfg.center_dot && fade > 0.02);
    }

    pub fn set_visible(&mut self, visible: bool) {
        self.root.set_visible(visible);
    }
}

fn set_rect(rect: &mut Gd<ColorRect>, left: f32, top: f32, right: f32, bottom: f32, color: Color) {
    rect.set_color(color);
    rect.set_offset(Side::LEFT, left);
    rect.set_offset(Side::TOP, top);
    rect.set_offset(Side::RIGHT, right);
    rect.set_offset(Side::BOTTOM, bottom);
}

pub fn make_panel_style(border_color: Color) -> Gd<StyleBoxFlat> {
    let mut style = StyleBoxFlat::new_gd();
    style.set_bg_color(Color::from_rgba(0.05, 0.07, 0.11, 0.86));
    style.set_border_width_all(1);
    style.set_border_color(border_color);
    style.set_corner_radius_all(6);
    style
}

struct HomeAccountBar {
    summary_label: Gd<Label>,
    signed_out_row: Gd<HBoxContainer>,
    signed_in_row: Gd<HBoxContainer>,
    rejoin_panel: Gd<PanelContainer>,
    rejoin_label: Gd<Label>,
}

struct AuthModal {
    root: Gd<Control>,
    sign_in_tab: Gd<Button>,
    register_tab: Gd<Button>,
    username_input: Gd<LineEdit>,
    password_input: Gd<LineEdit>,
    display_name_row: Gd<HBoxContainer>,
    display_name_input: Gd<LineEdit>,
    insecure_http_warn: Gd<Label>,
    allow_insecure_http: Gd<CheckButton>,
    feedback_label: Gd<Label>,
    submit_btn: Gd<Button>,
    is_register_mode: bool,
}

struct PlayScreen {
    root: Gd<Control>,
    rejoin_panel: Gd<PanelContainer>,
    rejoin_label: Gd<Label>,
    mode_buttons: Vec<(u8, Gd<Button>)>,
    map_buttons: Vec<(&'static str, Gd<Button>)>,
    name_input: Gd<LineEdit>,
    mm_region_input: Gd<LineEdit>,
    mm_status_label: Gd<Label>,
    mm_find_btn: Gd<Button>,
    server_browser_status: Gd<Label>,
    server_list_vbox: Gd<VBoxContainer>,
    host_port_input: Gd<LineEdit>,
    score_limit_spin: Gd<SpinBox>,
    match_sec_spin: Gd<SpinBox>,
    warmup_sec_spin: Gd<SpinBox>,
    min_players_spin: Gd<SpinBox>,
    join_ip_input: Gd<LineEdit>,
    join_port_input: Gd<LineEdit>,
    status_label: Gd<Label>,
}

struct SettingsScreen {
    root: Gd<Control>,
    tab_buttons: [Gd<Button>; 5],
    tab_pages: [Gd<Control>; 5],
    feedback_label: Gd<Label>,

    name_input: Gd<LineEdit>,
    backend_url_input: Gd<LineEdit>,
    sens_slider: Gd<HSlider>,
    sens_value: Gd<Label>,
    ads_mode_buttons: Vec<(AdsMode, Gd<Button>)>,
    crouch_mode_buttons: Vec<(CrouchMode, Gd<Button>)>,
    lean_mode_buttons: Vec<(LeanMode, Gd<Button>)>,
    ads_sens_slider: Gd<HSlider>,
    ads_sens_value: Gd<Label>,
    invert_y: Gd<CheckButton>,

    crosshair_preview: CrosshairWidget,
    color_buttons: Vec<(CrosshairColor, Gd<Button>)>,
    ch_len_slider: Gd<HSlider>,
    ch_len_value: Gd<Label>,
    ch_thick_slider: Gd<HSlider>,
    ch_thick_value: Gd<Label>,
    ch_gap_slider: Gd<HSlider>,
    ch_gap_value: Gd<Label>,
    ch_dot: Gd<CheckButton>,

    fov_slider: Gd<HSlider>,
    fov_value: Gd<Label>,
    window_buttons: Vec<(WindowModePref, Gd<Button>)>,
    resolution_label: Gd<Label>,
    resolution_buttons: Vec<(DisplayResolution, Gd<Button>)>,
    render_scale_slider: Gd<HSlider>,
    render_scale_value: Gd<Label>,
    msaa_buttons: Vec<(MsaaQuality, Gd<Button>)>,
    vsync: Gd<CheckButton>,
    max_fps_spin: Gd<SpinBox>,
    show_speedo: Gd<CheckButton>,
    show_netgraph: Gd<CheckButton>,

    audio_master_slider: Gd<HSlider>,
    audio_master_value: Gd<Label>,
    audio_sfx_slider: Gd<HSlider>,
    audio_sfx_value: Gd<Label>,
    audio_ui_slider: Gd<HSlider>,
    audio_ui_value: Gd<Label>,
    audio_music_slider: Gd<HSlider>,
    audio_music_value: Gd<Label>,

    bind_buttons: Vec<(KeybindAction, Gd<Button>)>,
}

struct ReplaysScreen {
    root: Gd<Control>,
    dir_label: Gd<Label>,
    status_label: Gd<Label>,
    list_vbox: Gd<VBoxContainer>,
    demo_dir: String,
}

struct DemoPlaybackBar {
    root: Gd<Control>,
    title_label: Gd<Label>,
    time_label: Gd<Label>,
    play_pause_btn: Gd<Button>,
    speed_buttons: Vec<(f32, Gd<Button>)>,
    scrubber: Gd<HSlider>,
    camera_btn: Gd<Button>,
}

/// Out-of-game screens (`Home`, `Play`, `Replays`, `Connecting`, `PauseMenu`, `DemoPlayback`,
/// `Settings`) composed inside `HudController`'s `CanvasLayer`.
pub struct MenuShell {
    menu_backdrop_root: Gd<Control>,
    home_root: Gd<Control>,
    home_profile_label: Gd<Label>,
    home_account: HomeAccountBar,
    home_status_label: Gd<Label>,
    auth_modal: AuthModal,

    play: PlayScreen,
    replays: ReplaysScreen,
    demo_bar: DemoPlaybackBar,

    connecting_root: Gd<Control>,
    connecting_target_label: Gd<Label>,
    connecting_status_label: Gd<Label>,

    pause_root: Gd<Control>,
    pause_ready_btn: Gd<Button>,
    pause_role_btn: Gd<Button>,
    pause_record_btn: Gd<Button>,

    settings: SettingsScreen,
    pub settings_draft: UserSettings,
    pub capturing_bind: Option<KeybindAction>,
}

impl MenuShell {
    pub fn build(
        parent: &mut Gd<Control>,
        hud: Gd<HudController>,
        net: Gd<NetworkManager>,
        world: Gd<GameWorld>,
        settings_store: Gd<SettingsStore>,
    ) -> Self {
        let initial_settings = settings_store.bind().current().clone();
        let initial_net_name = net.bind().local_player_name().to_string();
        let initial_match_cfg = net.bind().initial_match_config();
        let demo_dir = net.bind().demo_dir().to_string();

        // Dedicated opaque 2D menu backdrop mounted behind out-of-game screens when no 3D
        // `menu_backdrop_scene` is configured on GameWorld (keeps startup map-free and crisp).
        let menu_backdrop_root = build_menu_2d_backdrop(parent);

        let (home_root, home_profile_label, home_account, home_status_label) =
            build_home_screen(parent, hud.clone());

        let play = build_play_screen(
            parent,
            hud.clone(),
            net.clone(),
            settings_store.clone(),
            &initial_net_name,
            &initial_settings,
            initial_match_cfg,
        );

        let replays = build_replays_screen(parent, hud.clone(), demo_dir);
        let demo_bar = build_demo_playback_bar(parent, hud.clone(), world.clone());

        let (connecting_root, connecting_target_label, connecting_status_label) =
            build_connecting_screen(parent, hud.clone(), net.clone());

        let (pause_root, pause_ready_btn, pause_role_btn, pause_record_btn) =
            build_pause_screen(parent, hud.clone(), net, world);

        let settings = build_settings_screen(parent, hud.clone(), settings_store, &initial_settings);
        let auth_modal = build_auth_modal(parent, hud);

        let mut shell = Self {
            menu_backdrop_root,
            home_root,
            home_profile_label,
            home_account,
            home_status_label,
            auth_modal,
            play,
            replays,
            demo_bar,
            connecting_root,
            connecting_target_label,
            connecting_status_label,
            pause_root,
            pause_ready_btn,
            pause_role_btn,
            pause_record_btn,
            settings,
            settings_draft: initial_settings.clone(),
            capturing_bind: None,
        };
        shell.select_settings_tab(0);
        shell.sync_from_saved_settings(&initial_settings, &initial_net_name);
        shell
    }

    pub fn open_auth_modal(&mut self, register_mode: bool, backend_url: &str) {
        self.set_auth_modal_mode(register_mode);
        let insecure = is_insecure_non_loopback_http(backend_url);
        self.auth_modal.insecure_http_warn.set_visible(insecure);
        self.auth_modal.allow_insecure_http.set_visible(insecure);
        self.auth_modal
            .allow_insecure_http
            .set_pressed_no_signal(false);
        self.auth_modal.feedback_label.set_text("");
        self.auth_modal.root.set_visible(true);
    }

    pub fn close_auth_modal(&mut self) {
        self.auth_modal.root.set_visible(false);
        self.auth_modal.password_input.set_text("");
    }

    pub fn set_auth_modal_mode(&mut self, register_mode: bool) {
        self.auth_modal.is_register_mode = register_mode;
        set_button_selected(&mut self.auth_modal.sign_in_tab, !register_mode);
        set_button_selected(&mut self.auth_modal.register_tab, register_mode);
        self.auth_modal
            .display_name_row
            .set_visible(register_mode);
        self.auth_modal.submit_btn.set_text(if register_mode {
            "CREATE ACCOUNT"
        } else {
            "SIGN IN"
        });
    }

    pub fn auth_modal_inputs(&self) -> (bool, String, String, String, bool) {
        (
            self.auth_modal.is_register_mode,
            self.auth_modal.username_input.get_text().to_string(),
            self.auth_modal.password_input.get_text().to_string(),
            self.auth_modal.display_name_input.get_text().to_string(),
            self.auth_modal.allow_insecure_http.is_pressed(),
        )
    }

    pub fn mm_region_text(&self) -> String {
        let raw = self.play.mm_region_input.get_text().to_string();
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            "local".to_string()
        } else {
            trimmed.to_ascii_lowercase()
        }
    }

    pub fn sync_control_plane(
        &mut self,
        cp: &ClientControlPlane,
        local_weapon_hash_hex: &str,
        hud: Gd<HudController>,
    ) {
        // 1. Home Account / Profile Bar
        if let Some(sess) = cp.session() {
            self.home_account.signed_out_row.set_visible(false);
            self.home_account.signed_in_row.set_visible(true);
            let summary = if sess.is_guest {
                format!("ACCOUNT: {}  [GUEST]   •   Stats not saved", sess.display_name)
            } else if let Some(prof) = cp.profile() {
                format!(
                    "ACCOUNT: {}   •   W/L {}-{}   •   K/D {}-{}   •   {} Matches",
                    prof.display_name,
                    prof.wins,
                    prof.losses,
                    prof.kills,
                    prof.deaths,
                    prof.matches_played
                )
            } else {
                format!("ACCOUNT: {}   •   Loading stats...", sess.display_name)
            };
            self.home_account.summary_label.set_text(&summary);
            if self.auth_modal.root.is_visible() {
                self.close_auth_modal();
            }
        } else {
            self.home_account.signed_out_row.set_visible(true);
            self.home_account.signed_in_row.set_visible(false);
            self.home_account
                .summary_label
                .set_text("NOT SIGNED IN   •   Play offline/LAN or sign in for Matchmaking & Stats");
        }

        self.auth_modal
            .feedback_label
            .set_text(cp.auth_feedback());

        // 2. Rejoin Match banner on both Home and Play screens
        if let Some(offer) = cp.rejoin_offer() {
            let text = format!(
                "ACTIVE MATCH IN PROGRESS  •  {} ({}:{})",
                offer.map_id, offer.public_host, offer.public_port
            );
            self.home_account.rejoin_label.set_text(&text);
            self.home_account.rejoin_panel.set_visible(true);
            self.play.rejoin_label.set_text(&text);
            self.play.rejoin_panel.set_visible(true);
        } else {
            self.home_account.rejoin_panel.set_visible(false);
            self.play.rejoin_panel.set_visible(false);
        }

        // 3. Play Matchmaking Queue widget
        if cp.is_searching() {
            self.play.mm_find_btn.set_text("CANCEL SEARCH");
        } else {
            self.play.mm_find_btn.set_text("FIND MATCH");
        }
        let mm_text = if cp.queue_status_text().is_empty() {
            format!("Backend: {}   •   Ready to queue", cp.backend_url())
        } else {
            cp.queue_status_text().to_string()
        };
        self.play.mm_status_label.set_text(&mm_text);

        // 4. Play Server Browser list (with compatibility gating!)
        self.play
            .server_browser_status
            .set_text(cp.server_browser_status());
        for mut child in self.play.server_list_vbox.get_children().iter_shared() {
            self.play.server_list_vbox.remove_child(&child);
            child.queue_free();
        }
        let local_hash_lower = local_weapon_hash_hex.to_ascii_lowercase();
        for srv in cp.servers() {
            let compatible = srv.protocol_version == PROTOCOL_VERSION
                && srv.weapon_content_hash_hex.eq_ignore_ascii_case(&local_hash_lower);
            let mut row = HBoxContainer::new_alloc();
            row.add_theme_constant_override("separation", 8);
            let compat_tag = if compatible { "OK" } else { "INCOMPAT" };
            let lock_tag = if srv.requires_ticket { " [TKT]" } else { "" };
            let mut info = make_label(
                &format!(
                    "{} [{}]  •  {}/{}  •  {}/{}  •  {}  [{}]{}",
                    srv.server_name,
                    srv.region,
                    srv.map_id,
                    mode_slug(srv.mode_id),
                    srv.player_count,
                    srv.max_players,
                    srv.status.to_ascii_uppercase(),
                    compat_tag,
                    lock_tag
                ),
                11,
                if compatible {
                    Color::from_rgb(0.86, 0.94, 0.98)
                } else {
                    Color::from_rgb(0.55, 0.58, 0.64)
                },
                HorizontalAlignment::LEFT,
            );
            info.set_h_size_flags(SizeFlags::EXPAND_FILL);
            row.add_child(&info);

            let mut join_btn = make_button(if compatible { "JOIN" } else { "MISMATCH" }, 24.0);
            join_btn.set_custom_minimum_size(Vector2::new(72.0, 24.0));
            join_btn.set_disabled(!compatible || srv.status != "idle");
            let mut h = hud.clone();
            let sid = srv.server_id.clone();
            join_btn.signals().pressed().connect(move || {
                h.bind_mut().servers_join(GString::from(sid.as_str()));
            });
            row.add_child(&join_btn);
            self.play.server_list_vbox.add_child(&row);
        }
    }

    pub fn sync_screen(&mut self, router: &UiRouter, has_3d_backdrop: bool) {
        let screen = router.screen();
        self.menu_backdrop_root
            .set_visible(router.shows_backdrop_camera() && !has_3d_backdrop);
        self.home_root.set_visible(matches!(screen, UiScreen::Home));
        self.play.root.set_visible(matches!(screen, UiScreen::Play));
        self.replays
            .root
            .set_visible(matches!(screen, UiScreen::Replays));
        self.demo_bar
            .root
            .set_visible(matches!(screen, UiScreen::DemoPlayback));
        self.connecting_root
            .set_visible(matches!(screen, UiScreen::Connecting { .. }));
        self.pause_root
            .set_visible(matches!(screen, UiScreen::PauseMenu));
        self.settings
            .root
            .set_visible(matches!(screen, UiScreen::Settings { .. }));

        let selected_mode = router.selected_mode().mode_id;
        for (mode_id, btn) in &mut self.play.mode_buttons {
            set_button_selected(btn, *mode_id == selected_mode);
        }
        let selected_map = router.selected_map().id;
        for (map_id, btn) in &mut self.play.map_buttons {
            set_button_selected(btn, *map_id == selected_map);
        }

        let banner = router.status_banner();
        self.home_status_label.set_text(banner);
        self.home_status_label.set_visible(!banner.is_empty());
        self.play.status_label.set_text(banner);
        self.play.status_label.set_visible(!banner.is_empty());
        self.replays.status_label.set_text(banner);
        self.replays.status_label.set_visible(!banner.is_empty());

        if let UiScreen::Connecting { target, status } = screen {
            self.connecting_target_label.set_text(target);
            self.connecting_status_label.set_text(status);
        }
        if !matches!(screen, UiScreen::Settings { .. }) {
            self.capturing_bind = None;
            self.refresh_bind_labels();
        }
    }

    pub fn set_host_score_limit(&mut self, score_limit: i32) {
        self.play
            .score_limit_spin
            .set_value_no_signal(f64::from(score_limit.clamp(1, 9999)));
    }

    pub fn set_pause_recording_state(&mut self, recording: bool) {
        self.pause_record_btn.set_text(if recording {
            "STOP DEMO RECORDING  [REC ●]"
        } else {
            "RECORD DEMO  (.afps)"
        });
    }

    pub fn refresh_replays(&mut self, world: Gd<GameWorld>) {
        let resolved = resolve_godot_path(&self.replays.demo_dir);
        self.replays
            .dir_label
            .set_text(&format!("Folder: {}", resolved.display()));

        for mut child in self.replays.list_vbox.get_children().iter_shared() {
            self.replays.list_vbox.remove_child(&child);
            child.queue_free();
        }

        let demos = list_demo_files(&self.replays.demo_dir);
        if demos.is_empty() {
            let mut empty = make_label(
                "No .afps demos found yet. Record a match from the Match Menu or launch with --record-demo=<path>.",
                13,
                Color::from_rgb(0.68, 0.76, 0.85),
                HorizontalAlignment::CENTER,
            );
            empty.set_autowrap_mode(AutowrapMode::WORD);
            self.replays.list_vbox.add_child(&empty);
            return;
        }

        for entry in demos {
            let (mut card, mut m) =
                make_padded_panel(Color::from_rgba(0.25, 0.85, 0.95, 0.42), 10);
            card.set_h_size_flags(SizeFlags::EXPAND_FILL);
            let mut row = HBoxContainer::new_alloc();
            row.add_theme_constant_override("separation", 12);

            let mut info = VBoxContainer::new_alloc();
            info.set_h_size_flags(SizeFlags::EXPAND_FILL);
            info.add_theme_constant_override("separation", 2);

            let kb = (entry.file_size_bytes as f64 / 1024.0).max(0.1);
            match &entry.summary {
                Ok(sum) => {
                    let secs = sum.duration_sec.round() as u32;
                    let mins = secs / 60;
                    let rem = secs % 60;
                    let trunc_tag = if sum.truncated_tail { "  [RECOVERED]" } else { "" };
                    let map_label = find_map(&sum.header.map_id)
                        .map_or(sum.header.map_id.as_str(), |m| m.display_name);
                    info.add_child(&make_label(
                        &format!("{}  —  {}{}", entry.file_name, sum.header.server_name, trunc_tag),
                        14,
                        Color::from_rgb(0.95, 0.98, 1.0),
                        HorizontalAlignment::LEFT,
                    ));
                    info.add_child(&make_label(
                        &format!(
                            "Map: {map_label}  •  Duration {mins:02}:{rem:02}  •  {} frames  •  {} Hz  •  {kb:.1} KB",
                            sum.frame_count, sum.header.tick_rate
                        ),
                        12,
                        Color::from_rgb(0.65, 0.78, 0.88),
                        HorizontalAlignment::LEFT,
                    ));
                }
                Err(err) => {
                    info.add_child(&make_label(
                        &format!("{}  ({kb:.1} KB)", entry.file_name),
                        14,
                        Color::from_rgb(1.0, 0.65, 0.65),
                        HorizontalAlignment::LEFT,
                    ));
                    info.add_child(&make_label(
                        err,
                        12,
                        Color::from_rgb(1.0, 0.45, 0.45),
                        HorizontalAlignment::LEFT,
                    ));
                }
            }
            row.add_child(&info);

            let mut watch_btn = make_button("WATCH", 32.0);
            watch_btn.set_custom_minimum_size(Vector2::new(96.0, 32.0));
            let demo_path = entry.path.display().to_string();
            let mut w = world.clone();
            watch_btn.signals().pressed().connect(move || {
                w.bind_mut()
                    .start_demo_playback(GString::from(demo_path.as_str()));
            });
            row.add_child(&watch_btn);

            m.add_child(&row);
            self.replays.list_vbox.add_child(&card);
        }
    }

    pub fn update_demo_transport(&mut self, snap: &DemoTransportSnapshot) {
        self.demo_bar
            .title_label
            .set_text(&format!("REPLAY  •  {}", snap.server_name));
        self.demo_bar
            .play_pause_btn
            .set_text(if snap.playing { "PAUSE" } else { "PLAY" });

        let rate = f64::from(snap.tick_rate.max(1));
        let cur_sec = (f64::from(snap.current_tick.saturating_sub(snap.start_tick)) / rate) as u32;
        let tot_sec = (f64::from(snap.end_tick.saturating_sub(snap.start_tick)) / rate) as u32;
        self.demo_bar.time_label.set_text(&format!(
            "{:02}:{:02} / {:02}:{:02}  •  Tick {} / {}",
            cur_sec / 60,
            cur_sec % 60,
            tot_sec / 60,
            tot_sec % 60,
            snap.current_tick,
            snap.end_tick
        ));

        self.demo_bar.scrubber.set_block_signals(true);
        self.demo_bar.scrubber.set_min(f64::from(snap.start_tick));
        self.demo_bar
            .scrubber
            .set_max(f64::from(snap.end_tick.max(snap.start_tick.saturating_add(1))));
        self.demo_bar
            .scrubber
            .set_value_no_signal(f64::from(snap.current_tick));
        self.demo_bar.scrubber.set_block_signals(false);

        for (spd, btn) in &mut self.demo_bar.speed_buttons {
            set_button_selected(btn, (*spd - snap.speed).abs() < 0.01);
        }
        self.demo_bar
            .camera_btn
            .set_text(&format!("CAM: {}", snap.camera_label));
    }

    pub fn select_settings_tab(&mut self, index: usize) {
        let idx = index.min(4);
        for (i, page) in self.settings.tab_pages.iter_mut().enumerate() {
            page.set_visible(i == idx);
        }
        for (i, btn) in self.settings.tab_buttons.iter_mut().enumerate() {
            set_button_selected(btn, i == idx);
        }
    }

    pub fn load_settings_draft(&mut self, settings: &UserSettings) {
        self.settings_draft = settings.clone();
        self.capturing_bind = None;
        self.settings.feedback_label.set_text("");
        self.refresh_settings_widgets();
    }

    pub fn sync_from_saved_settings(&mut self, settings: &UserSettings, active_name: &str) {
        let shown_name = if active_name.is_empty() {
            settings.player_name.as_str()
        } else {
            active_name
        };
        self.home_profile_label.set_text(&format!(
            "PLAYER: {shown_name}   •   FOV {:.0}°   •   SENS {:.2}   •   {}",
            settings.fov_deg,
            settings.mouse_sensitivity,
            settings.window_mode.label()
        ));
        self.play.name_input.set_text(shown_name);
        self.play.join_ip_input.set_text(&settings.last_server_ip);
        self.play
            .join_port_input
            .set_text(&settings.last_server_port.to_string());

        let ready_key = settings
            .keybinds
            .get(KeybindAction::ToggleReady)
            .display_label();
        let spec_key = settings
            .keybinds
            .get(KeybindAction::ToggleSpectate)
            .display_label();
        let ng_key = settings
            .keybinds
            .get(KeybindAction::ToggleNetgraph)
            .display_label();
        self.pause_ready_btn
            .set_text(&format!("TOGGLE READY  [{ready_key}]"));
        self.pause_role_btn
            .set_text(&format!("TOGGLE SPECTATOR / JOIN  [{spec_key}]"));
        self.settings
            .show_netgraph
            .set_text(&format!("Show Netgraph [{ng_key}] automatically on join"));

        self.settings_draft = settings.clone();
        self.refresh_settings_widgets();
    }

    pub fn set_settings_feedback(&mut self, msg: &str) {
        self.settings.feedback_label.set_text(msg);
    }

    pub fn set_draft_crosshair_color(&mut self, color: CrosshairColor) {
        self.settings_draft.crosshair.color = color;
        self.refresh_crosshair_preview();
    }

    pub fn set_draft_window_mode(&mut self, mode: WindowModePref) {
        self.settings_draft.window_mode = mode;
        for (m, btn) in &mut self.settings.window_buttons {
            set_button_selected(btn, *m == mode);
        }
        self.refresh_resolution_label();
    }

    pub fn set_draft_resolution(&mut self, resolution: DisplayResolution) {
        self.settings_draft.resolution = resolution;
        for (r, btn) in &mut self.settings.resolution_buttons {
            set_button_selected(btn, *r == resolution);
        }
        self.refresh_resolution_label();
    }

    fn refresh_resolution_label(&mut self) {
        let res = self.settings_draft.resolution;
        let is_preset = DisplayResolution::PRESETS.contains(&res);
        let is_windowed = self.settings_draft.window_mode == WindowModePref::Windowed;
        let text = match (is_windowed, is_preset) {
            (true, true) => "Resolution (Win):".to_string(),
            (false, true) => "Resolution (Win only):".to_string(),
            (true, false) => format!("Resolution ({res}):"),
            (false, false) => format!("Resolution ({res}, Win):"),
        };
        self.settings.resolution_label.set_text(&text);
    }

    pub fn set_draft_msaa_3d(&mut self, msaa: MsaaQuality) {
        self.settings_draft.msaa_3d = msaa;
        for (q, btn) in &mut self.settings.msaa_buttons {
            set_button_selected(btn, *q == msaa);
        }
    }

    pub fn set_draft_ads_mode(&mut self, mode: AdsMode) {
        self.settings_draft.ads_mode = mode;
        for (m, btn) in &mut self.settings.ads_mode_buttons {
            set_button_selected(btn, *m == mode);
        }
    }

    pub fn set_draft_crouch_mode(&mut self, mode: CrouchMode) {
        self.settings_draft.crouch_mode = mode;
        for (m, btn) in &mut self.settings.crouch_mode_buttons {
            set_button_selected(btn, *m == mode);
        }
    }

    pub fn set_draft_lean_mode(&mut self, mode: LeanMode) {
        self.settings_draft.lean_mode = mode;
        for (m, btn) in &mut self.settings.lean_mode_buttons {
            set_button_selected(btn, *m == mode);
        }
    }

    pub fn read_draft_from_controls(&mut self) -> UserSettings {
        let s = &self.settings;
        self.settings_draft.player_name = s.name_input.get_text().to_string();
        self.settings_draft.backend_url = s.backend_url_input.get_text().to_string();
        self.settings_draft.mouse_sensitivity = s.sens_slider.get_value() as f32;
        self.settings_draft.ads_sens_scale = s.ads_sens_slider.get_value() as f32;
        self.settings_draft.invert_y = s.invert_y.is_pressed();

        self.settings_draft.crosshair.length = s.ch_len_slider.get_value().round() as u8;
        self.settings_draft.crosshair.thickness = s.ch_thick_slider.get_value().round() as u8;
        self.settings_draft.crosshair.gap = s.ch_gap_slider.get_value().round() as u8;
        self.settings_draft.crosshair.center_dot = s.ch_dot.is_pressed();

        self.settings_draft.fov_deg = s.fov_slider.get_value() as f32;
        self.settings_draft.render_scale = s.render_scale_slider.get_value() as f32;
        self.settings_draft.vsync = s.vsync.is_pressed();
        self.settings_draft.max_fps = s.max_fps_spin.get_value().round().max(0.0) as u16;
        self.settings_draft.show_speedometer = s.show_speedo.is_pressed();
        self.settings_draft.show_netgraph_on_join = s.show_netgraph.is_pressed();

        self.settings_draft.audio.master_volume = s.audio_master_slider.get_value() as f32;
        self.settings_draft.audio.sfx_volume = s.audio_sfx_slider.get_value() as f32;
        self.settings_draft.audio.ui_volume = s.audio_ui_slider.get_value() as f32;
        self.settings_draft.audio.music_volume = s.audio_music_slider.get_value() as f32;

        self.settings_draft.clone().sanitized()
    }

    pub fn refresh_crosshair_preview(&mut self) {
        let len = self.settings.ch_len_slider.get_value().round() as u8;
        let thick = self.settings.ch_thick_slider.get_value().round() as u8;
        let gap = self.settings.ch_gap_slider.get_value().round() as u8;
        let dot = self.settings.ch_dot.is_pressed();
        self.settings_draft.crosshair.length = len;
        self.settings_draft.crosshair.thickness = thick;
        self.settings_draft.crosshair.gap = gap;
        self.settings_draft.crosshair.center_dot = dot;

        self.settings.ch_len_value.set_text(&format!("{len} px"));
        self.settings
            .ch_thick_value
            .set_text(&format!("{thick} px"));
        self.settings.ch_gap_value.set_text(&format!("{gap} px"));
        self.settings
            .crosshair_preview
            .apply(self.settings_draft.crosshair);
        for (color, btn) in &mut self.settings.color_buttons {
            set_button_selected(btn, *color == self.settings_draft.crosshair.color);
        }
    }

    pub fn refresh_slider_labels(&mut self) {
        self.settings
            .sens_value
            .set_text(&format!("{:.2}", self.settings.sens_slider.get_value()));
        self.settings
            .ads_sens_value
            .set_text(&format!("{:.2}x", self.settings.ads_sens_slider.get_value()));
        self.settings
            .fov_value
            .set_text(&format!("{:.0}°", self.settings.fov_slider.get_value()));
        self.settings.render_scale_value.set_text(&format!(
            "{:.0}%",
            self.settings.render_scale_slider.get_value() * 100.0
        ));
        self.settings.audio_master_value.set_text(&format!(
            "{:.0}%",
            self.settings.audio_master_slider.get_value() * 100.0
        ));
        self.settings.audio_sfx_value.set_text(&format!(
            "{:.0}%",
            self.settings.audio_sfx_slider.get_value() * 100.0
        ));
        self.settings.audio_ui_value.set_text(&format!(
            "{:.0}%",
            self.settings.audio_ui_slider.get_value() * 100.0
        ));
        self.settings.audio_music_value.set_text(&format!(
            "{:.0}%",
            self.settings.audio_music_slider.get_value() * 100.0
        ));
    }

    pub fn start_bind_capture(&mut self, action: KeybindAction) {
        self.capturing_bind = Some(action);
        self.settings.feedback_label.set_text(&format!(
            "Press a key or mouse button for '{}' (ESC cancels)...",
            action.display_name()
        ));
        self.refresh_bind_labels();
    }

    pub fn refresh_bind_labels(&mut self) {
        for (action, btn) in &mut self.settings.bind_buttons {
            if self.capturing_bind == Some(*action) {
                btn.set_text("[ Press key... ]");
            } else {
                btn.set_text(&self.settings_draft.keybinds.get(*action).display_label());
            }
        }
    }

    pub fn set_host_inputs(
        &mut self,
        score_limit: i32,
        match_sec: i32,
        warmup_sec: i32,
        min_players: i32,
    ) {
        self.play
            .score_limit_spin
            .set_value_no_signal(f64::from(score_limit));
        self.play
            .match_sec_spin
            .set_value_no_signal(f64::from(match_sec));
        self.play
            .warmup_sec_spin
            .set_value_no_signal(f64::from(warmup_sec));
        self.play
            .min_players_spin
            .set_value_no_signal(f64::from(min_players));
    }

    pub fn host_config_from_inputs(&self) -> (String, String, i32, i32, i32, i32) {
        (
            self.play.name_input.get_text().to_string(),
            self.play.host_port_input.get_text().to_string(),
            self.play.score_limit_spin.get_value().round() as i32,
            self.play.match_sec_spin.get_value().round() as i32,
            self.play.warmup_sec_spin.get_value().round() as i32,
            self.play.min_players_spin.get_value().round() as i32,
        )
    }

    fn refresh_settings_widgets(&mut self) {
        let cfg = self.settings_draft.clone();
        let ui = &mut self.settings;
        ui.name_input.set_text(&cfg.player_name);
        ui.backend_url_input.set_text(&cfg.backend_url);
        ui.sens_slider
            .set_value_no_signal(f64::from(cfg.mouse_sensitivity));
        for (mode, btn) in &mut ui.ads_mode_buttons {
            set_button_selected(btn, *mode == cfg.ads_mode);
        }
        for (mode, btn) in &mut ui.crouch_mode_buttons {
            set_button_selected(btn, *mode == cfg.crouch_mode);
        }
        for (mode, btn) in &mut ui.lean_mode_buttons {
            set_button_selected(btn, *mode == cfg.lean_mode);
        }
        ui.ads_sens_slider
            .set_value_no_signal(f64::from(cfg.ads_sens_scale));
        ui.invert_y.set_pressed_no_signal(cfg.invert_y);

        ui.ch_len_slider
            .set_value_no_signal(f64::from(cfg.crosshair.length));
        ui.ch_thick_slider
            .set_value_no_signal(f64::from(cfg.crosshair.thickness));
        ui.ch_gap_slider
            .set_value_no_signal(f64::from(cfg.crosshair.gap));
        ui.ch_dot.set_pressed_no_signal(cfg.crosshair.center_dot);

        ui.fov_slider.set_value_no_signal(f64::from(cfg.fov_deg));
        ui.render_scale_slider
            .set_value_no_signal(f64::from(cfg.render_scale));
        ui.vsync.set_pressed_no_signal(cfg.vsync);
        ui.max_fps_spin.set_value_no_signal(f64::from(cfg.max_fps));
        ui.show_speedo.set_pressed_no_signal(cfg.show_speedometer);
        ui.show_netgraph
            .set_pressed_no_signal(cfg.show_netgraph_on_join);

        ui.audio_master_slider
            .set_value_no_signal(f64::from(cfg.audio.master_volume));
        ui.audio_sfx_slider
            .set_value_no_signal(f64::from(cfg.audio.sfx_volume));
        ui.audio_ui_slider
            .set_value_no_signal(f64::from(cfg.audio.ui_volume));
        ui.audio_music_slider
            .set_value_no_signal(f64::from(cfg.audio.music_volume));

        for (mode, btn) in &mut ui.window_buttons {
            set_button_selected(btn, *mode == cfg.window_mode);
        }
        for (res, btn) in &mut ui.resolution_buttons {
            set_button_selected(btn, *res == cfg.resolution);
        }
        for (msaa, btn) in &mut ui.msaa_buttons {
            set_button_selected(btn, *msaa == cfg.msaa_3d);
        }
        self.refresh_resolution_label();
        self.refresh_slider_labels();
        self.refresh_crosshair_preview();
        self.refresh_bind_labels();
    }
}

fn set_button_selected(btn: &mut Gd<Button>, selected: bool) {
    btn.set_disabled(selected);
    if selected {
        let mut style = StyleBoxFlat::new_gd();
        style.set_bg_color(Color::from_rgba(0.10, 0.24, 0.34, 0.95));
        style.set_border_width_all(2);
        style.set_border_color(Color::from_rgba(0.30, 0.95, 1.0, 0.95));
        style.set_corner_radius_all(4);
        btn.add_theme_stylebox_override("disabled", &style);
        btn.add_theme_color_override("font_disabled_color", Color::from_rgb(0.45, 1.0, 0.85));
    } else {
        btn.remove_theme_stylebox_override("disabled");
        btn.remove_theme_color_override("font_disabled_color");
    }
}

fn build_menu_2d_backdrop(parent: &mut Gd<Control>) -> Gd<Control> {
    let mut root = Control::new_alloc();
    root.set_name("MenuBackdrop2D");
    root.set_anchors_preset(LayoutPreset::FULL_RECT);
    root.set_mouse_filter(MouseFilter::IGNORE);
    parent.add_child(&root);

    // Solid dark tactical slate background (no 3D map loaded behind menus by default).
    let mut bg = ColorRect::new_alloc();
    bg.set_anchors_preset(LayoutPreset::FULL_RECT);
    bg.set_color(Color::from_rgb(0.045, 0.065, 0.105));
    bg.set_mouse_filter(MouseFilter::IGNORE);
    root.add_child(&bg);

    // Subtle horizontal header/footer atmospheric bands for clean visual depth.
    let mut top_band = ColorRect::new_alloc();
    top_band.set_anchors_preset(LayoutPreset::TOP_WIDE);
    top_band.set_offset(Side::BOTTOM, 160.0);
    top_band.set_color(Color::from_rgba(0.08, 0.15, 0.24, 0.55));
    top_band.set_mouse_filter(MouseFilter::IGNORE);
    root.add_child(&top_band);

    let mut top_accent = ColorRect::new_alloc();
    top_accent.set_anchors_preset(LayoutPreset::TOP_WIDE);
    top_accent.set_offset(Side::TOP, 3.0);
    top_accent.set_offset(Side::BOTTOM, 5.0);
    top_accent.set_color(Color::from_rgba(0.24, 0.84, 0.96, 0.45));
    top_accent.set_mouse_filter(MouseFilter::IGNORE);
    root.add_child(&top_accent);

    let mut bottom_band = ColorRect::new_alloc();
    bottom_band.set_anchors_preset(LayoutPreset::BOTTOM_WIDE);
    bottom_band.set_offset(Side::TOP, -96.0);
    bottom_band.set_color(Color::from_rgba(0.025, 0.038, 0.065, 0.80));
    bottom_band.set_mouse_filter(MouseFilter::IGNORE);
    root.add_child(&bottom_band);

    root
}

fn build_backdrop_root(
    parent: &mut Gd<Control>,
    scrim_alpha: f32,
    pass_through_scrim: bool,
) -> (Gd<Control>, Gd<CenterContainer>) {
    let mut root = Control::new_alloc();
    root.set_anchors_preset(LayoutPreset::FULL_RECT);
    if pass_through_scrim {
        root.set_mouse_filter(MouseFilter::IGNORE);
    }
    parent.add_child(&root);

    let mut scrim = ColorRect::new_alloc();
    scrim.set_color(Color::from_rgba(0.03, 0.05, 0.09, scrim_alpha));
    scrim.set_anchors_preset(LayoutPreset::FULL_RECT);
    if pass_through_scrim {
        scrim.set_mouse_filter(MouseFilter::IGNORE);
    }
    root.add_child(&scrim);

    let mut center = CenterContainer::new_alloc();
    center.set_anchors_preset(LayoutPreset::FULL_RECT);
    if pass_through_scrim {
        center.set_mouse_filter(MouseFilter::IGNORE);
    }
    root.add_child(&center);

    (root, center)
}

fn make_padded_panel(border: Color, padding: i32) -> (Gd<PanelContainer>, Gd<MarginContainer>) {
    let mut panel = PanelContainer::new_alloc();
    panel.add_theme_stylebox_override("panel", &make_panel_style(border));

    let mut margin = MarginContainer::new_alloc();
    for side in ["margin_left", "margin_right", "margin_top", "margin_bottom"] {
        margin.add_theme_constant_override(side, padding);
    }
    panel.add_child(&margin);
    (panel, margin)
}

fn make_card(
    center: &mut Gd<CenterContainer>,
    width: f32,
    border: Color,
    padding: i32,
) -> Gd<VBoxContainer> {
    let (mut panel, mut margin) = make_padded_panel(border, padding);
    panel.set_custom_minimum_size(Vector2::new(width, 0.0));
    center.add_child(&panel);

    let mut vbox = VBoxContainer::new_alloc();
    vbox.add_theme_constant_override("separation", 12);
    margin.add_child(&vbox);
    vbox
}

fn make_label(text: &str, font_size: i32, color: Color, align: HorizontalAlignment) -> Gd<Label> {
    let mut lbl = Label::new_alloc();
    lbl.set_text(text);
    lbl.set_horizontal_alignment(align);
    lbl.add_theme_font_size_override("font_size", font_size);
    lbl.add_theme_color_override("font_color", color);
    lbl
}

fn make_button(text: &str, min_height: f32) -> Gd<Button> {
    let mut btn = Button::new_alloc();
    btn.set_text(text);
    btn.set_custom_minimum_size(Vector2::new(0.0, min_height));
    btn
}

fn build_rejoin_banner(
    hud: Gd<HudController>,
    padding: i32,
    btn_height: f32,
) -> (Gd<PanelContainer>, Gd<Label>) {
    let (mut panel, mut margin) =
        make_padded_panel(Color::from_rgba(1.0, 0.78, 0.24, 0.85), padding);
    panel.set_visible(false);
    let mut row = HBoxContainer::new_alloc();
    row.add_theme_constant_override("separation", 10);
    let mut label = make_label(
        "ACTIVE MATCH IN PROGRESS",
        12,
        Color::from_rgb(1.0, 0.86, 0.35),
        HorizontalAlignment::LEFT,
    );
    label.set_h_size_flags(SizeFlags::EXPAND_FILL);
    let mut rejoin_btn = make_button("REJOIN MATCH", btn_height);
    rejoin_btn.set_custom_minimum_size(Vector2::new(132.0, btn_height));
    row.add_child(&label);
    row.add_child(&rejoin_btn);
    margin.add_child(&row);
    {
        let mut h = hud;
        rejoin_btn.signals().pressed().connect(move || {
            h.bind_mut().mm_rejoin_match();
        });
    }
    (panel, label)
}

fn build_home_screen(
    parent: &mut Gd<Control>,
    hud: Gd<HudController>,
) -> (Gd<Control>, Gd<Label>, HomeAccountBar, Gd<Label>) {
    let (root, mut center) = build_backdrop_root(parent, 0.42, false);
    let mut vbox = make_card(
        &mut center,
        540.0,
        Color::from_rgba(0.25, 0.85, 0.95, 0.65),
        24,
    );

    vbox.add_child(&make_label(
        "OPEN MULTIPLAYER FPS BASE",
        12,
        Color::from_rgb(0.42, 0.92, 1.0),
        HorizontalAlignment::CENTER,
    ));
    vbox.add_child(&make_label(
        "TRIGGER",
        34,
        Color::from_rgb(0.96, 0.98, 1.0),
        HorizontalAlignment::CENTER,
    ));
    vbox.add_child(&make_label(
        "64 Hz Authoritative  •  Sub-Tick Hitscan  •  Rust + Godot 4.4",
        12,
        Color::from_rgb(0.70, 0.77, 0.86),
        HorizontalAlignment::CENTER,
    ));

    // Account / Profile Bar (Control Plane)
    let (acct_panel, mut acct_margin) =
        make_padded_panel(Color::from_rgba(0.28, 0.82, 0.96, 0.45), 10);
    let mut acct_vbox = VBoxContainer::new_alloc();
    acct_vbox.add_theme_constant_override("separation", 6);
    let mut summary_label = make_label(
        "NOT SIGNED IN   •   Play offline/LAN or sign in for Matchmaking & Stats",
        12,
        Color::from_rgb(0.86, 0.95, 1.0),
        HorizontalAlignment::CENTER,
    );
    summary_label.set_autowrap_mode(AutowrapMode::WORD);
    acct_vbox.add_child(&summary_label);

    let mut signed_out_row = HBoxContainer::new_alloc();
    signed_out_row.add_theme_constant_override("separation", 8);
    let mut sign_in_btn = make_button("SIGN IN", 28.0);
    sign_in_btn.set_h_size_flags(SizeFlags::EXPAND_FILL);
    let mut register_btn = make_button("REGISTER", 28.0);
    register_btn.set_h_size_flags(SizeFlags::EXPAND_FILL);
    let mut guest_btn = make_button("PLAY AS GUEST", 28.0);
    guest_btn.set_h_size_flags(SizeFlags::EXPAND_FILL);
    signed_out_row.add_child(&sign_in_btn);
    signed_out_row.add_child(&register_btn);
    signed_out_row.add_child(&guest_btn);
    acct_vbox.add_child(&signed_out_row);

    let mut signed_in_row = HBoxContainer::new_alloc();
    signed_in_row.add_theme_constant_override("separation", 8);
    signed_in_row.set_visible(false);
    let mut refresh_prof_btn = make_button("REFRESH STATS", 26.0);
    refresh_prof_btn.set_h_size_flags(SizeFlags::EXPAND_FILL);
    let mut sign_out_btn = make_button("SIGN OUT", 26.0);
    sign_out_btn.set_h_size_flags(SizeFlags::EXPAND_FILL);
    let mut sign_out_all_btn = make_button("SIGN OUT ALL", 26.0);
    sign_out_all_btn.set_h_size_flags(SizeFlags::EXPAND_FILL);
    signed_in_row.add_child(&refresh_prof_btn);
    signed_in_row.add_child(&sign_out_btn);
    signed_in_row.add_child(&sign_out_all_btn);
    acct_vbox.add_child(&signed_in_row);

    acct_margin.add_child(&acct_vbox);
    vbox.add_child(&acct_panel);

    // Active-Match Rejoin Banner (hidden unless backend reports an in-progress match)
    let (rejoin_panel, rejoin_label) = build_rejoin_banner(hud.clone(), 8, 28.0);
    vbox.add_child(&rejoin_panel);

    let profile = make_label(
        "PLAYER: Player   •   FOV 103°   •   SENS 1.00",
        12,
        Color::from_rgb(0.45, 1.0, 0.78),
        HorizontalAlignment::CENTER,
    );
    vbox.add_child(&profile);

    let play_btn = make_button("PLAY  —  MATCHMAKING, BROWSER & LAN", 40.0);
    let replays_btn = make_button("REPLAYS  —  WATCH .afps DEMOS", 34.0);
    let settings_btn = make_button("SETTINGS", 34.0);
    let quit_btn = make_button("QUIT TO DESKTOP", 32.0);
    vbox.add_child(&play_btn);
    vbox.add_child(&replays_btn);
    vbox.add_child(&settings_btn);
    vbox.add_child(&quit_btn);

    let mut status = make_label(
        "",
        13,
        Color::from_rgb(1.0, 0.78, 0.35),
        HorizontalAlignment::CENTER,
    );
    status.set_autowrap_mode(AutowrapMode::WORD);
    status.set_visible(false);
    vbox.add_child(&status);

    {
        let mut h = hud.clone();
        sign_in_btn.signals().pressed().connect(move || {
            h.bind_mut().open_auth_modal(false);
        });
    }
    {
        let mut h = hud.clone();
        register_btn.signals().pressed().connect(move || {
            h.bind_mut().open_auth_modal(true);
        });
    }
    {
        let mut h = hud.clone();
        guest_btn.signals().pressed().connect(move || {
            h.bind_mut().auth_play_guest(GString::new());
        });
    }
    {
        let mut h = hud.clone();
        refresh_prof_btn.signals().pressed().connect(move || {
            h.bind_mut().auth_refresh_profile();
        });
    }
    {
        let mut h = hud.clone();
        sign_out_btn.signals().pressed().connect(move || {
            h.bind_mut().auth_sign_out(false);
        });
    }
    {
        let mut h = hud.clone();
        sign_out_all_btn.signals().pressed().connect(move || {
            h.bind_mut().auth_sign_out(true);
        });
    }
    {
        let mut h = hud.clone();
        play_btn.signals().pressed().connect(move || {
            h.bind_mut().navigate_play();
        });
    }
    {
        let mut h = hud.clone();
        replays_btn.signals().pressed().connect(move || {
            h.bind_mut().navigate_replays();
        });
    }
    {
        let mut h = hud.clone();
        settings_btn.signals().pressed().connect(move || {
            h.bind_mut().navigate_settings();
        });
    }
    {
        let h = hud;
        quit_btn.signals().pressed().connect(move || {
            h.get_tree().quit();
        });
    }

    let home_account = HomeAccountBar {
        summary_label,
        signed_out_row,
        signed_in_row,
        rejoin_panel,
        rejoin_label,
    };

    (root, profile, home_account, status)
}

fn build_auth_modal(parent: &mut Gd<Control>, hud: Gd<HudController>) -> AuthModal {
    let (mut root, mut center) = build_backdrop_root(parent, 0.86, false);
    root.set_visible(false);
    let mut modal_style = make_panel_style(Color::from_rgba(0.32, 0.88, 1.0, 0.85));
    modal_style.set_bg_color(Color::from_rgba(0.05, 0.08, 0.13, 0.98));
    let mut panel = PanelContainer::new_alloc();
    panel.add_theme_stylebox_override("panel", &modal_style);
    panel.set_custom_minimum_size(Vector2::new(440.0, 0.0));
    let mut margin = MarginContainer::new_alloc();
    for side in ["margin_left", "margin_right", "margin_top", "margin_bottom"] {
        margin.add_theme_constant_override(side, 22);
    }
    let mut vbox = VBoxContainer::new_alloc();
    vbox.add_theme_constant_override("separation", 12);
    margin.add_child(&vbox);
    panel.add_child(&margin);
    center.add_child(&panel);

    vbox.add_child(&make_label(
        "ACCOUNT  —  CONTROL PLANE",
        18,
        Color::from_rgb(0.95, 0.98, 1.0),
        HorizontalAlignment::CENTER,
    ));

    let mut tabs = HBoxContainer::new_alloc();
    tabs.add_theme_constant_override("separation", 8);
    let mut sign_in_tab = make_button("SIGN IN", 30.0);
    sign_in_tab.set_h_size_flags(SizeFlags::EXPAND_FILL);
    let mut register_tab = make_button("REGISTER", 30.0);
    register_tab.set_h_size_flags(SizeFlags::EXPAND_FILL);
    tabs.add_child(&sign_in_tab);
    tabs.add_child(&register_tab);
    vbox.add_child(&tabs);

    let mut username_input = LineEdit::new_alloc();
    username_input.set_placeholder("username (3-24 chars)");
    username_input.set_max_length(24);
    username_input.set_h_size_flags(SizeFlags::EXPAND_FILL);
    vbox.add_child(&labeled_row("Username", username_input.clone().upcast()));

    let mut password_input = LineEdit::new_alloc();
    password_input.set_placeholder("password (min 8 chars)");
    password_input.set_secret(true);
    password_input.set_max_length(128);
    password_input.set_h_size_flags(SizeFlags::EXPAND_FILL);
    vbox.add_child(&labeled_row("Password", password_input.clone().upcast()));

    let mut display_name_input = LineEdit::new_alloc();
    display_name_input.set_placeholder("Optional in-game display name");
    display_name_input.set_max_length(MAX_PLAYER_NAME_CHARS as i32);
    display_name_input.set_h_size_flags(SizeFlags::EXPAND_FILL);
    let mut display_name_row = labeled_row("Display Name", display_name_input.clone().upcast());
    display_name_row.set_visible(false);
    vbox.add_child(&display_name_row);

    let mut insecure_http_warn = make_label(
        "WARNING: Configured backend URL uses unencrypted http:// on a non-local host. Credentials will be sent in plaintext unless you switch to https://.",
        11,
        Color::from_rgb(1.0, 0.45, 0.35),
        HorizontalAlignment::LEFT,
    );
    insecure_http_warn.set_autowrap_mode(AutowrapMode::WORD);
    insecure_http_warn.set_visible(false);
    vbox.add_child(&insecure_http_warn);

    let mut allow_insecure_http = CheckButton::new_alloc();
    allow_insecure_http.set_text("I understand — allow plaintext HTTP auth");
    allow_insecure_http.set_visible(false);
    vbox.add_child(&allow_insecure_http);

    let mut feedback_label = make_label(
        "",
        12,
        Color::from_rgb(1.0, 0.78, 0.35),
        HorizontalAlignment::CENTER,
    );
    feedback_label.set_autowrap_mode(AutowrapMode::WORD);
    vbox.add_child(&feedback_label);

    let mut btn_row = HBoxContainer::new_alloc();
    btn_row.add_theme_constant_override("separation", 10);
    let mut cancel_btn = make_button("CANCEL", 34.0);
    cancel_btn.set_h_size_flags(SizeFlags::EXPAND_FILL);
    let mut submit_btn = make_button("SIGN IN", 34.0);
    submit_btn.set_h_size_flags(SizeFlags::EXPAND_FILL);
    btn_row.add_child(&cancel_btn);
    btn_row.add_child(&submit_btn);
    vbox.add_child(&btn_row);

    {
        let mut h = hud.clone();
        sign_in_tab.signals().pressed().connect(move || {
            h.bind_mut()
                .with_menu_shell(|s| s.set_auth_modal_mode(false));
        });
    }
    {
        let mut h = hud.clone();
        register_tab.signals().pressed().connect(move || {
            h.bind_mut()
                .with_menu_shell(|s| s.set_auth_modal_mode(true));
        });
    }
    {
        let mut h = hud.clone();
        cancel_btn.signals().pressed().connect(move || {
            h.bind_mut().close_auth_modal();
        });
    }
    {
        let mut h = hud;
        submit_btn.signals().pressed().connect(move || {
            h.bind_mut().submit_auth_modal();
        });
    }

    AuthModal {
        root,
        sign_in_tab,
        register_tab,
        username_input,
        password_input,
        display_name_row,
        display_name_input,
        insecure_http_warn,
        allow_insecure_http,
        feedback_label,
        submit_btn,
        is_register_mode: false,
    }
}

fn build_play_screen(
    parent: &mut Gd<Control>,
    hud: Gd<HudController>,
    net: Gd<NetworkManager>,
    settings_store: Gd<SettingsStore>,
    initial_name: &str,
    initial_settings: &UserSettings,
    initial_match_cfg: MatchConfig,
) -> PlayScreen {
    let (mut root, mut center) = build_backdrop_root(parent, 0.56, false);
    root.set_visible(false);
    let mut vbox = make_card(
        &mut center,
        1040.0,
        Color::from_rgba(0.25, 0.85, 0.95, 0.65),
        16,
    );
    vbox.add_theme_constant_override("separation", 8);

    let mut top = HBoxContainer::new_alloc();
    top.add_theme_constant_override("separation", 12);
    let mut back_btn = make_button("← HOME", 30.0);
    back_btn.set_custom_minimum_size(Vector2::new(100.0, 30.0));
    let mut heading = make_label(
        "PLAY  —  MATCHMAKING, SERVER BROWSER & LAN",
        17,
        Color::from_rgb(0.95, 0.98, 1.0),
        HorizontalAlignment::CENTER,
    );
    heading.set_h_size_flags(SizeFlags::EXPAND_FILL);
    let mut cfg_btn = make_button("SETTINGS", 30.0);
    cfg_btn.set_custom_minimum_size(Vector2::new(100.0, 30.0));
    top.add_child(&back_btn);
    top.add_child(&heading);
    top.add_child(&cfg_btn);
    vbox.add_child(&top);

    // Rejoin banner (visible when player has an active in-progress match)
    let (rejoin_panel, rejoin_label) = build_rejoin_banner(hud.clone(), 6, 26.0);
    vbox.add_child(&rejoin_panel);

    // Compact Mode + Map + Name selector strip
    let mut modes_row = HBoxContainer::new_alloc();
    modes_row.add_theme_constant_override("separation", 8);
    let mut mode_buttons = Vec::with_capacity(REGISTERED_MODES.len());
    for mode in REGISTERED_MODES {
        let mut btn = make_button(mode.name, 34.0);
        btn.set_h_size_flags(SizeFlags::EXPAND_FILL);
        btn.set_tooltip_text(mode.tagline);
        btn.add_theme_font_size_override("font_size", 12);
        let mut h = hud.clone();
        let mode_id = i32::from(mode.mode_id);
        btn.signals().pressed().connect(move || {
            h.bind_mut().select_play_mode(mode_id);
        });
        modes_row.add_child(&btn);
        mode_buttons.push((mode.mode_id, btn));
    }
    vbox.add_child(&modes_row);

    let mut maps_and_name = HBoxContainer::new_alloc();
    maps_and_name.add_theme_constant_override("separation", 8);
    let mut map_buttons = Vec::with_capacity(REGISTERED_MAPS.len());
    for map in REGISTERED_MAPS {
        let mut btn = make_button(&format!("{} [{}]", map.display_name, map.id), 32.0);
        btn.set_h_size_flags(SizeFlags::EXPAND_FILL);
        btn.set_tooltip_text(map.tagline);
        btn.add_theme_font_size_override("font_size", 12);
        let mut h = hud.clone();
        let map_id = map.id;
        btn.signals().pressed().connect(move || {
            h.bind_mut().select_play_map(GString::from(map_id));
        });
        maps_and_name.add_child(&btn);
        map_buttons.push((map.id, btn));
    }
    let mut name_input = LineEdit::new_alloc();
    name_input.set_text(initial_name);
    name_input.set_placeholder("Player Name");
    name_input.set_max_length(MAX_PLAYER_NAME_CHARS as i32);
    name_input.set_custom_minimum_size(Vector2::new(210.0, 32.0));
    maps_and_name.add_child(&name_input);
    vbox.add_child(&maps_and_name);

    let col_border = Color::from_rgba(0.25, 0.85, 0.95, 0.45);

    // Row 1: Matchmaking Queue (left) + Public Server Browser (right)
    let mut online_cols = HBoxContainer::new_alloc();
    online_cols.add_theme_constant_override("separation", 12);

    let (mut mm_panel, mut mm_margin) = make_padded_panel(col_border, 10);
    mm_panel.set_h_size_flags(SizeFlags::EXPAND_FILL);
    let mut mm_vbox = VBoxContainer::new_alloc();
    mm_vbox.add_theme_constant_override("separation", 6);
    mm_vbox.add_child(&make_label(
        "MATCHMAKING QUEUE  (ONLINE)",
        13,
        Color::from_rgb(0.45, 0.95, 1.0),
        HorizontalAlignment::LEFT,
    ));
    let mut mm_reg_row = HBoxContainer::new_alloc();
    mm_reg_row.add_theme_constant_override("separation", 8);
    mm_reg_row.add_child(&make_label(
        "Region:",
        12,
        Color::from_rgb(0.82, 0.87, 0.94),
        HorizontalAlignment::LEFT,
    ));
    let mut mm_region_input = LineEdit::new_alloc();
    mm_region_input.set_text("local");
    mm_region_input.set_placeholder("local / us-east / eu-west");
    mm_region_input.set_h_size_flags(SizeFlags::EXPAND_FILL);
    mm_reg_row.add_child(&mm_region_input);
    mm_vbox.add_child(&mm_reg_row);

    let mut mm_status_label = make_label(
        "Ready to queue for the selected Game Mode.",
        11,
        Color::from_rgb(0.76, 0.86, 0.95),
        HorizontalAlignment::LEFT,
    );
    mm_status_label.set_autowrap_mode(AutowrapMode::WORD);
    mm_status_label.set_custom_minimum_size(Vector2::new(0.0, 38.0));
    mm_vbox.add_child(&mm_status_label);

    let mm_find_btn = make_button("FIND MATCH", 34.0);
    mm_vbox.add_child(&mm_find_btn);
    mm_margin.add_child(&mm_vbox);
    online_cols.add_child(&mm_panel);

    let (mut browser_panel, mut browser_margin) = make_padded_panel(col_border, 10);
    browser_panel.set_h_size_flags(SizeFlags::EXPAND_FILL);
    let mut bv = VBoxContainer::new_alloc();
    bv.add_theme_constant_override("separation", 6);
    let mut b_head = HBoxContainer::new_alloc();
    b_head.add_theme_constant_override("separation", 8);
    let mut b_title = make_label(
        "SERVER BROWSER  (PUBLIC LOBBIES)",
        13,
        Color::from_rgb(0.45, 0.95, 1.0),
        HorizontalAlignment::LEFT,
    );
    b_title.set_h_size_flags(SizeFlags::EXPAND_FILL);
    let mut refresh_servers_btn = make_button("REFRESH", 24.0);
    refresh_servers_btn.set_custom_minimum_size(Vector2::new(82.0, 24.0));
    b_head.add_child(&b_title);
    b_head.add_child(&refresh_servers_btn);
    bv.add_child(&b_head);

    let server_browser_status = make_label(
        "Press REFRESH to query live servers.",
        11,
        Color::from_rgb(0.70, 0.80, 0.90),
        HorizontalAlignment::LEFT,
    );
    bv.add_child(&server_browser_status);

    let mut srv_scroll = ScrollContainer::new_alloc();
    srv_scroll.set_custom_minimum_size(Vector2::new(0.0, 76.0));
    srv_scroll.set_h_size_flags(SizeFlags::EXPAND_FILL);
    let mut server_list_vbox = VBoxContainer::new_alloc();
    server_list_vbox.set_h_size_flags(SizeFlags::EXPAND_FILL);
    server_list_vbox.add_theme_constant_override("separation", 4);
    srv_scroll.add_child(&server_list_vbox);
    bv.add_child(&srv_scroll);

    browser_margin.add_child(&bv);
    online_cols.add_child(&browser_panel);
    vbox.add_child(&online_cols);

    // Row 2: Host Local Match (left) + Direct Connect (right)
    let mut cols = HBoxContainer::new_alloc();
    cols.add_theme_constant_override("separation", 12);

    let (mut host_panel, mut hm) = make_padded_panel(col_border, 10);
    host_panel.set_h_size_flags(SizeFlags::EXPAND_FILL);
    let mut hv = VBoxContainer::new_alloc();
    hv.add_theme_constant_override("separation", 6);
    hv.add_child(&make_label(
        "HOST LOCAL MATCH  (LISTEN SERVER)",
        13,
        Color::from_rgb(0.45, 0.92, 1.0),
        HorizontalAlignment::LEFT,
    ));

    let mut host_grid = GridContainer::new_alloc();
    host_grid.set_columns(4);
    host_grid.add_theme_constant_override("h_separation", 8);
    host_grid.add_theme_constant_override("v_separation", 5);

    let mut host_port_input = LineEdit::new_alloc();
    host_port_input.set_text(&NetworkManager::DEFAULT_PORT.to_string());
    host_port_input.set_h_size_flags(SizeFlags::EXPAND_FILL);

    let make_spin = |min: f64, max: f64, val: f64| {
        let mut s = SpinBox::new_alloc();
        s.set_min(min);
        s.set_max(max);
        s.set_step(1.0);
        s.set_value_no_signal(val);
        s.set_h_size_flags(SizeFlags::EXPAND_FILL);
        s
    };
    let score_limit_spin = make_spin(1.0, 9999.0, f64::from(initial_match_cfg.score_limit));
    let match_sec_spin = make_spin(5.0, 3600.0, f64::from(initial_match_cfg.match_duration_sec));
    let warmup_sec_spin = make_spin(1.0, 300.0, f64::from(initial_match_cfg.warmup_duration_sec));
    let min_players_spin = make_spin(1.0, 16.0, f64::from(initial_match_cfg.min_players));

    let add_field = |grid: &mut Gd<GridContainer>, label: &str, ctrl: &Gd<Control>| {
        grid.add_child(&make_label(
            label,
            12,
            Color::from_rgb(0.82, 0.87, 0.94),
            HorizontalAlignment::LEFT,
        ));
        grid.add_child(ctrl);
    };
    add_field(&mut host_grid, "Port", &host_port_input.clone().upcast());
    add_field(
        &mut host_grid,
        "Score",
        &score_limit_spin.clone().upcast(),
    );
    add_field(
        &mut host_grid,
        "Match (s)",
        &match_sec_spin.clone().upcast(),
    );
    add_field(
        &mut host_grid,
        "Warmup (s)",
        &warmup_sec_spin.clone().upcast(),
    );
    add_field(
        &mut host_grid,
        "Min Players",
        &min_players_spin.clone().upcast(),
    );
    hv.add_child(&host_grid);

    let host_btn = make_button("HOST & PLAY", 34.0);
    hv.add_child(&host_btn);
    hm.add_child(&hv);
    cols.add_child(&host_panel);

    let (mut join_panel, mut jm) = make_padded_panel(col_border, 10);
    join_panel.set_h_size_flags(SizeFlags::EXPAND_FILL);
    let mut jv = VBoxContainer::new_alloc();
    jv.add_theme_constant_override("separation", 6);
    jv.add_child(&make_label(
        "DIRECT CONNECT  (LAN / CUSTOM IP)",
        13,
        Color::from_rgb(0.45, 0.92, 1.0),
        HorizontalAlignment::LEFT,
    ));

    let mut join_grid = GridContainer::new_alloc();
    join_grid.set_columns(2);
    join_grid.add_theme_constant_override("h_separation", 8);
    join_grid.add_theme_constant_override("v_separation", 5);

    let mut join_ip_input = LineEdit::new_alloc();
    join_ip_input.set_text(&initial_settings.last_server_ip);
    join_ip_input.set_placeholder("127.0.0.1");
    join_ip_input.set_h_size_flags(SizeFlags::EXPAND_FILL);

    let mut join_port_input = LineEdit::new_alloc();
    join_port_input.set_text(&initial_settings.last_server_port.to_string());
    join_port_input.set_placeholder("7777");
    join_port_input.set_h_size_flags(SizeFlags::EXPAND_FILL);

    add_field(&mut join_grid, "Server IP", &join_ip_input.clone().upcast());
    add_field(
        &mut join_grid,
        "UDP Port",
        &join_port_input.clone().upcast(),
    );
    jv.add_child(&join_grid);

    let mut join_hint = make_label(
        "Connect directly by IP & UDP port without using the online control plane.",
        11,
        Color::from_rgb(0.68, 0.74, 0.83),
        HorizontalAlignment::LEFT,
    );
    join_hint.set_autowrap_mode(AutowrapMode::WORD);
    jv.add_child(&join_hint);

    let join_btn = make_button("JOIN SERVER", 34.0);
    jv.add_child(&join_btn);
    jm.add_child(&jv);
    cols.add_child(&join_panel);

    vbox.add_child(&cols);

    let mut status_label = make_label(
        "",
        12,
        Color::from_rgb(1.0, 0.78, 0.35),
        HorizontalAlignment::CENTER,
    );
    status_label.set_autowrap_mode(AutowrapMode::WORD);
    status_label.set_visible(false);
    vbox.add_child(&status_label);

    // Standalone button closures (never borrow HudController across NetworkManager/SettingsStore emissions)
    {
        let mut h = hud.clone();
        back_btn.signals().pressed().connect(move || {
            h.bind_mut().navigate_home();
        });
    }
    {
        let mut h = hud.clone();
        cfg_btn.signals().pressed().connect(move || {
            h.bind_mut().navigate_settings();
        });
    }
    {
        let mut h = hud.clone();
        mm_find_btn.signals().pressed().connect(move || {
            h.bind_mut().mm_toggle_search();
        });
    }
    {
        let mut h = hud.clone();
        refresh_servers_btn.signals().pressed().connect(move || {
            h.bind_mut().servers_refresh();
        });
    }
    {
        let mut h = hud.clone();
        let mut n = net.clone();
        let mut store = settings_store.clone();
        let name_in = name_input.clone();
        let port_in = host_port_input.clone();
        let s_lim = score_limit_spin.clone();
        let m_sec = match_sec_spin.clone();
        let w_sec = warmup_sec_spin.clone();
        let m_ply = min_players_spin.clone();
        host_btn.signals().pressed().connect(move || {
            let Some(port) = parse_port_str(&port_in.get_text().to_string()) else {
                h.bind_mut()
                    .set_lobby_status("Enter a port number between 1 and 65535.");
                return;
            };
            let (selected_map_id, selected_mode_id) = {
                let hb = h.bind();
                (hb.get_selected_map_id(), hb.get_selected_mode_id())
            };
            let pname = name_in.get_text().to_string();
            n.bind_mut().set_player_name(GString::from(pname.as_str()));
            store
                .bind_mut()
                .update_last_connection(None, port as u16, &pname);
            n.bind_mut()
                .set_host_map_and_mode(selected_map_id, selected_mode_id);
            n.bind_mut().set_host_match_config(
                s_lim.get_value().round() as i32,
                m_sec.get_value().round() as i32,
                w_sec.get_value().round() as i32,
                m_ply.get_value().round() as i32,
            );
            if n.bind_mut().start_server(port, false) != Error::OK {
                h.bind_mut().set_lobby_status(&format!(
                    "Could not start server on port {port}. Close any app using that port or choose another."
                ));
            }
        });
    }
    {
        let mut h = hud;
        let mut n = net;
        let mut store = settings_store;
        let name_in = name_input.clone();
        let ip_in = join_ip_input.clone();
        let port_in = join_port_input.clone();
        join_btn.signals().pressed().connect(move || {
            let ip_raw = ip_in.get_text().to_string();
            let ip = ip_raw.trim();
            if ip.is_empty() {
                h.bind_mut()
                    .set_lobby_status("Enter a server IP address or hostname.");
                return;
            }
            let Some(port) = parse_port_str(&port_in.get_text().to_string()) else {
                h.bind_mut()
                    .set_lobby_status("Enter a port number between 1 and 65535.");
                return;
            };
            let pname = name_in.get_text().to_string();
            n.bind_mut().set_player_name(GString::from(pname.as_str()));
            store
                .bind_mut()
                .update_last_connection(Some(ip), port as u16, &pname);
            h.bind_mut().begin_connecting(
                &format!("{ip}:{port}"),
                &format!("Connecting to {ip}:{port}..."),
            );
            if n.bind_mut().join_server(ip.into(), port) != Error::OK {
                h.bind_mut().show_lobby(&format!(
                    "Could not connect to {ip}:{port}. Check the address and try again."
                ));
            }
        });
    }

    PlayScreen {
        root,
        rejoin_panel,
        rejoin_label,
        mode_buttons,
        map_buttons,
        name_input,
        mm_region_input,
        mm_status_label,
        mm_find_btn,
        server_browser_status,
        server_list_vbox,
        host_port_input,
        score_limit_spin,
        match_sec_spin,
        warmup_sec_spin,
        min_players_spin,
        join_ip_input,
        join_port_input,
        status_label,
    }
}

fn build_connecting_screen(
    parent: &mut Gd<Control>,
    hud: Gd<HudController>,
    net: Gd<NetworkManager>,
) -> (Gd<Control>, Gd<Label>, Gd<Label>) {
    let (mut root, mut center) = build_backdrop_root(parent, 0.64, false);
    root.set_visible(false);
    let mut vbox = make_card(
        &mut center,
        440.0,
        Color::from_rgba(0.25, 0.85, 0.95, 0.65),
        24,
    );

    vbox.add_child(&make_label(
        "CONNECTING",
        20,
        Color::from_rgb(0.45, 0.92, 1.0),
        HorizontalAlignment::CENTER,
    ));
    let target = make_label(
        "127.0.0.1:7777",
        15,
        Color::from_rgb(0.95, 0.98, 1.0),
        HorizontalAlignment::CENTER,
    );
    vbox.add_child(&target);
    let mut status = make_label(
        "Establishing UDP session...",
        13,
        Color::from_rgb(0.75, 0.82, 0.90),
        HorizontalAlignment::CENTER,
    );
    status.set_autowrap_mode(AutowrapMode::WORD);
    vbox.add_child(&status);

    let cancel_btn = make_button("CANCEL", 36.0);
    vbox.add_child(&cancel_btn);

    cancel_btn.signals().pressed().connect(move || {
        let mut n = net.clone();
        let mut h = hud.clone();
        n.bind_mut().close_session();
        h.bind_mut().cancel_connecting_ui();
    });

    (root, target, status)
}

fn build_pause_screen(
    parent: &mut Gd<Control>,
    hud: Gd<HudController>,
    net: Gd<NetworkManager>,
    world: Gd<GameWorld>,
) -> (Gd<Control>, Gd<Button>, Gd<Button>, Gd<Button>) {
    let (mut root, mut center) = build_backdrop_root(parent, 0.52, true);
    root.set_visible(false);
    let mut vbox = make_card(
        &mut center,
        380.0,
        Color::from_rgba(0.25, 0.85, 0.95, 0.65),
        24,
    );

    vbox.add_child(&make_label(
        "MATCH MENU",
        22,
        Color::from_rgb(0.96, 0.98, 1.0),
        HorizontalAlignment::CENTER,
    ));
    vbox.add_child(&make_label(
        "Live multiplayer simulation continues in background",
        12,
        Color::from_rgb(0.68, 0.76, 0.85),
        HorizontalAlignment::CENTER,
    ));

    let resume_btn = make_button("RESUME MATCH  [ESC]", 38.0);
    let ready_btn = make_button("TOGGLE READY  [F4]", 34.0);
    let role_btn = make_button("TOGGLE SPECTATOR / JOIN  [M]", 34.0);
    let record_btn = make_button("RECORD DEMO  (.afps)", 34.0);
    let settings_btn = make_button("SETTINGS", 34.0);
    let disconnect_btn = make_button("DISCONNECT TO MENU", 34.0);

    vbox.add_child(&resume_btn);
    vbox.add_child(&ready_btn);
    vbox.add_child(&role_btn);
    vbox.add_child(&record_btn);
    vbox.add_child(&settings_btn);
    vbox.add_child(&disconnect_btn);

    {
        let mut h = hud.clone();
        resume_btn.signals().pressed().connect(move || {
            h.bind_mut().resume_from_pause();
        });
    }
    {
        let mut w = world.clone();
        let mut h = hud.clone();
        ready_btn.signals().pressed().connect(move || {
            w.bind_mut().toggle_local_ready();
            h.bind_mut().resume_from_pause();
        });
    }
    {
        let mut w = world.clone();
        let mut h = hud.clone();
        role_btn.signals().pressed().connect(move || {
            w.bind_mut().toggle_local_role();
            h.bind_mut().resume_from_pause();
        });
    }
    {
        let mut w = world;
        let mut h = hud.clone();
        record_btn.signals().pressed().connect(move || {
            let (msg, now_recording) = {
                let mut wb = w.bind_mut();
                if wb.is_recording_demo() {
                    (wb.stop_demo_recording().to_string(), false)
                } else {
                    (wb.start_demo_recording(GString::new()).to_string(), wb.is_recording_demo())
                }
            };
            let mut hb = h.bind_mut();
            hb.add_killfeed_entry(&msg);
            hb.with_menu_shell(|s| s.set_pause_recording_state(now_recording));
        });
    }
    {
        let mut h = hud;
        settings_btn.signals().pressed().connect(move || {
            h.bind_mut().navigate_settings();
        });
    }
    {
        let mut n = net;
        disconnect_btn.signals().pressed().connect(move || {
            n.bind_mut()
                .close_with_reason("Disconnected from match.".into());
        });
    }

    (root, ready_btn, role_btn, record_btn)
}

fn build_settings_screen(
    parent: &mut Gd<Control>,
    hud: Gd<HudController>,
    settings_store: Gd<SettingsStore>,
    initial: &UserSettings,
) -> SettingsScreen {
    let (mut root, mut center) = build_backdrop_root(parent, 0.62, false);
    root.set_visible(false);
    let mut vbox = make_card(
        &mut center,
        780.0,
        Color::from_rgba(0.25, 0.85, 0.95, 0.65),
        22,
    );

    vbox.add_child(&make_label(
        "SETTINGS",
        20,
        Color::from_rgb(0.95, 0.98, 1.0),
        HorizontalAlignment::CENTER,
    ));

    let mut tab_bar = HBoxContainer::new_alloc();
    tab_bar.add_theme_constant_override("separation", 8);
    let tab_names = ["Controls", "Crosshair", "Video & HUD", "Audio", "Keybinds"];
    let mut tab_btns_vec = Vec::with_capacity(5);
    for (idx, name) in tab_names.into_iter().enumerate() {
        let mut btn = make_button(name, 32.0);
        btn.set_h_size_flags(SizeFlags::EXPAND_FILL);
        let mut h = hud.clone();
        btn.signals().pressed().connect(move || {
            h.bind_mut().select_settings_tab(idx as i32);
        });
        tab_bar.add_child(&btn);
        tab_btns_vec.push(btn);
    }
    vbox.add_child(&tab_bar);

    let (mut page_holder, mut pm) =
        make_padded_panel(Color::from_rgba(0.25, 0.85, 0.95, 0.30), 16);
    page_holder.set_custom_minimum_size(Vector2::new(0.0, 340.0));
    vbox.add_child(&page_holder);

    // Tab 0: Controls
    let mut p0 = VBoxContainer::new_alloc();
    p0.add_theme_constant_override("separation", 10);
    let mut name_input = LineEdit::new_alloc();
    name_input.set_max_length(MAX_PLAYER_NAME_CHARS as i32);
    name_input.set_h_size_flags(SizeFlags::EXPAND_FILL);
    p0.add_child(&labeled_row("Default Player Name", name_input.clone().upcast()));

    let mut backend_url_input = LineEdit::new_alloc();
    backend_url_input.set_text(&initial.backend_url);
    backend_url_input.set_placeholder("http://127.0.0.1:8080 or https://api.example.com");
    backend_url_input.set_max_length(256);
    backend_url_input.set_h_size_flags(SizeFlags::EXPAND_FILL);
    p0.add_child(&labeled_row(
        "Backend API URL",
        backend_url_input.clone().upcast(),
    ));

    let (sens_row, sens_slider, sens_value) = make_slider_row(
        "Mouse Sensitivity",
        f64::from(MIN_MOUSE_SENS),
        f64::from(MAX_MOUSE_SENS),
        0.05,
        f64::from(initial.mouse_sensitivity),
        hud.clone(),
        false,
    );
    p0.add_child(&sens_row);

    let mut ads_row = HBoxContainer::new_alloc();
    ads_row.add_theme_constant_override("separation", 8);
    let mut ads_lbl = make_label(
        "Aim (ADS) Mode",
        13,
        Color::from_rgb(0.84, 0.89, 0.96),
        HorizontalAlignment::LEFT,
    );
    ads_lbl.set_custom_minimum_size(Vector2::new(170.0, 0.0));
    ads_row.add_child(&ads_lbl);
    let mut ads_mode_buttons = Vec::new();
    for mode in AdsMode::ALL {
        let mut btn = make_button(mode.label(), 28.0);
        btn.set_h_size_flags(SizeFlags::EXPAND_FILL);
        let mut h = hud.clone();
        btn.signals().pressed().connect(move || {
            h.bind_mut()
                .with_menu_shell(|s| s.set_draft_ads_mode(mode));
        });
        ads_row.add_child(&btn);
        ads_mode_buttons.push((mode, btn));
    }
    p0.add_child(&ads_row);

    let mut crouch_row = HBoxContainer::new_alloc();
    crouch_row.add_theme_constant_override("separation", 8);
    let mut crouch_lbl = make_label(
        "Crouch Mode",
        13,
        Color::from_rgb(0.84, 0.89, 0.96),
        HorizontalAlignment::LEFT,
    );
    crouch_lbl.set_custom_minimum_size(Vector2::new(170.0, 0.0));
    crouch_row.add_child(&crouch_lbl);
    let mut crouch_mode_buttons = Vec::new();
    for mode in CrouchMode::ALL {
        let mut btn = make_button(mode.label(), 28.0);
        btn.set_h_size_flags(SizeFlags::EXPAND_FILL);
        let mut h = hud.clone();
        btn.signals().pressed().connect(move || {
            h.bind_mut()
                .with_menu_shell(|s| s.set_draft_crouch_mode(mode));
        });
        crouch_row.add_child(&btn);
        crouch_mode_buttons.push((mode, btn));
    }
    p0.add_child(&crouch_row);

    let mut lean_row = HBoxContainer::new_alloc();
    lean_row.add_theme_constant_override("separation", 8);
    let mut lean_lbl = make_label(
        "Lean Mode",
        13,
        Color::from_rgb(0.84, 0.89, 0.96),
        HorizontalAlignment::LEFT,
    );
    lean_lbl.set_custom_minimum_size(Vector2::new(170.0, 0.0));
    lean_row.add_child(&lean_lbl);
    let mut lean_mode_buttons = Vec::new();
    for mode in LeanMode::ALL {
        let mut btn = make_button(mode.label(), 28.0);
        btn.set_h_size_flags(SizeFlags::EXPAND_FILL);
        let mut h = hud.clone();
        btn.signals().pressed().connect(move || {
            h.bind_mut()
                .with_menu_shell(|s| s.set_draft_lean_mode(mode));
        });
        lean_row.add_child(&btn);
        lean_mode_buttons.push((mode, btn));
    }
    p0.add_child(&lean_row);

    let (ads_sens_row, ads_sens_slider, ads_sens_value) = make_slider_row(
        "ADS Sensitivity Scale",
        f64::from(MIN_ADS_SENS_SCALE),
        f64::from(MAX_ADS_SENS_SCALE),
        0.05,
        f64::from(initial.ads_sens_scale),
        hud.clone(),
        false,
    );
    p0.add_child(&ads_sens_row);

    let mut invert_y = CheckButton::new_alloc();
    invert_y.set_text("Invert Vertical Mouse (Y-Axis)");
    p0.add_child(&invert_y);
    pm.add_child(&p0);

    // Tab 1: Crosshair
    let mut p1 = VBoxContainer::new_alloc();
    p1.add_theme_constant_override("separation", 10);

    let mut preview_box = PanelContainer::new_alloc();
    preview_box.set_custom_minimum_size(Vector2::new(0.0, 110.0));
    preview_box.add_theme_stylebox_override(
        "panel",
        &make_panel_style(Color::from_rgba(0.35, 0.45, 0.58, 0.55)),
    );
    let mut preview_stage = Control::new_alloc();
    preview_stage.set_custom_minimum_size(Vector2::new(0.0, 106.0));
    let crosshair_preview = CrosshairWidget::build();
    preview_stage.add_child(&crosshair_preview.root);
    preview_box.add_child(&preview_stage);
    p1.add_child(&preview_box);

    let mut color_row = HBoxContainer::new_alloc();
    color_row.add_theme_constant_override("separation", 6);
    color_row.add_child(&make_label(
        "Color:",
        13,
        Color::from_rgb(0.84, 0.89, 0.96),
        HorizontalAlignment::LEFT,
    ));
    let mut color_buttons = Vec::new();
    for color in CrosshairColor::ALL {
        let mut btn = make_button(color.label(), 28.0);
        btn.set_h_size_flags(SizeFlags::EXPAND_FILL);
        let mut h = hud.clone();
        btn.signals().pressed().connect(move || {
            h.bind_mut()
                .with_menu_shell(|s| s.set_draft_crosshair_color(color));
        });
        color_row.add_child(&btn);
        color_buttons.push((color, btn));
    }
    p1.add_child(&color_row);

    let (len_row, ch_len_slider, ch_len_value) = make_slider_row(
        "Arm Length",
        f64::from(CrosshairConfig::MIN_LENGTH),
        f64::from(CrosshairConfig::MAX_LENGTH),
        1.0,
        f64::from(initial.crosshair.length),
        hud.clone(),
        true,
    );
    let (thick_row, ch_thick_slider, ch_thick_value) = make_slider_row(
        "Thickness",
        f64::from(CrosshairConfig::MIN_THICKNESS),
        f64::from(CrosshairConfig::MAX_THICKNESS),
        1.0,
        f64::from(initial.crosshair.thickness),
        hud.clone(),
        true,
    );
    let (gap_row, ch_gap_slider, ch_gap_value) = make_slider_row(
        "Center Gap",
        f64::from(CrosshairConfig::MIN_GAP),
        f64::from(CrosshairConfig::MAX_GAP),
        1.0,
        f64::from(initial.crosshair.gap),
        hud.clone(),
        true,
    );
    p1.add_child(&len_row);
    p1.add_child(&thick_row);
    p1.add_child(&gap_row);

    let mut ch_dot = CheckButton::new_alloc();
    ch_dot.set_text("Show Center Dot");
    {
        let mut h = hud.clone();
        ch_dot.signals().toggled().connect(move |_| {
            h.bind_mut()
                .with_menu_shell(MenuShell::refresh_crosshair_preview);
        });
    }
    p1.add_child(&ch_dot);
    pm.add_child(&p1);

    // Tab 2: Video & HUD
    let mut p2 = VBoxContainer::new_alloc();
    p2.add_theme_constant_override("separation", 10);

    let (fov_row, fov_slider, fov_value) = make_slider_row(
        "Field of View (FOV)",
        f64::from(MIN_FOV_DEG),
        f64::from(MAX_FOV_DEG),
        1.0,
        f64::from(initial.fov_deg),
        hud.clone(),
        false,
    );
    p2.add_child(&fov_row);

    let mut win_row = HBoxContainer::new_alloc();
    win_row.add_theme_constant_override("separation", 8);
    win_row.add_child(&make_label(
        "Window Mode:",
        13,
        Color::from_rgb(0.84, 0.89, 0.96),
        HorizontalAlignment::LEFT,
    ));
    let mut window_buttons = Vec::new();
    for mode in WindowModePref::ALL {
        let mut btn = make_button(mode.label(), 28.0);
        btn.set_h_size_flags(SizeFlags::EXPAND_FILL);
        let mut h = hud.clone();
        btn.signals().pressed().connect(move || {
            h.bind_mut()
                .with_menu_shell(|s| s.set_draft_window_mode(mode));
        });
        win_row.add_child(&btn);
        window_buttons.push((mode, btn));
    }
    p2.add_child(&win_row);

    let mut res_row = HBoxContainer::new_alloc();
    res_row.add_theme_constant_override("separation", 6);
    const RES_TOOLTIP: &str =
        "Applies in Windowed mode; Borderless and Fullscreen use native display size + Render Scale";
    let mut resolution_label = make_label(
        "Resolution (Win):",
        13,
        Color::from_rgb(0.84, 0.89, 0.96),
        HorizontalAlignment::LEFT,
    );
    resolution_label.set_tooltip_text(RES_TOOLTIP);
    res_row.add_child(&resolution_label);
    let mut resolution_buttons = Vec::new();
    for res in DisplayResolution::PRESETS {
        let label = res.to_cfg_string();
        let mut btn = make_button(&label, 28.0);
        btn.set_h_size_flags(SizeFlags::EXPAND_FILL);
        btn.set_tooltip_text(RES_TOOLTIP);
        let mut h = hud.clone();
        btn.signals().pressed().connect(move || {
            h.bind_mut()
                .with_menu_shell(|s| s.set_draft_resolution(res));
        });
        res_row.add_child(&btn);
        resolution_buttons.push((res, btn));
    }
    p2.add_child(&res_row);

    let (render_scale_row, render_scale_slider, render_scale_value) = make_slider_row(
        "Render Scale",
        f64::from(MIN_RENDER_SCALE),
        f64::from(MAX_RENDER_SCALE),
        0.05,
        f64::from(initial.render_scale),
        hud.clone(),
        false,
    );
    p2.add_child(&render_scale_row);

    let mut msaa_row = HBoxContainer::new_alloc();
    msaa_row.add_theme_constant_override("separation", 8);
    msaa_row.add_child(&make_label(
        "Anti-Aliasing (MSAA):",
        13,
        Color::from_rgb(0.84, 0.89, 0.96),
        HorizontalAlignment::LEFT,
    ));
    let mut msaa_buttons = Vec::new();
    for msaa in MsaaQuality::ALL {
        let mut btn = make_button(msaa.label(), 28.0);
        btn.set_h_size_flags(SizeFlags::EXPAND_FILL);
        let mut h = hud.clone();
        btn.signals().pressed().connect(move || {
            h.bind_mut()
                .with_menu_shell(|s| s.set_draft_msaa_3d(msaa));
        });
        msaa_row.add_child(&btn);
        msaa_buttons.push((msaa, btn));
    }
    p2.add_child(&msaa_row);

    let mut vsync = CheckButton::new_alloc();
    vsync.set_text("VSync (Off recommended for lowest input latency)");
    p2.add_child(&vsync);

    let mut max_fps_spin = SpinBox::new_alloc();
    max_fps_spin.set_min(0.0);
    max_fps_spin.set_max(f64::from(MAX_CAP_FPS));
    max_fps_spin.set_step(10.0);
    max_fps_spin.set_prefix("0=Uncapped | ");
    max_fps_spin.set_tooltip_text(&format!(
        "0 for uncapped, or {MIN_CAP_FPS}..={MAX_CAP_FPS} FPS"
    ));
    max_fps_spin.set_h_size_flags(SizeFlags::EXPAND_FILL);
    p2.add_child(&labeled_row("Frame Rate Limit", max_fps_spin.clone().upcast()));

    let mut show_speedo = CheckButton::new_alloc();
    show_speedo.set_text("Show Speedometer (m/s) in HUD");
    p2.add_child(&show_speedo);

    let mut show_netgraph = CheckButton::new_alloc();
    show_netgraph.set_text("Show Netgraph [F3] automatically on join");
    p2.add_child(&show_netgraph);
    pm.add_child(&p2);

    // Tab 3: Audio
    let mut p3 = VBoxContainer::new_alloc();
    p3.add_theme_constant_override("separation", 14);
    let mut audio_note = make_label(
        "Mixer buses route through Godot AudioServer (Master -> SFX / UI / Music). Drop optional .wav/.ogg overrides into res://assets/audio/<cue>.",
        12,
        Color::from_rgb(0.68, 0.78, 0.90),
        HorizontalAlignment::LEFT,
    );
    audio_note.set_autowrap_mode(AutowrapMode::WORD_SMART);
    p3.add_child(&audio_note);

    let mut add_vol_slider = |label: &str, init_val: f32| {
        let (row, slider, value_lbl) =
            make_slider_row(label, 0.0, 1.0, 0.05, f64::from(init_val), hud.clone(), false);
        p3.add_child(&row);
        (slider, value_lbl)
    };
    let (audio_master_slider, audio_master_value) =
        add_vol_slider("Master Volume", initial.audio.master_volume);
    let (audio_sfx_slider, audio_sfx_value) =
        add_vol_slider("SFX Volume", initial.audio.sfx_volume);
    let (audio_ui_slider, audio_ui_value) =
        add_vol_slider("UI Volume", initial.audio.ui_volume);
    let (audio_music_slider, audio_music_value) =
        add_vol_slider("Music Volume", initial.audio.music_volume);
    pm.add_child(&p3);

    // Tab 4: Keybinds
    let mut p4 = ScrollContainer::new_alloc();
    p4.set_custom_minimum_size(Vector2::new(0.0, 300.0));
    let mut bind_grid = GridContainer::new_alloc();
    bind_grid.set_columns(2);
    bind_grid.add_theme_constant_override("h_separation", 16);
    bind_grid.add_theme_constant_override("v_separation", 6);
    bind_grid.set_h_size_flags(SizeFlags::EXPAND_FILL);
    let mut bind_buttons = Vec::with_capacity(KeybindAction::COUNT);
    for action in KeybindAction::ALL {
        let mut lbl = make_label(
            action.display_name(),
            13,
            Color::from_rgb(0.88, 0.92, 0.97),
            HorizontalAlignment::LEFT,
        );
        lbl.set_h_size_flags(SizeFlags::EXPAND_FILL);
        let mut btn = make_button(&initial.keybinds.get(action).display_label(), 28.0);
        btn.set_custom_minimum_size(Vector2::new(160.0, 28.0));
        let mut h = hud.clone();
        btn.signals().pressed().connect(move || {
            h.bind_mut()
                .with_menu_shell(|s| s.start_bind_capture(action));
        });
        bind_grid.add_child(&lbl);
        bind_grid.add_child(&btn);
        bind_buttons.push((action, btn));
    }
    p4.add_child(&bind_grid);
    pm.add_child(&p4);

    let feedback_label = make_label(
        "",
        12,
        Color::from_rgb(0.45, 1.0, 0.78),
        HorizontalAlignment::CENTER,
    );
    vbox.add_child(&feedback_label);

    let mut footer = HBoxContainer::new_alloc();
    footer.add_theme_constant_override("separation", 10);
    let mut reset_btn = make_button("RESET DEFAULTS", 36.0);
    let mut back_btn = make_button("BACK", 36.0);
    let mut save_btn = make_button("APPLY & SAVE", 36.0);
    reset_btn.set_h_size_flags(SizeFlags::EXPAND_FILL);
    back_btn.set_h_size_flags(SizeFlags::EXPAND_FILL);
    save_btn.set_h_size_flags(SizeFlags::EXPAND_FILL);
    footer.add_child(&reset_btn);
    footer.add_child(&back_btn);
    footer.add_child(&save_btn);
    vbox.add_child(&footer);

    // Closures never hold a HudController borrow across SettingsStore::apply_and_save!
    {
        let mut h = hud.clone();
        let mut store = settings_store.clone();
        save_btn.signals().pressed().connect(move || {
            let draft = h
                .bind_mut()
                .with_menu_shell(MenuShell::read_draft_from_controls)
                .unwrap_or_default();
            let saved = store.bind_mut().apply_and_save(draft);
            h.bind_mut().with_menu_shell(|s| {
                s.set_settings_feedback(if saved {
                    "Settings applied and saved."
                } else {
                    "Settings applied (could not write config file)."
                });
            });
        });
    }
    {
        let mut h = hud.clone();
        let mut store = settings_store;
        reset_btn.signals().pressed().connect(move || {
            let saved = store.bind_mut().reset_to_defaults();
            h.bind_mut().with_menu_shell(|s| {
                s.set_settings_feedback(if saved {
                    "Restored default settings and saved."
                } else {
                    "Restored default settings (could not write config file)."
                });
            });
        });
    }
    {
        let mut h = hud;
        back_btn.signals().pressed().connect(move || {
            h.bind_mut().close_settings_screen();
        });
    }

    let tab_buttons: [Gd<Button>; 5] = tab_btns_vec.try_into().expect("5 tab buttons");
    let tab_pages: [Gd<Control>; 5] = [
        p0.upcast(),
        p1.upcast(),
        p2.upcast(),
        p3.upcast(),
        p4.upcast(),
    ];

    SettingsScreen {
        root,
        tab_buttons,
        tab_pages,
        feedback_label,
        name_input,
        backend_url_input,
        sens_slider,
        sens_value,
        ads_mode_buttons,
        crouch_mode_buttons,
        lean_mode_buttons,
        ads_sens_slider,
        ads_sens_value,
        invert_y,
        crosshair_preview,
        color_buttons,
        ch_len_slider,
        ch_len_value,
        ch_thick_slider,
        ch_thick_value,
        ch_gap_slider,
        ch_gap_value,
        ch_dot,
        fov_slider,
        fov_value,
        window_buttons,
        resolution_label,
        resolution_buttons,
        render_scale_slider,
        render_scale_value,
        msaa_buttons,
        vsync,
        max_fps_spin,
        show_speedo,
        show_netgraph,
        audio_master_slider,
        audio_master_value,
        audio_sfx_slider,
        audio_sfx_value,
        audio_ui_slider,
        audio_ui_value,
        audio_music_slider,
        audio_music_value,
        bind_buttons,
    }
}

fn labeled_row(text: &str, control: Gd<Control>) -> Gd<HBoxContainer> {
    let mut row = HBoxContainer::new_alloc();
    row.add_theme_constant_override("separation", 10);
    let mut lbl = make_label(
        text,
        13,
        Color::from_rgb(0.84, 0.89, 0.96),
        HorizontalAlignment::LEFT,
    );
    lbl.set_custom_minimum_size(Vector2::new(170.0, 0.0));
    row.add_child(&lbl);
    row.add_child(&control);
    row
}

fn make_slider_row(
    label: &str,
    min: f64,
    max: f64,
    step: f64,
    initial: f64,
    hud: Gd<HudController>,
    updates_crosshair: bool,
) -> (Gd<HBoxContainer>, Gd<HSlider>, Gd<Label>) {
    let mut row = HBoxContainer::new_alloc();
    row.add_theme_constant_override("separation", 10);

    let mut lbl = make_label(
        label,
        13,
        Color::from_rgb(0.84, 0.89, 0.96),
        HorizontalAlignment::LEFT,
    );
    lbl.set_custom_minimum_size(Vector2::new(170.0, 0.0));

    let mut slider = HSlider::new_alloc();
    slider.set_min(min);
    slider.set_max(max);
    slider.set_step(step);
    slider.set_value_no_signal(initial);
    slider.set_h_size_flags(SizeFlags::EXPAND_FILL);

    let mut value_lbl = make_label(
        "",
        13,
        Color::from_rgb(0.45, 1.0, 0.78),
        HorizontalAlignment::RIGHT,
    );
    value_lbl.set_custom_minimum_size(Vector2::new(64.0, 0.0));

    slider.signals().value_changed().connect(move |_| {
        let mut h = hud.clone();
        if updates_crosshair {
            h.bind_mut()
                .with_menu_shell(MenuShell::refresh_crosshair_preview);
        } else {
            h.bind_mut()
                .with_menu_shell(MenuShell::refresh_slider_labels);
        }
    });

    row.add_child(&lbl);
    row.add_child(&slider);
    row.add_child(&value_lbl);
    (row, slider, value_lbl)
}

fn build_replays_screen(
    parent: &mut Gd<Control>,
    hud: Gd<HudController>,
    demo_dir: String,
) -> ReplaysScreen {
    let (mut root, mut center) = build_backdrop_root(parent, 0.58, false);
    root.set_visible(false);
    let mut vbox = make_card(
        &mut center,
        780.0,
        Color::from_rgba(0.25, 0.85, 0.95, 0.65),
        22,
    );

    let mut top = HBoxContainer::new_alloc();
    top.add_theme_constant_override("separation", 12);
    let mut back_btn = make_button("← HOME", 32.0);
    back_btn.set_custom_minimum_size(Vector2::new(100.0, 32.0));
    let mut heading = make_label(
        "MATCH REPLAYS  (.afps)",
        18,
        Color::from_rgb(0.95, 0.98, 1.0),
        HorizontalAlignment::CENTER,
    );
    heading.set_h_size_flags(SizeFlags::EXPAND_FILL);
    let mut refresh_btn = make_button("REFRESH", 32.0);
    refresh_btn.set_custom_minimum_size(Vector2::new(100.0, 32.0));
    top.add_child(&back_btn);
    top.add_child(&heading);
    top.add_child(&refresh_btn);
    vbox.add_child(&top);

    let dir_label = make_label(
        &format!("Folder: {demo_dir}"),
        12,
        Color::from_rgb(0.58, 0.72, 0.84),
        HorizontalAlignment::LEFT,
    );
    vbox.add_child(&dir_label);

    let mut scroll = ScrollContainer::new_alloc();
    scroll.set_custom_minimum_size(Vector2::new(0.0, 320.0));
    scroll.set_h_size_flags(SizeFlags::EXPAND_FILL);
    let mut list_vbox = VBoxContainer::new_alloc();
    list_vbox.set_h_size_flags(SizeFlags::EXPAND_FILL);
    list_vbox.add_theme_constant_override("separation", 8);
    scroll.add_child(&list_vbox);
    vbox.add_child(&scroll);

    let mut status_label = make_label(
        "",
        13,
        Color::from_rgb(1.0, 0.78, 0.35),
        HorizontalAlignment::CENTER,
    );
    status_label.set_autowrap_mode(AutowrapMode::WORD);
    status_label.set_visible(false);
    vbox.add_child(&status_label);

    {
        let mut h = hud.clone();
        back_btn.signals().pressed().connect(move || {
            h.bind_mut().navigate_home();
        });
    }
    {
        let mut h = hud;
        refresh_btn.signals().pressed().connect(move || {
            h.bind_mut().refresh_replays_list();
        });
    }

    ReplaysScreen {
        root,
        dir_label,
        status_label,
        list_vbox,
        demo_dir,
    }
}

fn build_demo_playback_bar(
    parent: &mut Gd<Control>,
    hud: Gd<HudController>,
    world: Gd<GameWorld>,
) -> DemoPlaybackBar {
    let mut root = Control::new_alloc();
    root.set_anchors_preset(LayoutPreset::FULL_RECT);
    root.set_mouse_filter(MouseFilter::IGNORE);
    root.set_visible(false);
    parent.add_child(&root);

    let mut margin = MarginContainer::new_alloc();
    margin.set_anchors_preset(LayoutPreset::BOTTOM_WIDE);
    margin.set_offset(Side::TOP, -124.0);
    margin.set_offset(Side::BOTTOM, -12.0);
    margin.set_offset(Side::LEFT, 24.0);
    margin.set_offset(Side::RIGHT, -24.0);
    margin.set_mouse_filter(MouseFilter::IGNORE);
    root.add_child(&margin);

    let (panel, mut pad) = make_padded_panel(Color::from_rgba(0.25, 0.85, 0.95, 0.72), 12);
    margin.add_child(&panel);

    let mut vbox = VBoxContainer::new_alloc();
    vbox.add_theme_constant_override("separation", 8);
    pad.add_child(&vbox);

    let mut top = HBoxContainer::new_alloc();
    top.add_theme_constant_override("separation", 12);
    let mut title_label = make_label(
        "REPLAY",
        14,
        Color::from_rgb(0.45, 0.95, 1.0),
        HorizontalAlignment::LEFT,
    );
    title_label.set_h_size_flags(SizeFlags::EXPAND_FILL);
    let time_label = make_label(
        "00:00 / 00:00  •  Tick 0 / 0",
        13,
        Color::from_rgb(0.86, 0.92, 0.98),
        HorizontalAlignment::RIGHT,
    );
    top.add_child(&title_label);
    top.add_child(&time_label);
    vbox.add_child(&top);

    let mut scrubber = HSlider::new_alloc();
    scrubber.set_min(0.0);
    scrubber.set_max(100.0);
    scrubber.set_step(1.0);
    scrubber.set_h_size_flags(SizeFlags::EXPAND_FILL);
    vbox.add_child(&scrubber);

    let mut controls = HBoxContainer::new_alloc();
    controls.add_theme_constant_override("separation", 8);
    let mut play_pause_btn = make_button("PAUSE", 30.0);
    play_pause_btn.set_custom_minimum_size(Vector2::new(82.0, 30.0));
    controls.add_child(&play_pause_btn);

    let mut speed_buttons = Vec::new();
    for &spd in &DEMO_PLAYBACK_SPEEDS {
        let mut btn = make_button(&format!("{spd}x"), 30.0);
        btn.set_custom_minimum_size(Vector2::new(54.0, 30.0));
        let mut w = world.clone();
        btn.signals().pressed().connect(move || {
            w.bind_mut().set_demo_speed(spd);
        });
        controls.add_child(&btn);
        speed_buttons.push((spd, btn));
    }

    let mut hint = make_label(
        "SPACE: Play/Pause  •  RMB + WASD: Free-Fly  •  F: Camera  •  TAB: Scoreboard",
        11,
        Color::from_rgb(0.64, 0.74, 0.84),
        HorizontalAlignment::CENTER,
    );
    hint.set_h_size_flags(SizeFlags::EXPAND_FILL);
    controls.add_child(&hint);

    let mut camera_btn = make_button("CAM: FREE-FLY", 30.0);
    camera_btn.set_custom_minimum_size(Vector2::new(150.0, 30.0));
    controls.add_child(&camera_btn);

    let mut exit_btn = make_button("EXIT REPLAY", 30.0);
    exit_btn.set_custom_minimum_size(Vector2::new(112.0, 30.0));
    controls.add_child(&exit_btn);

    vbox.add_child(&controls);

    {
        let mut w = world.clone();
        play_pause_btn.signals().pressed().connect(move || {
            w.bind_mut().toggle_demo_pause();
        });
    }
    {
        let mut w = world.clone();
        scrubber.signals().value_changed().connect(move |val| {
            w.bind_mut().seek_demo_tick(val.round() as i64);
        });
    }
    {
        let mut w = world.clone();
        camera_btn.signals().pressed().connect(move || {
            w.bind_mut().cycle_demo_camera();
        });
    }
    {
        let mut w = world;
        let mut h = hud;
        exit_btn.signals().pressed().connect(move || {
            w.bind_mut().stop_demo_playback();
            h.bind_mut().exit_demo_playback_ui("");
        });
    }

    DemoPlaybackBar {
        root,
        title_label,
        time_label,
        play_pause_btn,
        speed_buttons,
        scrubber,
        camera_btn,
    }
}

pub fn parse_port_str(raw: &str) -> Option<i32> {
    match raw.trim().parse::<i32>() {
        Ok(port) if (1..=65535).contains(&port) => Some(port),
        _ => None,
    }
}
