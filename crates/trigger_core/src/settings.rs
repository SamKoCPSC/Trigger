use std::fmt::{self, Write as _};

use crate::protocol::clean_player_name;

pub const SETTINGS_VERSION: u32 = 1;
pub const BASE_MOUSE_SENS_RAD_PER_PX: f32 = 0.0022;
pub const MAX_SERVER_IP_CHARS: usize = 64;

// Godot 4 physical keycodes (matching `project.godot` and `godot::global::Key`).
pub const KEY_SPACE: u32 = 32;
pub const KEY_ESCAPE: u32 = 4_194_305;
pub const KEY_TAB: u32 = 4_194_306;
pub const KEY_BACKSPACE: u32 = 4_194_308;
pub const KEY_ENTER: u32 = 4_194_309;
pub const KEY_LEFT: u32 = 4_194_319;
pub const KEY_UP: u32 = 4_194_320;
pub const KEY_RIGHT: u32 = 4_194_321;
pub const KEY_DOWN: u32 = 4_194_322;
pub const KEY_SHIFT: u32 = 4_194_325;
pub const KEY_CTRL: u32 = 4_194_326;
pub const KEY_ALT: u32 = 4_194_328;
pub const KEY_F1: u32 = 4_194_332;
pub const KEY_F3: u32 = 4_194_334;
pub const KEY_F4: u32 = 4_194_335;
pub const KEY_F12: u32 = 4_194_343;

pub const MIN_MOUSE_SENS: f32 = 0.1;
pub const MAX_MOUSE_SENS: f32 = 10.0;
pub const DEFAULT_MOUSE_SENS: f32 = 1.0;

pub const MIN_ADS_SENS_SCALE: f32 = 0.2;
pub const MAX_ADS_SENS_SCALE: f32 = 2.0;
pub const DEFAULT_ADS_SENS_SCALE: f32 = 0.75;

pub const MIN_FOV_DEG: f32 = 70.0;
pub const MAX_FOV_DEG: f32 = 120.0;
pub const DEFAULT_FOV_DEG: f32 = 103.0;

pub const MIN_CAP_FPS: u16 = 60;
pub const MAX_CAP_FPS: u16 = 500;

pub const MIN_RENDER_SCALE: f32 = 0.50;
pub const MAX_RENDER_SCALE: f32 = 1.00;
pub const DEFAULT_RENDER_SCALE: f32 = 1.00;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayResolution {
    pub width: u16,
    pub height: u16,
}

impl DisplayResolution {
    pub const MIN_WIDTH: u16 = 640;
    pub const MAX_WIDTH: u16 = 7680;
    pub const MIN_HEIGHT: u16 = 360;
    pub const MAX_HEIGHT: u16 = 4320;
    pub const DEFAULT: Self = Self::new(1280, 720);

    pub const PRESETS: [Self; 5] = [
        Self::new(1280, 720),
        Self::new(1600, 900),
        Self::new(1920, 1080),
        Self::new(2560, 1440),
        Self::new(3840, 2160),
    ];

    pub const fn new(width: u16, height: u16) -> Self {
        Self { width, height }
    }

    pub fn sanitized(self) -> Self {
        Self {
            width: self.width.clamp(Self::MIN_WIDTH, Self::MAX_WIDTH),
            height: self.height.clamp(Self::MIN_HEIGHT, Self::MAX_HEIGHT),
        }
    }

    pub fn to_cfg_string(self) -> String {
        format!("{}x{}", self.width, self.height)
    }

    pub fn from_cfg_str(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        let (w_str, h_str) = trimmed.split_once(['x', 'X'])?;
        let width = w_str.trim().parse::<u16>().ok()?;
        let height = h_str.trim().parse::<u16>().ok()?;
        if (Self::MIN_WIDTH..=Self::MAX_WIDTH).contains(&width)
            && (Self::MIN_HEIGHT..=Self::MAX_HEIGHT).contains(&height)
        {
            Some(Self { width, height })
        } else {
            None
        }
    }
}

impl Default for DisplayResolution {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl fmt::Display for DisplayResolution {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}x{}", self.width, self.height)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MsaaQuality {
    Off,
    X2,
    #[default]
    X4,
    X8,
}

impl MsaaQuality {
    pub const ALL: [Self; 4] = [Self::Off, Self::X2, Self::X4, Self::X8];

