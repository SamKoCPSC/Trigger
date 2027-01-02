# Forking & Extending Trigger

**Trigger** is structured so forks can customize gameplay, content, presentation, and backend services by extending small data registries and traits—without rewriting netcode, prediction, or engine plumbing.

---

## Architecture Boundary

- **`crates/trigger_core`** — Zero-dependency pure Rust. Owns all deterministic 64 Hz simulation, wire codecs (Protocol v12), prediction/reconciliation, lag compensation, match rules, `WeaponRegistry`/`WeaponSpec`, settings INI parsing, server ops, signed join-ticket crypto (`ticket_crypto`), and `.afps` demo playback.
- **`crates/trigger_content`** — Pure Rust (`serde` + `toml`, no Godot dependency). Loads, merges, and validates the declarative TOML configs under `config/` (`config/movement.toml` and `config/weapons/`) into `trigger_core` simulation structs plus presentation asset metadata (`WeaponContentBundle`).
- **`crates/trigger_backend`** — Standalone Rust control-plane HTTP/JSON service (`tiny_http` + SQLite WAL + Argon2id + HS256 JWT). Owns accounts, stateless guests, persistent profile stats, two-phase matchmaking, warm dedicated-server allocation, public server browser, and signed join tickets.
- **`crates/trigger_godot`** — Thin Godot 4.4 GDExtension (`cdylib`) runtime shell. Binds `trigger_core` and `trigger_content` into `GameWorld`, `PlayerController`, `NetworkManager`, `SettingsStore`, `HudController`, `MenuShell`, `ViewmodelRig`, `FpAnimDriver`, `TpAnimDriver`, `AudioRouter`, `ClientControlPlane`, and `ServerControlPlane`.

**Golden rule for forks**: Keep gameplay rules and data specs in `trigger_core` and declarative tuning in `config/*.toml` so client prediction, authoritative servers, unit tests, and backend services share one source of truth.

---

## Extension Points Available Today

### 1. Adding or Tuning a Weapon (`config/weapons/`)
Weapons are loaded dynamically at startup from `config/weapons/` (override with `--weapons-dir=<path>`)—no Rust or `scenes/player.tscn` edits required:
1. **Use the 3-layer TOML hierarchy** (unknown keys fail loudly at load time):
   - `config/weapons/_defaults.toml` — Game-wide defaults (`[defaults.sim.*]`, `[defaults.assets.*]`) and starting `default_loadout = ["assault_rifle", "pistol", "knife"]`.
   - `config/weapons/archetypes/<name>.toml` — Optional shared category template referenced via `extends = "archetypes/<name>"` (single hop only; archetypes cannot extend other archetypes).
   - `config/weapons/<slug>.toml` — Per-weapon overrides (`[sim.mobility]`, `[sim.handling]`, `[sim.fire]`, `[sim.ballistics]`, `[sim.spread]`, `[sim.recoil]`, `[sim.reload]`) and presentation bindings (`[assets.viewmodel]`, `[assets.tp_attach]`, `[assets.audio]`).
   - Enum sections (`[sim.fire]` mode, `[sim.spread]` kind, `[sim.recoil]` kind) merge field-by-field when the variant matches the parent layer, and swap atomically when a child changes `mode` or `kind`.
2. **Attach 1P/3P models & audio**:
   - Export a `.glb` under `assets/weapons/<slug>/` containing the required Asset Contract `Node3D` anchors (`Muzzle`, `EjectPort`, `IronSightAim`, `OpticMount`, `LeftHandGrip`, `RightHandGrip`, `MagWell`) and point `[assets.viewmodel].scene` at it.
   - Omit `[assets.viewmodel.clay_material]` on textured PBR models so their authored materials stay intact (the built-in clay blockouts opt into `clay_material` explicitly).
   - Drop `assets/audio/<shot_cue>.wav` or `.ogg` to override the procedural fallback configured by `[assets.audio].fallback_synth`.
   - `PlayerController`, `ViewmodelRig`, `TpAnimDriver`, and `AudioRouter` bind every weapon in `WeaponContentBundle` dynamically.
3. **Multiplayer & demo compatibility**:
   - Wire `WeaponId` values are assigned in deterministic sorted-slug order (`0..N`), and `WeaponRegistry::content_hash()` hashes `[sim.*]` + `default_loadout` (excluding `[assets.*]`).
   - Protocol v12 `ClientMessage::Hello` and Demo v2 headers reject mismatched simulation configs while allowing client-side skin/model/audio mods. Note: Protocol v12 adds `join_ticket` to `Hello`; legacy Protocol v11 `.afps` recordings are incompatible with Protocol v12.

