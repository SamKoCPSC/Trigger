use std::fs;

use crate::server_ops_runtime::resolve_godot_path;
use crate::settings_store::SettingsStore;
use trigger_core::{
    DEFAULT_SERVER_PORT, DeliveryChannel, MatchConfig, NetSimConfig, NetTransport, ServerConfig,
    clean_player_name, parse_play_demo_cli_arg, parse_player_name_cli_arg,
    parse_record_demo_cli_arg, parse_server_config_path_cli_arg,
};
use godot::classes::multiplayer_peer::TransferMode;
use godot::classes::{
    DisplayServer, ENetMultiplayerPeer, MultiplayerPeer, Node, Os, SceneMultiplayer,
};
use godot::global::Error;
use godot::prelude::*;

/// Manages ENetMultiplayerPeer lifecycle and implements the pure-Rust `NetTransport` boundary
/// over Godot 4's `SceneMultiplayer` (`send_bytes_ex` / `peer_packet` / `disconnect_peer`).
#[derive(GodotClass)]
#[class(base = Node)]
pub struct NetworkManager {
    is_dedicated_server: bool,
    initial_net_sim: NetSimConfig,
    server_config: ServerConfig,
    record_demo_cli_path: Option<String>,
    play_demo_cli_path: Option<String>,
    local_player_name: String,
    last_synced_settings_name: String,
    pending_join_ticket: String,
    base: Base<Node>,
}

impl NetworkManager {
    pub const DEFAULT_PORT: i32 = DEFAULT_SERVER_PORT as i32;

    pub fn initial_net_sim(&self) -> NetSimConfig {
        self.initial_net_sim
    }

    pub fn initial_match_config(&self) -> MatchConfig {
        self.server_config.match_config
    }

    pub fn server_config(&self) -> &ServerConfig {
        &self.server_config
    }

    pub fn record_demo_cli_path(&self) -> Option<&str> {
        self.record_demo_cli_path.as_deref()
    }

    pub fn play_demo_cli_path(&self) -> Option<&str> {
        self.play_demo_cli_path.as_deref()
    }

    pub fn demo_dir(&self) -> &str {
        &self.server_config.demo_dir
    }

    pub fn local_player_name(&self) -> &str {
        &self.local_player_name
    }

    pub fn take_pending_join_ticket(&mut self) -> String {
        std::mem::take(&mut self.pending_join_ticket)
    }

    fn scene_multiplayer(&self) -> Option<Gd<SceneMultiplayer>> {
        self.base()
            .get_multiplayer()
            .and_then(|mp| mp.try_cast::<SceneMultiplayer>().ok())
    }
}

impl NetTransport for NetworkManager {
    fn send(&mut self, peer_id: i64, channel: DeliveryChannel, payload: &[u8]) {
        let Some(mut mp) = self.scene_multiplayer() else {
            return;
        };
        let Ok(target_id) = i32::try_from(peer_id) else {
            return;
        };
        let bytes = PackedByteArray::from(payload);
        let err = mp
            .send_bytes_ex(&bytes)
            .id(target_id)
            .mode(to_transfer_mode(channel))
            .channel(0)
            .done();
        if err != Error::OK {
            godot_warn!("[Net] send_bytes to peer {peer_id} ({channel:?}) failed: {err:?}");
        }
    }

    fn disconnect_peer(&mut self, peer_id: i64) {
        let Some(mut mp) = self.scene_multiplayer() else {
            return;
        };
        if let Ok(target_id) = i32::try_from(peer_id) {
            mp.disconnect_peer(target_id);
        }
    }
}

#[godot_api]
impl INode for NetworkManager {
    fn init(base: Base<Node>) -> Self {
        Self {
            is_dedicated_server: false,
            initial_net_sim: NetSimConfig::DISABLED,
            server_config: ServerConfig::default(),
            record_demo_cli_path: None,
            play_demo_cli_path: None,
            local_player_name: "Player".to_string(),
            last_synced_settings_name: "Player".to_string(),
            pending_join_ticket: String::new(),
            base,
        }
    }

