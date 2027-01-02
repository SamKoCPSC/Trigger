use std::path::Path;

use trigger_core::{
    AdsMode, CrosshairColor, CrosshairConfig, CrouchMode, DisplayResolution, InputBinding,
    KeybindAction, LeanMode, MAX_CAP_FPS, MIN_CAP_FPS, MsaaQuality, RebindOutcome, UserSettings,
    WindowModePref, clean_player_name, parse_backend_ca_file_cli_arg, parse_backend_url_cli_arg,
    parse_settings_path_cli_arg, sanitize_backend_url, sanitize_server_ip,
};
use godot::classes::display_server::{VSyncMode, WindowMode};
use godot::classes::file_access::ModeFlags;
use godot::classes::viewport::Msaa;
use godot::classes::{
    DirAccess, DisplayServer, Engine, FileAccess, INode, InputEvent, InputEventKey,
    InputEventMouseButton, InputMap, Node, Os, ProjectSettings,
};
use godot::global::{Error, Key, MouseButton};
use godot::prelude::*;

const DEFAULT_SETTINGS_PATH: &str = "user://settings.cfg";

/// Authoritative runtime owner of `UserSettings`, disk persistence (`user://settings.cfg` or
/// `--settings-path=`), and live application to Godot's `InputMap`, `DisplayServer`, and `Engine`.
#[derive(GodotClass)]
#[class(base = Node)]
pub struct SettingsStore {
    settings: UserSettings,
    config_path: String,
    backend_url_cli_override: Option<String>,
    backend_ca_file_cli: Option<String>,
    is_headless: bool,
    cli_windowed: bool,
    base: Base<Node>,
}

#[godot_api]
impl INode for SettingsStore {
    fn init(base: Base<Node>) -> Self {
        Self {
            settings: UserSettings::default(),
            config_path: DEFAULT_SETTINGS_PATH.to_string(),
            backend_url_cli_override: None,
            backend_ca_file_cli: None,
            is_headless: false,
            cli_windowed: false,
            base,
        }
    }

    fn ready(&mut self) {
        let display_name = DisplayServer::singleton().get_name().to_string();
        let headless_display = display_name.eq_ignore_ascii_case("headless");

        let os = Os::singleton();
        let (engine_args, user_args) = (os.get_cmdline_args(), os.get_cmdline_user_args());
        let all_args: Vec<String> = engine_args
            .as_slice()
            .iter()
            .chain(user_args.as_slice())
            .map(ToString::to_string)
            .collect();

        let server_flag = all_args.iter().any(|a| a == "--server");
        self.cli_windowed = all_args.iter().any(|a| a == "--windowed");
        self.is_headless = headless_display || server_flag;

        if let Some(custom_path) = parse_settings_path_cli_arg(&all_args) {
            self.config_path = custom_path;
        }
        self.backend_url_cli_override = parse_backend_url_cli_arg(&all_args);
        self.backend_ca_file_cli = parse_backend_ca_file_cli_arg(&all_args).or_else(|| {
            std::env::var("TRIGGER_BACKEND_CA_FILE")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        });

        self.load_from_disk();
        self.apply_engine_settings();
    }
}

#[godot_api]
impl SettingsStore {
    #[signal]
    pub fn settings_changed();

    #[func]
    pub fn get_config_path(&self) -> GString {
        GString::from(self.config_path.as_str())
    }

    #[func]
    pub fn get_backend_url(&self) -> GString {
        GString::from(self.effective_backend_url().as_str())
    }

    #[func]
    pub fn get_player_name(&self) -> GString {
        GString::from(self.settings.player_name.as_str())
    }

    #[func]
    pub fn get_mouse_sensitivity(&self) -> f32 {
        self.settings.mouse_sensitivity
    }

    #[func]
    pub fn get_ads_mode(&self) -> GString {
        GString::from(self.settings.ads_mode.as_cfg_str())
    }

    #[func]
    pub fn get_crouch_mode(&self) -> GString {
        GString::from(self.settings.crouch_mode.as_cfg_str())
    }

    #[func]
    pub fn get_lean_mode(&self) -> GString {
        GString::from(self.settings.lean_mode.as_cfg_str())
    }

    #[func]
    pub fn get_ads_sens_scale(&self) -> f32 {
        self.settings.ads_sens_scale
    }

    #[func]
    pub fn get_invert_y(&self) -> bool {
        self.settings.invert_y
    }

    #[func]
    pub fn get_fov_deg(&self) -> f32 {
        self.settings.fov_deg
    }

    #[func]
    pub fn get_window_mode(&self) -> GString {
        GString::from(self.settings.window_mode.as_cfg_str())
    }

    #[func]
    pub fn get_resolution(&self) -> GString {
        GString::from(self.settings.resolution.to_cfg_string().as_str())
    }