### 2. Adding a Game Mode
1. **Implement `GameModeRules`** in `crates/trigger_core/src/match_state.rs`:
   - Implement `mode_id`, `mode_name`, `on_event`, and `evaluate_winner` (scoreboard ordering uses `sort_scoreboard_entries`), and configure defaults via `MatchConfig`.
   - Assign a unique `mode_id: u8` and register its UI metadata in `REGISTERED_MODES` (`crates/trigger_core/src/ui_state.rs`).
2. **Wire mode instantiation** by constructing `MatchController::with_rules(cfg, rules)` (see `MatchController::new_ffa` in `crates/trigger_godot/src/game_world.rs`).
3. **Unit-test lifecycle invariants** (`Warmup -> Countdown -> Live -> PostMatch`) directly in `trigger_core` without launching Godot.

### 3. Tuning Movement & Physics (`config/movement.toml`)
- **Declarative movement profile**: Edit `config/movement.toml` to pick a built-in preset under `[profile]` (`sandbox` [default — all mechanics], `tactical`, `arena`, or `classic`) and override any mechanic toggle under `[features]` (`allow_sprint`, `allow_omni_sprint`, `allow_crouch`, `allow_slide`, `allow_downhill_slide`, `allow_dive`, `allow_prone`, `allow_supine`, `allow_auto_supine`, `allow_lean`, `allow_wall_jump`, `allow_wall_run`, `allow_mantle`, `allow_coyote_time`, `allow_jump_buffer`, `max_air_jumps`) or fine-tune `[jump]`, `[slide]`, `[dive]`, `[supine]`, `[wall]`, `[mantle]`, `[lean]`, and `[melee]` parameters. Unknown keys fail strictly at load time.
- **CLI overrides**: Launch servers or local test sessions with `--movement-config=<path>` (alias `--movement-cfg=<path>`) and/or `--movement-preset=<sandbox|tactical|arena|classic>`.
- **Server-authoritative sync**: On handshake, the server transmits its active `MovementConfig` inside Protocol v12 `ServerMessage::Welcome` so all clients predict using the exact same rules as the server.
- **Core physics baseline**: Adjust foundational Quake/Source constants (`max_ground_speed`, `ground_accelerate`, `air_accelerate`, `air_speed_cap`, `gravity`, `jump_velocity`, `tick_rate`) in `SimConfig::DEFAULT` (`crates/trigger_core/src/config.rs`). Per-weapon movement multipliers flow automatically into `PMove::step_velocity_with_movement` (`crates/trigger_core/src/pmove.rs`).

### 4. Adding Settings or Rebindable Actions
1. **Core schema**: Add fields to `UserSettings` (and/or variants to `KeybindAction`) in `crates/trigger_core/src/settings.rs` with strict clamping in `sanitized()`, INI serialization in `to_cfg_string()`, and backward-compatible parsing in `from_cfg_str()`.
2. **Godot runtime**: Expose getters and `set_and_save_from_dict` keys in `crates/trigger_godot/src/settings_store.rs` and apply live engine changes inside `apply_engine_settings()`.
3. **UI controls**: Add widgets to the appropriate tab in `crates/trigger_godot/src/menu_shell.rs` (`Controls`, `Crosshair`, `Video & HUD`, `Keybinds`).

### 5. Dedicated Server Ops & Match Replays
- Configure dedicated servers via `server.cfg` (`crates/trigger_core/src/server_ops.rs`) or CLI flags (`--server --port=7777 --server-config=... --record-demo=...`).
- Manage live servers over stdin (`help`, `status`, `kick`, `start`, `restart`, `set`, `demo`, `drain`, `quit`) and inspect structured JSONL ops logs.
- Replay `.afps` recordings from the **Replays** menu or `--play-demo=<path>`.

### 6. Online Control Plane (`trigger_backend`) & Self-Hosting
`crates/trigger_backend` provides a self-hostable control plane for accounts, matchmaking, warm-pool server orchestration, public server browsing, and persistent stats while keeping offline LAN / Direct Connect / Listen Server workflows 100% functional without a backend.