    fn ready(&mut self) {
        if let Some(mp) = self.base().get_multiplayer() {
            let me = self.to_gd();
            mp.signals()
                .peer_connected()
                .connect_other(&me, Self::on_peer_connected);
            mp.signals()
                .peer_disconnected()
                .connect_other(&me, Self::on_peer_disconnected);
            mp.signals()
                .connected_to_server()
                .connect_other(&me, Self::on_connected_to_server);
            mp.signals()
                .connection_failed()
                .connect_other(&me, Self::on_connection_failed);
            mp.signals()
                .server_disconnected()
                .connect_other(&me, Self::on_server_disconnected);

            if let Ok(scene_mp) = mp.try_cast::<SceneMultiplayer>() {
                scene_mp
                    .signals()
                    .peer_packet()
                    .connect_other(&me, Self::on_peer_packet);
            }
        }

        let display_name = DisplayServer::singleton().get_name().to_string();
        let headless = display_name.eq_ignore_ascii_case("headless");

        let os = Os::singleton();
        let (engine_args, user_args) = (os.get_cmdline_args(), os.get_cmdline_user_args());
        let all_args: Vec<String> = engine_args
            .as_slice()
            .iter()
            .chain(user_args.as_slice())
            .map(ToString::to_string)
            .collect();

        let server_flag = all_args.iter().any(|arg| arg == "--server");

        // Resolve ServerConfig with precedence: DEFAULT < server.cfg < CLI flags.
        let mut srv_cfg = ServerConfig::default();
        if let Some(cfg_path_raw) = parse_server_config_path_cli_arg(&all_args) {
            let cfg_path = resolve_godot_path(&cfg_path_raw);
            match fs::read_to_string(&cfg_path) {
                Ok(raw) => {
                    let (parsed, warnings) = ServerConfig::from_cfg_str(&raw);
                    for warning in warnings {
                        godot_warn!("{warning}");
                    }
                    srv_cfg = parsed;
                    godot_print!("[Net] Loaded server config from '{}'.", cfg_path.display());
                }
                Err(err) => {
                    godot_warn!(
                        "[Net] Could not read --server-config '{}': {err}; using defaults.",
                        cfg_path.display()
                    );
                }
            }
        }
        let cli_warnings = srv_cfg.apply_cli_args(&all_args);
        for warning in cli_warnings {
            godot_warn!("{warning}");
        }
        if srv_cfg.backend_url.is_none()
            && let Ok(env_url) = std::env::var("TRIGGER_BACKEND_URL")
        {
            let trimmed = env_url.trim();
            if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
                srv_cfg.backend_url = Some(trigger_core::sanitize_backend_url(trimmed));
            }
        }
        if srv_cfg.backend_ca_file.is_none()
            && let Ok(env_ca) = std::env::var("TRIGGER_BACKEND_CA_FILE")
        {
            let trimmed = env_ca.trim();
            if !trimmed.is_empty() {
                srv_cfg.backend_ca_file = Some(trimmed.to_string());
            }
        }
        self.server_config = srv_cfg.sanitized();
        self.record_demo_cli_path = parse_record_demo_cli_arg(&all_args);
        self.play_demo_cli_path = parse_play_demo_cli_arg(&all_args);

        let store = self.base().try_get_node_as::<SettingsStore>("../SettingsStore");
        if let Some(store) = &store {
            self.last_synced_settings_name = store.bind().current().player_name.clone();
            let me = self.to_gd();
            store
                .signals()
                .settings_changed()
                .connect_other(&me, Self::on_settings_changed);
        }

        if let Some(cli_name) = parse_player_name_cli_arg(&all_args) {
            self.local_player_name = cli_name;
        } else {
            self.local_player_name = self.last_synced_settings_name.clone();
        }

        let (net_sim, sim_warnings) = NetSimConfig::from_cli_args(&all_args);
        for warning in sim_warnings {
            godot_warn!("{warning}");
        }
        self.initial_net_sim = net_sim;
        if !net_sim.is_disabled() {
            if headless || server_flag {
                godot_warn!(
                    "[Net] --net-* simulator flags apply only to client sessions and are ignored in server mode."
                );
            } else {
                godot_print!(
                    "[Net] Network simulator initialized from CLI: {}",
                    net_sim.summary()
                );
            }
        }