    #[func]
    pub fn get_render_scale(&self) -> f32 {
        self.settings.render_scale
    }

    #[func]
    pub fn get_msaa_3d(&self) -> GString {
        GString::from(self.settings.msaa_3d.as_cfg_str())
    }

    #[func]
    pub fn get_vsync(&self) -> bool {
        self.settings.vsync
    }

    #[func]
    pub fn get_max_fps(&self) -> i32 {
        i32::from(self.settings.max_fps)
    }

    #[func]
    pub fn get_show_netgraph_on_join(&self) -> bool {
        self.settings.show_netgraph_on_join
    }

    #[func]
    pub fn get_show_speedometer(&self) -> bool {
        self.settings.show_speedometer
    }

    #[func]
    pub fn get_crosshair_dict(&self) -> VarDictionary {
        let ch = self.settings.crosshair;
        let mut dict = VarDictionary::new();
        dict.set("color", ch.color.as_cfg_str());
        dict.set("length", i64::from(ch.length));
        dict.set("thickness", i64::from(ch.thickness));
        dict.set("gap", i64::from(ch.gap));
        dict.set("center_dot", ch.center_dot);
        dict
    }

    #[func]
    pub fn get_audio_dict(&self) -> VarDictionary {
        let a = self.settings.audio;
        let mut dict = VarDictionary::new();
        dict.set("master_volume", f64::from(a.master_volume));
        dict.set("sfx_volume", f64::from(a.sfx_volume));
        dict.set("ui_volume", f64::from(a.ui_volume));
        dict.set("music_volume", f64::from(a.music_volume));
        dict
    }

    #[func]
    pub fn get_audio_bus_db(&self, bus_name: GString) -> f32 {
        crate::audio_router::read_bus_volume_db(&bus_name.to_string())
    }

    #[func]
    pub fn get_keybind_token(&self, action_name: GString) -> GString {
        let name = action_name.to_string();
        KeybindAction::from_action_name(&name)
            .map(|a| GString::from(self.settings.keybinds.get(a).to_cfg_token().as_str()))
            .unwrap_or_default()
    }

    /// Batch-updates settings fields supplied in `dict`, sanitizes, applies live, and saves to disk.
    #[func]
    pub fn set_and_save_from_dict(&mut self, dict: VarDictionary) -> bool {
        let get_bool = |k: &str| dict.get(k).and_then(|v| v.try_to::<bool>().ok());
        let get_i64 = |k: &str| dict.get(k).and_then(|v| v.try_to::<i64>().ok());
        let get_finite_f32 = |k: &str| {
            dict.get(k)
                .and_then(|v| v.try_to::<f64>().ok())
                .map(|v| v as f32)
                .filter(|v| v.is_finite())
        };

        let mut next = self.settings.clone();

        if let Some(v) = dict.get("player_name") {
            let cleaned = clean_player_name(&v.to_string());
            if !cleaned.is_empty() {
                next.player_name = cleaned;
            }
        }
        if let Some(f) = get_finite_f32("mouse_sensitivity") {
            next.mouse_sensitivity = f;
        }
        if let Some(v) = dict.get("ads_mode")
            && let Some(mode) = AdsMode::from_cfg_str(&v.to_string())
        {
            next.ads_mode = mode;
        }
        if let Some(v) = dict.get("crouch_mode")
            && let Some(mode) = CrouchMode::from_cfg_str(&v.to_string())
        {
            next.crouch_mode = mode;
        }
        if let Some(v) = dict.get("lean_mode")
            && let Some(mode) = LeanMode::from_cfg_str(&v.to_string())
        {
            next.lean_mode = mode;
        }
        if let Some(f) = get_finite_f32("ads_sens_scale") {
            next.ads_sens_scale = f;
        }
        if let Some(b) = get_bool("invert_y") {
            next.invert_y = b;
        }
        if let Some(f) = get_finite_f32("fov_deg") {
            next.fov_deg = f;
        }
        if let Some(v) = dict.get("window_mode")
            && let Some(mode) = WindowModePref::from_cfg_str(&v.to_string())
        {
            next.window_mode = mode;
        }
        if let Some(v) = dict.get("resolution")
            && let Some(res) = DisplayResolution::from_cfg_str(&v.to_string())
        {
            next.resolution = res;
        }
        if let Some(f) = get_finite_f32("render_scale") {
            next.render_scale = f;
        }
        if let Some(v) = dict.get("msaa_3d")
            && let Some(msaa) = MsaaQuality::from_cfg_str(&v.to_string())
        {
            next.msaa_3d = msaa;
        }
        if let Some(b) = get_bool("vsync") {
            next.vsync = b;
        }
        if let Some(v) = get_i64("max_fps") {
            next.max_fps = if v <= 0 {
                0
            } else {
                v.clamp(i64::from(MIN_CAP_FPS), i64::from(MAX_CAP_FPS)) as u16
            };
        }
        if let Some(v) = dict.get("crosshair_color")
            && let Some(color) = CrosshairColor::from_cfg_str(&v.to_string())
        {
            next.crosshair.color = color;
        }
        if let Some(v) = get_i64("crosshair_length") {
            next.crosshair.length = v.clamp(
                i64::from(CrosshairConfig::MIN_LENGTH),
                i64::from(CrosshairConfig::MAX_LENGTH),
            ) as u8;
        }
        if let Some(v) = get_i64("crosshair_thickness") {
            next.crosshair.thickness = v.clamp(
                i64::from(CrosshairConfig::MIN_THICKNESS),
                i64::from(CrosshairConfig::MAX_THICKNESS),
            ) as u8;
        }
        if let Some(v) = get_i64("crosshair_gap") {
            next.crosshair.gap = v.clamp(
                i64::from(CrosshairConfig::MIN_GAP),
                i64::from(CrosshairConfig::MAX_GAP),
            ) as u8;
        }
        if let Some(b) = get_bool("crosshair_center_dot") {
            next.crosshair.center_dot = b;
        }
        if let Some(f) = get_finite_f32("audio_master_volume") {
            next.audio.master_volume = f;
        }
        if let Some(f) = get_finite_f32("audio_sfx_volume") {
            next.audio.sfx_volume = f;
        }
        if let Some(f) = get_finite_f32("audio_ui_volume") {
            next.audio.ui_volume = f;
        }
        if let Some(f) = get_finite_f32("audio_music_volume") {
            next.audio.music_volume = f;
        }
        if let Some(v) = dict.get("last_server_ip") {
            next.last_server_ip = sanitize_server_ip(&v.to_string());
        }
        if let Some(v) = get_i64("last_server_port")
            && (1..=65535).contains(&v)
        {
            next.last_server_port = v as u16;
        }
        if let Some(v) = dict.get("backend_url") {
            let raw = v.to_string();
            let trimmed = raw.trim();
            if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
                next.backend_url = sanitize_backend_url(trimmed);
                self.backend_url_cli_override = None;
            }
        }
        if let Some(b) = get_bool("show_netgraph_on_join") {
            next.show_netgraph_on_join = b;
        }
        if let Some(b) = get_bool("show_speedometer") {
            next.show_speedometer = b;
        }