    pub const fn as_cfg_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::X2 => "2x",
            Self::X4 => "4x",
            Self::X8 => "8x",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::X2 => "2x",
            Self::X4 => "4x",
            Self::X8 => "8x",
        }
    }

    pub fn from_cfg_str(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        Self::ALL
            .into_iter()
            .find(|v| v.as_cfg_str().eq_ignore_ascii_case(trimmed))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AdsMode {
    #[default]
    Hold,
    Toggle,
}

impl AdsMode {
    pub const ALL: [Self; 2] = [Self::Hold, Self::Toggle];

    pub const fn as_cfg_str(self) -> &'static str {
        match self {
            Self::Hold => "hold",
            Self::Toggle => "toggle",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Hold => "Hold",
            Self::Toggle => "Toggle",
        }
    }

    pub fn from_cfg_str(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        Self::ALL
            .into_iter()
            .find(|v| v.as_cfg_str().eq_ignore_ascii_case(trimmed))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CrouchMode {
    #[default]
    Hold,
    Toggle,
}

impl CrouchMode {
    pub const ALL: [Self; 2] = [Self::Hold, Self::Toggle];

    pub const fn as_cfg_str(self) -> &'static str {
        match self {
            Self::Hold => "hold",
            Self::Toggle => "toggle",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Hold => "Hold",
            Self::Toggle => "Toggle",
        }
    }

    pub fn from_cfg_str(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        Self::ALL
            .into_iter()
            .find(|v| v.as_cfg_str().eq_ignore_ascii_case(trimmed))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LeanMode {
    #[default]
    Hold,
    Toggle,
}

impl LeanMode {
    pub const ALL: [Self; 2] = [Self::Hold, Self::Toggle];

    pub const fn as_cfg_str(self) -> &'static str {
        match self {
            Self::Hold => "hold",
            Self::Toggle => "toggle",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Hold => "Hold",
            Self::Toggle => "Toggle",
        }
    }

    pub fn from_cfg_str(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        Self::ALL
            .into_iter()
            .find(|v| v.as_cfg_str().eq_ignore_ascii_case(trimmed))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowModePref {
    Windowed,
    Borderless,
    Fullscreen,
}

impl WindowModePref {
    pub const ALL: [Self; 3] = [Self::Windowed, Self::Borderless, Self::Fullscreen];

    pub fn as_cfg_str(self) -> &'static str {
        match self {
            Self::Windowed => "windowed",
            Self::Borderless => "borderless",
            Self::Fullscreen => "fullscreen",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Windowed => "Windowed",
            Self::Borderless => "Borderless",
            Self::Fullscreen => "Fullscreen",
        }
    }

    pub fn from_cfg_str(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        Self::ALL
            .into_iter()
            .find(|v| v.as_cfg_str().eq_ignore_ascii_case(trimmed))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrosshairColor {
    Cyan,
    Green,
    Yellow,
    White,
    Magenta,
    Red,
}

impl CrosshairColor {
    pub const ALL: [Self; 6] = [
        Self::Cyan,
        Self::Green,
        Self::Yellow,
        Self::White,
        Self::Magenta,
        Self::Red,
    ];

    pub fn as_cfg_str(self) -> &'static str {
        match self {
            Self::Cyan => "cyan",
            Self::Green => "green",
            Self::Yellow => "yellow",
            Self::White => "white",
            Self::Magenta => "magenta",
            Self::Red => "red",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Cyan => "Cyan",
            Self::Green => "Green",
            Self::Yellow => "Yellow",
            Self::White => "White",
            Self::Magenta => "Magenta",
            Self::Red => "Red",
        }
    }

    pub fn rgba(self) -> (f32, f32, f32, f32) {
        match self {
            Self::Cyan => (0.20, 1.00, 0.78, 0.95),
            Self::Green => (0.25, 1.00, 0.30, 0.95),
            Self::Yellow => (1.00, 0.92, 0.25, 0.95),
            Self::White => (0.96, 0.98, 1.00, 0.95),
            Self::Magenta => (1.00, 0.32, 0.85, 0.95),
            Self::Red => (1.00, 0.25, 0.28, 0.95),
        }
    }

    pub fn from_cfg_str(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        Self::ALL
            .into_iter()
            .find(|v| v.as_cfg_str().eq_ignore_ascii_case(trimmed))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrosshairConfig {
    pub color: CrosshairColor,
    pub length: u8,
    pub thickness: u8,
    pub gap: u8,
    pub center_dot: bool,
}

impl CrosshairConfig {
    pub const MIN_LENGTH: u8 = 2;
    pub const MAX_LENGTH: u8 = 20;
    pub const MIN_THICKNESS: u8 = 1;
    pub const MAX_THICKNESS: u8 = 6;
    pub const MIN_GAP: u8 = 0;
    pub const MAX_GAP: u8 = 16;

    pub fn sanitized(self) -> Self {
        Self {
            color: self.color,
            length: self.length.clamp(Self::MIN_LENGTH, Self::MAX_LENGTH),
            thickness: self.thickness.clamp(Self::MIN_THICKNESS, Self::MAX_THICKNESS),
            gap: self.gap.clamp(Self::MIN_GAP, Self::MAX_GAP),
            center_dot: self.center_dot,
        }
    }
}

impl Default for CrosshairConfig {
    fn default() -> Self {
        Self {
            color: CrosshairColor::Cyan,
            length: 6,
            thickness: 2,
            gap: 3,
            center_dot: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioConfig {
    pub master_volume: f32,
    pub sfx_volume: f32,
    pub ui_volume: f32,
    pub music_volume: f32,
}

impl AudioConfig {
    pub const MIN_VOLUME: f32 = 0.0;
    pub const MAX_VOLUME: f32 = 1.0;

    pub fn sanitized(self) -> Self {
        let clamp_vol = |v: f32, fallback: f32| {
            if v.is_finite() {
                v.clamp(Self::MIN_VOLUME, Self::MAX_VOLUME)
            } else {
                fallback
            }
        };
        let d = Self::default();
        Self {
            master_volume: clamp_vol(self.master_volume, d.master_volume),
            sfx_volume: clamp_vol(self.sfx_volume, d.sfx_volume),
            ui_volume: clamp_vol(self.ui_volume, d.ui_volume),
            music_volume: clamp_vol(self.music_volume, d.music_volume),
        }
    }

    /// Converts a `[0.0, 1.0]` linear gain slider to Godot `AudioServer` decibels (`-80.0..=0.0`).
    pub fn linear_to_db(linear: f32) -> f32 {
        if !linear.is_finite() || linear <= 0.0001 {
            -80.0
        } else {
            (20.0 * linear.clamp(0.0001, 1.0).log10()).clamp(-80.0, 0.0)
        }
    }
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self {
            master_volume: 0.85,
            sfx_volume: 0.90,
            ui_volume: 0.75,
            music_volume: 0.60,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeybindAction {
    MoveForward,
    MoveBack,
    MoveLeft,
    MoveRight,
    Jump,
    Sprint,
    Crouch,
    Prone,
    Dive,
    LeanLeft,
    LeanRight,
    QuickMelee,
    Fire,
    Aim,
    Reload,
    AbilityPrimary,
    QuickSwap,
    WeaponSlot1,
    WeaponSlot2,
    WeaponSlot3,
    Scoreboard,
    ToggleReady,
    ToggleSpectate,
    ToggleNetgraph,
}

impl KeybindAction {
    pub const COUNT: usize = 24;
    pub const ALL: [Self; Self::COUNT] = [
        Self::MoveForward,
        Self::MoveBack,
        Self::MoveLeft,
        Self::MoveRight,
        Self::Jump,
        Self::Sprint,
        Self::Crouch,
        Self::Prone,
        Self::Dive,
        Self::LeanLeft,
        Self::LeanRight,
        Self::QuickMelee,
        Self::Fire,
        Self::Aim,
        Self::Reload,
        Self::AbilityPrimary,
        Self::QuickSwap,
        Self::WeaponSlot1,
        Self::WeaponSlot2,
        Self::WeaponSlot3,
        Self::Scoreboard,
        Self::ToggleReady,
        Self::ToggleSpectate,
        Self::ToggleNetgraph,
    ];

    pub const fn index(self) -> usize {
        self as usize
    }

    pub const fn action_name(self) -> &'static str {
        match self {
            Self::MoveForward => "move_forward",
            Self::MoveBack => "move_back",
            Self::MoveLeft => "move_left",
            Self::MoveRight => "move_right",
            Self::Jump => "jump",
            Self::Sprint => "sprint",
            Self::Crouch => "crouch",
            Self::Prone => "prone",
            Self::Dive => "dive",
            Self::LeanLeft => "lean_left",
            Self::LeanRight => "lean_right",
            Self::QuickMelee => "quick_melee",
            Self::Fire => "fire",
            Self::Aim => "aim",
            Self::Reload => "reload",
            Self::AbilityPrimary => "ability_primary",
            Self::QuickSwap => "weapon_quick_swap",
            Self::WeaponSlot1 => "weapon_slot_1",
            Self::WeaponSlot2 => "weapon_slot_2",
            Self::WeaponSlot3 => "weapon_slot_3",
            Self::Scoreboard => "scoreboard",
            Self::ToggleReady => "toggle_ready",
            Self::ToggleSpectate => "toggle_spectate",
            Self::ToggleNetgraph => "toggle_netgraph",
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::MoveForward => "Move Forward",
            Self::MoveBack => "Move Back",
            Self::MoveLeft => "Move Left",
            Self::MoveRight => "Move Right",
            Self::Jump => "Jump / Mantle / Wall Jump",
            Self::Sprint => "Sprint / Fly Down",
            Self::Crouch => "Crouch / Slide",
            Self::Prone => "Prone",
            Self::Dive => "Dive / Supine Roll",
            Self::LeanLeft => "Lean Left",
            Self::LeanRight => "Lean Right",
            Self::QuickMelee => "Quick Melee (Bash)",
            Self::Fire => "Fire / Follow Next",
            Self::Aim => "Aim (ADS) / Free-Fly",
            Self::Reload => "Reload",
            Self::AbilityPrimary => "Primary Ability (Dash)",
            Self::QuickSwap => "Quick Swap Weapon",
            Self::WeaponSlot1 => "Weapon Slot 1",
            Self::WeaponSlot2 => "Weapon Slot 2",
            Self::WeaponSlot3 => "Weapon Slot 3",
            Self::Scoreboard => "Scoreboard",
            Self::ToggleReady => "Toggle Ready",
            Self::ToggleSpectate => "Toggle Spectate",
            Self::ToggleNetgraph => "Toggle Netgraph",
        }
    }

    pub const fn default_binding(self) -> InputBinding {
        match self {
            Self::MoveForward => InputBinding::Key(b'W' as u32),
            Self::MoveBack => InputBinding::Key(b'S' as u32),
            Self::MoveLeft => InputBinding::Key(b'A' as u32),
            Self::MoveRight => InputBinding::Key(b'D' as u32),
            Self::Jump => InputBinding::Key(KEY_SPACE),
            Self::Sprint => InputBinding::Key(KEY_SHIFT),
            Self::Crouch => InputBinding::Key(KEY_CTRL),
            Self::Prone => InputBinding::Key(b'Z' as u32),
            Self::Dive => InputBinding::Key(KEY_ALT),
            Self::LeanLeft => InputBinding::Key(b'X' as u32),
            Self::LeanRight => InputBinding::Key(b'C' as u32),
            Self::QuickMelee => InputBinding::Key(b'V' as u32),
            Self::Fire => InputBinding::MouseButton(1),
            Self::Aim => InputBinding::MouseButton(2),
            Self::Reload => InputBinding::Key(b'R' as u32),
            Self::AbilityPrimary => InputBinding::Key(b'E' as u32),
            Self::QuickSwap => InputBinding::Key(b'Q' as u32),
            Self::WeaponSlot1 => InputBinding::Key(b'1' as u32),
            Self::WeaponSlot2 => InputBinding::Key(b'2' as u32),
            Self::WeaponSlot3 => InputBinding::Key(b'3' as u32),
            Self::Scoreboard => InputBinding::Key(KEY_TAB),
            Self::ToggleReady => InputBinding::Key(KEY_F4),
            Self::ToggleSpectate => InputBinding::Key(b'M' as u32),
            Self::ToggleNetgraph => InputBinding::Key(KEY_F3),
        }
    }

    pub fn from_action_name(name: &str) -> Option<Self> {
        let trimmed = name.trim();
        if trimmed.eq_ignore_ascii_case("spectate_free") {
            return Some(Self::Aim);
        }
        if trimmed.eq_ignore_ascii_case("move_down") {
            return Some(Self::Sprint);
        }
        Self::ALL
            .into_iter()
            .find(|a| a.action_name().eq_ignore_ascii_case(trimmed))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputBinding {
    Key(u32),
    MouseButton(u8),
}

impl InputBinding {
    pub const fn is_reserved(self) -> bool {
        matches!(self, Self::Key(KEY_ESCAPE))
    }

    pub const fn is_valid(self) -> bool {
        match self {
            Self::Key(code) => code != 0 && code != KEY_ESCAPE,
            Self::MouseButton(btn) => btn >= 1 && btn <= 5,
        }
    }

    pub fn display_label(self) -> String {
        match self {
            Self::MouseButton(1) => "LMB".to_string(),
            Self::MouseButton(2) => "RMB".to_string(),
            Self::MouseButton(3) => "MMB".to_string(),
            Self::MouseButton(n) => format!("Mouse {n}"),
            Self::Key(code) => named_key_label(code)
                .map(ToString::to_string)
                .unwrap_or_else(|| format!("Key #{code}")),
        }
    }

    pub fn to_cfg_token(self) -> String {
        match self {
            Self::MouseButton(n) => format!("Mouse:{n}"),
            Self::Key(code) => match named_key_label(code) {
                Some(name) => format!("Key:{name}"),
                None => format!("KeyCode:{code}"),
            },
        }
    }

    pub fn from_cfg_token(token: &str) -> Option<Self> {
        let trimmed = token.trim();
        if let Some(rest) = trimmed.strip_prefix("Mouse:") {
            let btn = rest.parse::<u8>().ok()?;
            let binding = Self::MouseButton(btn);
            return binding.is_valid().then_some(binding);
        }
        if let Some(rest) = trimmed.strip_prefix("KeyCode:") {
            let code = rest.parse::<u32>().ok()?;
            let binding = Self::Key(code);
            return binding.is_valid().then_some(binding);
        }
        if let Some(rest) = trimmed.strip_prefix("Key:") {
            let code = parse_named_key(rest)?;
            let binding = Self::Key(code);
            return binding.is_valid().then_some(binding);
        }
        None
    }
}

impl fmt::Display for InputBinding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.display_label())
    }
}

fn named_key_label(code: u32) -> Option<&'static str> {
    if (b'A' as u32..=b'Z' as u32).contains(&code) {
        const LETTERS: [&str; 26] = [
            "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q",
            "R", "S", "T", "U", "V", "W", "X", "Y", "Z",
        ];
        return Some(LETTERS[(code - b'A' as u32) as usize]);
    }
    if (b'0' as u32..=b'9' as u32).contains(&code) {
        const DIGITS: [&str; 10] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];
        return Some(DIGITS[(code - b'0' as u32) as usize]);
    }
    if (KEY_F1..=KEY_F12).contains(&code) {
        const FKEYS: [&str; 12] = [
            "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12",
        ];
        return Some(FKEYS[(code - KEY_F1) as usize]);
    }
    match code {
        KEY_SPACE => Some("Space"),
        KEY_TAB => Some("Tab"),
        KEY_BACKSPACE => Some("Backspace"),
        KEY_ENTER => Some("Enter"),
        KEY_SHIFT => Some("Shift"),
        KEY_CTRL => Some("Ctrl"),
        KEY_ALT => Some("Alt"),
        KEY_LEFT => Some("Left"),
        KEY_UP => Some("Up"),
        KEY_RIGHT => Some("Right"),
        KEY_DOWN => Some("Down"),
        _ => None,
    }
}

fn parse_named_key(name: &str) -> Option<u32> {
    let trimmed = name.trim();
    if trimmed.len() == 1 {
        let ch = trimmed.as_bytes()[0].to_ascii_uppercase();
        if ch.is_ascii_uppercase() || ch.is_ascii_digit() {
            return Some(u32::from(ch));
        }
    }
    if let Some(num) = trimmed
        .strip_prefix('F')
        .or_else(|| trimmed.strip_prefix('f'))
        && let Ok(idx) = num.parse::<u32>()
        && (1..=12).contains(&idx)
    {
        return Some(KEY_F1 + (idx - 1));
    }
    match trimmed.to_ascii_lowercase().as_str() {
        "space" => Some(KEY_SPACE),
        "escape" | "esc" => Some(KEY_ESCAPE),
        "tab" => Some(KEY_TAB),
        "backspace" => Some(KEY_BACKSPACE),
        "enter" | "return" => Some(KEY_ENTER),
        "shift" => Some(KEY_SHIFT),
        "ctrl" | "control" => Some(KEY_CTRL),
        "alt" => Some(KEY_ALT),
        "left" => Some(KEY_LEFT),
        "up" => Some(KEY_UP),
        "right" => Some(KEY_RIGHT),
        "down" => Some(KEY_DOWN),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RebindOutcome {
    Bound,
    SwappedWith(KeybindAction),
    RejectedReserved,
    RejectedInvalid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeybindMap {
    bindings: [InputBinding; KeybindAction::COUNT],
}

impl Default for KeybindMap {
    fn default() -> Self {
        Self {
            bindings: KeybindAction::ALL.map(KeybindAction::default_binding),
        }
    }
}

impl KeybindMap {
    pub fn get(&self, action: KeybindAction) -> InputBinding {
        self.bindings[action.index()]
    }

    pub fn rebind(&mut self, action: KeybindAction, binding: InputBinding) -> RebindOutcome {
        if binding.is_reserved() {
            return RebindOutcome::RejectedReserved;
        }
        if !binding.is_valid() {
            return RebindOutcome::RejectedInvalid;
        }
        let target_idx = action.index();
        let prev = self.bindings[target_idx];
        if prev == binding {
            return RebindOutcome::Bound;
        }
        if let Some(conflict) = KeybindAction::ALL
            .into_iter()
            .find(|&other| other != action && self.bindings[other.index()] == binding)
        {
            self.bindings[conflict.index()] = prev;
            self.bindings[target_idx] = binding;
            return RebindOutcome::SwappedWith(conflict);
        }
        self.bindings[target_idx] = binding;
        RebindOutcome::Bound
    }

    pub fn reset_defaults(&mut self) {
        *self = Self::default();
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct UserSettings {
    pub player_name: String,
    pub mouse_sensitivity: f32,
    pub ads_mode: AdsMode,
    pub crouch_mode: CrouchMode,
    pub lean_mode: LeanMode,
    pub ads_sens_scale: f32,
    pub invert_y: bool,
    pub fov_deg: f32,
    pub window_mode: WindowModePref,
    pub resolution: DisplayResolution,
    pub render_scale: f32,
    pub msaa_3d: MsaaQuality,
    pub vsync: bool,
    pub max_fps: u16,
    pub crosshair: CrosshairConfig,
    pub last_server_ip: String,
    pub last_server_port: u16,
    pub backend_url: String,
    pub show_netgraph_on_join: bool,
    pub show_speedometer: bool,
    pub audio: AudioConfig,
    pub keybinds: KeybindMap,
}

impl Default for UserSettings {
    fn default() -> Self {
        Self {
            player_name: "Player".to_string(),
            mouse_sensitivity: DEFAULT_MOUSE_SENS,
            ads_mode: AdsMode::default(),
            crouch_mode: CrouchMode::default(),
            lean_mode: LeanMode::default(),
            ads_sens_scale: DEFAULT_ADS_SENS_SCALE,
            invert_y: false,
            fov_deg: DEFAULT_FOV_DEG,
            window_mode: WindowModePref::Windowed,
            resolution: DisplayResolution::default(),
            render_scale: DEFAULT_RENDER_SCALE,
            msaa_3d: MsaaQuality::default(),
            vsync: false,
            max_fps: 0,
            crosshair: CrosshairConfig::default(),
            last_server_ip: "127.0.0.1".to_string(),
            last_server_port: 7777,
            backend_url: crate::default_backend_url(),
            show_netgraph_on_join: false,
            show_speedometer: true,
            audio: AudioConfig::default(),
            keybinds: KeybindMap::default(),
        }
    }
}

impl UserSettings {
    pub fn effective_mouse_rad_per_px(&self) -> f32 {
        let sens = if self.mouse_sensitivity.is_finite() {
            self.mouse_sensitivity.clamp(MIN_MOUSE_SENS, MAX_MOUSE_SENS)
        } else {
            DEFAULT_MOUSE_SENS
        };
        BASE_MOUSE_SENS_RAD_PER_PX * sens
    }

    pub fn sanitized(mut self) -> Self {
        let cleaned_name = clean_player_name(&self.player_name);
        self.player_name = if cleaned_name.is_empty() {
            "Player".to_string()
        } else {
            cleaned_name
        };
        self.mouse_sensitivity = if self.mouse_sensitivity.is_finite() {
            self.mouse_sensitivity.clamp(MIN_MOUSE_SENS, MAX_MOUSE_SENS)
        } else {
            DEFAULT_MOUSE_SENS
        };
        self.ads_sens_scale = if self.ads_sens_scale.is_finite() {
            self.ads_sens_scale
                .clamp(MIN_ADS_SENS_SCALE, MAX_ADS_SENS_SCALE)
        } else {
            DEFAULT_ADS_SENS_SCALE
        };
        self.fov_deg = if self.fov_deg.is_finite() {
            self.fov_deg.clamp(MIN_FOV_DEG, MAX_FOV_DEG)
        } else {
            DEFAULT_FOV_DEG
        };
        self.resolution = self.resolution.sanitized();
        self.render_scale = if self.render_scale.is_finite() {
            self.render_scale.clamp(MIN_RENDER_SCALE, MAX_RENDER_SCALE)
        } else {
            DEFAULT_RENDER_SCALE
        };
        self.max_fps = sanitize_max_fps(self.max_fps);
        self.crosshair = self.crosshair.sanitized();
        self.audio = self.audio.sanitized();
        self.last_server_ip = sanitize_server_ip(&self.last_server_ip);
        if self.last_server_port == 0 {
            self.last_server_port = 7777;
        }
        self.backend_url = crate::sanitize_backend_url(&self.backend_url);
        self
    }

    pub fn to_cfg_string(&self) -> String {
        let s = self.clone().sanitized();
        let mut out = String::with_capacity(768);
        let _ = writeln!(out, "# Trigger user configuration");
        let _ = writeln!(out, "version = {SETTINGS_VERSION}");
        let _ = writeln!(out);
        let _ = writeln!(out, "[player]");
        let _ = writeln!(out, "player_name = {}", s.player_name);
        let _ = writeln!(out);
        let _ = writeln!(out, "[controls]");
        let _ = writeln!(out, "mouse_sensitivity = {:.3}", s.mouse_sensitivity);
        let _ = writeln!(out, "ads_mode = {}", s.ads_mode.as_cfg_str());
        let _ = writeln!(out, "crouch_mode = {}", s.crouch_mode.as_cfg_str());
        let _ = writeln!(out, "lean_mode = {}", s.lean_mode.as_cfg_str());
        let _ = writeln!(out, "ads_sens_scale = {:.3}", s.ads_sens_scale);
        let _ = writeln!(out, "invert_y = {}", s.invert_y);
        let _ = writeln!(out);
        let _ = writeln!(out, "[video]");
        let _ = writeln!(out, "fov_deg = {:.1}", s.fov_deg);
        let _ = writeln!(out, "window_mode = {}", s.window_mode.as_cfg_str());
        let _ = writeln!(out, "resolution = {}", s.resolution);
        let _ = writeln!(out, "render_scale = {:.2}", s.render_scale);
        let _ = writeln!(out, "msaa_3d = {}", s.msaa_3d.as_cfg_str());
        let _ = writeln!(out, "vsync = {}", s.vsync);
        let _ = writeln!(out, "max_fps = {}", s.max_fps);
        let _ = writeln!(out);
        let _ = writeln!(out, "[crosshair]");
        let _ = writeln!(out, "color = {}", s.crosshair.color.as_cfg_str());
        let _ = writeln!(out, "length = {}", s.crosshair.length);
        let _ = writeln!(out, "thickness = {}", s.crosshair.thickness);
        let _ = writeln!(out, "gap = {}", s.crosshair.gap);
        let _ = writeln!(out, "center_dot = {}", s.crosshair.center_dot);
        let _ = writeln!(out);
        let _ = writeln!(out, "[audio]");
        let _ = writeln!(out, "master_volume = {:.2}", s.audio.master_volume);
        let _ = writeln!(out, "sfx_volume = {:.2}", s.audio.sfx_volume);
        let _ = writeln!(out, "ui_volume = {:.2}", s.audio.ui_volume);
        let _ = writeln!(out, "music_volume = {:.2}", s.audio.music_volume);
        let _ = writeln!(out);
        let _ = writeln!(out, "[network]");
        let _ = writeln!(out, "last_server_ip = {}", s.last_server_ip);
        let _ = writeln!(out, "last_server_port = {}", s.last_server_port);
        let _ = writeln!(out, "backend_url = {}", s.backend_url);
        let _ = writeln!(out, "show_netgraph_on_join = {}", s.show_netgraph_on_join);
        let _ = writeln!(out, "show_speedometer = {}", s.show_speedometer);
        let _ = writeln!(out);
        let _ = writeln!(out, "[binds]");
        for action in KeybindAction::ALL {
            let _ = writeln!(
                out,
                "{} = {}",
                action.action_name(),
                s.keybinds.get(action).to_cfg_token()
            );
        }
        out
    }

    pub fn from_cfg_str(input: &str) -> (Self, Vec<String>) {
        let mut settings = Self::default();
        let mut warnings = Vec::new();
        let mut section = String::new();

        for (line_idx, raw_line) in input.lines().enumerate() {
            let line_no = line_idx + 1;
            let trimmed = raw_line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
                continue;
            }
            if let Some(inner) = trimmed.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                section = inner.trim().to_ascii_lowercase();
                continue;
            }
            let Some((raw_key, raw_val)) = trimmed.split_once('=') else {
                warnings.push(format!(
                    "[Settings] Line {line_no}: expected 'key = value', ignoring."
                ));
                continue;
            };
            let key = raw_key.trim().to_ascii_lowercase();
            let val = raw_val.trim();

            if section.is_empty() && key == "version" {
                match val.parse::<u32>() {
                    Ok(v) if v == SETTINGS_VERSION => {}
                    _ => warnings.push(format!(
                        "[Settings] Line {line_no}: unsupported settings version '{val}'; applying compatible fields."
                    )),
                }
                continue;
            }

            match section.as_str() {
                "player" => match key.as_str() {
                    "player_name" => {
                        let cleaned = clean_player_name(val);
                        if cleaned.is_empty() {
                            warnings.push(format!(
                                "[Settings] Line {line_no}: blank player_name; keeping default."
                            ));
                        } else {
                            settings.player_name = cleaned;
                        }
                    }
                    _ => warnings.push(format!(
                        "[Settings] Line {line_no}: unknown key '[{section}].{key}'."
                    )),
                },
                "controls" => match key.as_str() {
                    "mouse_sensitivity" => match val.parse::<f32>() {
                        Ok(v) if v.is_finite() && (MIN_MOUSE_SENS..=MAX_MOUSE_SENS).contains(&v) => {
                            settings.mouse_sensitivity = v;
                        }
                        _ => warnings.push(format!(
                            "[Settings] Line {line_no}: invalid mouse_sensitivity '{val}'."
                        )),
                    },
                    "ads_mode" => match AdsMode::from_cfg_str(val) {
                        Some(m) => settings.ads_mode = m,
                        None => warnings.push(format!(
                            "[Settings] Line {line_no}: invalid ads_mode '{val}'."
                        )),
                    },
                    "crouch_mode" => match CrouchMode::from_cfg_str(val) {
                        Some(m) => settings.crouch_mode = m,
                        None => warnings.push(format!(
                            "[Settings] Line {line_no}: invalid crouch_mode '{val}'."
                        )),
                    },
                    "lean_mode" => match LeanMode::from_cfg_str(val) {
                        Some(m) => settings.lean_mode = m,
                        None => warnings.push(format!(
                            "[Settings] Line {line_no}: invalid lean_mode '{val}'."
                        )),
                    },
                    "ads_sens_scale" => match val.parse::<f32>() {
                        Ok(v)
                            if v.is_finite()
                                && (MIN_ADS_SENS_SCALE..=MAX_ADS_SENS_SCALE).contains(&v) =>
                        {
                            settings.ads_sens_scale = v;
                        }
                        _ => warnings.push(format!(
                            "[Settings] Line {line_no}: invalid ads_sens_scale '{val}'."
                        )),
                    },
                    "invert_y" => parse_bool_field(
                        val,
                        &mut settings.invert_y,
                        line_no,
                        "invert_y",
                        &mut warnings,
                    ),
                    _ => warnings.push(format!(
                        "[Settings] Line {line_no}: unknown key '[{section}].{key}'."
                    )),
                },
                "video" => match key.as_str() {
                    "fov_deg" => match val.parse::<f32>() {
                        Ok(v) if v.is_finite() && (MIN_FOV_DEG..=MAX_FOV_DEG).contains(&v) => {
                            settings.fov_deg = v;
                        }
                        _ => warnings.push(format!(
                            "[Settings] Line {line_no}: invalid fov_deg '{val}'."
                        )),
                    },
                    "window_mode" => match WindowModePref::from_cfg_str(val) {
                        Some(m) => settings.window_mode = m,
                        None => warnings.push(format!(
                            "[Settings] Line {line_no}: invalid window_mode '{val}'."
                        )),
                    },
                    "resolution" => match DisplayResolution::from_cfg_str(val) {
                        Some(r) => settings.resolution = r,
                        None => warnings.push(format!(
                            "[Settings] Line {line_no}: invalid resolution '{val}'."
                        )),
                    },
                    "render_scale" => match val.parse::<f32>() {
                        Ok(v)
                            if v.is_finite()
                                && (MIN_RENDER_SCALE..=MAX_RENDER_SCALE).contains(&v) =>
                        {
                            settings.render_scale = v;
                        }
                        _ => warnings.push(format!(
                            "[Settings] Line {line_no}: invalid render_scale '{val}'."
                        )),
                    },
                    "msaa_3d" => match MsaaQuality::from_cfg_str(val) {
                        Some(q) => settings.msaa_3d = q,
                        None => warnings.push(format!(
                            "[Settings] Line {line_no}: invalid msaa_3d '{val}'."
                        )),
                    },
                    "vsync" => parse_bool_field(
                        val,
                        &mut settings.vsync,
                        line_no,
                        "vsync",
                        &mut warnings,
                    ),
                    "max_fps" => match val.parse::<u16>() {
                        Ok(v) if v == 0 || (MIN_CAP_FPS..=MAX_CAP_FPS).contains(&v) => {
                            settings.max_fps = v;
                        }
                        _ => warnings.push(format!(
                            "[Settings] Line {line_no}: invalid max_fps '{val}'."
                        )),
                    },
                    _ => warnings.push(format!(
                        "[Settings] Line {line_no}: unknown key '[{section}].{key}'."
                    )),
                },
                "crosshair" => match key.as_str() {
                    "color" => match CrosshairColor::from_cfg_str(val) {
                        Some(c) => settings.crosshair.color = c,
                        None => warnings.push(format!(
                            "[Settings] Line {line_no}: invalid crosshair color '{val}'."
                        )),
                    },
                    "length" => parse_u8_range(
                        val,
                        CrosshairConfig::MIN_LENGTH..=CrosshairConfig::MAX_LENGTH,
                        &mut settings.crosshair.length,
                        line_no,
                        "length",
                        &mut warnings,
                    ),
                    "thickness" => parse_u8_range(
                        val,
                        CrosshairConfig::MIN_THICKNESS..=CrosshairConfig::MAX_THICKNESS,
                        &mut settings.crosshair.thickness,
                        line_no,
                        "thickness",
                        &mut warnings,
                    ),
                    "gap" => parse_u8_range(
                        val,
                        CrosshairConfig::MIN_GAP..=CrosshairConfig::MAX_GAP,
                        &mut settings.crosshair.gap,
                        line_no,
                        "gap",
                        &mut warnings,
                    ),
                    "center_dot" => parse_bool_field(
                        val,
                        &mut settings.crosshair.center_dot,
                        line_no,
                        "center_dot",
                        &mut warnings,
                    ),
                    _ => warnings.push(format!(
                        "[Settings] Line {line_no}: unknown key '[{section}].{key}'."
                    )),
                },
                "audio" => match key.as_str() {
                    "master_volume" => parse_unit_f32(
                        val,
                        &mut settings.audio.master_volume,
                        line_no,
                        "master_volume",
                        &mut warnings,
                    ),
                    "sfx_volume" => parse_unit_f32(
                        val,
                        &mut settings.audio.sfx_volume,
                        line_no,
                        "sfx_volume",
                        &mut warnings,
                    ),
                    "ui_volume" => parse_unit_f32(
                        val,
                        &mut settings.audio.ui_volume,
                        line_no,
                        "ui_volume",
                        &mut warnings,
                    ),
                    "music_volume" => parse_unit_f32(
                        val,
                        &mut settings.audio.music_volume,
                        line_no,
                        "music_volume",
                        &mut warnings,
                    ),
                    _ => warnings.push(format!(
                        "[Settings] Line {line_no}: unknown key '[{section}].{key}'."
                    )),
                },
                "network" => match key.as_str() {
                    "last_server_ip" => {
                        let cleaned = sanitize_server_ip(val);
                        if val.trim().is_empty() {
                            warnings.push(format!(
                                "[Settings] Line {line_no}: blank last_server_ip; keeping default."
                            ));
                        } else {
                            settings.last_server_ip = cleaned;
                        }
                    }
                    "last_server_port" => match val.parse::<u16>() {
                        Ok(p) if p >= 1 => settings.last_server_port = p,
                        _ => warnings.push(format!(
                            "[Settings] Line {line_no}: invalid last_server_port '{val}'."
                        )),
                    },
                    "backend_url" => {
                        let trimmed = val.trim();
                        if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
                            settings.backend_url = crate::sanitize_backend_url(trimmed);
                        } else {
                            warnings.push(format!(
                                "[Settings] Line {line_no}: invalid backend_url '{val}'; keeping default."
                            ));
                        }
                    }
                    "show_netgraph_on_join" => parse_bool_field(
                        val,
                        &mut settings.show_netgraph_on_join,
                        line_no,
                        "show_netgraph_on_join",
                        &mut warnings,
                    ),
                    "show_speedometer" => parse_bool_field(
                        val,
                        &mut settings.show_speedometer,
                        line_no,
                        "show_speedometer",
                        &mut warnings,
                    ),
                    _ => warnings.push(format!(
                        "[Settings] Line {line_no}: unknown key '[{section}].{key}'."
                    )),
                },
                "binds" => match KeybindAction::from_action_name(&key) {
                    Some(action) => match InputBinding::from_cfg_token(val) {
                        Some(binding) => {
                            settings.keybinds.rebind(action, binding);
                        }
                        None => warnings.push(format!(
                            "[Settings] Line {line_no}: invalid bind '{val}' for '{key}'."
                        )),
                    },
                    None => warnings.push(format!(
                        "[Settings] Line {line_no}: unknown bind action '{key}'."
                    )),
                },
                _ => warnings.push(format!(
                    "[Settings] Line {line_no}: unknown section/key '[{section}].{key}'."
                )),
            }
        }

        (settings.sanitized(), warnings)
    }
}

pub fn parse_settings_path_cli_arg<I, S>(args: I) -> Option<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    parse_nonempty_cli_flag(args, "--settings-path=")
}

pub fn parse_backend_url_cli_arg<I, S>(args: I) -> Option<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    parse_nonempty_cli_flag(args, "--backend-url=").and_then(|v| {
        if v.starts_with("http://") || v.starts_with("https://") {
            Some(crate::sanitize_backend_url(&v))
        } else {
            None
        }
    })
}

pub fn parse_backend_ca_file_cli_arg<I, S>(args: I) -> Option<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    parse_nonempty_cli_flag(args, "--backend-ca-file=")
}

fn parse_nonempty_cli_flag<I, S>(args: I, prefix: &str) -> Option<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut found = None;
    for raw in args {
        if let Some(val) = raw.as_ref().strip_prefix(prefix) {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                found = Some(trimmed.to_string());
            }
        }
    }
    found
}

fn parse_bool_field(
    val: &str,
    slot: &mut bool,
    line_no: usize,
    field: &str,
    warnings: &mut Vec<String>,
) {
    match val.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" => *slot = true,
        "false" | "0" | "no" => *slot = false,
        _ => warnings.push(format!(
            "[Settings] Line {line_no}: invalid {field} '{val}'."
        )),
    }
}

fn parse_u8_range(
    val: &str,
    range: std::ops::RangeInclusive<u8>,
    slot: &mut u8,
    line_no: usize,
    field: &str,
    warnings: &mut Vec<String>,
) {
    match val.parse::<u8>() {
        Ok(v) if range.contains(&v) => *slot = v,
        _ => warnings.push(format!(
            "[Settings] Line {line_no}: invalid {field} '{val}'; expected {}..={}.",
            range.start(),
            range.end()
        )),
    }
}

fn parse_unit_f32(
    val: &str,
    slot: &mut f32,
    line_no: usize,
    field: &str,
    warnings: &mut Vec<String>,
) {
    match val.parse::<f32>() {
        Ok(v)
            if v.is_finite()
                && (AudioConfig::MIN_VOLUME..=AudioConfig::MAX_VOLUME).contains(&v) =>
        {
            *slot = v;
        }
        _ => warnings.push(format!(
            "[Settings] Line {line_no}: invalid {field} '{val}'; expected 0.0..=1.0."
        )),
    }
}

fn sanitize_max_fps(fps: u16) -> u16 {
    if fps == 0 {
        0
    } else {
        fps.clamp(MIN_CAP_FPS, MAX_CAP_FPS)
    }
}

pub fn sanitize_server_ip(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| !c.is_control() && !c.is_whitespace())
        .take(MAX_SERVER_IP_CHARS)
        .collect();
    if cleaned.is_empty() {
        "127.0.0.1".to_string()
    } else {
        cleaned
    }
}