        // Skip auto-starting dedicated server when explicitly booting into demo playback.
        if (headless || server_flag) && self.play_demo_cli_path.is_none() {
            let port = i32::from(self.server_config.port);
            godot_print!(
                "[Net] Auto-starting dedicated server '{}' on port {port} (max_players={})...",
                self.server_config.server_name,
                self.server_config.max_players
            );
            self.base_mut()
                .call_deferred("start_server", &[port.to_variant(), true.to_variant()]);
        }
    }
}

#[godot_api]
impl NetworkManager {
    #[signal]
    pub fn session_started(is_server: bool, is_dedicated: bool);

    #[signal]
    pub fn session_closed();

    #[signal]
    pub fn session_ended(reason: GString);

    #[signal]
    pub fn peer_joined(peer_id: i64);

    #[signal]
    pub fn peer_left(peer_id: i64);

    #[signal]
    pub fn packet_received(peer_id: i64, payload: PackedByteArray);

    #[func]
    pub fn is_dedicated_server(&self) -> bool {
        self.is_dedicated_server
    }

    #[func]
    pub fn set_player_name(&mut self, name: GString) {
        self.local_player_name = clean_player_name(&name.to_string());
    }

    #[func]
    pub fn get_player_name(&self) -> GString {
        GString::from(self.local_player_name.as_str())
    }

    #[func]
    pub fn get_server_name(&self) -> GString {
        GString::from(self.server_config.server_name.as_str())
    }

    #[func]
    pub fn get_max_players(&self) -> i32 {
        i32::from(self.server_config.max_players)
    }

    #[func]
    pub fn set_host_match_config(
        &mut self,
        score_limit: i32,
        match_sec: i32,
        warmup_sec: i32,
        min_players: i32,
    ) {
        let mut cfg = self.server_config.match_config;
        cfg.score_limit = score_limit.clamp(1, 9999);
        cfg.match_duration_sec = match_sec.clamp(5, 3600) as u16;
        cfg.warmup_duration_sec = warmup_sec.clamp(1, 300) as u16;
        cfg.min_players = min_players.clamp(1, 16) as u8;
        self.server_config.match_config = cfg;
    }

    #[func]
    pub fn set_host_map_and_mode(&mut self, map_id: GString, mode_id: i32) {
        let raw_map = map_id.to_string();
        self.set_active_server_map_and_mode(&raw_map, u8::try_from(mode_id).unwrap_or(u8::MAX));
    }

    pub fn set_active_server_map_and_mode(&mut self, map_id: &str, mode_id: u8) {
        self.server_config.map_id = trigger_core::sanitize_map_id(map_id).to_string();
        if trigger_core::BuiltinRules::from_mode_id(mode_id).is_some() {
            self.server_config.match_config.mode_id = mode_id;
        }
    }

    #[func]
    pub fn start_server(&mut self, port: i32, dedicated: bool) -> Error {
        self.close_session();
        let Some(mut mp) = self.base().get_multiplayer() else {
            godot_error!("[Net] Cannot start server: MultiplayerAPI is unavailable.");
            return Error::ERR_UNCONFIGURED;
        };

        // Keep transport headroom above logical `max_players` so `PeerGuard::handle_hello` remains
        // the authoritative capacity gate — allowing full servers to reject overflow with a clean
        // `Welcome(accepted=false)` and admit duplicate-account ticket reconnects to kick stale peers.
        let max_clients = i32::from(
            self.server_config
                .max_players
                .max(1)
                .saturating_add(4)
                .min(64),
        );
        let mut peer = ENetMultiplayerPeer::new_gd();
        let err = peer
            .create_server_ex(port)
            .max_clients(max_clients)
            .done();
        if err != Error::OK {
            godot_error!("[Net] Failed to start server on port {port}: {err:?}");
            return err;
        }

        if let Ok(port_u16) = u16::try_from(port)
            && port_u16 >= 1
        {
            self.server_config.port = port_u16;
        }
        self.is_dedicated_server = dedicated;
        mp.set_multiplayer_peer(&peer.upcast::<MultiplayerPeer>());
        godot_print!(
            "[Net] Server '{}' listening on UDP port {port} (dedicated={dedicated}, max_players={max_clients})",
            self.server_config.server_name
        );
        self.signals().session_started().emit(true, dedicated);
        Error::OK
    }