        self.apply_and_save(next)
    }

    #[func]
    pub fn rebind_action_key(&mut self, action_name: GString, physical_keycode: i64) -> GString {
        let Ok(code) = u32::try_from(physical_keycode) else {
            return GString::from("INVALID");
        };
        self.rebind_action_inner(&action_name.to_string(), InputBinding::Key(code))
    }

    #[func]
    pub fn rebind_action_mouse(&mut self, action_name: GString, button_index: i32) -> GString {
        let Ok(btn) = u8::try_from(button_index) else {
            return GString::from("INVALID");
        };
        self.rebind_action_inner(&action_name.to_string(), InputBinding::MouseButton(btn))
    }

    #[func]
    pub fn reset_to_defaults(&mut self) -> bool {
        self.apply_and_save(UserSettings::default())
    }
}

impl SettingsStore {
    pub fn current(&self) -> &UserSettings {
        &self.settings
    }

    pub fn effective_backend_url(&self) -> String {
        self.backend_url_cli_override
            .clone()
            .unwrap_or_else(|| self.settings.backend_url.clone())
    }

    pub fn backend_ca_file(&self) -> Option<&str> {
        self.backend_ca_file_cli.as_deref()
    }

    pub fn apply_and_save(&mut self, next: UserSettings) -> bool {
        self.settings = next.sanitized();
        self.apply_engine_settings();
        let saved = self.save_to_disk();
        self.signals().settings_changed().emit();
        saved
    }

    pub fn update_last_connection(&mut self, ip: Option<&str>, port: u16, player_name: &str) {
        let mut next = self.settings.clone();
        if let Some(ip) = ip {
            next.last_server_ip = sanitize_server_ip(ip);
        }
        if port >= 1 {
            next.last_server_port = port;
        }
        let cleaned = clean_player_name(player_name);
        if !cleaned.is_empty() {
            next.player_name = cleaned;
        }
        if next != self.settings {
            self.settings = next.sanitized();
            let _ = self.save_to_disk();
            self.signals().settings_changed().emit();
        }
    }