1. **Swappable Backend Traits** (`crates/trigger_backend/src/traits.rs`):
   - `AccountStore` & `StatsStore` — Default implementation is `SqliteStore` (WAL mode, bundled SQLite). Forks scaling past a single control-plane instance can implement these traits against PostgreSQL or another shared store.
   - `AuthProvider` — Default implementation is `LocalAuthProvider` (Argon2id + HS256 JWT + rotating 30-day refresh tokens with reuse family revocation + stateless guests). Swap this trait to integrate Steam/Epic/OIDC/SSO.
   - `ServerAllocator` — Default implementation is `WarmPoolAllocator` (two-phase `Pending -> Reserved -> InMatch` allocation over registered dedicated servers). Swap this trait to orchestrate on-demand containers (Agones, Nomad, Fly Machines, etc.).
2. **TLS Termination & Trusted Proxies**:
   - `trigger_backend` binds `127.0.0.1:8080` by default and speaks plain HTTP behind a reverse proxy. In production, terminate TLS with **Caddy** or **nginx** and forward `X-Forwarded-For`:
     ```caddyfile
     api.example.com {
         reverse_proxy 127.0.0.1:8080
     }
     ```
   - Pass `--trusted-proxies=127.0.0.1,::1` (or your proxy's private IP) so per-IP rate limiting trusts `X-Forwarded-For` only from your reverse proxy and cannot be spoofed by arbitrary peers.
   - On non-loopback binds (e.g., `--bind=0.0.0.0:8080`), `trigger_backend` **fails closed** unless `TRIGGER_JWT_SECRET`, `TRIGGER_TICKET_SECRET`, and `TRIGGER_BACKEND_SECRET` (or their `*_FILE` equivalents: `TRIGGER_JWT_SECRET_FILE`, `TRIGGER_TICKET_SECRET_FILE`, `TRIGGER_BACKEND_SECRET_FILE`) are all explicitly configured and at least 32 bytes long. Secrets are loaded only via environment variables or secret files—never CLI flags—so they do not leak in `ps` / `/proc`.
   - Clients and dedicated servers verify TLS certificates strictly via Godot's native `HTTPRequest`. For local/staging self-signed CAs, pass `--backend-ca-file=/path/to/ca.pem` (or `TRIGGER_BACKEND_CA_FILE`) instead of disabling TLS verification.
3. **Dedicated Server Registration & Remapped UDP Ports**:
   - Configure `[control_plane]` in `server.cfg` or CLI flags: `--backend-url=https://api.example.com --server-id=us-east-01 --region=us-east --public-host=play.example.com --public-port=27015 --require-ticket --public-lobby`, plus `TRIGGER_BACKEND_SECRET_FILE` and `TRIGGER_TICKET_SECRET_FILE`.
   - When deploying behind NAT/Docker/Kubernetes port remapping, set `--public-host` and `--public-port` to the external address/port clients dial while `--port` binds the container's local UDP socket.
4. **SQLite WAL Backups & Operations**:
   - Never copy a live SQLite database with plain `cp` while `trigger_backend` is writing in WAL mode. Take consistent online snapshots with `sqlite3 trigger_backend.db ".backup /backups/trigger.db"` or `VACUUM INTO '/backups/trigger.db'`.
   - Ensure **NTP clock synchronization** (`chrony` / `systemd-timesyncd`) across `trigger_backend` and all dedicated servers. Signed join tickets allow `±30 s` clock-skew leeway; larger drift will cause valid tickets to be rejected.
5. **Graceful Server Draining & Docker `stop_grace_period`**:
   - Issue `drain` on a dedicated server's stdin before rolling updates or host maintenance. The server immediately heartbeats `status = draining` so the allocator stops assigning new matches, waits for any live match to finish and upload its result, and exits cleanly once idle.
   - Set Docker/Kubernetes `stop_grace_period` / `terminationGracePeriodSeconds` to at least `max_match_duration + 60s` so draining servers are never SIGKILLed mid-match.
6. **Asymmetric Ticket Upgrade Path (Ed25519)**:
   - By default, `trigger_core::ticket_crypto` signs join tickets with HMAC-SHA256 using a shared `ticket_secret` so `trigger_core` remains zero-dependency. Forks operating untrusted community dedicated servers can swap `sign_join_ticket` / `verify_join_ticket` to Ed25519 (holding the private key only on `trigger_backend` and distributing only the public key to game servers) without changing the wire protocol or `JoinTicketClaims` compact binary payload format.

---

## Upcoming Extension Contracts (Phase 12)

See [docs/ROADMAP.md](ROADMAP.md) for the full plan as the final milestone lands:
- **Phase 12 — Deployment Packaging**: `Dockerfile.backend`, `Dockerfile.server`, `docker-compose.yml`, and desktop export presets.