    #[func]
    pub fn join_server(&mut self, address: GString, port: i32) -> Error {
        self.join_server_with_ticket(address, port, GString::new())
    }

    #[func]
    pub fn join_server_with_ticket(
        &mut self,
        address: GString,
        port: i32,
        join_ticket: GString,
    ) -> Error {
        self.close_session();
        let Some(mut mp) = self.base().get_multiplayer() else {
            godot_error!("[Net] Cannot join server: MultiplayerAPI is unavailable.");
            return Error::ERR_UNCONFIGURED;
        };

        let mut peer = ENetMultiplayerPeer::new_gd();
        let err = peer.create_client(&address, port);
        if err != Error::OK {
            godot_error!("[Net] Failed to connect to {address}:{port}: {err:?}");
            return err;
        }

        self.pending_join_ticket = join_ticket.to_string();
        mp.set_multiplayer_peer(&peer.upcast::<MultiplayerPeer>());
        godot_print!("[Net] Connecting to {address}:{port}...");
        Error::OK
    }

    /// Tears down the active ENet peer without emitting `session_closed`, for callers inside
    /// `GameWorld` that already own `session` and `clear_world()` teardown.
    pub fn close_session_quiet(&mut self) -> bool {
        let mut had_enet = false;
        if let Some(mut mp) = self.base().get_multiplayer() {
            if let Some(mut existing) = mp.get_multiplayer_peer() {
                existing.close();
                had_enet = existing.try_cast::<ENetMultiplayerPeer>().is_ok();
            }
            mp.set_multiplayer_peer(Gd::null_arg());
        }
        self.is_dedicated_server = false;
        self.pending_join_ticket.clear();
        had_enet
    }

    #[func]
    pub fn close_session(&mut self) {
        if self.close_session_quiet() {
            self.signals().session_closed().emit();
        }
    }

    /// Tears down the active ENet peer and emits `session_ended(reason)` so the Lobby shows
    /// the exact server rejection or kick reason without a follow-up generic disconnect event.
    #[func]
    pub fn close_with_reason(&mut self, reason: GString) {
        self.close_session();
        self.signals().session_ended().emit(&reason);
    }

    fn on_peer_connected(&mut self, id: i64) {
        godot_print!("[Net] Peer connected: {id}");
        self.signals().peer_joined().emit(id);
    }

    fn on_peer_disconnected(&mut self, id: i64) {
        godot_print!("[Net] Peer disconnected: {id}");
        self.signals().peer_left().emit(id);
    }

    fn on_peer_packet(&mut self, id: i64, packet: PackedByteArray) {
        self.signals().packet_received().emit(id, &packet);
    }

    fn on_connected_to_server(&mut self) {
        let uid = self
            .base()
            .get_multiplayer()
            .map(|mp| mp.get_unique_id())
            .unwrap_or(0);
        godot_print!("[Net] Connected to server as peer {uid}");
        self.signals().session_started().emit(false, false);
    }

    fn on_connection_failed(&mut self) {
        godot_print!("[Net] Connection failed.");
        self.close_session();
        self.signals().session_ended().emit(
            "Could not reach the server. Check the IP, port, and that the host is running.",
        );
    }

    fn on_server_disconnected(&mut self) {
        godot_print!("[Net] Disconnected from server.");
        self.close_session();
        self.signals()
            .session_ended()
            .emit("Disconnected from the server. Rejoin or host a new session.");
    }
    fn on_settings_changed(&mut self) {
        if let Some(store) = self
            .base()
            .try_get_node_as::<SettingsStore>("../SettingsStore")
        {
            let saved_name = store.bind().current().player_name.clone();
            if saved_name != self.last_synced_settings_name {
                self.local_player_name = saved_name.clone();
                self.last_synced_settings_name = saved_name;
            }
        }
    }
}

fn to_transfer_mode(channel: DeliveryChannel) -> TransferMode {
    match channel {
        DeliveryChannel::Unreliable => TransferMode::UNRELIABLE,
        DeliveryChannel::UnreliableOrdered => TransferMode::UNRELIABLE_ORDERED,
        DeliveryChannel::Reliable => TransferMode::RELIABLE,
    }
}