    fn rebind_action_inner(&mut self, action_name: &str, binding: InputBinding) -> GString {
        let Some(action) = KeybindAction::from_action_name(action_name) else {
            return GString::from("UNKNOWN_ACTION");
        };
        let mut next = self.settings.clone();
        match next.keybinds.rebind(action, binding) {
            RebindOutcome::Bound => {
                self.apply_and_save(next);
                GString::from("BOUND")
            }
            RebindOutcome::SwappedWith(other) => {
                self.apply_and_save(next);
                GString::from(format!("SWAPPED:{}", other.action_name()).as_str())
            }
            RebindOutcome::RejectedReserved => GString::from("RESERVED"),
            RebindOutcome::RejectedInvalid => GString::from("INVALID"),
        }
    }

    fn load_from_disk(&mut self) {
        if !FileAccess::file_exists(&self.config_path) {
            return;
        }
        let Some(file) = FileAccess::open(&self.config_path, ModeFlags::READ) else {
            godot_warn!("[Settings] Could not open '{}' for reading.", self.config_path);
            return;
        };
        let raw = file.get_as_text().to_string();
        let (parsed, warnings) = UserSettings::from_cfg_str(&raw);
        for warning in warnings {
            godot_warn!("{warning}");
        }
        self.settings = parsed;
    }

    fn save_to_disk(&self) -> bool {
        let abs_path = ProjectSettings::singleton()
            .globalize_path(&self.config_path)
            .to_string();
        if let Some(parent) = Path::new(&abs_path).parent().and_then(Path::to_str)
            && !parent.is_empty()
        {
            let err = DirAccess::make_dir_recursive_absolute(parent);
            if err != Error::OK && err != Error::ERR_ALREADY_EXISTS {
                godot_warn!(
                    "[Settings] Could not create parent directory '{parent}': {err:?}"
                );
                return false;
            }
        }
        let Some(mut file) = FileAccess::open(&self.config_path, ModeFlags::WRITE) else {
            godot_warn!("[Settings] Could not open '{}' for writing.", self.config_path);
            return false;
        };
        file.store_string(&self.settings.to_cfg_string());
        file.flush();
        let err = file.get_error();
        if err != Error::OK {
            godot_warn!("[Settings] Error writing '{}': {err:?}", self.config_path);
            return false;
        }
        true
    }

    fn apply_engine_settings(&self) {
        crate::audio_router::apply_audio_config(&self.settings.audio);
        if self.is_headless {
            return;
        }

        Engine::singleton().set_max_fps(i32::from(self.settings.max_fps));

        let mut ds = DisplayServer::singleton();
        ds.window_set_vsync_mode(if self.settings.vsync {
            VSyncMode::ENABLED
        } else {
            VSyncMode::DISABLED
        });

        if !self.cli_windowed {
            let target_mode = match self.settings.window_mode {
                WindowModePref::Windowed => WindowMode::WINDOWED,
                WindowModePref::Borderless => WindowMode::FULLSCREEN,
                WindowModePref::Fullscreen => WindowMode::EXCLUSIVE_FULLSCREEN,
            };
            if ds.window_get_mode() != target_mode {
                ds.window_set_mode(target_mode);
            }
            if self.settings.window_mode == WindowModePref::Windowed {
                let target_size = Vector2i::new(
                    i32::from(self.settings.resolution.width),
                    i32::from(self.settings.resolution.height),
                );
                if ds.window_get_size() != target_size {
                    ds.window_set_size(target_size);
                }
            }
        }

        if self.base().is_inside_tree()
            && let Some(mut root) = self.base().get_tree().get_root()
        {
            root.set_scaling_3d_scale(self.settings.render_scale);
            let msaa = match self.settings.msaa_3d {
                MsaaQuality::Off => Msaa::DISABLED,
                MsaaQuality::X2 => Msaa::MSAA_2X,
                MsaaQuality::X4 => Msaa::MSAA_4X,
                MsaaQuality::X8 => Msaa::MSAA_8X,
            };
            root.set_msaa_3d(msaa);
        }

        let mut input_map = InputMap::singleton();
        for action in KeybindAction::ALL {
            let action_name = StringName::from(action.action_name());
            if !input_map.has_action(&action_name) {
                input_map.add_action(&action_name);
            }
            input_map.action_erase_events(&action_name);
            match self.settings.keybinds.get(action) {
                InputBinding::Key(code) => {
                    let mut ev = InputEventKey::new_gd();
                    ev.set_physical_keycode(Key::from_ord(code as i32));
                    input_map.action_add_event(&action_name, &ev.upcast::<InputEvent>());
                }
                InputBinding::MouseButton(btn) => {
                    let mut ev = InputEventMouseButton::new_gd();
                    ev.set_button_index(MouseButton::from_ord(i32::from(btn)));
                    input_map.action_add_event(&action_name, &ev.upcast::<InputEvent>());
                }
            }
        }
    }
}
