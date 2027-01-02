mod ability;
mod config;
mod control_plane;
mod delta_snapshot;
mod demo;
mod input_buffer;
mod interpolation;
mod lag_comp;
mod map;
mod match_state;
mod movement_config;
mod net_clock;
mod net_sim;
mod net_types;
mod peer_guard;
mod pmove;
mod prediction;
mod protocol;
mod server_ops;
mod settings;
mod stance;
mod telemetry;
mod ticket_crypto;
mod transport;
mod ui_state;
mod vec3;
mod weapon;

pub use ability::{
    ABILITY_PHASE_ACTIVE, ABILITY_PHASE_CASTING, ABILITY_PHASE_READY, AbilityEffect, AbilityId,
    AbilityInput, AbilityPhase, AbilitySnapshotState, AbilitySpec, AbilityState,
    AbilityStepOutcome,
};
pub use config::SimConfig;
pub use control_plane::{
    DEFAULT_LOCAL_BACKEND_URL, MAX_BACKEND_URL_CHARS, MatchAssignment, MatchParticipantResult,
    MatchResultReport, PlayerProfileStats, PublicServerInfo, QueueState, RecentMatchSummary,
    ServerPoolStatus, default_backend_url, format_content_hash_hex,
    is_insecure_non_loopback_http, parse_content_hash_hex, sanitize_backend_url,
};
pub use delta_snapshot::SnapshotHistory;
pub use demo::{
    DEMO_FORMAT_VERSION, DEMO_MAGIC, DEMO_PLAYBACK_SPEEDS, DemoEncoder, DemoError, DemoEvent,
    DemoFrame, DemoHeader, DemoPlaybackStep, DemoPlayer, DemoRecording, DemoShotFx, DemoSummary,
    KEYFRAME_INTERVAL_TICKS, MAX_DEMO_FILE_BYTES, MAX_DEMO_FRAME_BYTES,
};
pub use input_buffer::ServerInputBuffer;
pub use interpolation::{InterpolatedPose, SnapshotInterpolator, lerp_angle};
pub use lag_comp::{
    CapsulePose, LagCompHit, LagCompensationHistory, SubTickKillTracker,
    intersect_ray_vertical_capsule, interpolate_subtick_eye,
};
pub use map::{
    ControlPointState, DEFAULT_MAP_ID, MAX_MAP_ID_BYTES, MapSpec, REGISTERED_MAPS, default_map,
    find_map, is_valid_map_id_token, sanitize_map_id,
};
pub use match_state::{
    BuiltinRules, FfaDeathmatchRules, GameModeRules, MAX_TEAMS, MODE_FFA_DEATHMATCH,
    MODE_TEAM_CONTROL_POINT, MODE_TEAM_DEATHMATCH, MatchConfig, MatchController, MatchEndReason,
    MatchEvent, MatchOutcome, MatchPhase, MatchStateSnapshot, MatchTransition, PeerRole,
    ScoreboardEntry, ServerRttTracker, TEAM_ALPHA, TEAM_BRAVO, TEAM_FFA, TeamControlPointRules,
    TeamDeathmatchRules, TeamId, is_team_mode_id, mode_slug, parse_mode_id,
    sort_scoreboard_entries, team_name, team_score_index,
};
pub use movement_config::{
    MAX_AIR_JUMPS_CAP, MAX_WALL_JUMPS_CAP, MovementCliOverrides, MovementConfig, MovementFeatures,
    MovementPreset, parse_movement_cli_args,
};
pub use net_clock::ClockSyncController;
pub use net_sim::{NetSimConfig, PacketDelayQueue};
pub use net_types::{
    DecodeError, InputButtons, PlayerInputCmd, PlayerSnapshot, SubTickShot, WorldSnapshot,
    wrap_angle,
};
pub use peer_guard::{
    GuardVerdict, HandshakeResult, PeerGuard, PeerGuardConfig, TicketValidationContext,
};
pub use pmove::PMove;
pub use prediction::{ClientPredictionBuffer, PredictedFrame, ReconcileOutcome};
pub use protocol::{
    ClientMessage, MAX_PACKET_BYTES, MAX_PLAYER_NAME_CHARS, MAX_ROSTER_ENTRIES, MAX_TEXT_BYTES,
    PROTOCOL_VERSION, ProtocolCodec, ServerMessage, clean_player_name, parse_player_name_cli_arg,
    sanitize_player_name,
};
pub use server_ops::{
    AdminCommand, DEFAULT_MATCH_START_DEADLINE_SEC, DEFAULT_RECONNECT_GRACE_SEC,
    DEFAULT_SERVER_MAX_PLAYERS, DEFAULT_SERVER_PORT, MAX_SERVER_PLAYERS, MIN_SERVER_PLAYERS,
    MatchRulePatch, OpsLogEvent, SERVER_CONFIG_VERSION, ServerConfig, load_secret_env_or_file,
    parse_play_demo_cli_arg, parse_record_demo_cli_arg, parse_server_config_path_cli_arg,
};
pub use settings::{
    AdsMode, AudioConfig, BASE_MOUSE_SENS_RAD_PER_PX, CrosshairColor, CrosshairConfig, CrouchMode,
    DEFAULT_ADS_SENS_SCALE, DEFAULT_RENDER_SCALE, DisplayResolution, InputBinding, KEY_ALT,
    KEY_CTRL, KEY_ESCAPE, KEY_SHIFT, KeybindAction, KeybindMap, LeanMode, MAX_ADS_SENS_SCALE,
    MAX_CAP_FPS, MAX_FOV_DEG, MAX_MOUSE_SENS, MAX_RENDER_SCALE, MIN_ADS_SENS_SCALE, MIN_CAP_FPS,
    MIN_FOV_DEG, MIN_MOUSE_SENS, MIN_RENDER_SCALE, MsaaQuality, RebindOutcome, SETTINGS_VERSION,
    UserSettings, WindowModePref, parse_backend_ca_file_cli_arg, parse_backend_url_cli_arg,
    parse_settings_path_cli_arg, sanitize_server_ip,
};
pub use stance::{
    LedgeProbe, STANCE_CROUCHING, STANCE_DIVING, STANCE_MANTLING, STANCE_PRONE, STANCE_SLIDING,
    STANCE_STANDING, STANCE_SUPINE, STANCE_WALL_RUNNING, StanceConfig, StanceInput, StanceKind,
    StanceSnapshotState, StanceState, StanceStepOutcome, WallContact,
};
pub use telemetry::{NetStats, NetTelemetry};
pub use ticket_crypto::{
    JoinTicketClaims, MAX_JOIN_TICKET_BYTES, TICKET_CLOCK_SKEW_LEEWAY_SEC, TicketError, TicketKind,
    base64url_decode, base64url_encode, constant_time_eq, hmac_sha256, sha256, sha256_hex,
    sign_join_ticket, verify_join_ticket,
};
pub use transport::{DeliveryChannel, NetTransport};
pub use ui_state::{ModeDescriptor, REGISTERED_MODES, SettingsReturn, UiRouter, UiScreen};
pub use vec3::Vec3;
pub use weapon::{
    BallisticsConfig, BallisticsKind, BloomSpread, FireConfig, FireMode, FiredShot,
    HandlingConfig, KickAndSpringRecoil, LoadoutState, LoadoutStepOutcome,
    MAX_WEAPON_SLUG_BYTES, MAX_WEAPONS_PER_REGISTRY, MobilityConfig, RecoilModel, ReloadConfig,
    SpreadModel, WEAPON_PHASE_EQUIPPING, WEAPON_PHASE_HOLSTERING, WEAPON_PHASE_READY,
    WEAPON_PHASE_RELOADING_EMPTY, WEAPON_PHASE_RELOADING_TACTICAL, WeaponId, WeaponInput,
    WeaponMobilityFactors, WeaponPhase, WeaponRegistry, WeaponRegistryError, WeaponSnapshotState,
    WeaponSpec, WeaponState, WeaponStepOutcome, is_valid_weapon_slug, parse_weapons_dir_cli_arg,
};

#[cfg(test)]
mod tests {
    use std::f32::consts::PI;

    use super::*;

    #[test]
    fn pmove_ground_acceleration_and_friction() {
        let cfg = SimConfig::DEFAULT;
        let mut vel = Vec3::ZERO;

        let forward = PlayerInputCmd {
            tick: 1,
            client_view_tick: 0,
            move_right: 0.0,
            move_forward: 1.0,
            yaw: 0.0,
            pitch: 0.0,
            buttons: InputButtons::NONE,
            subtick_shot: None,
            weapon_switch_slot: None,
        };
        for _ in 0..64 {
            vel = PMove::step_velocity(vel, true, forward, cfg.tick_delta(), &cfg);
        }

        let top_speed = PMove::horizontal_speed(vel);
        assert!(top_speed > cfg.max_ground_speed * 0.98 && top_speed <= cfg.max_ground_speed + 0.01);
        assert!(vel.z < -cfg.max_ground_speed * 0.98);

        let idle = PlayerInputCmd {
            move_forward: 0.0,
            ..forward
        };
        for _ in 0..64 {
            vel = PMove::step_velocity(vel, true, idle, cfg.tick_delta(), &cfg);
        }
        assert!(PMove::horizontal_speed(vel) < 0.01);
    }

    #[test]
    fn pmove_air_strafing_gains_speed_above_ground_cap() {
        let cfg = SimConfig::DEFAULT;
        let mut vel = Vec3::new(0.0, cfg.jump_velocity, -cfg.max_ground_speed);
        let mut yaw = 0.0f32;

        for i in 0..40 {
            yaw -= 0.03;
            let cmd = PlayerInputCmd {
                tick: i + 1,
                client_view_tick: 0,
                move_right: 1.0,
                move_forward: 0.0,
                yaw,
                pitch: 0.0,
                buttons: InputButtons::NONE,
                subtick_shot: None,
                weapon_switch_slot: None,
            };
            vel = PMove::step_velocity(vel, false, cmd, cfg.tick_delta(), &cfg);
        }

        assert!(PMove::horizontal_speed(vel) > cfg.max_ground_speed + 0.5);
    }

    #[test]
    fn pmove_bunny_hop_preserves_horizontal_and_jump_pad_velocity() {
        let cfg = SimConfig::DEFAULT;
        let jump_cmd = PlayerInputCmd {
            tick: 1,
            client_view_tick: 0,
            move_right: 0.0,
            move_forward: 0.0,
            yaw: 0.0,
            pitch: 0.0,
            buttons: InputButtons::JUMP,
            subtick_shot: None,
            weapon_switch_slot: None,
        };

        let bhop = PMove::step_velocity(Vec3::new(0.0, 0.0, -12.0), true, jump_cmd, cfg.tick_delta(), &cfg);
        assert!((bhop.y - cfg.jump_velocity).abs() < 1e-4);
        assert!((PMove::horizontal_speed(bhop) - 12.0).abs() < 1e-4);

        let pad = PMove::step_velocity(Vec3::new(0.0, 16.0, -9.0), true, jump_cmd, cfg.tick_delta(), &cfg);
        assert!((pad.y - 16.0).abs() < 1e-4);
    }

    #[test]
    fn net_types_binary_round_trip_and_boundary_validation() {
        let cfg = SimConfig::DEFAULT;
        let cmd = PlayerInputCmd {
            tick: 42,
            client_view_tick: 36,
            move_right: -0.5,
            move_forward: 1.0,
            yaw: 1.23,
            pitch: -0.45,
            buttons: InputButtons::JUMP.union(InputButtons::FIRE),
            subtick_shot: Some(SubTickShot {
                fire_frac: 64,
                view_frac: 128,
                aim_yaw: 0.95,
                aim_pitch: -0.12,
            }),
            weapon_switch_slot: None,
        };
        let fire_bytes = cmd.to_bytes();
        assert_eq!(fire_bytes.len(), PlayerInputCmd::FIRE_WIRE_SIZE);
        let decoded = PlayerInputCmd::try_from_bytes(&fire_bytes, &cfg).unwrap();
        assert_eq!(decoded, cmd);

        // Non-firing command stays compact 26 bytes
        let non_fire = PlayerInputCmd {
            buttons: InputButtons::JUMP,
            subtick_shot: None,
            ..cmd
        };
        let base_bytes = non_fire.to_bytes();
        assert_eq!(base_bytes.len(), PlayerInputCmd::BASE_WIRE_SIZE);
        assert_eq!(PlayerInputCmd::try_from_bytes(&base_bytes, &cfg).unwrap(), non_fire);

        // Truncated & trailing bytes rejected
        assert!(matches!(
            PlayerInputCmd::try_from_bytes(&[0u8; 10], &cfg),
            Err(DecodeError::InvalidLength { .. })
        ));
        assert!(matches!(
            PlayerInputCmd::try_from_bytes(&[0u8; 27], &cfg),
            Err(DecodeError::InvalidLength { .. })
        ));

        // NaN / Infinity rejected
        let nan_cmd = PlayerInputCmd { move_right: f32::NAN, ..cmd };
        assert_eq!(
            PlayerInputCmd::try_from_bytes(&nan_cmd.to_bytes(), &cfg),
            Err(DecodeError::NonFiniteFloat)
        );
        let inf_cmd = PlayerInputCmd { yaw: f32::INFINITY, ..cmd };
        assert_eq!(
            PlayerInputCmd::try_from_bytes(&inf_cmd.to_bytes(), &cfg),
            Err(DecodeError::NonFiniteFloat)
        );

        // Out-of-range axes clamped, extreme finite yaw wrapped, unknown button bits masked
        let mut raw = PlayerInputCmd {
            move_right: 3.0,
            move_forward: -2.5,
            yaw: 3e38,
            pitch: 4.0,
            weapon_switch_slot: Some(1),
            ..cmd
        }
        .to_bytes();
        raw[24] = 0xFF;
        raw[25] = 0xFF;
        let clamped = PlayerInputCmd::try_from_bytes(&raw, &cfg).unwrap();
        assert_eq!(clamped.move_right, 1.0);
        assert_eq!(clamped.move_forward, -1.0);
        assert!(clamped.yaw.abs() <= PI + 1e-4);
        assert!((clamped.pitch - cfg.max_pitch_rad).abs() < 1e-5);
        assert_eq!(
            clamped.buttons,
            InputButtons::JUMP
                .union(InputButtons::FIRE)
                .union(InputButtons::ADS)
                .union(InputButtons::RELOAD)
                .union(InputButtons::SPRINT)
                .union(InputButtons::ABILITY_PRIMARY)
                .union(InputButtons::WEAPON_SWITCH)
                .union(InputButtons::CROUCH)
                .union(InputButtons::PRONE)
                .union(InputButtons::MELEE)
                .union(InputButtons::DIVE)
                .union(InputButtons::LEAN_LEFT)
                .union(InputButtons::LEAN_RIGHT)
        );
    }

    #[test]
    fn client_prediction_reconciles_position_and_velocity_divergence() {
        let mut buf = ClientPredictionBuffer::new(SimConfig::DEFAULT);
        for t in 1..=6 {
            let cmd = PlayerInputCmd {
                tick: t,
                client_view_tick: 0,
                move_right: 0.0,
                move_forward: 1.0,
                yaw: 0.0,
                pitch: 0.0,
                buttons: InputButtons::NONE,
                subtick_shot: None,
                weapon_switch_slot: None,
            };
            buf.record(cmd, Vec3::new(0.0, 0.0, -(t as f32)), Vec3::new(0.0, 0.0, -9.0));
        }

        // Within thresholds -> InSync
        assert_eq!(
            buf.reconcile(2, Vec3::new(0.0, 0.0, -2.01), Vec3::new(0.0, 0.0, -9.1)),
            ReconcileOutcome::InSync
        );
        assert_eq!(buf.pending_count(), 4);

        // Velocity-only divergence (e.g., jump pad launch) -> CorrectionNeeded
        match buf.reconcile(3, Vec3::new(0.0, 0.0, -3.0), Vec3::new(0.0, 16.0, -9.0)) {
            ReconcileOutcome::CorrectionNeeded { replay_inputs, .. } => {
                assert_eq!(replay_inputs.len(), 3);
                assert_eq!(replay_inputs[0].tick, 4);
                assert_eq!(replay_inputs[2].tick, 6);
            }
            ReconcileOutcome::InSync => panic!("expected velocity divergence correction"),
        }

        // Position divergence -> CorrectionNeeded
        match buf.reconcile(4, Vec3::new(0.0, 0.0, -3.5), Vec3::new(0.0, 0.0, -9.0)) {
            ReconcileOutcome::CorrectionNeeded { replay_inputs, .. } => {
                assert_eq!(replay_inputs.len(), 2);
                assert_eq!(replay_inputs[0].tick, 5);
                assert_eq!(replay_inputs[1].tick, 6);
            }
            ReconcileOutcome::InSync => panic!("expected position divergence correction"),
        }

        // update_frame updates stored prediction so subsequent reconcile at tick 5 is InSync
        buf.update_frame(5, Vec3::new(0.0, 0.0, -4.5), Vec3::new(0.0, 0.0, -9.0));
        assert_eq!(
            buf.reconcile(5, Vec3::new(0.0, 0.0, -4.5), Vec3::new(0.0, 0.0, -9.0)),
            ReconcileOutcome::InSync
        );

        // Missing acked_tick (e.g., server idle tick repeating already-pruned tick 5) triggers correction
        match buf.reconcile(5, Vec3::new(0.0, 0.0, -4.5), Vec3::new(0.0, 0.0, -9.0)) {
            ReconcileOutcome::CorrectionNeeded {
                replay_inputs,
                acked_weapon,
                ..
            } => {
                assert_eq!(replay_inputs.len(), 1);
                assert_eq!(replay_inputs[0].tick, 6);
                assert!(
                    acked_weapon.is_some(),
                    "cached last_acked weapon should survive repeated idle ack on pruned tick"
                );
            }
            ReconcileOutcome::InSync => panic!("expected correction on missing acked tick"),
        }
    }

    #[test]
    fn snapshot_interpolator_lerps_wraps_yaw_and_snaps_respawn() {
        let mut interp = SnapshotInterpolator::new(32);
        assert!(interp.sample(0.0).is_none());

        let mk = |tick: u32, x: f32, yaw: f32, alive: bool, deaths: i32| PlayerSnapshot {
            peer_id: 2,
            server_tick: tick,
            last_processed_input_tick: tick,
            position: Vec3::new(x, 0.0, 0.0),
            velocity: Vec3::ZERO,
            yaw,
            pitch: 0.0,
            is_grounded: true,
            health: if alive { 100 } else { 0 },
            is_alive: alive,
            kills: 0,
            deaths,
            server_input_buffer_depth: 2,
            echoed_client_time_ms: 0,
            weapon: WeaponSnapshotState::default(),
            ability: AbilitySnapshotState::default(),
            stance: StanceSnapshotState::default(),
        };

        interp.push(mk(10, 0.0, 3.0, true, 0));
        interp.push(mk(10, 99.0, 0.0, true, 0)); // duplicate ignored
        interp.push(mk(5, 88.0, 0.0, true, 0)); // out-of-order ignored
        interp.push(mk(20, 10.0, -3.0, true, 0));
        assert_eq!(interp.len(), 2);

        let mid = interp.sample(15.0).unwrap();
        assert!(mid.is_alive);
        assert_eq!(mid.health, 100);
        assert!((mid.position.x - 5.0).abs() < 1e-4);
        assert!((mid.yaw.abs() - PI).abs() < 0.05);

        // Death + respawn across arena snaps cleanly with full 100 HP and without streaking
        interp.push(mk(25, 10.0, 0.0, false, 1));
        interp.push(mk(29, 10.0, 0.0, false, 1));
        interp.push(mk(30, -18.0, 1.0, true, 1));
        let dead = interp.sample(27.0).unwrap();
        assert!(!dead.is_alive && dead.health == 0);
        let respawn = interp.sample(29.5).unwrap();
        assert!(respawn.is_alive && respawn.health == 100);
        assert!((respawn.position.x - (-18.0)).abs() < 1e-4);

        // Also snaps cleanly if all dead snapshots were lost (deaths incremented while both alive)
        interp.push(mk(160, 18.0, 0.0, true, 2));
        let skipped_respawn = interp.sample(90.0).unwrap();
        assert!(skipped_respawn.is_alive && skipped_respawn.health == 100);
        assert!((skipped_respawn.position.x - 18.0).abs() < 1e-4);
    }

    #[test]
    fn lag_comp_rewind_headshot_body_self_dead_occlusion_closest_and_wraparound() {
        let cfg = SimConfig::DEFAULT;
        let mut history = LagCompensationHistory::new(cfg, 24);

        for t in 10..=20u32 {
            history.record_tick(
                t,
                vec![
                    CapsulePose {
                        peer_id: 1,
                        feet_position: Vec3::new(0.0, 0.0, 10.0),
                        radius: cfg.player_radius,
                        height: cfg.player_height,
                        is_alive: true,
                    },
                    CapsulePose {
                        peer_id: 2,
                        feet_position: Vec3::new((t - 10) as f32, 0.0, 0.0),
                        radius: cfg.player_radius,
                        height: cfg.player_height,
                        is_alive: true,
                    },
                    CapsulePose {
                        peer_id: 3,
                        feet_position: Vec3::new(4.0, 0.0, 5.0),
                        radius: cfg.player_radius,
                        height: cfg.player_height,
                        is_alive: false,
                    },
                ],
            );
        }

        let dir = Vec3::new(0.0, 0.0, -1.0);
        let head = history
            .rewind_and_raycast(14, 1, Vec3::new(4.0, 1.55, 10.0), dir, 50.0)
            .unwrap();
        assert_eq!(head.hit_peer_id, 2);
        assert!(head.is_headshot);

        let body = history
            .rewind_and_raycast(14, 1, Vec3::new(4.0, 0.9, 10.0), dir, 50.0)
            .unwrap();
        assert_eq!(body.hit_peer_id, 2);
        assert!(!body.is_headshot);

        assert!(history
            .rewind_and_raycast(20, 1, Vec3::new(0.0, 1.0, 10.0), dir, 50.0)
            .is_none());

        // Ring wraparound + rewind clamping + wall occlusion + closest hit
        history.clear();
        assert!(history.poses_at_tick(20).is_none());
        for t in 1..=100u32 {
            history.record_tick(
                t,
                vec![
                    CapsulePose {
                        peer_id: 2,
                        feet_position: Vec3::new(if t == 1 { 0.0 } else { t as f32 }, 0.0, 0.0),
                        radius: cfg.player_radius,
                        height: cfg.player_height,
                        is_alive: true,
                    },
                    CapsulePose {
                        peer_id: 3,
                        feet_position: Vec3::new(t as f32, 0.0, -5.0),
                        radius: cfg.player_radius,
                        height: cfg.player_height,
                        is_alive: true,
                    },
                ],
            );
        }

        // Tick 1 clamped to 100 - 16 = 84 (target at x=84, not x=0)
        assert!(history
            .rewind_and_raycast(1, 1, Vec3::new(0.0, 1.0, 10.0), dir, 50.0)
            .is_none());

        // Wall at dist 5 occludes target at dist ~9.6
        assert!(history
            .rewind_and_raycast(100, 1, Vec3::new(100.0, 1.0, 10.0), dir, 5.0)
            .is_none());

        // Closest aligned target wins after wraparound
        let closest = history
            .rewind_and_raycast(90, 1, Vec3::new(90.0, 1.0, 10.0), dir, 50.0)
            .unwrap();
        assert_eq!(closest.hit_peer_id, 2);
    }

    #[test]
    fn capsule_intersection_handles_non_unit_and_vertical_rays() {
        // Vertical ray 10 m off-target with non-unit dir must miss (regression against unnormalized sphere math)
        assert!(intersect_ray_vertical_capsule(
            Vec3::new(10.0, 5.0, 0.0),
            Vec3::new(0.0, -100.0, 0.0),
            Vec3::ZERO,
            0.4,
            1.8,
            50.0,
        )
        .is_none());

        // Vertical downward ray directly above top cap with non-unit dir hits at exact Euclidean distance 3.2 m (5.0 - 1.8)
        let dist = intersect_ray_vertical_capsule(
            Vec3::new(0.0, 5.0, 0.0),
            Vec3::new(0.0, -2.0, 0.0),
            Vec3::ZERO,
            0.4,
            1.8,
            50.0,
        )
        .unwrap();
        assert!((dist - 3.2).abs() < 1e-4, "expected 3.2 m, got {dist}");

        // Zero direction returns None safely
        assert!(intersect_ray_vertical_capsule(Vec3::ZERO, Vec3::ZERO, Vec3::ZERO, 0.4, 1.8, 50.0).is_none());
    }

    #[test]
    fn prediction_recent_inputs_returns_oldest_to_newest_window() {
        let mut buf = ClientPredictionBuffer::new(SimConfig::DEFAULT);
        assert!(buf.recent_inputs(4).is_empty());

        let mk = |tick: u32| PlayerInputCmd {
            tick,
            client_view_tick: 0,
            move_right: 0.0,
            move_forward: 1.0,
            yaw: 0.0,
            pitch: 0.0,
            buttons: InputButtons::NONE,
            subtick_shot: None,
            weapon_switch_slot: None,
        };

        // Fewer than max_count recorded -> returns all in oldest-to-newest order
        buf.record(mk(1), Vec3::ZERO, Vec3::ZERO);
        buf.record(mk(2), Vec3::ZERO, Vec3::ZERO);
        let two: Vec<u32> = buf.recent_inputs(4).iter().map(|c| c.tick).collect();
        assert_eq!(two, vec![1, 2]);

        // More than max_count recorded -> returns last 4 in oldest-to-newest order
        for t in 3..=7 {
            buf.record(mk(t), Vec3::ZERO, Vec3::ZERO);
        }
        let four: Vec<u32> = buf.recent_inputs(4).iter().map(|c| c.tick).collect();
        assert_eq!(four, vec![4, 5, 6, 7]);
        assert!(buf.recent_inputs(0).is_empty());
    }

    #[test]
    fn server_input_buffer_recovers_drops_reorders_dedups_and_bounds() {
        let mk = |tick: u32| PlayerInputCmd {
            tick,
            client_view_tick: 0,
            move_right: 0.0,
            move_forward: 1.0,
            yaw: tick as f32 * 0.01,
            pitch: 0.0,
            buttons: InputButtons::NONE,
            subtick_shot: None,
            weapon_switch_slot: None,
        };

        let mut buf = ServerInputBuffer::new(6);
        // Starving before first command doesn't count as starvation
        assert!(buf.pop_next().is_none());
        assert_eq!(buf.starvation_count(), 0);

        // Tick 1 arrives cleanly
        buf.ingest_bundle(100, &[mk(1)]);
        assert_eq!(buf.buffered_len(), 1);
        assert_eq!(buf.last_client_time_ms(), 100);
        assert_eq!(buf.pop_next().unwrap().tick, 1);
        assert_eq!(buf.buffered_len(), 0);

        // Packets for ticks 2, 3, 4 are dropped; packet 5 carries redundant [2, 3, 4, 5]!
        buf.ingest_bundle(160, &[mk(2), mk(3), mk(4), mk(5)]);
        assert_eq!(buf.buffered_len(), 4);
        assert_eq!(buf.last_client_time_ms(), 160);

        // Late reordered packet carrying [1, 2, 3] with older timestamp 130 must not regress timestamp or duplicate
        buf.ingest_bundle(130, &[mk(1), mk(2), mk(3)]);
        assert_eq!(buf.buffered_len(), 4);
        assert_eq!(buf.last_client_time_ms(), 160);

        // Pop 2..=5 in strict ascending tick order with zero starvation
        for expected in 2..=5 {
            assert_eq!(buf.pop_next().unwrap().tick, expected);
        }
        assert_eq!(buf.starvation_count(), 0);

        // Empty pop after consumption increments starvation_count
        assert!(buf.pop_next().is_none());
        assert_eq!(buf.starvation_count(), 1);

        // Far-future spam tick (> last_consumed + 32) is rejected
        buf.ingest_bundle(200, &[mk(100)]);
        assert_eq!(buf.buffered_len(), 0);

        // Overflow (> max_queued = 6) drops oldest and keeps newest 6 ticks (8..=13)
        for t in 6..=13 {
            buf.ingest_bundle(200 + t * 15, &[mk(t)]);
        }
        assert_eq!(buf.buffered_len(), 6);
        let popped: Vec<u32> = std::iter::from_fn(|| buf.pop_next().map(|c| c.tick)).collect();
        assert_eq!(popped, vec![8, 9, 10, 11, 12, 13]);

        // Dropped ticks 6 & 7 cannot be re-inserted by a stale bundle after overflow trim
        buf.ingest_bundle(250, &[mk(6), mk(7)]);
        assert_eq!(buf.buffered_len(), 0);

        // Regression: >500ms (40-tick) uplink blackout while alive must recover cleanly
        for _ in 0..40 {
            assert!(buf.pop_next().is_none());
        }
        // Client tick kept incrementing during the 40-tick blackout (13 -> 53); bundle [51..=54] must be accepted
        buf.ingest_bundle(900, &[mk(51), mk(52), mk(53), mk(54)]);
        assert_eq!(buf.buffered_len(), 4);
        assert_eq!(buf.pop_next().unwrap().tick, 51);
        // Once recovered (starved ticks reset), an immediate +40 jump is rejected again
        buf.ingest_bundle(950, &[mk(95)]);
        assert_eq!(buf.buffered_len(), 3);

        // Death cleanup clears queued inputs while preserving cumulative starvation_count and rejecting pre-death ticks
        let starvations_before_death = buf.starvation_count();
        assert_eq!(starvations_before_death, 42);
        buf.clear_pending();
        assert_eq!(buf.buffered_len(), 0);
        assert_eq!(buf.starvation_count(), starvations_before_death);
        buf.ingest_bundle(960, &[mk(50), mk(51), mk(54)]); // pre-death & discarded queued ticks rejected
        assert_eq!(buf.buffered_len(), 0);
        // ~1 RTT of empty pops immediately after respawn does not falsely inflate starvation_count
        for _ in 0..5 {
            assert!(buf.pop_next().is_none());
        }
        assert_eq!(buf.starvation_count(), starvations_before_death);
        buf.ingest_bundle(970, &[mk(55)]); // post-respawn next tick accepted
        assert_eq!(buf.buffered_len(), 1);
        assert_eq!(buf.pop_next().unwrap().tick, 55);

        // Regression: blackout (30 ticks) -> killed -> 128 dead ticks (client missed death snapshots)
        // must still recover on respawn without permanent lockout or dead-tick starvation inflation
        let starvations_before_blackout = buf.starvation_count();
        for _ in 0..30 {
            assert!(buf.pop_next().is_none());
        }
        assert_eq!(buf.starvation_count(), starvations_before_blackout + 30);
        buf.clear_pending();
        for _ in 0..128 {
            buf.advance_dead_tick();
        }
        assert_eq!(buf.starvation_count(), starvations_before_blackout + 30);
        // Client kept ticking across blackout + 128 dead ticks (55 + 160 = 215)
        buf.ingest_bundle(4000, &[mk(213), mk(214), mk(215)]);
        assert_eq!(buf.buffered_len(), 3);
        assert_eq!(buf.pop_next().unwrap().tick, 213);
        // Anti-spam +32 ceiling immediately re-arms once recovered
        buf.ingest_bundle(4050, &[mk(260)]);
        assert_eq!(buf.buffered_len(), 2);
    }

    #[test]
    fn clock_sync_adapts_time_scale_and_interp_delay() {
        let cfg = SimConfig::DEFAULT;
        let mut clock = ClockSyncController::new(cfg);

        // Steady LAN: 16ms cadence, 20ms RTT, buffer depth = 2 (inside deadband) -> time_scale == 1.0
        for i in 1..=20u32 {
            let now = i * 16;
            clock.on_snapshot(now, i, now.saturating_sub(20), 2, true);
        }
        assert!((clock.rtt_ms() - 20.0).abs() < 2.0, "rtt={}", clock.rtt_ms());
        assert_eq!(clock.target_buffer_ticks(), 2);
        assert!((clock.desired_time_scale() - 1.0).abs() < 1e-6);
        assert!(
            clock.interp_delay_ticks() < 4.0 && clock.interp_delay_ticks() >= cfg.min_interp_delay_ticks,
            "expected low LAN interp delay, got {}",
            clock.interp_delay_ticks()
        );

        // Starved server buffer (depth = 0) -> client speeds up (1.0 < scale <= 1.04)
        for i in 21..=35u32 {
            let now = i * 16;
            clock.on_snapshot(now, i, now - 20, 0, true);
        }
        assert!(
            clock.desired_time_scale() > 1.01 && clock.desired_time_scale() <= 1.0 + cfg.clock_sync_max_scale_delta + 1e-9,
            "expected speedup on starvation, got {}",
            clock.desired_time_scale()
        );

        // Dead client immediately resets time_scale to 1.0 so silence doesn't cause speedup
        clock.on_snapshot(36 * 16, 36, 36 * 16 - 20, 0, false);
        assert_eq!(clock.desired_time_scale(), 1.0);

        // Bloated server buffer (depth = 8) -> client slows down (0.96 <= scale < 1.0)
        for i in 37..=55u32 {
            let now = i * 16;
            clock.on_snapshot(now, i, now - 20, 8, true);
        }
        assert!(
            clock.desired_time_scale() < 0.99 && clock.desired_time_scale() >= 1.0 - cfg.clock_sync_max_scale_delta - 1e-9,
            "expected slowdown on bloat, got {}",
            clock.desired_time_scale()
        );

        // Stale echoed timestamp must not perturb RTT
        let rtt_before = clock.rtt_ms();
        clock.on_snapshot(56 * 16 + 500, 56, 55 * 16 - 20, 2, true);
        assert!((clock.rtt_ms() - rtt_before).abs() < 1e-6);

        // Heavy snapshot jitter expands dynamic interp delay and target buffer up to bounds
        let mut t = 2000u32;
        for i in 57..=90u32 {
            let jitter_step = if i % 2 == 0 { 45 } else { 2 };
            t += jitter_step;
            let rtt_sample = if i % 2 == 0 { 110 } else { 60 };
            clock.on_snapshot(t, i, t - rtt_sample, 3, true);
        }
        assert!(clock.target_buffer_ticks() > 2 && clock.target_buffer_ticks() <= cfg.max_input_buffer_ticks);
        assert!(
            clock.interp_delay_ticks() > 4.0 && clock.interp_delay_ticks() <= cfg.max_interp_delay_ticks,
            "expected expanded interp delay under jitter, got {}",
            clock.interp_delay_ticks()
        );
    }

    #[test]
    fn net_telemetry_tracks_loss_bandwidth_and_mispredictions() {
        let mut clock = ClockSyncController::new(SimConfig::DEFAULT);
        clock.on_snapshot(100, 1, 50, 2, true);

        let mut tel = NetTelemetry::new();
        // Record 10 ticks where 2 are missing (ticks 1,2,4,5,6,8,9,10 -> 8 received, 2 lost = 20%)
        for tick in [1u32, 2, 4, 5, 6, 8, 9, 10] {
            tel.record_snapshot_tick(tick);
        }
        tel.record_tx(100, 1024);
        tel.record_tx(500, 1024);
        tel.record_rx(500, 2048);
        tel.record_misprediction();
        tel.record_misprediction();

        let stats = tel.snapshot_stats(600, &clock);
        assert!((stats.loss_pct - 20.0).abs() < 1.0, "loss_pct={}", stats.loss_pct);
        assert!((stats.tx_kbps - 2.0).abs() < 0.05, "tx_kbps={}", stats.tx_kbps);
        assert!((stats.rx_kbps - 2.0).abs() < 0.05, "rx_kbps={}", stats.rx_kbps);
        assert_eq!(stats.mispredictions_total, 2);
        assert!((stats.rtt_ms - 50.0).abs() < 1.0);

        // After > 1 second without traffic, rolling bandwidth decays to 0
        let quiet = tel.snapshot_stats(2000, &clock);
        assert_eq!(quiet.tx_kbps, 0.0);
        assert_eq!(quiet.rx_kbps, 0.0);
    }

    #[test]
    fn packet_delay_queue_simulates_delay_jitter_reordering_and_deterministic_loss() {
        // Disabled config delivers immediately on the same timestamp
        let mut off = PacketDelayQueue::new(NetSimConfig::DISABLED);
        off.enqueue(100, 7u32);
        assert_eq!(off.drain_ready(100), vec![7]);
        assert_eq!(off.dropped_count(), 0);

        // Fixed 80 ms RTT (= 40 ms one-way) releases only at now >= send + 40
        let fixed_cfg = NetSimConfig::sanitized(80.0, 0.0, 0.0, 42);
        let mut fixed = PacketDelayQueue::new(fixed_cfg);
        fixed.enqueue(100, 1u32);
        fixed.enqueue(110, 2u32);
        assert!(fixed.drain_ready(139).is_empty());
        assert_eq!(fixed.drain_ready(140), vec![1]);
        assert_eq!(fixed.drain_ready(150), vec![2]);
        assert_eq!(fixed.pending_len(), 0);

        // Deterministic seed produces identical delivery & drop pattern across two queues
        let harsh = NetSimConfig::sanitized(80.0, 25.0, 0.25, 1337);
        let mut q1 = PacketDelayQueue::new(harsh);
        let mut q2 = PacketDelayQueue::new(harsh);
        for i in 0..80u32 {
            let t = u64::from(i) * 10;
            q1.enqueue(t, i);
            q2.enqueue(t, i);
        }
        let mut out1 = Vec::new();
        let mut out2 = Vec::new();
        for t in (0..=1200u64).step_by(5) {
            out1.extend(q1.drain_ready(t));
            out2.extend(q2.drain_ready(t));
        }
        assert_eq!(out1, out2);
        assert_eq!(q1.dropped_count(), q2.dropped_count());
        assert!(q1.dropped_count() > 5 && q1.dropped_count() < 40, "dropped={}", q1.dropped_count());

        // Jitter > send interval with 0% loss delivers every packet and can reorder arrivals
        let jitter_only = NetSimConfig::sanitized(60.0, 30.0, 0.0, 99);
        let mut jq = PacketDelayQueue::new(jitter_only);
        for i in 0..50u32 {
            jq.enqueue(u64::from(i) * 5, i);
        }
        let mut delivered = Vec::new();
        for t in (0..=600u64).step_by(2) {
            delivered.extend(jq.drain_ready(t));
        }
        assert_eq!(delivered.len(), 50);
        assert_eq!(jq.dropped_count(), 0);
        assert!(delivered.windows(2).any(|w| w[0] > w[1]), "expected jitter reordering");

        // clear() drops pending packets
        jq.enqueue(700, 999);
        assert_eq!(jq.pending_len(), 1);
        jq.clear();
        assert_eq!(jq.pending_len(), 0);
    }

    #[test]
    fn net_sim_cli_arg_parsing_validates_and_warns_on_bad_values() {
        let (cfg, warnings) = NetSimConfig::from_cli_args([
            "--server",
            "--net-lag-ms=80",
            "--net-jitter-ms=15",
            "--net-loss=0.05",
            "--net-seed=42",
        ]);
        assert!(warnings.is_empty(), "warnings={warnings:?}");
        assert_eq!(cfg.rtt_ms, 80.0);
        assert_eq!(cfg.jitter_ms, 15.0);
        assert!((cfg.loss_rate - 0.05).abs() < 1e-6);
        assert_eq!(cfg.seed, 42);

        // Invalid / out-of-range args emit warnings and keep safe defaults
        let (bad, bad_warnings) = NetSimConfig::from_cli_args([
            "--net-lag-ms=-10",
            "--net-jitter-ms=abc",
            "--net-loss=0.9",
            "--net-seed=0",
        ]);
        assert_eq!(bad_warnings.len(), 4);
        assert!(bad.is_disabled());
        assert_eq!(bad.seed, 1);
    }

    #[test]
    fn clock_sync_fractional_accumulator_paces_client_steps() {
        let mut clock = ClockSyncController::new(SimConfig::DEFAULT);

        // Neutral 1.0x -> exact 1 step per frame
        let neutral: Vec<u32> = (0..50).map(|_| clock.advance_client_steps()).collect();
        assert!(neutral.iter().all(|&s| s == 1));

        // Drive into starvation speedup (~1.04x) -> > 100 steps over 100 frames, all in 1..=2
        for i in 1..=20u32 {
            clock.on_snapshot(i * 16, i, i * 16, 0, true);
        }
        assert!(clock.desired_time_scale() > 1.02);
        let fast: Vec<u32> = (0..100).map(|_| clock.advance_client_steps()).collect();
        assert!(fast.iter().all(|&s| (1..=2).contains(&s)));
        let fast_total: u32 = fast.iter().sum();
        assert!(
            (102..=104).contains(&fast_total),
            "expected 102..=104 steps over 100 frames, got {fast_total}"
        );

        // Drive into bloat slowdown (~0.96x) -> < 100 steps over 100 frames, all in 0..=1
        for i in 21..=50u32 {
            clock.on_snapshot(i * 16, i, i * 16, 8, true);
        }
        assert!(clock.desired_time_scale() < 0.98);
        let slow: Vec<u32> = (0..100).map(|_| clock.advance_client_steps()).collect();
        assert!(slow.iter().all(|&s| s <= 1));
        let slow_total: u32 = slow.iter().sum();
        assert!(
            (96..=98).contains(&slow_total),
            "expected 96..=98 steps over 100 frames, got {slow_total}"
        );
    }

    #[test]
    fn protocol_codec_round_trip_and_boundary_validation() {
        let cfg = SimConfig::DEFAULT;

        // ClientMessage::Hello roundtrip
        let hello = ClientMessage::Hello {
            protocol_version: PROTOCOL_VERSION,
            sim_tick_rate: 64,
            weapon_content_hash: WeaponRegistry::builtin_default().content_hash(),
            player_name: "Alice".to_string(),
            join_ticket: String::new(),
        };
        let hello_bytes = ProtocolCodec::encode_client(&hello);
        assert_eq!(
            ProtocolCodec::try_decode_client(&hello_bytes, &cfg).unwrap(),
            hello
        );

        // ClientMessage::Input roundtrip (mixed non-firing 25B + firing 35B sub-tick cmds)
        let cmds = vec![
            PlayerInputCmd {
                tick: 20,
                client_view_tick: 15,
                move_right: -1.0,
                move_forward: 0.5,
                yaw: 0.8,
                pitch: -0.2,
                buttons: InputButtons::JUMP,
                subtick_shot: None,
                weapon_switch_slot: None,
            },
            PlayerInputCmd {
                tick: 21,
                client_view_tick: 16,
                move_right: 0.0,
                move_forward: 1.0,
                yaw: 0.9,
                pitch: -0.1,
                buttons: InputButtons::FIRE,
                subtick_shot: Some(SubTickShot {
                    fire_frac: 96,
                    view_frac: 192,
                    aim_yaw: 0.42,
                    aim_pitch: -0.05,
                }),
                weapon_switch_slot: None,
            },
        ];
        let input_msg = ClientMessage::Input {
            client_send_time_ms: 12_345,
            acked_server_tick: 88,
            commands: cmds,
        };
        let input_bytes = ProtocolCodec::encode_client(&input_msg);
        assert_eq!(input_bytes.len(), 10 + PlayerInputCmd::BASE_WIRE_SIZE + PlayerInputCmd::FIRE_WIRE_SIZE);
        assert_eq!(
            ProtocolCodec::try_decode_client(&input_bytes, &cfg).unwrap(),
            input_msg
        );

        // All ServerMessage variants roundtrip
        let server_msgs = vec![
            ServerMessage::Welcome {
                accepted: true,
                protocol_version: PROTOCOL_VERSION,
                assigned_peer_id: 42,
                server_tick: 99,
                map_id: DEFAULT_MAP_ID.to_string(),
                reason: String::new(),
                roster: vec![(1, "Host".to_string()), (42, "Alice".to_string())],
                movement: Box::new(MovementConfig::tactical()),
            },
            ServerMessage::Welcome {
                accepted: false,
                protocol_version: PROTOCOL_VERSION,
                assigned_peer_id: 0,
                server_tick: 0,
                map_id: String::new(),
                reason: "Protocol version mismatch".to_string(),
                roster: vec![],
                movement: Box::new(MovementConfig::default()),
            },
            ServerMessage::Kick {
                reason: "Rate limit exceeded".to_string(),
            },
            ServerMessage::Snapshot(vec![1, 2, 3, 4, 5]),
            ServerMessage::PlayerJoined {
                peer_id: 7,
                name: "Bob".to_string(),
            },
            ServerMessage::PlayerLeft { peer_id: 7 },
            ServerMessage::ShotFx {
                shooter_peer_id: 7,
                weapon_id: WeaponId::ASSAULT_RIFLE,
                start: Vec3::new(1.0, 2.0, 3.0),
                end: Vec3::new(10.0, 2.5, -8.0),
                hit_player: true,
            },
            ServerMessage::Killfeed {
                message: "Alice fragged Bob [HEADSHOT]".to_string(),
            },
            ServerMessage::HitConfirm {
                is_headshot: true,
                is_kill: false,
                damage: 48,
            },
            ServerMessage::DamageTaken {
                attacker_pos: Vec3::new(-4.0, 1.8, 12.0),
                damage: 34,
                is_headshot: false,
            },
        ];
        for msg in server_msgs {
            let enc = ProtocolCodec::encode_server(&msg);
            assert_eq!(ProtocolCodec::try_decode_server(&enc).unwrap(), msg);
        }

        // Reject unknown tags, empty, oversized (>4096 B), invalid UTF-8, NaN ShotFx
        assert_eq!(
            ProtocolCodec::try_decode_client(&[0xFF], &cfg),
            Err(DecodeError::UnknownMessageTag(0xFF))
        );
        assert_eq!(
            ProtocolCodec::try_decode_server(&[0xEE]),
            Err(DecodeError::UnknownMessageTag(0xEE))
        );
        assert_eq!(
            ProtocolCodec::try_decode_client(&vec![0u8; MAX_PACKET_BYTES + 1], &cfg),
            Err(DecodeError::PacketTooLarge {
                max: MAX_PACKET_BYTES,
                actual: MAX_PACKET_BYTES + 1
            })
        );
        let bad_utf8 = vec![0x82, 2, 0, 0xFF, 0xFE];
        assert_eq!(
            ProtocolCodec::try_decode_server(&bad_utf8),
            Err(DecodeError::InvalidUtf8)
        );
        let nan_shot = ProtocolCodec::encode_server(&ServerMessage::ShotFx {
            shooter_peer_id: 2,
            weapon_id: WeaponId::PISTOL,
            start: Vec3::new(f32::NAN, 0.0, 0.0),
            end: Vec3::ZERO,
            hit_player: false,
        });
        assert_eq!(
            ProtocolCodec::try_decode_server(&nan_shot),
            Err(DecodeError::NonFiniteFloat)
        );
    }

    #[test]
    fn player_name_sanitization_and_cli_parsing() {
        assert_eq!(sanitize_player_name("  Alice  ", 42), "Alice");
        assert_eq!(sanitize_player_name("   \n\t ", 123456), "Player_3456");
        assert_eq!(sanitize_player_name("A\x00l\x1Fi\nce", 1), "Alice");
        // Multi-byte UTF-8 safely truncated at <= 16 chars
        let long_utf8 = "éééééééééééééééééééé";
        let sanitized = sanitize_player_name(long_utf8, 1);
        assert_eq!(sanitized.chars().count(), MAX_PLAYER_NAME_CHARS);

        assert_eq!(
            parse_player_name_cli_arg(["--port=7777", "--name=  Bob  "]),
            Some("Bob".to_string())
        );
        assert_eq!(parse_player_name_cli_arg(["--name=   "]), None);
        assert_eq!(parse_player_name_cli_arg(["--server"]), None);
    }

    #[test]
    fn delta_snapshot_quantization_compression_removals_and_baseline_fallback() {
        let cfg = SimConfig::DEFAULT;
        let mut server_hist = SnapshotHistory::new(8);
        let mut client_hist = SnapshotHistory::new(8);

        let p1 = PlayerSnapshot {
            peer_id: 1,
            server_tick: 10,
            last_processed_input_tick: 9,
            position: Vec3::new(-18.123, 4.402, 12.789),
            velocity: Vec3::new(3.45, -1.23, -8.76),
            yaw: 1.234,
            pitch: -0.456,
            is_grounded: true,
            health: 100,
            is_alive: true,
            kills: 2,
            deaths: 1,
            server_input_buffer_depth: 2,
            echoed_client_time_ms: 5000,
            weapon: WeaponSnapshotState::default(),
            ability: AbilitySnapshotState::default(),
            stance: StanceSnapshotState::default(),
        };
        let p2 = PlayerSnapshot {
            peer_id: 2,
            server_tick: 10,
            last_processed_input_tick: 8,
            position: Vec3::new(15.5, 0.0, -14.25),
            velocity: Vec3::ZERO,
            yaw: -2.5,
            pitch: 0.1,
            is_grounded: true,
            health: 100,
            is_alive: true,
            kills: 0,
            deaths: 1,
            server_input_buffer_depth: 2,
            echoed_client_time_ms: 4990,
            weapon: WeaponSnapshotState::default(),
            ability: AbilitySnapshotState::default(),
            stance: StanceSnapshotState::default(),
        };

        // Tick 10: full baseline (acked = 0)
        server_hist.record_server_snapshot(10, &[p1, p2]);
        let full_bytes = server_hist.encode_for_peer(10, 0);
        let decoded_full = client_hist.decode_and_apply(&full_bytes).unwrap().unwrap();
        assert_eq!(decoded_full.server_tick, 10);
        assert_eq!(decoded_full.players.len(), 2);

        // Quantization accuracy must stay far below reconciliation thresholds
        let dp1 = decoded_full.players.iter().find(|p| p.peer_id == 1).unwrap();
        assert!(dp1.position.distance(p1.position) < 0.005, "pos err={}", dp1.position.distance(p1.position));
        assert!(dp1.velocity.distance(p1.velocity) < 0.015, "vel err={}", dp1.velocity.distance(p1.velocity));
        assert!(dp1.position.distance(p1.position) < cfg.reconcile_error_threshold * 0.1);
        assert!(dp1.velocity.distance(p1.velocity) < cfg.reconcile_velocity_threshold * 0.1);
        assert!((dp1.yaw - p1.yaw).abs() < 0.001);
        assert!((dp1.pitch - p1.pitch).abs() < 0.001);
        assert_eq!(dp1.health, 100);
        assert_eq!(dp1.kills, 2);
        assert_eq!(dp1.deaths, 1);
        assert_eq!(dp1.echoed_client_time_ms, 5000);

        // Tick 11: p2 completely unchanged, p1 only moved position + updated echoed_time -> much smaller delta
        let p1_t11 = PlayerSnapshot {
            server_tick: 11,
            last_processed_input_tick: 10,
            position: Vec3::new(-18.0, 4.402, 12.6),
            echoed_client_time_ms: 5016,
            ..p1
        };
        let p2_t11 = PlayerSnapshot {
            server_tick: 11,
            ..p2
        };
        server_hist.record_server_snapshot(11, &[p1_t11, p2_t11]);
        let delta_bytes = server_hist.encode_for_peer(11, 10);
        assert!(
            delta_bytes.len() < full_bytes.len() / 2,
            "expected delta ({}) < half of full ({})",
            delta_bytes.len(),
            full_bytes.len()
        );
        let decoded_delta = client_hist.decode_and_apply(&delta_bytes).unwrap().unwrap();
        assert_eq!(decoded_delta.server_tick, 11);
        assert_eq!(decoded_delta.players.len(), 2);
        let dp2_t11 = decoded_delta.players.iter().find(|p| p.peer_id == 2).unwrap();
        assert_eq!(dp2_t11.server_tick, 11);
        assert!(dp2_t11.position.distance(p2.position) < 0.005);

        // Tick 12: completely idle tick (both peers unchanged) -> minimal header-only delta
        let p1_t12 = PlayerSnapshot { server_tick: 12, ..p1_t11 };
        let p2_t12 = PlayerSnapshot { server_tick: 12, ..p2_t11 };
        server_hist.record_server_snapshot(12, &[p1_t12, p2_t12]);
        let idle_delta = server_hist.encode_for_peer(12, 11);
        assert!(idle_delta.len() <= 16, "expected tiny idle delta, got {} B", idle_delta.len());
        let decoded_idle = client_hist.decode_and_apply(&idle_delta).unwrap().unwrap();
        assert_eq!(decoded_idle.players.len(), 2);

        // Tick 13: p2 disconnects, p3 joins -> delta removes p2 and adds p3 with full fields
        let p3 = PlayerSnapshot {
            peer_id: 3,
            server_tick: 13,
            last_processed_input_tick: 1,
            position: Vec3::new(0.0, 4.4, 0.0),
            velocity: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            is_grounded: true,
            health: 100,
            is_alive: true,
            kills: 0,
            deaths: 0,
            server_input_buffer_depth: 1,
            echoed_client_time_ms: 100,
            weapon: WeaponSnapshotState::default(),
            ability: AbilitySnapshotState::default(),
            stance: StanceSnapshotState::default(),
        };
        let p1_t13 = PlayerSnapshot { server_tick: 13, ..p1_t12 };
        server_hist.record_server_snapshot(13, &[p1_t13, p3]);
        let churn_delta = server_hist.encode_for_peer(13, 12);
        let decoded_churn = client_hist.decode_and_apply(&churn_delta).unwrap().unwrap();
        assert_eq!(decoded_churn.players.len(), 2);
        assert!(decoded_churn.players.iter().all(|p| p.peer_id != 2));
        assert!(decoded_churn.players.iter().any(|p| p.peer_id == 3 && p.health == 100));

        // Client missing baseline_tick (e.g., fresh client receives delta for tick 12) returns Ok(None)
        let mut fresh_client = SnapshotHistory::new(8);
        assert!(fresh_client.decode_and_apply(&churn_delta).unwrap().is_none());

        // Expired client ACK (tick 10 evicted after 10 more ticks) automatically falls back to full baseline
        for t in 14..=24u32 {
            let snap = PlayerSnapshot { server_tick: t, ..p1_t13 };
            server_hist.record_server_snapshot(t, &[snap]);
        }
        let fallback_bytes = server_hist.encode_for_peer(24, 10);
        let decoded_fallback = fresh_client.decode_and_apply(&fallback_bytes).unwrap().unwrap();
        assert_eq!(decoded_fallback.server_tick, 24);
        assert_eq!(decoded_fallback.players.len(), 1);
    }

    #[test]
    fn peer_guard_handshake_rate_limit_speedhack_and_strike_kick() {
        let cfg = PeerGuardConfig::DEFAULT;

        // 1. Handshake timeout at > 5000 ms
        let pending = PeerGuard::new(1000, cfg);
        assert!(!pending.is_authenticated());
        assert!(pending.check_handshake_timeout(5999).is_none());
        assert!(pending.check_handshake_timeout(6001).is_some());

        // 2. Version, tick-rate, and max-players rejections
        let h = WeaponRegistry::builtin_default().content_hash();
        let mut g = PeerGuard::new(1000, cfg);
        assert!(matches!(
            g.handle_hello(2, PROTOCOL_VERSION + 1, 64, h, "Alice", "", 0, 16, 64, h, None),
            HandshakeResult::Rejected { reason } if reason.contains("version")
        ));
        assert!(matches!(
            g.handle_hello(2, PROTOCOL_VERSION, 30, h, "Alice", "", 0, 16, 64, h, None),
            HandshakeResult::Rejected { reason } if reason.contains("tick rate")
        ));
        assert!(matches!(
            g.handle_hello(2, PROTOCOL_VERSION, 64, h, "Alice", "", 16, 16, 64, h, None),
            HandshakeResult::Rejected { reason } if reason.contains("full")
        ));

        // 3. Valid handshake accepts sanitized name and rejects duplicate Hello
        assert_eq!(
            g.handle_hello(2, PROTOCOL_VERSION, 64, h, "  Alice  ", "", 1, 16, 64, h, None),
            HandshakeResult::Accepted {
                display_name: "Alice".to_string(),
                account_id: None,
                team_hint: None,
                is_guest: false,
            }
        );
        assert!(g.is_authenticated());
        assert_eq!(g.display_name(), Some("Alice"));
        assert!(g.check_handshake_timeout(99_999).is_none());
        assert_eq!(
            g.handle_hello(2, PROTOCOL_VERSION, 64, h, "Evil", "", 1, 16, 64, h, None),
            HandshakeResult::ProtocolViolation
        );

        // 4. Legitimate 64 Hz + 1.04x clock sync passes both packet rate and speedhack budget
        let mut leg = PeerGuard::new(0, cfg);
        assert!(matches!(
            leg.handle_hello(3, PROTOCOL_VERSION, 64, h, "Bob", "", 1, 16, 64, h, None),
            HandshakeResult::Accepted { .. }
        ));
        for i in 0..200u64 {
            // 1.04x rate = 1 packet & 1 new tick every ~15.0 ms (~66.6/s)
            let t = i * 15;
            assert_eq!(leg.allow_packet(t), GuardVerdict::Allow);
            assert_eq!(leg.allow_input_ticks(t, 1), GuardVerdict::Allow);
        }
        assert_eq!(leg.strike_count(3000), 0);

        // 5. Packet flood (> burst 24 in 0 ms) hits Drop then Kick at 20 strikes
        let mut flooder = PeerGuard::new(0, cfg);
        let mut drops = 0usize;
        let mut kicked = false;
        for _ in 0..60 {
            match flooder.allow_packet(100) {
                GuardVerdict::Allow => {}
                GuardVerdict::Drop => drops += 1,
                GuardVerdict::Kick { .. } => {
                    kicked = true;
                    break;
                }
            }
        }
        assert!(drops > 0 && kicked, "expected flood drops then kick (drops={drops})");

        // 6. Sustained 1.5x speedhack (96 ticks/s = 1 tick every ~10 ms) triggers SpeedhackLimit
        let mut speeder = PeerGuard::new(0, cfg);
        let mut speed_drops = 0usize;
        for i in 0..150u64 {
            let t = i * 10; // 100 packets/s (< 110 pkt/s limit), 100 ticks/s (> 69.12 speedhack limit!)
            assert_eq!(speeder.allow_packet(t), GuardVerdict::Allow);
            if speeder.allow_input_ticks(t, 1) != GuardVerdict::Allow {
                speed_drops += 1;
            }
        }
        assert!(speed_drops > 5, "expected speedhack drops, got {speed_drops}");

        // 7. Strikes older than 10_000 ms expire cleanly without kicking
        let mut expiring = PeerGuard::new(0, cfg);
        for i in 0..15u64 {
            assert_eq!(
                expiring.record_violation(i * 100, "malformed"),
                GuardVerdict::Drop
            );
        }
        assert_eq!(expiring.strike_count(1500), 15);
        // After 10 s window passes, old strikes expire
        assert_eq!(expiring.strike_count(15_000), 0);
        assert_eq!(
            expiring.record_violation(15_000, "malformed"),
            GuardVerdict::Drop
        );
    }

    #[test]
    fn server_input_buffer_count_new_ticks_dedups_arbitrary_slice_lengths() {
        let mut buf = ServerInputBuffer::new(ServerInputBuffer::DEFAULT_MAX_QUEUED);
        let mk = |tick: u32| PlayerInputCmd {
            tick,
            client_view_tick: 0,
            move_right: 0.0,
            move_forward: 0.0,
            yaw: 0.0,
            pitch: 0.0,
            buttons: InputButtons::NONE,
            subtick_shot: None,
            weapon_switch_slot: None,
        };
        buf.ingest_bundle(100, &[mk(1), mk(2)]);
        assert_eq!(buf.pop_next().unwrap().tick, 1);

        // Tick 1 is already consumed, tick 2 is already queued, ticks 3..=7 include duplicates
        // beyond index 4, and tick 100 exceeds MAX_FUTURE_TICK_JUMP.
        let batch = [
            mk(1),
            mk(2),
            mk(3),
            mk(4),
            mk(5),
            mk(6),
            mk(7),
            mk(6),
            mk(7),
            mk(100),
        ];
        assert_eq!(buf.count_new_ticks(&batch), 5);
    }

    #[test]
    fn protocol_and_delta_reject_negative_boundaries_and_clean_blank_names() {
        let cfg = SimConfig::DEFAULT;

        // Blank name stays empty under clean_player_name so server assigns Player_<peer_id>
        assert_eq!(clean_player_name(" \t\n "), "");
        assert_eq!(sanitize_player_name(&clean_player_name("   "), 42), "Player_42");

        // Empty, truncated, and trailing bytes rejected for client & server codecs
        assert!(matches!(
            ProtocolCodec::try_decode_client(&[], &cfg),
            Err(DecodeError::InvalidLength { .. })
        ));
        assert!(matches!(
            ProtocolCodec::try_decode_server(&[]),
            Err(DecodeError::InvalidLength { .. })
        ));

        let mut hello_with_trailing = ProtocolCodec::encode_client(&ClientMessage::Hello {
            protocol_version: PROTOCOL_VERSION,
            sim_tick_rate: 64,
            weapon_content_hash: 0,
            player_name: "Alice".to_string(),
            join_ticket: String::new(),
        });
        hello_with_trailing.push(0x00);
        assert!(matches!(
            ProtocolCodec::try_decode_client(&hello_with_trailing, &cfg),
            Err(DecodeError::InvalidLength { .. })
        ));

        // ClientMessage::Input with count = 0 and count = 5 rejected
        let mut zero_cmds = vec![2u8]; // TAG_CLIENT_INPUT
        zero_cmds.extend_from_slice(&100u32.to_le_bytes());
        zero_cmds.extend_from_slice(&10u32.to_le_bytes());
        zero_cmds.push(0u8);
        assert_eq!(
            ProtocolCodec::try_decode_client(&zero_cmds, &cfg),
            Err(DecodeError::InvalidCommandCount { count: 0 })
        );
        let mut five_cmds = zero_cmds.clone();
        *five_cmds.last_mut().unwrap() = 5u8;
        assert_eq!(
            ProtocolCodec::try_decode_client(&five_cmds, &cfg),
            Err(DecodeError::InvalidCommandCount { count: 5 })
        );

        // Invalid UTF-8 and oversized string length rejected
        let mut bad_utf8 = vec![1u8]; // TAG_CLIENT_HELLO
        bad_utf8.extend_from_slice(&PROTOCOL_VERSION.to_le_bytes());
        bad_utf8.extend_from_slice(&64u16.to_le_bytes());
        bad_utf8.extend_from_slice(&0u64.to_le_bytes());
        bad_utf8.extend_from_slice(&2u16.to_le_bytes());
        bad_utf8.extend_from_slice(&[0xFF, 0xFE]);
        assert_eq!(
            ProtocolCodec::try_decode_client(&bad_utf8, &cfg),
            Err(DecodeError::InvalidUtf8)
        );

        let mut too_long = vec![1u8];
        too_long.extend_from_slice(&PROTOCOL_VERSION.to_le_bytes());
        too_long.extend_from_slice(&64u16.to_le_bytes());
        too_long.extend_from_slice(&0u64.to_le_bytes());
        too_long.extend_from_slice(&500u16.to_le_bytes());
        assert!(matches!(
            ProtocolCodec::try_decode_client(&too_long, &cfg),
            Err(DecodeError::StringTooLong { actual: 500, .. })
        ));

        // SnapshotHistory rejects empty, invalid reserved masks, partial mask for new peer, and trailing bytes
        let mut hist = SnapshotHistory::new(8);
        assert!(matches!(
            hist.decode_and_apply(&[]),
            Err(DecodeError::InvalidLength { .. })
        ));

        // Full baseline (baseline_tick = 0) with 1 player and invalid reserved mask bit (0x8000)
        let mut bad_mask = Vec::new();
        bad_mask.extend_from_slice(&1u32.to_le_bytes()); // server_tick
        bad_mask.extend_from_slice(&0u32.to_le_bytes()); // baseline_tick = 0
        bad_mask.push(0u8); // removed_count
        bad_mask.extend_from_slice(&1u16.to_le_bytes()); // changed_count
        bad_mask.extend_from_slice(&1i64.to_le_bytes()); // peer_id
        bad_mask.extend_from_slice(&0x8000u16.to_le_bytes()); // invalid reserved bit
        assert!(matches!(
            hist.decode_and_apply(&bad_mask),
            Err(DecodeError::InvalidLength { .. })
        ));

        // New peer with partial mask (missing fields) rejected
        let mut partial_new = Vec::new();
        partial_new.extend_from_slice(&1u32.to_le_bytes());
        partial_new.extend_from_slice(&0u32.to_le_bytes());
        partial_new.push(0u8);
        partial_new.extend_from_slice(&1u16.to_le_bytes());
        partial_new.extend_from_slice(&1i64.to_le_bytes());
        partial_new.extend_from_slice(&0x0001u16.to_le_bytes());
        assert!(matches!(
            hist.decode_and_apply(&partial_new),
            Err(DecodeError::InvalidLength { .. })
        ));

        // Valid empty full snapshot + extra trailing byte -> InvalidLength
        let mut trailing_snap = Vec::new();
        trailing_snap.extend_from_slice(&1u32.to_le_bytes());
        trailing_snap.extend_from_slice(&0u32.to_le_bytes());
        trailing_snap.push(0u8);
        trailing_snap.extend_from_slice(&0u16.to_le_bytes());
        trailing_snap.push(0xAA);
        assert!(matches!(
            hist.decode_and_apply(&trailing_snap),
            Err(DecodeError::InvalidLength { .. })
        ));
    }

    #[test]
    fn subtick_shot_wire_encoding_and_validation() {
        let cfg = SimConfig::DEFAULT;
        assert_eq!(PROTOCOL_VERSION, 12);

        // Quantization bounds: negative/NaN/Inf -> 0, >= 1.0 -> 255, exact midpoint 0.5 -> 128
        assert_eq!(SubTickShot::quantize_frac(-0.5), 0);
        assert_eq!(SubTickShot::quantize_frac(f64::NAN), 0);
        assert_eq!(SubTickShot::quantize_frac(f64::INFINITY), 0);
        assert_eq!(SubTickShot::quantize_frac(0.0), 0);
        assert_eq!(SubTickShot::quantize_frac(0.5), 128);
        assert_eq!(SubTickShot::quantize_frac(0.99999), 255);
        assert_eq!(SubTickShot::quantize_frac(1.5), 255);

        // FIRE with subtick_shot=None defaults trailer cleanly to (0, 0, yaw, pitch)
        let held_fire = PlayerInputCmd {
            tick: 7,
            client_view_tick: 5,
            move_right: 0.0,
            move_forward: 1.0,
            yaw: 0.5,
            pitch: -0.25,
            buttons: InputButtons::FIRE,
            subtick_shot: None,
            weapon_switch_slot: None,
        };
        let bytes = held_fire.to_bytes();
        assert_eq!(bytes.len(), PlayerInputCmd::FIRE_WIRE_SIZE);
        let decoded = PlayerInputCmd::try_from_bytes(&bytes, &cfg).unwrap();
        assert_eq!(
            decoded.subtick_shot,
            Some(SubTickShot {
                fire_frac: 0,
                view_frac: 0,
                aim_yaw: 0.5,
                aim_pitch: -0.25,
            })
        );

        // Truncated sub-tick trailer rejected
        assert!(matches!(
            PlayerInputCmd::try_from_bytes(&bytes[..PlayerInputCmd::BASE_WIRE_SIZE], &cfg),
            Err(DecodeError::InvalidLength { .. })
        ));
        assert!(matches!(
            PlayerInputCmd::try_from_bytes(&bytes[..PlayerInputCmd::FIRE_WIRE_SIZE - 1], &cfg),
            Err(DecodeError::InvalidLength { .. })
        ));

        // Non-finite aim_yaw / aim_pitch rejected
        let nan_aim = PlayerInputCmd {
            subtick_shot: Some(SubTickShot {
                fire_frac: 32,
                view_frac: 64,
                aim_yaw: f32::NAN,
                aim_pitch: 0.0,
            }),
            ..held_fire
        };
        assert_eq!(
            PlayerInputCmd::try_from_bytes(&nan_aim.to_bytes(), &cfg),
            Err(DecodeError::NonFiniteFloat)
        );
        let inf_pitch = PlayerInputCmd {
            subtick_shot: Some(SubTickShot {
                fire_frac: 32,
                view_frac: 64,
                aim_yaw: 0.0,
                aim_pitch: f32::NEG_INFINITY,
            }),
            ..held_fire
        };
        assert_eq!(
            PlayerInputCmd::try_from_bytes(&inf_pitch.to_bytes(), &cfg),
            Err(DecodeError::NonFiniteFloat)
        );

        // Extreme finite aim_yaw wrapped & aim_pitch clamped
        let extreme_aim = PlayerInputCmd {
            subtick_shot: Some(SubTickShot {
                fire_frac: 200,
                view_frac: 100,
                aim_yaw: 10.0 * PI + 0.3,
                aim_pitch: -9.0,
            }),
            ..held_fire
        };
        let clamped = PlayerInputCmd::try_from_bytes(&extreme_aim.to_bytes(), &cfg).unwrap();
        let shot = clamped.subtick_shot.unwrap();
        assert_eq!(shot.fire_frac, 200);
        assert_eq!(shot.view_frac, 100);
        assert!((shot.aim_yaw - 0.3).abs() < 1e-4);
        assert!((shot.aim_pitch + cfg.max_pitch_rad).abs() < 1e-5);
    }

    #[test]
    fn subtick_lag_comp_fractional_interpolation_and_duel_ordering() {
        let cfg = SimConfig::DEFAULT;
        let mut hist = LagCompensationHistory::new(cfg, 32);

        // Target moves from x = -1.0 at tick 10 to x = +1.0 at tick 11 (2.0 m step <= 4.0 m guard).
        // With capsule radius 0.42 m, a ray straight down -Z at x = 0.0 MISSES at both integer
        // ticks 10 and 11, but HITS squarely at fractional tick 10.5 (view_frac = 128)!
        hist.record_tick(
            10,
            vec![CapsulePose {
                peer_id: 2,
                feet_position: Vec3::new(-1.0, 0.0, -10.0),
                radius: cfg.player_radius,
                height: cfg.player_height,
                is_alive: true,
            }],
        );
        hist.record_tick(
            11,
            vec![CapsulePose {
                peer_id: 2,
                feet_position: Vec3::new(1.0, 0.0, -10.0),
                radius: cfg.player_radius,
                height: cfg.player_height,
                is_alive: true,
            }],
        );

        let origin = Vec3::new(0.0, 1.6, 0.0);
        let dir = Vec3::new(0.0, 0.0, -1.0);
        assert!(hist.rewind_and_raycast(10, 1, origin, dir, 100.0).is_none());
        assert!(hist.rewind_and_raycast(11, 1, origin, dir, 100.0).is_none());

        let hit = hist
            .rewind_and_raycast_subtick(10, 128, 1, origin, dir, 100.0)
            .expect("fractional tick 10.5 should hit target at x=0.0");
        assert_eq!(hit.hit_peer_id, 2);
        assert!(hit.is_headshot);

        // Latest tick (11) with non-zero view_frac must NOT extrapolate into the future
        assert!(
            hist.rewind_and_raycast_subtick(11, 128, 1, origin, dir, 100.0)
                .is_none()
        );

        // Lower-bound rewind clamp (requested_tick < min_allowed) snaps to exact min_allowed
        let mut bounded = LagCompensationHistory::new(cfg, 64);
        let min_tick = 40u32;
        bounded.record_tick(
            min_tick,
            vec![CapsulePose {
                peer_id: 2,
                feet_position: Vec3::new(-1.0, 0.0, -10.0),
                radius: cfg.player_radius,
                height: cfg.player_height,
                is_alive: true,
            }],
        );
        bounded.record_tick(
            min_tick + 1,
            vec![CapsulePose {
                peer_id: 2,
                feet_position: Vec3::new(1.0, 0.0, -10.0),
                radius: cfg.player_radius,
                height: cfg.player_height,
                is_alive: true,
            }],
        );
        bounded.record_tick(min_tick + cfg.max_rewind_ticks, vec![]);
        // Requesting tick 1 (< min_tick) with view_frac = 128 snaps to min_tick (x = -1.0), not midpoint x = 0.0
        assert!(
            bounded
                .rewind_and_raycast_subtick(1, 128, 1, origin, dir, 100.0)
                .is_none()
        );
        assert!(
            bounded
                .rewind_and_raycast_subtick(1, 128, 1, Vec3::new(-1.0, 1.6, 0.0), dir, 100.0)
                .is_some()
        );

        // Teleport/respawn guard: jump > 4.0 m between tick 11 (x=+1.0) and tick 12 (x=+11.0)
        // must NOT create a ghost hitbox at midpoint x=+6.0
        hist.record_tick(
            12,
            vec![CapsulePose {
                peer_id: 2,
                feet_position: Vec3::new(11.0, 0.0, -10.0),
                radius: cfg.player_radius,
                height: cfg.player_height,
                is_alive: true,
            }],
        );
        assert!(
            hist.rewind_and_raycast_subtick(11, 128, 1, Vec3::new(6.0, 1.6, 0.0), dir, 100.0)
                .is_none()
        );
        // Should snap to tick 11 position (x=+1.0)
        assert!(
            hist.rewind_and_raycast_subtick(11, 128, 1, Vec3::new(1.0, 1.6, 0.0), dir, 100.0)
                .is_some()
        );

        // Shooter eye interpolation lerps within 4 m and snaps on respawn teleports
        let eye_mid = interpolate_subtick_eye(Vec3::new(0.0, 1.5, 0.0), Vec3::new(2.0, 1.5, 0.0), 128);
        assert!((eye_mid.x - 1.0).abs() < 1e-4);
        let eye_tp = interpolate_subtick_eye(Vec3::new(0.0, 1.5, 0.0), Vec3::new(20.0, 1.5, 0.0), 128);
        assert_eq!(eye_tp, Vec3::new(20.0, 1.5, 0.0));

        // Same-tick duel ordering: earlier fire_frac resolves first regardless of peer_id,
        // negating strictly later shots while allowing exact same-bin ties to trade.
        let mut duel = vec![(2i64, 200u8), (999i64, 32u8), (50i64, 32u8)];
        duel.sort_by_key(|&(peer_id, frac)| (frac, peer_id));
        assert_eq!(duel, vec![(50, 32), (999, 32), (2, 200)]);

        let mut kills = SubTickKillTracker::default();
        kills.record_kill(2, 32);
        kills.record_kill(999, 32);
        assert!(kills.was_killed_before(2, 200)); // killed at 32 < 200 -> negated
        assert!(!kills.was_killed_before(999, 32)); // exact tie 32 == 32 -> trade allowed
        assert!(!kills.was_killed_before(50, 32)); // alive -> allowed
    }

    #[test]
    fn match_controller_lifecycle_and_pluggable_team_objective_rules() {
        let cfg = MatchConfig {
            score_limit: 2,
            match_duration_sec: 10,
            warmup_duration_sec: 5,
            countdown_duration_sec: 1,
            post_match_duration_sec: 1,
            min_players: 2,
            ..MatchConfig::DEFAULT
        };
        let mut mc = MatchController::new_ffa(cfg, 4); // 4 ticks/sec for fast deterministic test
        assert_eq!(mc.phase(), MatchPhase::Warmup);

        // Single player holds warmup timer (cannot start below min_players)
        mc.add_peer(10, PeerRole::Active);
        for _ in 0..10 {
            assert_eq!(mc.step_tick(), MatchTransition::None);
        }
        assert_eq!(mc.phase(), MatchPhase::Warmup);

        // Spectator does not count toward min_players and cannot ready up
        mc.add_peer(30, PeerRole::Spectator);
        assert!(!mc.set_peer_ready(30, true));
        assert_eq!(mc.active_peer_count(), 1);
        assert_eq!(mc.step_tick(), MatchTransition::None);

        // Second active player joins; both ready up -> immediate transition to Countdown
        mc.add_peer(20, PeerRole::Active);
        assert!(mc.set_peer_ready(10, true));
        assert!(mc.set_peer_ready(20, true));
        assert_eq!(mc.step_tick(), MatchTransition::EnteredCountdown);
        assert_eq!(mc.phase(), MatchPhase::Countdown);
        assert_eq!(mc.snapshot().round_number, 1);

        // Dropping below min_players during Countdown aborts back to Warmup
        assert_eq!(
            mc.set_peer_role(20, PeerRole::Spectator),
            (true, MatchTransition::ReturnedToWarmup)
        );
        assert_eq!(mc.phase(), MatchPhase::Warmup);

        // Rejoin active and let countdown finish -> Live
        assert_eq!(
            mc.set_peer_role(20, PeerRole::Active),
            (true, MatchTransition::None)
        );
        mc.set_peer_ready(10, true);
        mc.set_peer_ready(20, true);
        assert_eq!(mc.step_tick(), MatchTransition::EnteredCountdown);
        assert_eq!(mc.snapshot().round_number, 2);
        // Countdown is 4 ticks; 3 decrements + final tick enters Live
        for _ in 0..3 {
            assert_eq!(mc.step_tick(), MatchTransition::None);
        }
        assert_eq!(mc.step_tick(), MatchTransition::EnteredLive);
        assert_eq!(mc.phase(), MatchPhase::Live);

        // Scoreboard ranks Active by score desc, kills desc, deaths asc, then Spectators
        assert_eq!(
            mc.record_event(MatchEvent::Elimination {
                killer_id: 20,
                victim_id: 10,
                is_headshot: true,
            }),
            MatchTransition::None
        );
        let board = mc.sorted_scoreboard();
        assert_eq!(board.len(), 3);
        assert_eq!(board[0].peer_id, 20);
        assert_eq!(board[0].score, 1);
        assert_eq!(board[1].peer_id, 10);
        assert_eq!(board[2].peer_id, 30);
        assert_eq!(board[2].role, PeerRole::Spectator);

        // Second elimination reaches score_limit == 2 -> PostMatch with PlayerWin(20)
        assert_eq!(
            mc.record_event(MatchEvent::Elimination {
                killer_id: 20,
                victim_id: 10,
                is_headshot: false,
            }),
            MatchTransition::EnteredPostMatch {
                outcome: MatchOutcome::PlayerWin { peer_id: 20 },
                reason: MatchEndReason::ScoreLimit,
            }
        );
        assert_eq!(mc.phase(), MatchPhase::PostMatch);

        // PostMatch expires after 4 ticks -> clean reset back to Warmup (0 score/kills/deaths)
        for _ in 0..3 {
            assert_eq!(mc.step_tick(), MatchTransition::None);
        }
        assert_eq!(mc.step_tick(), MatchTransition::ReturnedToWarmup);
        assert_eq!(mc.phase(), MatchPhase::Warmup);
        assert_eq!(mc.peer(20).unwrap().score, 0);
        assert_eq!(mc.peer(20).unwrap().kills, 0);
        assert_eq!(mc.peer(10).unwrap().deaths, 0);

        // Extensibility proof: pluggable non-deathmatch team objective mode works without changing MatchController
        struct MockTeamObjectiveMode;
        impl GameModeRules for MockTeamObjectiveMode {
            fn mode_id(&self) -> u8 {
                7
            }
            fn mode_name(&self) -> &'static str {
                "Mock CTF"
            }
            fn on_event(
                &self,
                event: MatchEvent,
                peers: &mut std::collections::BTreeMap<i64, ScoreboardEntry>,
                team_scores: &mut [i32; MAX_TEAMS],
                _config: &MatchConfig,
            ) {
                if let MatchEvent::ObjectiveScored {
                    peer_id,
                    team_id,
                    points,
                } = event
                {
                    if let Some(p) = peers.get_mut(&peer_id) {
                        p.score = p.score.saturating_add(points);
                    }
                    if let Some(slot) = team_id.checked_sub(1).and_then(|i| team_scores.get_mut(usize::from(i))) {
                        *slot = slot.saturating_add(points);
                    }
                }
            }
            fn evaluate_winner(
                &self,
                _peers: &std::collections::BTreeMap<i64, ScoreboardEntry>,
                team_scores: &[i32; MAX_TEAMS],
                config: &MatchConfig,
                time_expired: bool,
            ) -> MatchOutcome {
                if team_scores[0] >= config.score_limit {
                    return MatchOutcome::TeamWin { team_id: 1 };
                }
                if team_scores[1] >= config.score_limit {
                    return MatchOutcome::TeamWin { team_id: 2 };
                }
                if time_expired {
                    match team_scores[0].cmp(&team_scores[1]) {
                        std::cmp::Ordering::Greater => MatchOutcome::TeamWin { team_id: 1 },
                        std::cmp::Ordering::Less => MatchOutcome::TeamWin { team_id: 2 },
                        std::cmp::Ordering::Equal => MatchOutcome::Draw,
                    }
                } else {
                    MatchOutcome::None
                }
            }
        }

        let mut ctf = MatchController::with_rules(
            MatchConfig {
                score_limit: 3,
                min_players: 1,
                countdown_duration_sec: 1,
                ..MatchConfig::DEFAULT
            },
            MockTeamObjectiveMode,
            1,
        );
        ctf.add_peer_with_team(1, PeerRole::Active, 1);
        ctf.set_peer_ready(1, true);
        assert_eq!(ctf.step_tick(), MatchTransition::EnteredCountdown);
        assert_eq!(ctf.step_tick(), MatchTransition::EnteredLive);
        assert_eq!(ctf.snapshot().mode_id, 7);
        // Eliminations do NOT score in Mock CTF, only ObjectiveScored does!
        assert_eq!(
            ctf.record_event(MatchEvent::Elimination {
                killer_id: 1,
                victim_id: 2,
                is_headshot: true,
            }),
            MatchTransition::None
        );
        assert_eq!(ctf.peer(1).unwrap().score, 0);
        assert_eq!(
            ctf.record_event(MatchEvent::ObjectiveScored {
                peer_id: 1,
                team_id: 1,
                points: 3,
            }),
            MatchTransition::EnteredPostMatch {
                outcome: MatchOutcome::TeamWin { team_id: 1 },
                reason: MatchEndReason::ScoreLimit,
            }
        );
        assert_eq!(ctf.snapshot().team_scores, [3, 0]);
    }

    #[test]
    fn match_config_cli_and_server_rtt_tracker() {
        let (cfg, warnings) = MatchConfig::from_cli_args([
            "--score-limit=15",
            "--match-sec=180",
            "--warmup-sec=10",
            "--countdown-sec=2",
            "--postmatch-sec=5",
            "--min-players=1",
        ]);
        assert!(warnings.is_empty(), "warnings={warnings:?}");
        assert_eq!(cfg.score_limit, 15);
        assert_eq!(cfg.match_duration_sec, 180);
        assert_eq!(cfg.warmup_duration_sec, 10);
        assert_eq!(cfg.countdown_duration_sec, 2);
        assert_eq!(cfg.post_match_duration_sec, 5);
        assert_eq!(cfg.min_players, 1);

        let (_bad, bad_warnings) = MatchConfig::from_cli_args([
            "--score-limit=0",
            "--match-sec=1",
            "--min-players=99",
        ]);
        assert_eq!(bad_warnings.len(), 3);

        let mut rtt = ServerRttTracker::new();
        rtt.record_snapshot_sent(10, 1_000);
        rtt.record_snapshot_sent(11, 1_016);
        assert_eq!(rtt.observe_ack(2, 10, 1_040), Some(40));
        // Duplicate or older ACK ignored
        assert_eq!(rtt.observe_ack(2, 10, 1_200), None);
        assert_eq!(rtt.observe_ack(2, 9, 1_200), None);
        // Newer ACK smooths via 0.85/0.15 EMA: 40*0.85 + 80*0.15 = 46
        assert_eq!(rtt.observe_ack(2, 11, 1_096), Some(46));
        assert_eq!(rtt.ping_ms(2), 46);

        // Spoofed future tick must NOT poison peer_last_acked or freeze ping
        assert_eq!(rtt.observe_ack(2, u32::MAX, 1_100), None);
        rtt.record_snapshot_sent(12, 1_032);
        assert!(rtt.observe_ack(2, 12, 1_112).is_some());

        // High-latency spike (>1.0 s / >64 ticks) still resolves within 256-tick ring
        rtt.record_snapshot_sent(20, 2_000);
        for tick in 21..=160 {
            rtt.record_snapshot_sent(tick, 2_000 + u64::from(tick - 20) * 16);
        }
        assert!(rtt.observe_ack(2, 20, 4_200).is_some());

        rtt.remove_peer(2);
        assert_eq!(rtt.ping_ms(2), 0);

        // Programmatic min_players = 0 is clamped to 1 so empty servers stay in Warmup
        let mut zero_min = MatchController::new_ffa(
            MatchConfig {
                min_players: 0,
                warmup_duration_sec: 1,
                ..MatchConfig::DEFAULT
            },
            1,
        );
        assert_eq!(zero_min.config().min_players, 1);
        assert_eq!(zero_min.step_tick(), MatchTransition::None);
        assert_eq!(zero_min.phase(), MatchPhase::Warmup);
    }

    #[test]
    fn protocol_v4_match_state_scoreboard_and_role_codec() {
        let cfg = SimConfig::DEFAULT;

        for msg in [
            ClientMessage::SetReady { ready: true },
            ClientMessage::SetReady { ready: false },
            ClientMessage::SetRole {
                role: PeerRole::Active,
            },
            ClientMessage::SetRole {
                role: PeerRole::Spectator,
            },
            ClientMessage::SnapshotAck {
                acked_server_tick: 12345,
            },
        ] {
            let wire = ProtocolCodec::encode_client(&msg);
            assert_eq!(ProtocolCodec::try_decode_client(&wire, &cfg).unwrap(), msg);
        }

        // Invalid boolean / role enum values rejected
        assert_eq!(
            ProtocolCodec::try_decode_client(&[0x03, 2], &cfg),
            Err(DecodeError::InvalidEnumValue(2))
        );
        assert_eq!(
            ProtocolCodec::try_decode_client(&[0x04, 9], &cfg),
            Err(DecodeError::InvalidEnumValue(9))
        );

        // Server MatchState (all 4 outcome variants) + Scoreboard roundtrips
        for outcome in [
            MatchOutcome::None,
            MatchOutcome::PlayerWin { peer_id: 42 },
            MatchOutcome::TeamWin { team_id: 2 },
            MatchOutcome::Draw,
        ] {
            let ms = ServerMessage::MatchState(MatchStateSnapshot {
                mode_id: MODE_FFA_DEATHMATCH,
                phase: MatchPhase::PostMatch,
                phase_ticks_remaining: 512,
                score_limit: 10,
                min_players: 2,
                outcome,
                team_scores: [7, -2],
                round_number: 3,
                ..MatchStateSnapshot::default()
            });
            let wire = ProtocolCodec::encode_server(&ms);
            assert_eq!(ProtocolCodec::try_decode_server(&wire).unwrap(), ms);
        }

        let sb = ServerMessage::Scoreboard {
            entries: vec![
                ScoreboardEntry {
                    peer_id: 1,
                    role: PeerRole::Active,
                    team_id: TEAM_FFA,
                    is_ready: true,
                    is_alive: true,
                    score: 5,
                    kills: 5,
                    deaths: 1,
                    ping_ms: 0,
                },
                ScoreboardEntry {
                    peer_id: 99,
                    role: PeerRole::Spectator,
                    team_id: TEAM_FFA,
                    is_ready: false,
                    is_alive: false,
                    score: -1,
                    kills: 0,
                    deaths: 0,
                    ping_ms: 48,
                },
            ],
        };
        let sb_wire = ProtocolCodec::encode_server(&sb);
        assert_eq!(sb_wire.len(), 2 + 2 * ScoreboardEntry::WIRE_SIZE);
        assert_eq!(ProtocolCodec::try_decode_server(&sb_wire).unwrap(), sb);

        // Unknown upper flag bits in Scoreboard entry rejected
        let mut bad_flags = sb_wire.clone();
        bad_flags[2 + 10] = 0x04;
        assert_eq!(
            ProtocolCodec::try_decode_server(&bad_flags),
            Err(DecodeError::InvalidEnumValue(0x04))
        );

        // Invalid MatchPhase & Scoreboard count > MAX_ROSTER_ENTRIES rejected
        let mut bad_phase = ProtocolCodec::encode_server(&ServerMessage::MatchState(
            MatchStateSnapshot::default(),
        ));
        bad_phase[2] = 99;
        assert_eq!(
            ProtocolCodec::try_decode_server(&bad_phase),
            Err(DecodeError::InvalidEnumValue(99))
        );
        assert_eq!(
            ProtocolCodec::try_decode_server(&[0x89, 65]),
            Err(DecodeError::InvalidCommandCount { count: 65 })
        );
    }

    #[test]
    fn user_settings_cfg_round_trip_validation_and_keybind_swap() {
        let mut s = UserSettings::default();
        assert!((s.effective_mouse_rad_per_px() - BASE_MOUSE_SENS_RAD_PER_PX).abs() < 1e-6);
        assert_eq!(s.keybinds.get(KeybindAction::MoveForward), InputBinding::Key(87));
        assert_eq!(s.keybinds.get(KeybindAction::Jump), InputBinding::Key(32));
        assert_eq!(s.keybinds.get(KeybindAction::Fire), InputBinding::MouseButton(1));

        // Reserved ESC & invalid bindings rejected without mutating map
        assert_eq!(
            s.keybinds
                .rebind(KeybindAction::Jump, InputBinding::Key(KEY_ESCAPE)),
            RebindOutcome::RejectedReserved
        );
        assert_eq!(
            s.keybinds
                .rebind(KeybindAction::Jump, InputBinding::Key(0)),
            RebindOutcome::RejectedInvalid
        );
        assert_eq!(
            s.keybinds
                .rebind(KeybindAction::Jump, InputBinding::MouseButton(9)),
            RebindOutcome::RejectedInvalid
        );
        assert_eq!(s.keybinds.get(KeybindAction::Jump), InputBinding::Key(32));

        // Conflict swap: binding Jump -> W swaps Jump and MoveForward
        assert_eq!(
            s.keybinds
                .rebind(KeybindAction::Jump, InputBinding::Key(87)),
            RebindOutcome::SwappedWith(KeybindAction::MoveForward)
        );
        assert_eq!(s.keybinds.get(KeybindAction::Jump), InputBinding::Key(87));
        assert_eq!(
            s.keybinds.get(KeybindAction::MoveForward),
            InputBinding::Key(32)
        );
        // Fresh unbound key 'K' (75) binds cleanly
        assert_eq!(
            s.keybinds
                .rebind(KeybindAction::Jump, InputBinding::Key(75)),
            RebindOutcome::Bound
        );
        assert_eq!(s.keybinds.get(KeybindAction::Jump), InputBinding::Key(75));

        // Mutate every field & round-trip through .cfg string
        s.player_name = "  Kestrel  ".to_string();
        s.mouse_sensitivity = 2.5;
        s.invert_y = true;
        s.fov_deg = 115.0;
        s.window_mode = WindowModePref::Borderless;
        s.vsync = true;
        s.max_fps = 240;
        s.crosshair = CrosshairConfig {
            color: CrosshairColor::Green,
            length: 10,
            thickness: 3,
            gap: 5,
            center_dot: false,
        };
        s.last_server_ip = "192.168.1.42".to_string();
        s.last_server_port = 17777;
        s.show_netgraph_on_join = true;
        s.show_speedometer = false;

        let cfg_text = s.to_cfg_string();
        assert!(cfg_text.contains(&format!("version = {SETTINGS_VERSION}")));
        assert!(cfg_text.contains("jump = Key:K"));
        assert!(cfg_text.contains("fire = Mouse:1"));

        let (parsed, warnings) = UserSettings::from_cfg_str(&cfg_text);
        assert!(warnings.is_empty(), "unexpected warnings: {warnings:?}");
        assert_eq!(parsed.player_name, "Kestrel");
        assert!((parsed.mouse_sensitivity - 2.5).abs() < 1e-4);
        assert!(parsed.invert_y);
        assert!((parsed.fov_deg - 115.0).abs() < 1e-4);
        assert_eq!(parsed.window_mode, WindowModePref::Borderless);
        assert!(parsed.vsync);
        assert_eq!(parsed.max_fps, 240);
        assert_eq!(parsed.crosshair, s.crosshair);
        assert_eq!(parsed.last_server_ip, "192.168.1.42");
        assert_eq!(parsed.last_server_port, 17777);
        assert!(parsed.show_netgraph_on_join);
        assert!(!parsed.show_speedometer);
        assert_eq!(parsed.keybinds, s.keybinds);

        // Corrupted / out-of-range / NaN / unknown keys safely fall back with warnings
        let messy = "\
# comment line
version = 99
[controls]
mouse_sensitivity = NaN
invert_y = maybe
[video]
fov_deg = 999
max_fps = 12
window_mode = holographic
[crosshair]
color = ultraviolet
length = 200
[network]
last_server_port = 0
unknown_key = foo
[binds]
jump = Key:Escape
fire = Mouse:99
";
        let (safe, bad_warnings) = UserSettings::from_cfg_str(messy);
        assert!(bad_warnings.len() >= 8, "warnings={bad_warnings:?}");
        assert!((safe.mouse_sensitivity - 1.0).abs() < 1e-4);
        assert!(!safe.invert_y);
        assert!((safe.fov_deg - 103.0).abs() < 1e-4);
        assert_eq!(safe.max_fps, 0);
        assert_eq!(safe.window_mode, WindowModePref::Windowed);
        assert_eq!(safe.crosshair.color, CrosshairColor::Cyan);
        assert_eq!(safe.crosshair.length, CrosshairConfig::default().length);
        assert_eq!(safe.last_server_port, 7777);
        assert_eq!(safe.keybinds.get(KeybindAction::Jump), InputBinding::Key(32));
        assert_eq!(
            safe.keybinds.get(KeybindAction::Fire),
            InputBinding::MouseButton(1)
        );

        // CLI --settings-path= parser
        assert_eq!(
            parse_settings_path_cli_arg(["--port=7777", "--settings-path=/tmp/custom.cfg"]),
            Some("/tmp/custom.cfg".to_string())
        );
        assert_eq!(parse_settings_path_cli_arg(["--settings-path=   "]), None);
    }

    #[test]
    fn ui_router_transitions_escape_unwinding_and_mode_registry() {
        assert!(REGISTERED_MODES.len() >= 2);
        assert!(REGISTERED_MODES[0].playable);
        assert_eq!(REGISTERED_MODES[0].mode_id, MODE_FFA_DEATHMATCH);

        let mut router = UiRouter::new();
        assert_eq!(*router.screen(), UiScreen::Home);
        assert_eq!(router.screen_id(), "HOME");
        assert!(router.shows_backdrop_camera());
        assert!(!router.is_in_session());
        assert!(!router.is_capturing_gameplay_input());
        assert!(!router.on_escape_pressed());

        // Mode selection accepts all 3 built-in playable modes and rejects unknown modes
        assert!(router.select_mode(MODE_TEAM_DEATHMATCH));
        assert!(router.select_mode(MODE_TEAM_CONTROL_POINT));
        assert!(router.select_mode(MODE_FFA_DEATHMATCH));
        assert!(!router.select_mode(99));
        assert_eq!(router.selected_mode().mode_id, MODE_FFA_DEATHMATCH);

        // Home -> Settings(Home) -> ESC -> Home
        router.open_settings();
        assert_eq!(
            *router.screen(),
            UiScreen::Settings {
                return_to: SettingsReturn::Home
            }
        );
        assert!(router.shows_backdrop_camera());
        assert!(router.on_escape_pressed());
        assert_eq!(*router.screen(), UiScreen::Home);

        // Home -> Play -> Connecting -> Cancel -> Play
        router.open_play();
        assert_eq!(*router.screen(), UiScreen::Play);
        router.begin_connecting("127.0.0.1:7777", "Connecting...");
        assert_eq!(router.screen_id(), "CONNECTING");
        assert_eq!(router.status_banner(), "Connecting...");
        router.update_connecting_status("Handshaking...");
        assert_eq!(router.status_banner(), "Handshaking...");
        router.cancel_connecting();
        assert_eq!(*router.screen(), UiScreen::Play);
        assert!(!router.status_banner().is_empty());

        // Play -> Connecting -> InGame -> ESC (PauseMenu) -> Settings(PauseMenu) -> ESC -> PauseMenu -> ESC -> InGame
        router.begin_connecting("127.0.0.1:7777", "Connecting...");
        router.on_session_active();
        assert_eq!(*router.screen(), UiScreen::InGame);
        assert!(router.is_in_session());
        assert!(router.is_capturing_gameplay_input());
        assert!(!router.shows_backdrop_camera());
        assert!(router.status_banner().is_empty());

        assert!(router.on_escape_pressed());
        assert_eq!(*router.screen(), UiScreen::PauseMenu);
        assert!(router.is_in_session());
        assert!(!router.is_capturing_gameplay_input());
        assert!(!router.shows_backdrop_camera());

        router.open_settings();
        assert_eq!(
            *router.screen(),
            UiScreen::Settings {
                return_to: SettingsReturn::PauseMenu
            }
        );
        assert!(router.is_in_session());
        assert!(!router.shows_backdrop_camera());

        assert!(router.on_escape_pressed());
        assert_eq!(*router.screen(), UiScreen::PauseMenu);
        assert!(router.on_escape_pressed());
        assert_eq!(*router.screen(), UiScreen::InGame);

        // Session ended while in PauseMenu -> Settings still drops cleanly to Play with exact reason
        router.on_escape_pressed();
        router.open_settings();
        router.on_session_ended("Protocol version mismatch (server v4, client v3).");
        assert_eq!(*router.screen(), UiScreen::Play);
        assert_eq!(
            router.status_banner(),
            "Protocol version mismatch (server v4, client v3)."
        );
        assert!(!router.is_in_session());
        assert!(router.shows_backdrop_camera());

        // Play -> ESC -> Home
        assert!(router.on_escape_pressed());
        assert_eq!(*router.screen(), UiScreen::Home);
    }

    #[test]
    fn server_config_ini_round_trip_bounds_and_cli_precedence() {
        let mut cfg = ServerConfig {
            server_name: "US-West Arena #1".to_string(),
            port: 8899,
            max_players: 24,
            map_id: DEFAULT_MAP_ID.to_string(),
            match_config: MatchConfig {
                score_limit: 25,
                match_duration_sec: 600,
                warmup_duration_sec: 20,
                countdown_duration_sec: 5,
                post_match_duration_sec: 12,
                min_players: 4,
                ..MatchConfig::DEFAULT
            },
            guard_config: PeerGuardConfig {
                handshake_timeout_ms: 8_000,
                max_strikes_before_kick: 15,
                ..PeerGuardConfig::DEFAULT
            },
            ops_log_path: Some("/var/log/arena/ops.jsonl".to_string()),
            auto_record_demos: true,
            demo_dir: "/var/lib/arena/demos".to_string(),
            ..ServerConfig::default()
        };

        let encoded = cfg.to_cfg_string();
        let (mut parsed, warnings) = ServerConfig::from_cfg_str(&encoded);
        assert!(warnings.is_empty(), "unexpected warnings: {warnings:?}");
        assert_eq!(parsed, cfg);

        // Malformed INI values fall back with warnings and out-of-range values clamp cleanly
        let broken = r#"
[server]
name = "   "
port = 99999
max_players = 200
[match]
score_limit = not_a_number
min_players = 99
[guard]
max_strikes_before_kick = 0
[ops]
auto_record_demos = maybe
"#;
        let (repaired, bad_warnings) = ServerConfig::from_cfg_str(broken);
        assert!(!bad_warnings.is_empty());
        assert_eq!(repaired.server_name, ServerConfig::default().server_name);
        assert_eq!(repaired.port, DEFAULT_SERVER_PORT);
        assert_eq!(repaired.max_players, MAX_SERVER_PLAYERS);
        assert_eq!(repaired.match_config.score_limit, MatchConfig::DEFAULT.score_limit);
        assert_eq!(repaired.match_config.min_players, 16);
        assert!(repaired.guard_config.max_strikes_before_kick >= 1);

        // CLI args override file config cleanly
        let cli = [
            "--server-config=/etc/arena/server.cfg",
            "--port=7788",
            "--max-players=12",
            "--server-name=LAN Finals",
            "--score-limit=7",
            "--ops-log=/tmp/arena_ops.jsonl",
            "--record-demo=/tmp/finals.afps",
            "--play-demo=/tmp/replay.afps",
        ];
        assert_eq!(
            parse_server_config_path_cli_arg(cli),
            Some("/etc/arena/server.cfg".to_string())
        );
        assert_eq!(
            parse_record_demo_cli_arg(cli),
            Some("/tmp/finals.afps".to_string())
        );
        assert_eq!(
            parse_play_demo_cli_arg(cli),
            Some("/tmp/replay.afps".to_string())
        );

        let cli_warnings = parsed.apply_cli_args(cli);
        assert!(cli_warnings.is_empty(), "unexpected cli warnings: {cli_warnings:?}");
        assert_eq!(parsed.port, 7788);
        assert_eq!(parsed.max_players, 12);
        assert_eq!(parsed.server_name, "LAN Finals");
        assert_eq!(parsed.match_config.score_limit, 7);
        assert_eq!(parsed.ops_log_path.as_deref(), Some("/tmp/arena_ops.jsonl"));

        // Sanitized clamps extremes directly and keeps min_players <= max_players
        cfg.port = 0;
        cfg.max_players = 0;
        cfg.match_config.min_players = 4;
        let clamped = cfg.sanitized();
        assert_eq!(clamped.port, DEFAULT_SERVER_PORT);
        assert_eq!(clamped.max_players, MIN_SERVER_PLAYERS);
        assert_eq!(clamped.match_config.min_players, MIN_SERVER_PLAYERS);

        let mut solo = ServerConfig::default();
        let solo_warn = solo.apply_cli_args(["--max-players=1"]);
        assert!(solo_warn.is_empty());
        assert_eq!(solo.max_players, 1);
        assert_eq!(solo.match_config.min_players, 1);
    }

    #[test]
    fn admin_command_parser_and_ops_jsonl_escaping() {
        assert_eq!(AdminCommand::parse("help"), Ok(AdminCommand::Help));
        assert_eq!(AdminCommand::parse("  STATUS  "), Ok(AdminCommand::Status));
        assert_eq!(AdminCommand::parse("start"), Ok(AdminCommand::Start));
        assert_eq!(AdminCommand::parse("forcestart"), Ok(AdminCommand::Start));
        assert_eq!(AdminCommand::parse("restart"), Ok(AdminCommand::Restart));
        assert_eq!(
            AdminCommand::parse("kick 42 speedhack detected"),
            Ok(AdminCommand::Kick {
                peer_id: 42,
                reason: "speedhack detected".to_string(),
            })
        );
        assert_eq!(
            AdminCommand::parse("kick 7"),
            Ok(AdminCommand::Kick {
                peer_id: 7,
                reason: "Kicked by server admin.".to_string(),
            })
        );
        assert_eq!(
            AdminCommand::parse("set score_limit 15"),
            Ok(AdminCommand::SetRule(MatchRulePatch::ScoreLimit(15)))
        );
        assert_eq!(
            AdminCommand::parse("set match_sec 180"),
            Ok(AdminCommand::SetRule(MatchRulePatch::MatchDurationSec(180)))
        );
        assert_eq!(
            AdminCommand::parse("demo start /tmp/match1.afps"),
            Ok(AdminCommand::DemoStart {
                path: Some("/tmp/match1.afps".to_string()),
            })
        );
        assert_eq!(
            AdminCommand::parse("demo start"),
            Ok(AdminCommand::DemoStart { path: None })
        );
        assert_eq!(AdminCommand::parse("demo stop"), Ok(AdminCommand::DemoStop));
        assert_eq!(
            AdminCommand::parse("demo status"),
            Ok(AdminCommand::DemoStatus)
        );
        assert_eq!(AdminCommand::parse("quit"), Ok(AdminCommand::Quit));
        assert_eq!(AdminCommand::parse("shutdown"), Ok(AdminCommand::Quit));

        // Boundary / invalid commands return descriptive errors
        assert!(AdminCommand::parse("").is_err());
        assert!(AdminCommand::parse("kick not_a_num").is_err());
        assert!(AdminCommand::parse("kick 1").is_err()); // peer 1 is server/host
        assert!(AdminCommand::parse("set score_limit 0").is_err());
        assert!(AdminCommand::parse("set unknown_key 5").is_err());
        assert!(AdminCommand::parse("demo bogus").is_err());
        assert!(AdminCommand::help_text().contains("status"));

        // JSONL escaping handles quotes, backslashes, newlines, and control chars
        let line = OpsLogEvent::PeerKicked {
            peer_id: 99,
            reason: "Bad \"name\"\n\\tab\t\x01".to_string(),
        }
        .to_jsonl(12_345, 640);
        assert!(line.starts_with('{') && line.ends_with('}'));
        assert!(!line.contains('\n'));
        assert!(line.contains("\"event\":\"peer_kicked\""));
        assert!(line.contains("\"uptime_ms\":12345"));
        assert!(line.contains("\"tick\":640"));
        assert!(line.contains("\"peer_id\":99"));
        assert!(line.contains("Bad \\\"name\\\"\\n\\\\tab\\t\\u0001"));
    }

    #[test]
    fn match_controller_admin_force_start_restart_and_config_update() {
        let mut ctrl = MatchController::new_ffa(MatchConfig::DEFAULT, 64);
        ctrl.add_peer(1, PeerRole::Active);
        assert_eq!(ctrl.phase(), MatchPhase::Warmup);

        // force_start bypasses min_players & warmup wait -> Countdown
        assert_eq!(ctrl.force_start(), MatchTransition::EnteredCountdown);
        assert_eq!(ctrl.phase(), MatchPhase::Countdown);

        // Advance through countdown into Live
        for _ in 0..(u32::from(MatchConfig::DEFAULT.countdown_duration_sec) * 64) {
            ctrl.step_tick();
        }
        assert_eq!(ctrl.phase(), MatchPhase::Live);

        // Score a kill then force_restart -> resets scores and returns to Warmup
        ctrl.add_peer(2, PeerRole::Active);
        ctrl.record_event(MatchEvent::Elimination {
            killer_id: 1,
            victim_id: 2,
            is_headshot: true,
        });
        assert_eq!(ctrl.peer(1).unwrap().score, 1);

        let mut updated = ctrl.config();
        MatchRulePatch::ScoreLimit(3).apply(&mut updated);
        ctrl.update_config(updated);
        assert_eq!(ctrl.config().score_limit, 3);

        assert_eq!(ctrl.force_restart(), MatchTransition::ReturnedToWarmup);
        assert_eq!(ctrl.phase(), MatchPhase::Warmup);
        assert_eq!(ctrl.peer(1).unwrap().score, 0);
        assert_eq!(ctrl.peer(1).unwrap().kills, 0);
    }

    #[test]
    fn demo_binary_codec_round_trip_truncation_and_validation() {
        let header = DemoHeader {
            format_version: DEMO_FORMAT_VERSION,
            protocol_version: PROTOCOL_VERSION,
            tick_rate: 64,
            weapon_content_hash: WeaponRegistry::builtin_default().content_hash(),
            server_name: "Demo Arena #1".to_string(),
            map_id: DEFAULT_MAP_ID.to_string(),
            match_config: MatchConfig {
                score_limit: 15,
                ..MatchConfig::DEFAULT
            },
        };

        let mut hist = SnapshotHistory::new(SnapshotHistory::DEFAULT_CAPACITY);
        let p1 = PlayerSnapshot {
            peer_id: 1,
            server_tick: 1,
            last_processed_input_tick: 1,
            position: Vec3::new(2.0, 1.0, -3.0),
            velocity: Vec3::new(4.0, 0.0, 0.0),
            yaw: 0.5,
            pitch: -0.1,
            is_grounded: true,
            health: 100,
            is_alive: true,
            kills: 0,
            deaths: 0,
            server_input_buffer_depth: 1,
            echoed_client_time_ms: 10,
            weapon: WeaponSnapshotState::default(),
            ability: AbilitySnapshotState::default(),
            stance: StanceSnapshotState::default(),
        };
        let p2 = PlayerSnapshot {
            peer_id: 2,
            server_tick: 1,
            last_processed_input_tick: 1,
            position: Vec3::new(-4.0, 1.0, 5.0),
            velocity: Vec3::ZERO,
            yaw: -1.0,
            pitch: 0.0,
            is_grounded: true,
            health: 100,
            is_alive: true,
            kills: 0,
            deaths: 0,
            server_input_buffer_depth: 1,
            echoed_client_time_ms: 12,
            weapon: WeaponSnapshotState::default(),
            ability: AbilitySnapshotState::default(),
            stance: StanceSnapshotState::default(),
        };
        hist.record_server_snapshot(1, &[p1, p2]);
        let kf1 = hist.encode_for_peer(1, 0);

        let mut p1_t2 = p1;
        p1_t2.server_tick = 2;
        p1_t2.position.x = 2.5;
        let mut p2_t2 = p2;
        p2_t2.server_tick = 2;
        p2_t2.health = 65;
        hist.record_server_snapshot(2, &[p1_t2, p2_t2]);
        let d2 = hist.encode_for_peer(2, 1);

        let frames = vec![
            DemoFrame {
                tick: 1,
                event: DemoEvent::Roster(vec![
                    (1, "Alpha".to_string()),
                    (2, "Bravo".to_string()),
                ]),
            },
            DemoFrame {
                tick: 1,
                event: DemoEvent::MatchState(MatchStateSnapshot {
                    mode_id: MODE_FFA_DEATHMATCH,
                    phase: MatchPhase::Live,
                    phase_ticks_remaining: 640,
                    score_limit: 15,
                    min_players: 2,
                    outcome: MatchOutcome::None,
                    team_scores: [0; MAX_TEAMS],
                    round_number: 1,
                    ..MatchStateSnapshot::default()
                }),
            },
            DemoFrame {
                tick: 1,
                event: DemoEvent::KeyframeSnapshot(kf1),
            },
            DemoFrame {
                tick: 2,
                event: DemoEvent::ShotFx(DemoShotFx {
                    shooter_peer_id: 1,
                    weapon_id: WeaponId::ASSAULT_RIFLE,
                    start: Vec3::new(2.0, 2.5, -3.0),
                    end: Vec3::new(-4.0, 2.2, 5.0),
                    hit_player: true,
                }),
            },
            DemoFrame {
                tick: 2,
                event: DemoEvent::Killfeed("Alpha fragged Bravo [HEADSHOT]".to_string()),
            },
            DemoFrame {
                tick: 2,
                event: DemoEvent::DeltaSnapshot(d2),
            },
        ];

        let encoded = DemoEncoder::encode_recording(&header, &frames);
        assert_eq!(&encoded[..4], &DEMO_MAGIC);

        let decoded = DemoRecording::decode_bytes(&encoded).expect("valid demo");
        assert_eq!(decoded.header, header);
        assert_eq!(decoded.frames.len(), frames.len());
        assert_eq!(decoded.start_tick, 1);
        assert_eq!(decoded.end_tick, 2);
        assert_eq!(decoded.keyframe_indices, vec![(1, 2)]);
        assert!(!decoded.truncated_tail);

        let summary = DemoRecording::inspect_summary(&encoded).expect("summary");
        assert_eq!(summary.frame_count, frames.len());
        assert_eq!(summary.start_tick, 1);
        assert_eq!(summary.end_tick, 2);

        // Crash-truncated trailing frame still recovers all complete preceding frames cleanly
        let mut truncated = encoded.clone();
        truncated.truncate(encoded.len() - 5);
        let recovered = DemoRecording::decode_bytes(&truncated).expect("truncated recovery");
        assert!(recovered.truncated_tail);
        assert_eq!(recovered.frames.len(), frames.len() - 1);

        // Negative boundary rejections: bad magic, unsupported version, empty frames
        let mut bad_magic = encoded.clone();
        bad_magic[0] = b'X';
        assert_eq!(DemoRecording::decode_bytes(&bad_magic).unwrap_err(), DemoError::InvalidMagic);

        let mut bad_ver = encoded.clone();
        bad_ver[4..6].copy_from_slice(&99u16.to_le_bytes());
        assert_eq!(
            DemoRecording::decode_bytes(&bad_ver).unwrap_err(),
            DemoError::UnsupportedVersion(99)
        );

        let header_only = DemoEncoder::encode_header(&header);
        assert_eq!(
            DemoRecording::decode_bytes(&header_only).unwrap_err(),
            DemoError::EmptyRecording
        );

        let reversed = DemoEncoder::encode_recording(
            &header,
            &[
                DemoFrame {
                    tick: 20,
                    event: DemoEvent::Killfeed("later".to_string()),
                },
                DemoFrame {
                    tick: 10,
                    event: DemoEvent::Killfeed("earlier".to_string()),
                },
            ],
        );
        assert_eq!(
            DemoRecording::decode_bytes(&reversed).unwrap_err(),
            DemoError::NonMonotonicTick { prev: 20, tick: 10 }
        );

        let mid_backwards = DemoEncoder::encode_recording(
            &header,
            &[
                DemoFrame {
                    tick: 10,
                    event: DemoEvent::Killfeed("a".to_string()),
                },
                DemoFrame {
                    tick: 25,
                    event: DemoEvent::Killfeed("b".to_string()),
                },
                DemoFrame {
                    tick: 15,
                    event: DemoEvent::Killfeed("c".to_string()),
                },
                DemoFrame {
                    tick: 30,
                    event: DemoEvent::Killfeed("d".to_string()),
                },
            ],
        );
        assert_eq!(
            DemoRecording::decode_bytes(&mid_backwards).unwrap_err(),
            DemoError::NonMonotonicTick { prev: 25, tick: 15 }
        );
    }

    #[test]
    fn demo_player_playback_speed_and_seek_restores_exact_state() {
        let header = DemoHeader {
            format_version: DEMO_FORMAT_VERSION,
            protocol_version: PROTOCOL_VERSION,
            tick_rate: 64,
            weapon_content_hash: WeaponRegistry::builtin_default().content_hash(),
            server_name: "Replay Lab".to_string(),
            map_id: DEFAULT_MAP_ID.to_string(),
            match_config: MatchConfig::DEFAULT,
        };
        let mut hist = SnapshotHistory::new(SnapshotHistory::DEFAULT_CAPACITY);
        let mut frames = Vec::new();
        frames.push(DemoFrame {
            tick: 1,
            event: DemoEvent::Roster(vec![(1, "Runner".to_string())]),
        });
        for tick in 1..=130u32 {
            let snap = PlayerSnapshot {
                peer_id: 1,
                server_tick: tick,
                last_processed_input_tick: tick,
                position: Vec3::new(tick as f32 * 0.1, 1.0, 0.0),
                velocity: Vec3::new(6.4, 0.0, 0.0),
                yaw: 0.0,
                pitch: 0.0,
                is_grounded: true,
                health: 100,
                is_alive: true,
                kills: (tick / 64) as i32,
                deaths: 0,
                server_input_buffer_depth: 1,
                echoed_client_time_ms: tick * 15,
                weapon: WeaponSnapshotState::default(),
                ability: AbilitySnapshotState::default(),
                stance: StanceSnapshotState::default(),
            };
            hist.record_server_snapshot(tick, &[snap]);
            if tick == 1 || (tick - 1).is_multiple_of(KEYFRAME_INTERVAL_TICKS) {
                frames.push(DemoFrame {
                    tick,
                    event: DemoEvent::KeyframeSnapshot(hist.encode_for_peer(tick, 0)),
                });
            } else {
                frames.push(DemoFrame {
                    tick,
                    event: DemoEvent::DeltaSnapshot(hist.encode_for_peer(tick, tick - 1)),
                });
            }
            if tick == 80 {
                frames.push(DemoFrame {
                    tick,
                    event: DemoEvent::Killfeed("Runner hit tick 80".to_string()),
                });
            }
        }

        let bytes = DemoEncoder::encode_recording(&header, &frames);
        let recording = DemoRecording::decode_bytes(&bytes).expect("decode");
        // Keyframes at ticks 1, 65, 129
        assert_eq!(recording.keyframe_indices.len(), 3);

        let mut player = DemoPlayer::new(recording);
        assert_eq!(player.start_tick(), 1);
        assert_eq!(player.end_tick(), 130);
        assert!(player.is_playing());

        // Advance 0.5 s at 1.0x -> ~32 ticks
        let step1 = player.advance(0.5);
        assert!(player.current_tick() >= 32 && player.current_tick() <= 34);
        assert!(!step1.snapshots.is_empty());
        assert_eq!(step1.roster.as_deref(), Some(&[(1, "Runner".to_string())][..]));

        // Pause -> advance emits nothing
        assert!(!player.toggle_pause());
        let paused_tick = player.current_tick();
        let paused_step = player.advance(1.0);
        assert_eq!(player.current_tick(), paused_tick);
        assert!(paused_step.snapshots.is_empty());

        // 2.0x speed resumes and covers ~64 ticks in 0.5 s (passing tick 80 killfeed)
        player.set_playing(true);
        player.set_speed(2.0);
        let fast_step = player.advance(0.5);
        assert!(player.current_tick() >= 95);
        assert!(fast_step.killfeed.iter().any(|k| k.contains("tick 80")));

        // Backward seek to tick 70 restores exact position from keyframe 65 + 5 deltas
        let seek_back = player.seek_to_tick(70);
        assert!(seek_back.reset_world);
        assert_eq!(player.current_tick(), 70);
        let last_snap = seek_back.snapshots.last().expect("reconstructed snapshot");
        assert_eq!(last_snap.server_tick, 70);
        assert!((last_snap.players[0].position.x - 7.0).abs() < 0.02);
        assert_eq!(seek_back.roster.as_deref(), Some(&[(1, "Runner".to_string())][..]));

        // Seek to end clamps cleanly and pauses at end
        let seek_end = player.seek_to_tick(9999);
        assert_eq!(player.current_tick(), 130);
        assert_eq!(seek_end.snapshots.last().unwrap().server_tick, 130);
    }

    #[test]
    fn ui_router_replays_and_demo_playback_transitions() {
        let mut router = UiRouter::new();
        router.open_replays();
        assert_eq!(*router.screen(), UiScreen::Replays);
        assert_eq!(router.screen_id(), "REPLAYS");
        assert!(router.shows_backdrop_camera());
        assert!(!router.is_in_demo_playback());

        router.begin_demo_playback();
        assert_eq!(*router.screen(), UiScreen::DemoPlayback);
        assert_eq!(router.screen_id(), "DEMO_PLAYBACK");
        assert!(router.is_in_demo_playback());
        assert!(!router.shows_backdrop_camera());
        assert!(!router.is_capturing_gameplay_input());

        // ESC from DemoPlayback exits cleanly to Replays; ESC from Replays returns Home
        assert!(router.on_escape_pressed());
        assert_eq!(*router.screen(), UiScreen::Replays);
        assert!(router.shows_backdrop_camera());

        assert!(router.on_escape_pressed());
        assert_eq!(*router.screen(), UiScreen::Home);

        // Explicit exit with reason lands on Replays with status banner
        router.open_replays();
        router.begin_demo_playback();
        router.exit_demo_playback("Replay finished.");
        assert_eq!(*router.screen(), UiScreen::Replays);
        assert_eq!(router.status_banner(), "Replay finished.");
    }

    #[test]
    fn weapon_assault_rifle_draw_cadence_reload_and_dry_fire() {
        let rate = SimConfig::DEFAULT.tick_rate; // 64 Hz
        let spec = WeaponSpec::assault_rifle();
        let draw_ticks = spec.draw_ticks(rate);
        assert!(draw_ticks >= 20, "Assault Rifle should have noticeable draw time");

        let mut ws = WeaponState::new(&spec, rate);
        assert!(matches!(ws.phase, WeaponPhase::Equipping { .. }));
        assert!(ws.draw_progress().is_some());

        // Firing during draw must not emit a shot
        let fire_input = WeaponInput {
            fire: true,
            is_grounded: true,
            allow_combat: true,
            ..WeaponInput::default()
        };
        for t in 1..=u32::from(draw_ticks) {
            let out = ws.step_tick(&spec, 1, t, fire_input, rate);
            assert!(out.fired.is_none(), "cannot fire during draw tick {t}");
        }
        assert_eq!(ws.phase, WeaponPhase::Ready);
        assert_eq!(ws.ammo_in_mag, 30);

        // Full-auto 750 RPM over 64 ticks (1.0 second) -> 12 or 13 shots
        let mut shots_in_1s = 0u32;
        let mut tick = u32::from(draw_ticks) + 1;
        for _ in 0..rate {
            let out = ws.step_tick(&spec, 1, tick, fire_input, rate);
            if out.fired.is_some() {
                shots_in_1s += 1;
            }
            tick += 1;
        }
        assert!(
            (12..=13).contains(&shots_in_1s),
            "expected ~12.5 shots/sec at 750 RPM, got {shots_in_1s}"
        );
        assert_eq!(ws.ammo_in_mag, 30 - shots_in_1s as u8);

        // Manual tactical reload while partial mag + ADS held drops ADS and is faster than empty
        let tac_ticks = spec.tactical_reload_ticks(rate);
        let empty_ticks = spec.empty_reload_ticks(rate);
        assert!(tac_ticks > 0 && empty_ticks > tac_ticks);

        ws.ads_alpha = 1.0;
        let reload_in = WeaponInput {
            ads: true,
            reload: true,
            is_grounded: true,
            allow_combat: true,
            ..WeaponInput::default()
        };
        let start_out = ws.step_tick(&spec, 1, tick, reload_in, rate);
        tick += 1;
        assert!(start_out.started_reload);
        assert!(matches!(
            ws.phase,
            WeaponPhase::Reloading {
                is_empty: false,
                ..
            }
        ));
        assert!(ws.ads_alpha < 1.0, "reloading must drop ADS");

        let mut finished = false;
        for _ in 0..=tac_ticks {
            let out = ws.step_tick(
                &spec,
                1,
                tick,
                WeaponInput {
                    is_grounded: true,
                    allow_combat: true,
                    ..WeaponInput::default()
                },
                rate,
            );
            tick += 1;
            if out.finished_reload {
                finished = true;
                break;
            }
        }
        assert!(finished, "tactical reload should complete within tac_ticks");
        assert_eq!(ws.ammo_in_mag, 30);
        assert_eq!(ws.ammo_reserve, 120 - shots_in_1s as u16);

        // Empty mag auto-reload on fire press uses empty_reload_ticks
        ws.ammo_in_mag = 0;
        let auto_out = ws.step_tick(&spec, 1, tick, fire_input, rate);
        tick += 1;
        assert!(auto_out.fired.is_none());
        assert!(auto_out.started_reload);
        assert!(matches!(
            ws.phase,
            WeaponPhase::Reloading { is_empty: true, .. }
        ));

        // 0 mag + 0 reserve -> dry fire, no reload loop
        ws = WeaponState::new_ready(&spec);
        ws.ammo_in_mag = 0;
        ws.ammo_reserve = 0;
        let dry = ws.step_tick(&spec, 1, tick, fire_input, rate);
        assert!(dry.fired.is_none());
        assert!(!dry.started_reload);
        assert!(dry.dry_fire);
        assert_eq!(ws.phase, WeaponPhase::Ready);
    }

    #[test]
    fn weapon_fire_modes_semi_and_burst() {
        let rate = SimConfig::DEFAULT.tick_rate;
        let mut semi_spec = WeaponSpec::assault_rifle();
        semi_spec.fire = FireConfig {
            mode: FireMode::SemiAuto,
            rpm: 600,
        };
        let mut ws = WeaponState::new_ready(&semi_spec);
        let held_fire = WeaponInput {
            fire: true,
            is_grounded: true,
            allow_combat: true,
            ..WeaponInput::default()
        };
        // Holding fire on SemiAuto fires once and does not repeat until released
        let mut count = 0;
        for t in 1..=20 {
            if ws
                .step_tick(&semi_spec, 1, t, held_fire, rate)
                .fired
                .is_some()
            {
                count += 1;
            }
        }
        assert_eq!(count, 1, "SemiAuto must require trigger release");
        // Release for 1 tick, then pull again -> fires 2nd shot
        ws.step_tick(
            &semi_spec,
            1,
            21,
            WeaponInput {
                is_grounded: true,
                allow_combat: true,
                ..WeaponInput::default()
            },
            rate,
        );
        let second = ws.step_tick(&semi_spec, 1, 22, held_fire, rate);
        assert!(second.fired.is_some());

        // 3-round Burst emits exactly 3 shots on a single trigger tap then enforces cooldown
        let mut burst_spec = WeaponSpec::assault_rifle();
        burst_spec.fire = FireConfig {
            mode: FireMode::Burst {
                count: 3,
                burst_interval_ticks: 3,
                cooldown_ticks: 16,
            },
            rpm: 900,
        };
        let mut bw = WeaponState::new_ready(&burst_spec);
        let mut burst_shots = 0;
        for t in 1..=20 {
            let inp = WeaponInput {
                fire: t == 1,
                is_grounded: true,
                allow_combat: true,
                ..WeaponInput::default()
            };
            if bw
                .step_tick(&burst_spec, 1, t, inp, rate)
                .fired
                .is_some()
            {
                burst_shots += 1;
            }
        }
        assert_eq!(burst_shots, 3);
    }

    #[test]
    fn weapon_mobility_sprint_ads_and_firing_strafe_scales() {
        let rate = SimConfig::DEFAULT.tick_rate;
        let spec = WeaponSpec::assault_rifle();
        let mut ws = WeaponState::new_ready(&spec);

        // Standing hipfire mobility reflects base move & hip strafe scales
        let hip = ws.mobility_factors(&spec);
        assert!((hip.forward_speed_scale - spec.mobility.move_speed_scale).abs() < 1e-4);
        assert!((hip.strafe_speed_scale - spec.mobility.hip_strafe_speed_scale).abs() < 1e-4);
        assert!(!hip.is_sprinting);

        // Holding ADS ramps ads_alpha to 1.0 and reduces forward & ADS strafe speed
        for t in 1..=25 {
            ws.step_tick(
                &spec,
                1,
                t,
                WeaponInput {
                    ads: true,
                    is_grounded: true,
                    allow_combat: true,
                    ..WeaponInput::default()
                },
                rate,
            );
        }
        assert!((ws.ads_alpha - 1.0).abs() < 1e-4);
        let ads_mob = ws.mobility_factors(&spec);
        assert!((ads_mob.forward_speed_scale - spec.mobility.ads_move_speed_scale).abs() < 1e-3);
        assert!((ads_mob.strafe_speed_scale - spec.mobility.ads_strafe_speed_scale).abs() < 1e-3);

        // Sprinting forward on ground activates sprint speed, cancels ADS, and enforces sprint-to-fire
        let sprint_in = WeaponInput {
            sprint: true,
            ads: true,
            move_forward: 1.0,
            is_grounded: true,
            allow_combat: true,
            ..WeaponInput::default()
        };
        ws.step_tick(&spec, 1, 26, sprint_in, rate);
        let sp = ws.mobility_factors(&spec);
        assert!(sp.is_sprinting);
        assert!((sp.forward_speed_scale - spec.mobility.sprint_speed_scale).abs() < 1e-4);
        assert!(ws.ads_alpha < 1.0, "sprint must drop ADS");

        // Trying to fire immediately out of sprint is delayed by sprint_to_fire_ticks
        let stf = spec.sprint_to_fire_ticks(rate);
        assert!(stf >= 4);
        let immediate = ws.step_tick(
            &spec,
            1,
            27,
            WeaponInput {
                fire: true,
                is_grounded: true,
                allow_combat: true,
                ..WeaponInput::default()
            },
            rate,
        );
        assert!(immediate.fired.is_none(), "sprint-to-fire delay must block instant shot");

        // Wait out sprint-to-fire, then fire -> firing strafe slowdown applies
        let mut fired = false;
        for t in 28..=(28 + u32::from(stf) + 2) {
            if ws
                .step_tick(
                    &spec,
                    1,
                    t,
                    WeaponInput {
                        fire: true,
                        is_grounded: true,
                        allow_combat: true,
                        ..WeaponInput::default()
                    },
                    rate,
                )
                .fired
                .is_some()
            {
                fired = true;
                break;
            }
        }
        assert!(fired);
        let firing_mob = ws.mobility_factors(&spec);
        assert!(firing_mob.strafe_speed_scale <= spec.mobility.firing_strafe_speed_scale + 1e-3);
        assert!(firing_mob.forward_speed_scale <= spec.mobility.firing_move_speed_scale + 1e-3);
    }

    #[test]
    fn weapon_spread_recoil_models_and_ballistics_falloff() {
        let rate = SimConfig::DEFAULT.tick_rate;
        let spec = WeaponSpec::assault_rifle();
        let mut ws = WeaponState::new_ready(&spec);

        // Bloom spread: ADS < hip stand < hip moving < airborne
        let hip_stand = ws.current_spread_deg(&spec, 0.0, true);
        let hip_move = ws.current_spread_deg(&spec, 1.0, true);
        let hip_air = ws.current_spread_deg(&spec, 1.0, false);
        ws.ads_alpha = 1.0;
        let ads_stand = ws.current_spread_deg(&spec, 0.0, true);
        assert!(ads_stand < hip_stand && hip_stand < hip_move && hip_move < hip_air);

        // Deterministic seeded spread + recoil kick/drift + centerspeed recovery
        let mut a = WeaponState::new_ready(&spec);
        let mut b = WeaponState::new_ready(&spec);
        let fire = WeaponInput {
            fire: true,
            ads: true,
            is_grounded: true,
            allow_combat: true,
            ..WeaponInput::default()
        };
        let out_a = a.step_tick(&spec, 42, 100, fire, rate).fired.expect("shot a");
        let out_b = b.step_tick(&spec, 42, 100, fire, rate).fired.expect("shot b");
        assert_eq!(out_a, out_b, "identical inputs/peer/tick must produce identical spread & recoil");
        assert!(a.recoil_pitch_rad > 0.0, "firing must kick pitch upward");
        assert!(a.bloom_deg > 0.0, "firing must accumulate shot bloom");

        // Sustained firing clamps recoil & bloom within spec caps
        for t in 101..=180 {
            a.step_tick(&spec, 42, t, fire, rate);
        }
        let RecoilModel::KickAndSpring(rec) = &spec.recoil else {
            unreachable!();
        };
        assert!(a.recoil_pitch_rad <= rec.max_pitch_deg.to_radians() + 1e-4);
        assert!(a.recoil_yaw_rad.abs() <= rec.max_yaw_deg.to_radians() + 1e-4);

        // Releasing trigger recovers recoil via centerspeed back to 0 and decays bloom
        for t in 181..=300 {
            a.step_tick(
                &spec,
                42,
                t,
                WeaponInput {
                    is_grounded: true,
                    allow_combat: true,
                    ..WeaponInput::default()
                },
                rate,
            );
        }
        assert!(a.recoil_pitch_rad.abs() < 1e-4, "centerspeed must recenter pitch");
        assert!(a.recoil_yaw_rad.abs() < 1e-4, "centerspeed must recenter yaw");
        assert!(a.bloom_deg < 1e-4, "bloom must decay to zero");

        // Pattern & None recoil models + Fixed spread model
        let mut pat_spec = spec.clone();
        pat_spec.recoil = RecoilModel::Pattern {
            points: vec![(1.0, 0.5), (1.5, -0.5)],
            reset_ticks: 16,
            centerspeed_deg_per_sec: 12.0,
            visual_kick_z_m: 0.01,
            visual_kick_pitch_deg: 0.5,
        };
        pat_spec.spread = SpreadModel::Fixed { deg: 0.0 };
        let mut pw = WeaponState::new_ready(&pat_spec);
        let p_shot = pw
            .step_tick(&pat_spec, 1, 1, fire, rate)
            .fired
            .expect("pattern shot");
        assert!((p_shot.spread_yaw_rad).abs() < 1e-6);
        assert!((p_shot.kick_pitch_rad - 1.0f32.to_radians()).abs() < 1e-4);

        // Ballistics damage falloff & headshot multiplier
        assert_eq!(spec.ballistics.compute_damage(10.0, false), 28);
        assert_eq!(spec.ballistics.compute_damage(10.0, true), 42);
        let mid_dmg = spec.ballistics.compute_damage(46.5, false);
        let far_dmg = spec.ballistics.compute_damage(100.0, false);
        assert!(mid_dmg < 28 && mid_dmg > far_dmg);
        assert_eq!(far_dmg, (28.0 * spec.ballistics.min_damage_scale).round() as i32);
    }

    #[test]
    fn weapon_snapshot_state_round_trip_and_invalid_boundaries() {
        let rate = SimConfig::DEFAULT.tick_rate;
        let reg = WeaponRegistry::builtin_default();
        assert!(reg.contains(WeaponId::ASSAULT_RIFLE));
        assert!(!reg.contains(WeaponId::from_u8(99)));

        let ar_spec = reg.spec(WeaponId::ASSAULT_RIFLE).unwrap();
        let mut ws = WeaponState::new_ready(ar_spec);
        ws.ammo_in_mag = 17;
        ws.ammo_reserve = 83;
        ws.ads_alpha = 0.75;
        ws.phase = WeaponPhase::Reloading {
            ticks_left: 40,
            total_ticks: 112,
            is_empty: false,
        };

        let snap = ws.to_snapshot_state();
        assert_eq!(snap.ammo_in_mag, 17);
        assert_eq!(snap.ammo_reserve, 83);
        assert_eq!(snap.phase_kind, WEAPON_PHASE_RELOADING_TACTICAL);
        assert_eq!(snap.phase_ticks_left, 40);

        let mut restored = WeaponState::new_ready(ar_spec);
        restored.apply_snapshot_state(snap, &reg, rate);
        assert_eq!(restored.ammo_in_mag, 17);
        assert_eq!(restored.ammo_reserve, 83);
        assert!((restored.ads_alpha - 0.75).abs() < 0.01);
        assert!(matches!(
            restored.phase,
            WeaponPhase::Reloading {
                ticks_left: 40,
                is_empty: false,
                ..
            }
        ));
    }

    #[test]
    fn unit2_input_buttons_pmove_mobility_weapon_delta_and_prediction() {
        let cfg = SimConfig::DEFAULT;

        // 1. InputButtons round-trip cleanly; unknown upper bits masked
        let raw_bits = InputButtons::from_bits_truncate(0xFFFF);
        assert!(raw_bits.contains(InputButtons::JUMP));
        assert!(raw_bits.contains(InputButtons::FIRE));
        assert!(raw_bits.contains(InputButtons::ADS));
        assert!(raw_bits.contains(InputButtons::RELOAD));
        assert!(raw_bits.contains(InputButtons::SPRINT));
        assert!(raw_bits.contains(InputButtons::ABILITY_PRIMARY));
        assert!(raw_bits.contains(InputButtons::WEAPON_SWITCH));
        assert!(raw_bits.contains(InputButtons::CROUCH));
        assert!(raw_bits.contains(InputButtons::PRONE));
        assert!(raw_bits.contains(InputButtons::MELEE));
        assert!(raw_bits.contains(InputButtons::DIVE));
        assert!(raw_bits.contains(InputButtons::LEAN_LEFT));
        assert!(raw_bits.contains(InputButtons::LEAN_RIGHT));
        assert_eq!(raw_bits.bits(), 0b0001_1111_1111_1111);

        let cmd = PlayerInputCmd {
            tick: 12,
            client_view_tick: 10,
            move_right: 0.5,
            move_forward: 1.0,
            yaw: 0.25,
            pitch: -0.1,
            buttons: InputButtons::ADS.union(InputButtons::RELOAD).union(InputButtons::SPRINT),
            subtick_shot: None,
            weapon_switch_slot: None,
        };
        let wire = cmd.to_bytes();
        assert_eq!(wire.len(), PlayerInputCmd::BASE_WIRE_SIZE);
        let decoded = PlayerInputCmd::try_from_bytes(&wire, &cfg).expect("decode cmd");
        assert_eq!(decoded.buttons, cmd.buttons);

        // 2. PMove::step_velocity_with_mobility: default (1.0/1.0) matches step_velocity bit-for-bit;
        //    ADS strafe is slower than hip strafe; sprint forward exceeds base ground cap.
        let dt = cfg.tick_delta();
        let fwd_cmd = PlayerInputCmd {
            move_forward: 1.0,
            move_right: 0.0,
            buttons: InputButtons::NONE,
            ..cmd
        };
        let strafe_cmd = PlayerInputCmd {
            move_forward: 0.0,
            move_right: 1.0,
            buttons: InputButtons::NONE,
            ..cmd
        };
        let base_v = PMove::step_velocity(Vec3::ZERO, true, fwd_cmd, dt, &cfg);
        let mob_default_v = PMove::step_velocity_with_mobility(
            Vec3::ZERO,
            true,
            fwd_cmd,
            dt,
            &cfg,
            WeaponMobilityFactors::default(),
        );
        assert_eq!(base_v, mob_default_v);

        let mut sprint_v = Vec3::ZERO;
        let mut ads_strafe_v = Vec3::ZERO;
        let mut hip_strafe_v = Vec3::ZERO;
        let sprint_mob = WeaponMobilityFactors {
            forward_speed_scale: 1.32,
            strafe_speed_scale: 0.90,
            is_sprinting: true,
        };
        let ads_mob = WeaponMobilityFactors {
            forward_speed_scale: 0.72,
            strafe_speed_scale: 0.64,
            is_sprinting: false,
        };
        let hip_mob = WeaponMobilityFactors {
            forward_speed_scale: 0.94,
            strafe_speed_scale: 0.90,
            is_sprinting: false,
        };
        for _ in 0..90 {
            sprint_v = PMove::step_velocity_with_mobility(sprint_v, true, fwd_cmd, dt, &cfg, sprint_mob);
            ads_strafe_v = PMove::step_velocity_with_mobility(ads_strafe_v, true, strafe_cmd, dt, &cfg, ads_mob);
            hip_strafe_v = PMove::step_velocity_with_mobility(hip_strafe_v, true, strafe_cmd, dt, &cfg, hip_mob);
        }
        assert!(PMove::horizontal_speed(sprint_v) > cfg.max_ground_speed * 1.25);
        assert!(PMove::horizontal_speed(ads_strafe_v) < PMove::horizontal_speed(hip_strafe_v) * 0.8);

        // 3. SnapshotHistory MASK_WEAPON delta: 0 extra bytes when idle, 7 bytes on weapon change,
        //    and rejects invalid WeaponId / phase_kind bytes at the boundary.
        let mut srv_hist = SnapshotHistory::new(8);
        let mut cli_hist = SnapshotHistory::new(8);
        let base_snap = PlayerSnapshot {
            peer_id: 1,
            server_tick: 1,
            last_processed_input_tick: 1,
            position: Vec3::ZERO,
            velocity: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            is_grounded: true,
            health: 100,
            is_alive: true,
            kills: 0,
            deaths: 0,
            server_input_buffer_depth: 1,
            echoed_client_time_ms: 100,
            weapon: WeaponSnapshotState::default(),
            ability: AbilitySnapshotState::default(),
            stance: StanceSnapshotState::default(),
        };
        srv_hist.record_server_snapshot(1, &[base_snap]);
        let kf = srv_hist.encode_for_peer(1, 0);
        let d1 = cli_hist.decode_and_apply(&kf).unwrap().unwrap();
        assert_eq!(d1.players[0].weapon, WeaponSnapshotState::default());

        let mut fired_snap = base_snap;
        fired_snap.server_tick = 2;
        fired_snap.weapon = WeaponSnapshotState {
            weapon_id: WeaponId::ASSAULT_RIFLE,
            active_slot: 0,
            ammo_in_mag: 29,
            ammo_reserve: 120,
            phase_kind: WEAPON_PHASE_READY,
            phase_ticks_left: 0,
            ads_q: 128,
        };
        srv_hist.record_server_snapshot(2, &[fired_snap]);
        let weapon_delta = srv_hist.encode_for_peer(2, 1);
        let d2 = cli_hist.decode_and_apply(&weapon_delta).unwrap().unwrap();
        assert_eq!(d2.players[0].weapon, fired_snap.weapon);

        // Arbitrary data-driven u8 weapon_id decodes cleanly (offset: 11 hdr + 8 peer + 2 mask = 21)
        let mut custom_weapon_id = weapon_delta.clone();
        custom_weapon_id[21] = 99;
        let mut fresh_cli = SnapshotHistory::new(8);
        fresh_cli.decode_and_apply(&kf).unwrap();
        let d_custom = fresh_cli.decode_and_apply(&custom_weapon_id).unwrap().unwrap();
        assert_eq!(d_custom.players[0].weapon.weapon_id, WeaponId::from_u8(99));

        // Corrupt phase_kind byte (offset 21 + 5 = 26)
        let mut bad_phase = weapon_delta.clone();
        bad_phase[26] = 7;
        let mut fresh_cli2 = SnapshotHistory::new(8);
        fresh_cli2.decode_and_apply(&kf).unwrap();
        assert_eq!(
            fresh_cli2.decode_and_apply(&bad_phase).unwrap_err(),
            DecodeError::InvalidEnumValue(7)
        );

        // 4. ClientPredictionBuffer::reconcile_with_weapon flags ammo divergence even when pos/vel match
        let reg = WeaponRegistry::builtin_default();
        let ar_spec = reg.spec(WeaponId::ASSAULT_RIFLE).unwrap();
        let mut pred = ClientPredictionBuffer::new(cfg);
        let mut w_base = WeaponState::new_ready(ar_spec);
        w_base.apply_snapshot_state(base_snap.weapon, &reg, cfg.tick_rate);
        pred.record_with_weapon(cmd, Vec3::ZERO, Vec3::ZERO, w_base);
        let outcome = pred.reconcile_with_weapon(cmd.tick, Vec3::ZERO, Vec3::ZERO, fired_snap.weapon);
        assert!(matches!(
            outcome,
            ReconcileOutcome::CorrectionNeeded {
                acked_weapon: Some(_),
                ..
            }
        ));
    }

    #[test]
    fn unit2_settings_ads_mode_sens_scale_and_legacy_bind_migration() {
        let mut s = UserSettings::default();
        assert_eq!(s.ads_mode, AdsMode::Hold);
        assert!((s.ads_sens_scale - DEFAULT_ADS_SENS_SCALE).abs() < 1e-4);
        assert_eq!(s.keybinds.get(KeybindAction::Aim), InputBinding::MouseButton(2));
        assert_eq!(s.keybinds.get(KeybindAction::Reload), InputBinding::Key(b'R' as u32));
        assert_eq!(s.keybinds.get(KeybindAction::Sprint), InputBinding::Key(KEY_SHIFT));

        s.ads_mode = AdsMode::Toggle;
        s.ads_sens_scale = 0.55;
        let serialized = s.to_cfg_string();
        let (parsed, warnings) = UserSettings::from_cfg_str(&serialized);
        assert!(warnings.is_empty(), "unexpected warnings: {warnings:?}");
        assert_eq!(parsed.ads_mode, AdsMode::Toggle);
        assert!((parsed.ads_sens_scale - 0.55).abs() < 1e-3);

        // Legacy Phase 4/5 INI keys `spectate_free` and `move_down` migrate cleanly into Aim & Sprint
        let legacy_ini = "\
version = 1
[controls]
ads_mode = bogus
ads_sens_scale = 99.0
[binds]
spectate_free = Mouse:3
move_down = Key:C
";
        let (migrated, mig_warnings) = UserSettings::from_cfg_str(legacy_ini);
        assert_eq!(mig_warnings.len(), 2, "invalid ads_mode & ads_sens_scale should warn");
        assert_eq!(migrated.ads_mode, AdsMode::Hold);
        assert!((migrated.ads_sens_scale - DEFAULT_ADS_SENS_SCALE).abs() < 1e-4);
        assert_eq!(migrated.keybinds.get(KeybindAction::Aim), InputBinding::MouseButton(3));
        assert_eq!(migrated.keybinds.get(KeybindAction::Sprint), InputBinding::Key(b'C' as u32));
    }

    #[test]
    fn phase6_reconcile_restores_full_acked_weapon_state_without_doubling_recoil() {
        let cfg = SimConfig::DEFAULT;
        let reg = WeaponRegistry::builtin_default();
        let ar_spec = reg.spec(WeaponId::ASSAULT_RIFLE).unwrap();
        let mut pred = ClientPredictionBuffer::new(cfg);
        let mut w = WeaponState::new_ready(ar_spec);

        let fire_input = WeaponInput {
            fire: true,
            ads: true,
            is_grounded: true,
            allow_combat: true,
            ..WeaponInput::default()
        };

        // Predict 10 ticks of sustained full-auto firing
        let mut server_snap_t3 = WeaponSnapshotState::default();
        let mut expected_w_t3 = w;
        for tick in 1..=10u32 {
            let cmd = PlayerInputCmd {
                tick,
                client_view_tick: tick,
                move_right: 0.0,
                move_forward: 0.0,
                yaw: 0.0,
                pitch: 0.0,
                buttons: InputButtons::from_bits_truncate(
                    InputButtons::FIRE.bits() | InputButtons::ADS.bits(),
                ),
                subtick_shot: None,
                weapon_switch_slot: None,
            };
            w.step_tick(ar_spec, 2, tick, fire_input, cfg.tick_rate);
            if tick == 3 {
                server_snap_t3 = w.to_snapshot_state();
                expected_w_t3 = w;
            }
            pred.record_with_weapon(cmd, Vec3::new(tick as f32, 0.0, 0.0), Vec3::ZERO, w);
        }
        let expected_final = w;

        // Force a position-only server rollback at tick 3 (same weapon snapshot as predicted)
        let ReconcileOutcome::CorrectionNeeded {
            replay_inputs,
            acked_weapon,
            ..
        } = pred.reconcile_with_weapon(3, Vec3::new(9.0, 0.0, 0.0), Vec3::ZERO, server_snap_t3)
        else {
            panic!("expected position correction");
        };
        assert_eq!(replay_inputs.len(), 7);
        let restored_base = acked_weapon.expect("acked_weapon must be returned for tick 3");
        assert_eq!(restored_base.shot_seq, expected_w_t3.shot_seq);
        assert_eq!(restored_base.fire_cooldown_milli, expected_w_t3.fire_cooldown_milli);

        // Replay ticks 4..=10 from acked_weapon + apply_snapshot_state -> exact match to original tick 10
        let mut replayed = restored_base;
        replayed.apply_snapshot_state(server_snap_t3, &reg, cfg.tick_rate);
        for cmd in replay_inputs {
            replayed.step_tick(ar_spec, 2, cmd.tick, fire_input, cfg.tick_rate);
        }
        assert_eq!(replayed.ammo_in_mag, expected_final.ammo_in_mag);
        assert_eq!(replayed.shot_seq, expected_final.shot_seq);
        assert!(
            (replayed.recoil_pitch_rad - expected_final.recoil_pitch_rad).abs() < 1e-5,
            "recoil pitch must not double-accumulate on rollback: {} vs {}",
            replayed.recoil_pitch_rad,
            expected_final.recoil_pitch_rad
        );
        assert!((replayed.bloom_deg - expected_final.bloom_deg).abs() < 1e-5);
    }

    #[test]
    fn phase6_demo_rejects_mismatched_protocol_version() {
        let header = DemoHeader {
            format_version: DEMO_FORMAT_VERSION,
            protocol_version: PROTOCOL_VERSION.saturating_sub(1),
            tick_rate: 64,
            weapon_content_hash: WeaponRegistry::builtin_default().content_hash(),
            server_name: "Legacy v4".to_string(),
            map_id: DEFAULT_MAP_ID.to_string(),
            match_config: MatchConfig::DEFAULT,
        };
        let bytes = DemoEncoder::encode_recording(
            &header,
            &[DemoFrame {
                tick: 1,
                event: DemoEvent::Killfeed("legacy".to_string()),
            }],
        );
        assert_eq!(
            DemoRecording::decode_bytes(&bytes).unwrap_err(),
            DemoError::UnsupportedProtocolVersion {
                expected: PROTOCOL_VERSION,
                actual: PROTOCOL_VERSION - 1,
            }
        );
        assert_eq!(
            DemoRecording::inspect_summary(&bytes).unwrap_err(),
            DemoError::UnsupportedProtocolVersion {
                expected: PROTOCOL_VERSION,
                actual: PROTOCOL_VERSION - 1,
            }
        );
    }

    #[test]
    fn phase6_recoil_recenters_during_empty_reload_and_semiauto_hold() {
        let tick_rate = 64;
        let ar_spec = WeaponSpec::assault_rifle();

        // 1. Holding fire through an empty-mag auto-reload still recovers recoil via centerspeed
        let mut w = WeaponState::new_ready(&ar_spec);
        w.ammo_in_mag = 2;
        let hold_fire = WeaponInput {
            fire: true,
            is_grounded: true,
            allow_combat: true,
            ..WeaponInput::default()
        };
        let mut peak_recoil = 0.0f32;
        let mut entered_reload = false;
        for t in 1..=80u32 {
            let out = w.step_tick(&ar_spec, 1, t, hold_fire, tick_rate);
            peak_recoil = peak_recoil.max(w.recoil_pitch_rad);
            if out.started_reload {
                entered_reload = true;
            }
        }
        assert!(entered_reload, "holding fire on empty mag should start auto-reload");
        assert!(peak_recoil > 0.0, "firing 2 shots must build positive recoil");
        assert!(
            w.recoil_pitch_rad < 1e-4,
            "recoil should recover to ~0 during reload even with fire held, got {}",
            w.recoil_pitch_rad
        );

        // 2. SemiAuto weapon recovers recoil while trigger remains held after single shot
        let mut semi_spec = ar_spec.clone();
        semi_spec.fire.mode = FireMode::SemiAuto;
        let mut semi = WeaponState::new_ready(&semi_spec);
        let first = semi.step_tick(&semi_spec, 1, 1, hold_fire, tick_rate);
        assert!(first.fired.is_some());
        let after_shot_recoil = semi.recoil_pitch_rad;
        assert!(after_shot_recoil > 0.0);
        for t in 2..=32u32 {
            let out = semi.step_tick(&semi_spec, 1, t, hold_fire, tick_rate);
            assert!(out.fired.is_none(), "SemiAuto must not refire while trigger held");
        }
        assert!(
            semi.recoil_pitch_rad < 1e-4,
            "SemiAuto recoil must recover while trigger is held, got {}",
            semi.recoil_pitch_rad
        );
    }

    #[test]
    fn phase7_video_settings_resolution_render_scale_and_msaa_round_trip() {
        // 1. Defaults match project.godot (1280x720, 100% render scale, 4x MSAA)
        let mut s = UserSettings::default();
        assert_eq!(s.resolution, DisplayResolution::new(1280, 720));
        assert!((s.render_scale - DEFAULT_RENDER_SCALE).abs() < 1e-5);
        assert_eq!(s.msaa_3d, MsaaQuality::X4);

        // 2. Every curated preset round-trips cleanly via INI token
        for preset in DisplayResolution::PRESETS {
            let token = preset.to_cfg_string();
            assert_eq!(DisplayResolution::from_cfg_str(&token), Some(preset));
        }
        assert_eq!(
            DisplayResolution::from_cfg_str("1440x900"),
            Some(DisplayResolution::new(1440, 900))
        );
        assert_eq!(DisplayResolution::from_cfg_str("320x200"), None);
        assert_eq!(DisplayResolution::from_cfg_str("9999x9999"), None);
        assert_eq!(DisplayResolution::from_cfg_str("bogus"), None);

        // 3. Full INI round-trip for updated [video] fields
        s.resolution = DisplayResolution::new(1920, 1080);
        s.render_scale = 0.75;
        s.msaa_3d = MsaaQuality::X2;
        let ini = s.to_cfg_string();
        assert!(ini.contains("# Trigger user configuration"));
        assert!(ini.contains("resolution = 1920x1080"));
        assert!(ini.contains("render_scale = 0.75"));
        assert!(ini.contains("msaa_3d = 2x"));
        let (parsed, warnings) = UserSettings::from_cfg_str(&ini);
        assert!(warnings.is_empty(), "unexpected warnings: {warnings:?}");
        assert_eq!(parsed.resolution, DisplayResolution::new(1920, 1080));
        assert!((parsed.render_scale - 0.75).abs() < 1e-3);
        assert_eq!(parsed.msaa_3d, MsaaQuality::X2);

        // 4. Backward compatibility: Phase 4-6 [video] missing new keys loads with zero warnings
        let legacy_ini = "\
version = 1
[video]
fov_deg = 110.0
window_mode = borderless
vsync = true
max_fps = 240
";
        let (legacy, legacy_warnings) = UserSettings::from_cfg_str(legacy_ini);
        assert!(
            legacy_warnings.is_empty(),
            "legacy [video] should produce zero warnings: {legacy_warnings:?}"
        );
        assert_eq!(legacy.resolution, DisplayResolution::DEFAULT);
        assert!((legacy.render_scale - DEFAULT_RENDER_SCALE).abs() < 1e-5);
        assert_eq!(legacy.msaa_3d, MsaaQuality::X4);

        // 5. Invalid boundaries produce warnings and retain safe defaults; sanitized() clamps
        let bad_ini = "\
version = 1
[video]
resolution = 320x200
render_scale = 2.5
msaa_3d = 16x
";
        let (fallback, bad_warnings) = UserSettings::from_cfg_str(bad_ini);
        assert_eq!(bad_warnings.len(), 3, "expected 3 warnings: {bad_warnings:?}");
        assert_eq!(fallback.resolution, DisplayResolution::DEFAULT);
        assert!((fallback.render_scale - DEFAULT_RENDER_SCALE).abs() < 1e-5);
        assert_eq!(fallback.msaa_3d, MsaaQuality::X4);

        let mut extreme = UserSettings {
            resolution: DisplayResolution::new(100, 100),
            render_scale: f32::NAN,
            ..UserSettings::default()
        };
        extreme = extreme.sanitized();
        assert_eq!(
            extreme.resolution,
            DisplayResolution::new(DisplayResolution::MIN_WIDTH, DisplayResolution::MIN_HEIGHT)
        );
        assert!((extreme.render_scale - DEFAULT_RENDER_SCALE).abs() < 1e-5);

        let clamped_low = UserSettings {
            render_scale: 0.1,
            ..UserSettings::default()
        }
        .sanitized();
        assert!((clamped_low.render_scale - MIN_RENDER_SCALE).abs() < 1e-5);
        let clamped_high = UserSettings {
            render_scale: 5.0,
            ..UserSettings::default()
        }
        .sanitized();
        assert!((clamped_high.render_scale - MAX_RENDER_SCALE).abs() < 1e-5);
    }

    #[test]
    fn phase8_unit1_map_registry_control_point_and_team_modes() {
        // 1. MapRegistry lookup, defaults, and slug validation
        assert_eq!(REGISTERED_MAPS.len(), 2);
        assert_eq!(default_map().id, "arena_bridge");
        let courtyard = find_map("ARENA_COURTYARD").expect("case-insensitive map lookup");
        assert_eq!(courtyard.id, "arena_courtyard");
        assert_eq!(courtyard.scene_path, "res://scenes/arena_courtyard.tscn");
        assert!(find_map("../etc/passwd").is_none());
        assert_eq!(sanitize_map_id("bogus_map"), DEFAULT_MAP_ID);
        assert_eq!(sanitize_map_id("arena_courtyard"), "arena_courtyard");

        // 2. TeamDeathmatchRules: balanced team assignment, friendly-fire off, team scoring & win
        let tdm_cfg = MatchConfig {
            mode_id: MODE_TEAM_DEATHMATCH,
            score_limit: 2,
            min_players: 2,
            warmup_duration_sec: 5,
            countdown_duration_sec: 1,
            match_duration_sec: 60,
            post_match_duration_sec: 5,
        };
        let mut tdm = MatchController::for_mode(tdm_cfg, 64);
        assert!(tdm.is_team_mode());
        assert!(!tdm.uses_control_point());
        let t1 = tdm.add_peer_auto_team(10, PeerRole::Active);
        let t2 = tdm.add_peer_auto_team(20, PeerRole::Active);
        let t3 = tdm.add_peer_auto_team(30, PeerRole::Active);
        assert_eq!(t1, TEAM_ALPHA);
        assert_eq!(t2, TEAM_BRAVO);
        assert_eq!(t3, TEAM_ALPHA);
        assert!(!tdm.can_damage(10, 30), "friendly fire must be disabled in TDM");
        assert!(tdm.can_damage(10, 20), "opposing team damage must be allowed in TDM");

        assert_eq!(tdm.force_start(), MatchTransition::EnteredCountdown);
        for _ in 0..64 {
            tdm.step_tick();
        }
        assert_eq!(tdm.phase(), MatchPhase::Live);

        // Friendly elimination does not score; opposing elimination scores +1 for Alpha
        assert_eq!(
            tdm.record_event(MatchEvent::Elimination {
                killer_id: 10,
                victim_id: 30,
                is_headshot: false,
            }),
            MatchTransition::None
        );
        assert_eq!(tdm.snapshot().team_scores, [0, 0]);
        assert_eq!(
            tdm.record_event(MatchEvent::Elimination {
                killer_id: 10,
                victim_id: 20,
                is_headshot: true,
            }),
            MatchTransition::None
        );
        assert_eq!(tdm.snapshot().team_scores, [1, 0]);
        assert_eq!(
            tdm.record_event(MatchEvent::Elimination {
                killer_id: 30,
                victim_id: 20,
                is_headshot: false,
            }),
            MatchTransition::EnteredPostMatch {
                outcome: MatchOutcome::TeamWin {
                    team_id: TEAM_ALPHA
                },
                reason: MatchEndReason::ScoreLimit,
            }
        );

        // 3. TeamControlPointRules + ControlPointState: capture (~3s), contest pauses, hold ticks +1/s
        let cp_cfg = MatchConfig {
            mode_id: MODE_TEAM_CONTROL_POINT,
            score_limit: 2,
            min_players: 2,
            warmup_duration_sec: 5,
            countdown_duration_sec: 1,
            match_duration_sec: 60,
            post_match_duration_sec: 5,
        };
        let mut cp = MatchController::for_mode(cp_cfg, 64);
        assert!(cp.is_team_mode());
        assert!(cp.uses_control_point());
        cp.add_peer_auto_team(1, PeerRole::Active);
        cp.add_peer_auto_team(2, PeerRole::Active);
        cp.force_start();
        for _ in 0..64 {
            cp.step_tick();
        }
        assert_eq!(cp.phase(), MatchPhase::Live);

        // Contested zone does not advance capture
        cp.step_control_point(1, 1, 1);
        assert!(cp.snapshot().objective_contested);
        assert_eq!(cp.snapshot().objective_progress, 0);

        // Uncontested Alpha capture over 192 ticks (3.0s at 64 Hz) flips ownership to Alpha
        for _ in 0..192 {
            cp.step_control_point(1, 0, 1);
        }
        let s_cap = cp.snapshot();
        assert_eq!(s_cap.objective_owner, TEAM_ALPHA);
        assert!(!s_cap.objective_contested);
        assert_eq!(s_cap.objective_progress, 100);

        // Holding for 128 ticks (2.0s) ticks 2 objective points -> Alpha wins
        let mut final_tr = MatchTransition::None;
        for _ in 0..128 {
            let tr = cp.step_control_point(0, 0, 0);
            if tr != MatchTransition::None {
                final_tr = tr;
            }
        }
        assert_eq!(
            final_tr,
            MatchTransition::EnteredPostMatch {
                outcome: MatchOutcome::TeamWin {
                    team_id: TEAM_ALPHA
                },
                reason: MatchEndReason::ScoreLimit,
            }
        );
        assert_eq!(cp.snapshot().team_scores, [2, 0]);
    }

    #[test]
    fn phase8_unit2_protocol_v6_demo_server_ops_and_ui_router() {
        assert_eq!(PROTOCOL_VERSION, 12);

        // 1. Welcome with map_id + MapChange + MatchState objective fields round-trip
        let welcome = ServerMessage::Welcome {
            accepted: true,
            protocol_version: PROTOCOL_VERSION,
            assigned_peer_id: 2,
            server_tick: 120,
            map_id: "arena_courtyard".to_string(),
            reason: String::new(),
            roster: vec![(1, "Host".to_string()), (2, "Guest".to_string())],
            movement: Box::new(MovementConfig::arena()),
        };
        let w_wire = ProtocolCodec::encode_server(&welcome);
        assert_eq!(ProtocolCodec::try_decode_server(&w_wire).unwrap(), welcome);

        let map_change = ServerMessage::MapChange {
            map_id: "arena_bridge".to_string(),
            mode_id: MODE_TEAM_CONTROL_POINT,
            server_tick: 512,
        };
        let mc_wire = ProtocolCodec::encode_server(&map_change);
        assert_eq!(
            ProtocolCodec::try_decode_server(&mc_wire).unwrap(),
            map_change
        );

        let bad_mc = ProtocolCodec::encode_server(&ServerMessage::MapChange {
            map_id: "../bad".to_string(),
            mode_id: MODE_FFA_DEATHMATCH,
            server_tick: 1,
        });
        assert!(ProtocolCodec::try_decode_server(&bad_mc).is_err());

        let ms = ServerMessage::MatchState(MatchStateSnapshot {
            mode_id: MODE_TEAM_CONTROL_POINT,
            phase: MatchPhase::Live,
            phase_ticks_remaining: 1920,
            score_limit: 60,
            min_players: 2,
            outcome: MatchOutcome::None,
            team_scores: [14, 9],
            round_number: 2,
            objective_owner: TEAM_ALPHA,
            objective_capturing: TEAM_BRAVO,
            objective_progress: 45,
            objective_contested: true,
        });
        let ms_wire = ProtocolCodec::encode_server(&ms);
        assert_eq!(ProtocolCodec::try_decode_server(&ms_wire).unwrap(), ms);

        // 2. DemoHeader preserves map_id cleanly
        let header = DemoHeader {
            format_version: DEMO_FORMAT_VERSION,
            protocol_version: PROTOCOL_VERSION,
            tick_rate: 64,
            weapon_content_hash: WeaponRegistry::builtin_default().content_hash(),
            server_name: "Trigger Courtyard".to_string(),
            map_id: "arena_courtyard".to_string(),
            match_config: MatchConfig {
                mode_id: MODE_TEAM_DEATHMATCH,
                ..MatchConfig::DEFAULT
            },
        };
        let demo_bytes = DemoEncoder::encode_recording(
            &header,
            &[DemoFrame {
                tick: 1,
                event: DemoEvent::Killfeed("test".to_string()),
            }],
        );
        let decoded = DemoRecording::decode_bytes(&demo_bytes).expect("decode demo v6");
        assert_eq!(decoded.header.map_id, "arena_courtyard");
        assert_eq!(decoded.header.match_config.mode_id, MODE_TEAM_DEATHMATCH);

        // 3. ServerConfig map_id + mode_id INI & CLI precedence + AdminCommand map/mode
        let mut srv = ServerConfig::default();
        assert_eq!(srv.map_id, DEFAULT_MAP_ID);
        let cli_warns = srv.apply_cli_args(["--map=arena_courtyard", "--mode=control"]);
        assert!(cli_warns.is_empty(), "unexpected cli warnings: {cli_warns:?}");
        assert_eq!(srv.map_id, "arena_courtyard");
        assert_eq!(srv.match_config.mode_id, MODE_TEAM_CONTROL_POINT);
        let cfg_ini = srv.to_cfg_string();
        let (parsed_srv, cfg_warns) = ServerConfig::from_cfg_str(&cfg_ini);
        assert!(cfg_warns.is_empty(), "unexpected cfg warnings: {cfg_warns:?}");
        assert_eq!(parsed_srv.map_id, "arena_courtyard");
        assert_eq!(parsed_srv.match_config.mode_id, MODE_TEAM_CONTROL_POINT);

        assert_eq!(
            AdminCommand::parse("map arena_courtyard"),
            Ok(AdminCommand::Map {
                map_id: "arena_courtyard".to_string()
            })
        );
        assert!(AdminCommand::parse("map nonexistent_map").is_err());
        assert_eq!(
            AdminCommand::parse("mode tdm"),
            Ok(AdminCommand::Mode {
                mode_id: MODE_TEAM_DEATHMATCH
            })
        );
        assert_eq!(
            AdminCommand::parse("mode control"),
            Ok(AdminCommand::Mode {
                mode_id: MODE_TEAM_CONTROL_POINT
            })
        );
        assert!(AdminCommand::parse("mode bogus").is_err());

        // 4. UiRouter exposes all 3 playable modes + map selection
        assert_eq!(REGISTERED_MODES.len(), 3);
        assert!(REGISTERED_MODES.iter().all(|m| m.playable));
        let mut router = UiRouter::new();
        assert_eq!(router.selected_map().id, DEFAULT_MAP_ID);
        assert!(router.select_map("arena_courtyard"));
        assert_eq!(router.selected_map().id, "arena_courtyard");
        assert!(!router.select_map("unknown_map"));
        assert!(router.select_mode(MODE_TEAM_DEATHMATCH));
        assert_eq!(router.selected_mode().mode_id, MODE_TEAM_DEATHMATCH);
        assert!(router.select_mode(MODE_TEAM_CONTROL_POINT));
        assert_eq!(router.selected_mode().mode_id, MODE_TEAM_CONTROL_POINT);
    }

    #[test]
    fn phase8_review_security_and_switching_regressions() {
        // 1. is_valid_map_id_token rejects whitespace and control characters; find_map still trims user input
        assert!(!is_valid_map_id_token(""));
        assert!(!is_valid_map_id_token(" arena_bridge"));
        assert!(!is_valid_map_id_token("arena_bridge "));
        assert!(!is_valid_map_id_token("\r\narena_bridge\n"));
        assert!(!is_valid_map_id_token("../evil"));
        assert!(find_map("  arena_bridge \n").is_some());

        let dirty_welcome = ProtocolCodec::encode_server(&ServerMessage::Welcome {
            accepted: true,
            protocol_version: PROTOCOL_VERSION,
            assigned_peer_id: 2,
            server_tick: 10,
            map_id: "\r\narena_bridge\n ".to_string(),
            reason: String::new(),
            roster: vec![],
            movement: Box::new(MovementConfig::default()),
        });
        assert!(ProtocolCodec::try_decode_server(&dirty_welcome).is_err());

        let dirty_mc = ProtocolCodec::encode_server(&ServerMessage::MapChange {
            map_id: " arena_courtyard\n".to_string(),
            mode_id: MODE_TEAM_DEATHMATCH,
            server_tick: 42,
        });
        assert!(ProtocolCodec::try_decode_server(&dirty_mc).is_err());

        // 2. DemoHeader.map_id rejects invalid/control/traversal tokens in decode_bytes & inspect_summary
        for bad_map in ["", "../evil", "\r\narena_bridge\n"] {
            let bad_header = DemoHeader {
                format_version: DEMO_FORMAT_VERSION,
                protocol_version: PROTOCOL_VERSION,
                tick_rate: 64,
                weapon_content_hash: WeaponRegistry::builtin_default().content_hash(),
                server_name: "BadMap".to_string(),
                map_id: bad_map.to_string(),
                match_config: MatchConfig::DEFAULT,
            };
            let bytes = DemoEncoder::encode_recording(
                &bad_header,
                &[DemoFrame {
                    tick: 1,
                    event: DemoEvent::Killfeed("x".to_string()),
                }],
            );
            assert!(DemoRecording::decode_bytes(&bytes).is_err(), "bad_map={bad_map:?}");
            assert!(DemoRecording::inspect_summary(&bytes).is_err(), "bad_map={bad_map:?}");
        }

        // 3. SnapshotHistory::decode_and_apply_min_tick rejects stale pre-MapChange keyframes without poisoning history
        let mut srv_hist = SnapshotHistory::new(SnapshotHistory::DEFAULT_CAPACITY);
        let mk_snap = |tick: u32, x: f32| PlayerSnapshot {
            peer_id: 1,
            server_tick: tick,
            last_processed_input_tick: tick,
            position: Vec3::new(x, 1.0, 0.0),
            velocity: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            is_grounded: true,
            health: 100,
            is_alive: true,
            kills: 0,
            deaths: 0,
            server_input_buffer_depth: 1,
            echoed_client_time_ms: tick * 15,
            weapon: WeaponSnapshotState::default(),
            ability: AbilitySnapshotState::default(),
            stance: StanceSnapshotState::default(),
        };
        srv_hist.record_server_snapshot(100, &[mk_snap(100, -18.0)]);
        let stale_keyframe = srv_hist.encode_for_peer(100, 0);
        srv_hist.record_server_snapshot(105, &[mk_snap(105, 14.0)]);
        let post_switch_keyframe = srv_hist.encode_for_peer(105, 0);

        let mut cli_hist = SnapshotHistory::new(SnapshotHistory::DEFAULT_CAPACITY);
        // MapChange occurred at server_tick = 102 -> tick 100 must be dropped without inserting baseline 100
        assert!(
            cli_hist
                .decode_and_apply_min_tick(&stale_keyframe, 102)
                .unwrap()
                .is_none()
        );
        // Delta referencing dropped tick 100 also cannot apply; post-switch keyframe 105 applies cleanly
        let applied = cli_hist
            .decode_and_apply_min_tick(&post_switch_keyframe, 102)
            .unwrap()
            .expect("post-switch snapshot should apply");
        assert_eq!(applied.server_tick, 105);
        assert!((applied.players[0].position.x - 14.0).abs() < 0.05);

        // 4. MatchController::switch_mode reassigns teams, preserves spectators, overrides score_limit, resets CP
        let mut ctrl = MatchController::for_mode(
            MatchConfig {
                mode_id: MODE_TEAM_CONTROL_POINT,
                score_limit: 60,
                min_players: 2,
                warmup_duration_sec: 1,
                countdown_duration_sec: 1,
                ..MatchConfig::DEFAULT
            },
            64,
        );
        ctrl.add_peer_auto_team(1, PeerRole::Active);
        ctrl.add_peer_auto_team(2, PeerRole::Active);
        ctrl.add_peer_auto_team(3, PeerRole::Spectator);
        ctrl.force_start();
        for _ in 0..64 {
            ctrl.step_tick();
        }
        assert_eq!(ctrl.phase(), MatchPhase::Live);
        for _ in 0..192 {
            ctrl.step_control_point(1, 0, 1);
        }
        assert_eq!(ctrl.snapshot().objective_owner, TEAM_ALPHA);

        assert!(ctrl.switch_mode(MODE_TEAM_DEATHMATCH, Some(20)));
        assert_eq!(ctrl.phase(), MatchPhase::Warmup);
        assert_eq!(ctrl.config().mode_id, MODE_TEAM_DEATHMATCH);
        assert_eq!(ctrl.config().score_limit, 20);
        assert_eq!(ctrl.snapshot().objective_owner, TEAM_FFA);
        assert_eq!(ctrl.snapshot().objective_progress, 0);
        assert_eq!(ctrl.peer_team(1), TEAM_ALPHA);
        assert_eq!(ctrl.peer_team(2), TEAM_BRAVO);
        assert_eq!(ctrl.peer_team(3), TEAM_FFA); // spectator stays unassigned

        // 5. Active -> Spectator -> Active rebalances teams (never produces 3v1)
        ctrl.add_peer_auto_team(4, PeerRole::Active); // Alpha (2v1)
        ctrl.add_peer_auto_team(5, PeerRole::Active); // Bravo (2v2)
        assert_eq!(ctrl.peer_team(4), TEAM_ALPHA);
        assert_eq!(ctrl.peer_team(5), TEAM_BRAVO);
        // Peer 1 (Alpha) becomes Spectator -> cleared to TEAM_FFA, teams now 1 Alpha (4) vs 2 Bravo (2,5)
        let (changed, _) = ctrl.set_peer_role(1, PeerRole::Spectator);
        assert!(changed);
        assert_eq!(ctrl.peer_team(1), TEAM_FFA);
        // Now Bravo peer 2 also leaves -> 1 Alpha (4) vs 1 Bravo (5), then peer 6 joins Alpha (2 Alpha vs 1 Bravo)
        ctrl.remove_peer(2);
        ctrl.add_peer_auto_team(6, PeerRole::Active); // Alpha (2v1: 4,6 vs 5)
        assert_eq!(ctrl.peer_team(6), TEAM_ALPHA);
        // When former Alpha peer 1 rejoins Active, they MUST balance onto Bravo (2v2), not keep Alpha (3v1)!
        let (rejoined, _) = ctrl.set_peer_role(1, PeerRole::Active);
        assert!(rejoined);
        assert_eq!(ctrl.peer_team(1), TEAM_BRAVO);

        // 6. AdminCommand::parse("map") error derives valid maps dynamically from REGISTERED_MAPS
        let usage = AdminCommand::parse("map").unwrap_err();
        let bad = AdminCommand::parse("map unknown_xyz").unwrap_err();
        for map in REGISTERED_MAPS {
            assert!(usage.contains(map.id), "usage={usage}");
            assert!(bad.contains(map.id), "bad={bad}");
        }
    }

    #[test]
    fn phase9_unit1_sidearm_arbitrary_loadout_and_ability_framework() {
        let rate = 64u32;
        let reg = WeaponRegistry::builtin_default();

        // 1. Pistol & Knife specs: SemiAuto, faster draw/holster/ADS/mobility, distinct damage & falloff
        assert_eq!(reg.len(), 3);
        assert_eq!(reg.id_by_slug("assault_rifle"), Some(WeaponId::ASSAULT_RIFLE));
        assert_eq!(reg.id_by_slug("knife"), Some(WeaponId::KNIFE));
        assert_eq!(reg.id_by_slug("pistol"), Some(WeaponId::PISTOL));
        let rifle = reg.spec(WeaponId::ASSAULT_RIFLE).unwrap();
        let pistol = reg.spec(WeaponId::PISTOL).unwrap();
        let knife = reg.spec(WeaponId::KNIFE).unwrap();
        assert_eq!(pistol.fire.mode, FireMode::SemiAuto);
        assert!(pistol.handling.draw_sec < rifle.handling.draw_sec);
        assert!(pistol.handling.holster_sec < rifle.handling.holster_sec);
        assert!(pistol.handling.ads_enter_sec < rifle.handling.ads_enter_sec);
        assert!(pistol.mobility.move_speed_scale > rifle.mobility.move_speed_scale);
        assert!(knife.mobility.move_speed_scale > pistol.mobility.move_speed_scale);
        assert!(knife.mobility.sprint_speed_scale > pistol.mobility.sprint_speed_scale);
        assert!(knife.is_melee() && !pistol.is_melee() && !rifle.is_melee());
        assert!(
            pistol.ballistics.compute_damage(5.0, false)
                > pistol.ballistics.compute_damage(45.0, false)
        );

        // 2. Arbitrary-length LoadoutState: supports 1, 2, or N (e.g. 4) slots with independent per-slot ammo
        let mut loadout = LoadoutState::new(
            &[
                WeaponId::ASSAULT_RIFLE,
                WeaponId::PISTOL,
                WeaponId::ASSAULT_RIFLE,
                WeaponId::PISTOL,
            ],
            &reg,
            rate,
        );
        assert_eq!(loadout.slot_count(), 4);
        assert_eq!(loadout.active_slot(), 0);
        assert_eq!(loadout.active().weapon_id, WeaponId::ASSAULT_RIFLE);
        assert_eq!(loadout.push_weapon(WeaponId::PISTOL, &reg), 4);
        assert_eq!(loadout.slot_count(), 5);

        // Wait out initial draw on slot 0
        for tick in 1..=40u32 {
            loadout.step_tick(&reg, 1, tick, WeaponInput::default(), None, rate);
        }
        assert_eq!(loadout.active().phase, WeaponPhase::Ready);

        // Fire 2 rounds from slot 0 (Assault Rifle 30 -> 28), then start reload and immediately swap to slot 3 (Pistol)
        let fire_in = WeaponInput {
            fire: true,
            allow_combat: true,
            is_grounded: true,
            ..WeaponInput::default()
        };
        let mut fired_shots = 0;
        for tick in 41..=52u32 {
            let out = loadout.step_tick(&reg, 1, tick, fire_in, None, rate);
            if out.fired.is_some() {
                fired_shots += 1;
            }
        }
        assert!(fired_shots >= 2);
        let rifle_ammo_before_swap = loadout.active().ammo_in_mag;
        assert!(rifle_ammo_before_swap < rifle.reload.mag_size);

        // Start reload on slot 0
        let rel_out = loadout.step_tick(
            &reg,
            1,
            53,
            WeaponInput {
                reload: true,
                allow_combat: true,
                is_grounded: true,
                ..WeaponInput::default()
            },
            None,
            rate,
        );
        assert!(rel_out.started_reload);
        assert!(matches!(loadout.active().phase, WeaponPhase::Reloading { .. }));

        // Request swap to slot 3 (arbitrary index beyond 2!): cancels reload, enters Holstering -> Equipping -> Ready
        let swap_out = loadout.step_tick(&reg, 1, 54, WeaponInput::default(), Some(3), rate);
        assert!(swap_out.started_holster);
        assert!(matches!(loadout.active().phase, WeaponPhase::Holstering { .. }));
        assert_eq!(loadout.active_slot(), 0);

        let mut switched_now = false;
        for tick in 55..=120u32 {
            let o = loadout.step_tick(&reg, 1, tick, WeaponInput::default(), None, rate);
            if o.switched_slot {
                switched_now = true;
            }
        }
        assert!(switched_now);
        assert_eq!(loadout.active_slot(), 3);
        assert_eq!(loadout.previous_slot(), 0);
        assert_eq!(loadout.active().weapon_id, WeaponId::PISTOL);
        assert_eq!(loadout.active().phase, WeaponPhase::Ready);
        assert_eq!(loadout.active().ammo_in_mag, pistol.reload.mag_size);

        // Slot 0 preserved exact pre-swap ammo (reload was cancelled, not completed!)
        assert_eq!(loadout.slot(0).unwrap().ammo_in_mag, rifle_ammo_before_swap);

        // Cycle next wraps cleanly across all 5 slots (3 -> 4 -> 0) and quick-swap returns to previous_slot
        assert_eq!(loadout.cycle_target_slot(1), 4);
        assert_eq!(loadout.cycle_target_slot(-1), 2);
        assert_eq!(loadout.quick_swap_target_slot(), Some(0));

        // 3. Generic Ability Framework — Tactical Dash (2 charges, 5.0s recharge, active dash window & impulse)
        let dash_spec = AbilityId::TacticalDash.spec();
        assert_eq!(dash_spec.max_charges, 2);
        let mut ability = AbilityState::new(AbilityId::TacticalDash);
        assert_eq!(ability.charges, 2);
        assert_eq!(ability.phase, AbilityPhase::Ready);

        // Activate dash while strafing right (yaw = 0 -> +X is right)
        let act = ability.step_tick(
            AbilityInput {
                activate: true,
                allow_combat: true,
                is_grounded: true,
                wish_dir: Vec3::new(1.0, 0.0, 0.0),
                look_forward: Vec3::new(0.0, 0.0, -1.0),
            },
            rate,
        );
        assert!(act.activated);
        assert!(act.interrupt_ads);
        assert!(!act.interrupt_reload);
        assert_eq!(ability.charges, 1);
        assert!(matches!(ability.phase, AbilityPhase::Active { .. }));
        let impulse = act.impulse_velocity.expect("dash must emit impulse velocity");
        assert!(impulse.x > 15.0, "expected strong +X dash impulse, got {impulse:?}");
        assert!(impulse.y > 0.5, "expected slight upward lift, got {impulse:?}");

        // Holding activate key does NOT double-trigger (rising edge required)
        let held = ability.step_tick(
            AbilityInput {
                activate: true,
                allow_combat: true,
                is_grounded: true,
                wish_dir: Vec3::ZERO,
                look_forward: Vec3::new(0.0, 0.0, -1.0),
            },
            rate,
        );
        assert!(!held.activated);
        assert_eq!(ability.charges, 1);

        // Advance past active window (~12 ticks), then recharge over 320 ticks (5.0s at 64 Hz) -> back to 2 charges
        for _ in 0..20 {
            ability.step_tick(AbilityInput::default(), rate);
        }
        assert_eq!(ability.phase, AbilityPhase::Ready);
        assert_eq!(ability.charges, 1);
        for _ in 0..325 {
            ability.step_tick(AbilityInput::default(), rate);
        }
        assert_eq!(ability.charges, 2);
        assert_eq!(ability.cooldown_ticks_left, 0);

        // Snapshot round-trip preserves ability_id, phase, charges, and cooldown
        let snap = ability.to_snapshot_state();
        let mut restored = AbilityState::new(AbilityId::TacticalDash);
        restored.charges = 0;
        restored.apply_snapshot_state(snap, rate);
        assert_eq!(restored.charges, 2);
        assert_eq!(restored.phase, AbilityPhase::Ready);
    }

    #[test]
    fn phase9_unit2_protocol_v7_delta_prediction_and_keybinds() {
        let cfg = SimConfig::DEFAULT;

        // 1. Protocol bumped to v7
        assert_eq!(PROTOCOL_VERSION, 12);

        // 2. PlayerInputCmd wire encoding: 25 bytes plain, 26 bytes switch-only, 36 bytes fire+switch
        let plain_cmd = PlayerInputCmd {
            tick: 10,
            client_view_tick: 8,
            move_right: 0.5,
            move_forward: 1.0,
            yaw: 0.25,
            pitch: -0.1,
            buttons: InputButtons::ABILITY_PRIMARY,
            subtick_shot: None,
            weapon_switch_slot: None,
        };
        let plain_bytes = plain_cmd.to_bytes();
        assert_eq!(plain_bytes.len(), PlayerInputCmd::BASE_WIRE_SIZE);
        let decoded_plain = PlayerInputCmd::try_from_bytes(&plain_bytes, &cfg).unwrap();
        assert!(decoded_plain.buttons.contains(InputButtons::ABILITY_PRIMARY));
        assert!(!decoded_plain.buttons.contains(InputButtons::WEAPON_SWITCH));
        assert_eq!(decoded_plain.weapon_switch_slot, None);

        let switch_cmd = PlayerInputCmd {
            tick: 11,
            buttons: InputButtons::WEAPON_SWITCH,
            weapon_switch_slot: Some(4),
            ..plain_cmd
        };
        let switch_bytes = switch_cmd.to_bytes();
        assert_eq!(switch_bytes.len(), PlayerInputCmd::BASE_WIRE_SIZE + 1);
        let decoded_switch = PlayerInputCmd::try_from_bytes(&switch_bytes, &cfg).unwrap();
        assert!(decoded_switch.buttons.contains(InputButtons::WEAPON_SWITCH));
        assert_eq!(decoded_switch.weapon_switch_slot, Some(4));

        // Truncated switch packet (flag set without trailing slot byte) must be rejected
        assert!(PlayerInputCmd::try_from_bytes(&switch_bytes[..PlayerInputCmd::BASE_WIRE_SIZE], &cfg).is_err());

        // 3. Delta snapshot encodes WeaponSnapshotState.active_slot and PlayerSnapshot.ability (MASK_ABILITY)
        let mut srv_hist = SnapshotHistory::new(32);
        let mut cli_hist = SnapshotHistory::new(32);
        let p_base = PlayerSnapshot {
            peer_id: 2,
            server_tick: 1,
            last_processed_input_tick: 1,
            position: Vec3::new(1.0, 0.0, -2.0),
            velocity: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            is_grounded: true,
            health: 100,
            is_alive: true,
            kills: 0,
            deaths: 0,
            server_input_buffer_depth: 1,
            echoed_client_time_ms: 10,
            weapon: WeaponSnapshotState {
                weapon_id: WeaponId::ASSAULT_RIFLE,
                active_slot: 0,
                ammo_in_mag: 30,
                ammo_reserve: 120,
                phase_kind: WEAPON_PHASE_READY,
                phase_ticks_left: 0,
                ads_q: 0,
            },
            ability: AbilitySnapshotState::default(),
            stance: StanceSnapshotState::default(),
        };
        let p_switched = PlayerSnapshot {
            server_tick: 2,
            last_processed_input_tick: 2,
            weapon: WeaponSnapshotState {
                weapon_id: WeaponId::PISTOL,
                active_slot: 3,
                ammo_in_mag: 15,
                ammo_reserve: 60,
                phase_kind: WEAPON_PHASE_EQUIPPING,
                phase_ticks_left: 12,
                ads_q: 0,
            },
            ability: AbilitySnapshotState {
                ability_id: AbilityId::TacticalDash,
                phase_kind: ABILITY_PHASE_ACTIVE,
                charges: 1,
                cooldown_ticks_left: 315,
            },
            ..p_base
        };
        srv_hist.record_server_snapshot(1, &[p_base]);
        let pkt1 = srv_hist.encode_for_peer(1, 0);
        let dec1 = cli_hist.decode_and_apply(&pkt1).unwrap().unwrap();
        assert_eq!(dec1.players[0].weapon.active_slot, 0);
        assert_eq!(dec1.players[0].ability.charges, 2);

        srv_hist.record_server_snapshot(2, &[p_switched]);
        let pkt2 = srv_hist.encode_for_peer(2, 1);
        let dec2 = cli_hist.decode_and_apply(&pkt2).unwrap().unwrap();
        assert_eq!(dec2.players[0].weapon.active_slot, 3);
        assert_eq!(dec2.players[0].weapon.weapon_id, WeaponId::PISTOL);
        assert_eq!(dec2.players[0].ability.phase_kind, ABILITY_PHASE_ACTIVE);
        assert_eq!(dec2.players[0].ability.charges, 1);
        assert_eq!(dec2.players[0].ability.cooldown_ticks_left, 315);

        // 4. ClientPredictionBuffer reconciles full LoadoutState + AbilityState mismatch
        let reg = WeaponRegistry::builtin_default();
        let mut pred = ClientPredictionBuffer::new(cfg);
        let loadout = LoadoutState::new(&[WeaponId::ASSAULT_RIFLE, WeaponId::PISTOL], &reg, 64);
        let ability = AbilityState::new(AbilityId::TacticalDash);
        pred.record_with_state(plain_cmd, Vec3::ZERO, Vec3::ZERO, loadout.clone(), ability);
        let outcome = pred.reconcile_with_state(
            plain_cmd.tick,
            Vec3::ZERO,
            Vec3::ZERO,
            loadout.to_snapshot_state(),
            AbilitySnapshotState {
                ability_id: AbilityId::TacticalDash,
                phase_kind: ABILITY_PHASE_ACTIVE,
                charges: 1,
                cooldown_ticks_left: 318,
            },
        );
        match outcome {
            ReconcileOutcome::CorrectionNeeded {
                acked_loadout,
                acked_ability,
                ..
            } => {
                assert_eq!(acked_loadout.unwrap().slot_count(), 2);
                assert_eq!(acked_ability.unwrap().charges, 2);
            }
            ReconcileOutcome::InSync => panic!("expected correction on ability state divergence"),
        }

        // 5. New KeybindActions (AbilityPrimary, QuickSwap, WeaponSlot1, WeaponSlot2) persist via UserSettings
        let mut settings = UserSettings::default();
        assert_eq!(settings.keybinds.get(KeybindAction::AbilityPrimary), InputBinding::Key(b'E' as u32));
        assert_eq!(settings.keybinds.get(KeybindAction::QuickSwap), InputBinding::Key(b'Q' as u32));
        assert_eq!(settings.keybinds.get(KeybindAction::WeaponSlot1), InputBinding::Key(b'1' as u32));
        assert_eq!(settings.keybinds.get(KeybindAction::WeaponSlot2), InputBinding::Key(b'2' as u32));
        assert_eq!(
            settings.keybinds.rebind(KeybindAction::AbilityPrimary, InputBinding::Key(b'F' as u32)),
            RebindOutcome::Bound
        );
        let serialized = settings.to_cfg_string();
        let (reparsed, warnings) = UserSettings::from_cfg_str(&serialized);
        assert!(warnings.is_empty(), "unexpected warnings: {warnings:?}");
        assert_eq!(
            reparsed.keybinds.get(KeybindAction::AbilityPrimary),
            InputBinding::Key(b'F' as u32)
        );
    }

    #[test]
    fn phase9_starved_tick_preserves_semiauto_and_ability_edge_latches() {
        let rate = 64u32;
        let reg = WeaponRegistry::builtin_default();
        let mut loadout = LoadoutState::new(&[WeaponId::PISTOL], &reg, rate);
        for tick in 1..=30u32 {
            loadout.step_tick(&reg, 1, tick, WeaponInput::default(), None, rate);
        }
        assert_eq!(loadout.active().phase, WeaponPhase::Ready);

        let fire_held = WeaponInput {
            fire: true,
            allow_combat: true,
            is_grounded: true,
            ..WeaponInput::default()
        };
        // First real tick fires 1 SemiAuto round (15 -> 14)
        let first = loadout.step_tick(&reg, 1, 31, fire_held, None, rate);
        assert!(first.fired.is_some());
        assert_eq!(loadout.active().ammo_in_mag, 14);

        // Simulated starved server ticks (empty buttons) must NOT inject a synthetic trigger release
        for tick in 32..=45u32 {
            let starved = loadout.step_starved_tick(&reg, 1, tick, WeaponInput::default(), rate);
            assert!(starved.fired.is_none());
        }
        // Next real packet with trigger STILL held must NOT fire a phantom 2nd round
        let resumed = loadout.step_tick(&reg, 1, 46, fire_held, None, rate);
        assert!(resumed.fired.is_none());
        assert_eq!(loadout.active().ammo_in_mag, 14);

        // Real release followed by a fresh click DOES fire round #2 (14 -> 13)
        loadout.step_tick(&reg, 1, 47, WeaponInput::default(), None, rate);
        let second = loadout.step_tick(&reg, 1, 48, fire_held, None, rate);
        assert!(second.fired.is_some());
        assert_eq!(loadout.active().ammo_in_mag, 13);

        // Same rising-edge preservation for AbilityState across starved ticks
        let mut ability = AbilityState::new(AbilityId::TacticalDash);
        let ab_held = AbilityInput {
            activate: true,
            allow_combat: true,
            is_grounded: true,
            wish_dir: Vec3::new(0.0, 0.0, -1.0),
            look_forward: Vec3::new(0.0, 0.0, -1.0),
        };
        assert!(ability.step_tick(ab_held, rate).activated);
        assert_eq!(ability.charges, 1);
        for _ in 0..20 {
            assert!(!ability.step_starved_tick(rate).activated);
        }
        assert_eq!(ability.phase, AbilityPhase::Ready);
        assert!(!ability.step_tick(ab_held, rate).activated);
        assert_eq!(ability.charges, 1);
    }

    #[test]
    fn phase9_review_reconcile_pending_slot_and_oob_active_slot() {
        let rate = 64u32;
        let reg = WeaponRegistry::builtin_default();
        let mut loadout = LoadoutState::default_loadout(&reg, rate);
        for tick in 1..=40u32 {
            loadout.step_tick(&reg, 1, tick, WeaponInput::default(), None, rate);
        }
        assert_eq!(loadout.active_slot(), 0);
        assert_eq!(loadout.active().phase, WeaponPhase::Ready);

        // 1. Predict a swap to slot 1 (enters Holstering with pending_slot = Some(1)),
        // then simulate UDP drop where server reconciles back to slot 0 Ready.
        let out = loadout.step_tick(&reg, 1, 41, WeaponInput::default(), Some(1), rate);
        assert!(out.started_holster);
        assert_eq!(loadout.pending_slot(), Some(1));
        let server_ready_slot0 = WeaponSnapshotState {
            weapon_id: WeaponId::ASSAULT_RIFLE,
            active_slot: 0,
            ammo_in_mag: 30,
            ammo_reserve: 120,
            phase_kind: WEAPON_PHASE_READY,
            phase_ticks_left: 0,
            ads_q: 0,
        };
        loadout.apply_active_snapshot(server_ready_slot0, &reg, rate);
        assert_eq!(loadout.pending_slot(), None);
        assert_eq!(loadout.quick_swap_target_slot(), Some(1));
        assert_eq!(loadout.cycle_target_slot(1), 1);
        assert_eq!(loadout.cycle_target_slot(-1), 2);

        // 2. Out-of-bounds active_slot (255) from a remote/untrusted snapshot must NOT corrupt slot 0.
        let oob_snap = WeaponSnapshotState {
            weapon_id: WeaponId::PISTOL,
            active_slot: 255,
            ammo_in_mag: 3,
            ammo_reserve: 9,
            phase_kind: WEAPON_PHASE_READY,
            phase_ticks_left: 0,
            ads_q: 255,
        };
        loadout.apply_active_snapshot(oob_snap, &reg, rate);
        assert_eq!(loadout.active_slot(), 0);
        assert_eq!(loadout.active().weapon_id, WeaponId::ASSAULT_RIFLE);
        assert_eq!(loadout.active().ammo_in_mag, 30);

        // 3. In-bounds snapshot slot switch clears outgoing slot's transient ADS/recoil/bloom while keeping ammo.
        loadout.active_mut().ads_alpha = 0.85;
        loadout.active_mut().recoil_pitch_rad = 0.12;
        loadout.active_mut().bloom_deg = 2.0;
        loadout.active_mut().ammo_in_mag = 24;
        let server_slot1 = WeaponSnapshotState {
            weapon_id: WeaponId::PISTOL,
            active_slot: 1,
            ammo_in_mag: 15,
            ammo_reserve: 60,
            phase_kind: WEAPON_PHASE_READY,
            phase_ticks_left: 0,
            ads_q: 0,
        };
        loadout.apply_active_snapshot(server_slot1, &reg, rate);
        assert_eq!(loadout.active_slot(), 1);
        assert_eq!(loadout.previous_slot(), 0);
        let stowed = loadout.slot(0).unwrap();
        assert_eq!(stowed.ammo_in_mag, 24);
        assert_eq!(stowed.ads_alpha, 0.0);
        assert_eq!(stowed.recoil_pitch_rad, 0.0);
        assert_eq!(stowed.bloom_deg, 0.0);
    }

    #[test]
    fn phase9_knife_melee_and_default_three_slot_loadout() {
        let rate = 64u32;
        let reg = WeaponRegistry::builtin_default();
        let mut loadout = LoadoutState::default_loadout(&reg, rate);
        assert_eq!(loadout.slot_count(), 3);
        assert_eq!(loadout.slot(0).unwrap().weapon_id, WeaponId::ASSAULT_RIFLE);
        assert_eq!(loadout.slot(1).unwrap().weapon_id, WeaponId::PISTOL);
        assert_eq!(loadout.slot(2).unwrap().weapon_id, WeaponId::KNIFE);

        // Wait out initial draw on slot 0 then swap to slot 2 (Knife)
        for tick in 1..=40u32 {
            loadout.step_tick(&reg, 1, tick, WeaponInput::default(), None, rate);
        }
        loadout.step_tick(&reg, 1, 41, WeaponInput::default(), Some(2), rate);
        for tick in 42..=90u32 {
            loadout.step_tick(&reg, 1, tick, WeaponInput::default(), None, rate);
        }
        assert_eq!(loadout.active_slot(), 2);
        assert_eq!(loadout.active().weapon_id, WeaponId::KNIFE);
        assert_eq!(loadout.active().phase, WeaponPhase::Ready);

        // Knife never enters ADS or reloads, and swings infinitely without ammo or dry-fire
        let slash_and_ads = WeaponInput {
            fire: true,
            ads: true,
            reload: true,
            allow_combat: true,
            is_grounded: true,
            ..WeaponInput::default()
        };
        let first = loadout.step_tick(&reg, 1, 91, slash_and_ads, None, rate);
        assert!(first.fired.is_some());
        assert!(!first.started_reload);
        assert!(!first.dry_fire);
        assert_eq!(loadout.active().ads_alpha, 0.0);
        assert_eq!(loadout.active().ammo_in_mag, 0);

        // Holding fire does not double-slash; releasing and pressing after cooldown slashes again
        let held = loadout.step_tick(&reg, 1, 92, slash_and_ads, None, rate);
        assert!(held.fired.is_none());
        for tick in 93..=140u32 {
            loadout.step_tick(&reg, 1, tick, WeaponInput::default(), None, rate);
        }
        let second = loadout.step_tick(&reg, 1, 141, slash_and_ads, None, rate);
        assert!(second.fired.is_some());
        assert!(!second.dry_fire);
        assert_eq!(loadout.active().ads_alpha, 0.0);

        // WeaponSlot3 defaults to key '3', persists through cfg round-trip, and handles legacy cfg upgrades
        let mut settings = UserSettings::default();
        assert_eq!(
            settings.keybinds.get(KeybindAction::WeaponSlot3),
            InputBinding::Key(b'3' as u32)
        );
        assert_eq!(
            settings
                .keybinds
                .rebind(KeybindAction::WeaponSlot3, InputBinding::Key(b'K' as u32)),
            RebindOutcome::Bound
        );
        let cfg = settings.to_cfg_string();
        let (reparsed, warnings) = UserSettings::from_cfg_str(&cfg);
        assert!(warnings.is_empty(), "unexpected warnings: {warnings:?}");
        assert_eq!(
            reparsed.keybinds.get(KeybindAction::WeaponSlot3),
            InputBinding::Key(b'K' as u32)
        );

        // Legacy cfg without weapon_slot_3 where another action (ability_primary) already claimed key '3'
        let legacy_cfg = "[binds]\nability_primary = Key:3\n";
        let (upgraded, legacy_warnings) = UserSettings::from_cfg_str(legacy_cfg);
        assert!(legacy_warnings.is_empty(), "unexpected warnings: {legacy_warnings:?}");
        assert_eq!(
            upgraded.keybinds.get(KeybindAction::AbilityPrimary),
            InputBinding::Key(b'3' as u32)
        );
        assert_eq!(
            upgraded.keybinds.get(KeybindAction::WeaponSlot3),
            InputBinding::Key(b'E' as u32)
        );
    }

    #[test]
    fn phase9_5_stance_crouch_slide_momentum_slide_cancel_and_headroom_blocks() {
        let cfg = SimConfig::DEFAULT;
        let scfg = StanceConfig::DEFAULT;
        let rate = cfg.tick_rate;
        let dt = cfg.tick_delta();

        // 1. Capsule geometry invariant: every stance satisfies height >= 2 * radius
        for kind in StanceKind::ALL {
            assert!(
                kind.capsule_height() >= 2.0 * kind.capsule_radius(),
                "{kind:?} violates CapsuleShape3D invariant"
            );
            assert!(kind.eye_height() > 0.0 && kind.eye_height() < kind.capsule_height());
        }

        // 2. Normal walking speed without sprint -> crouch (never accidental slide)
        let mut st = StanceState::new();
        let walk_crouch = st.step_tick(
            StanceInput {
                crouch: true,
                sprint: false,
                is_grounded: true,
                can_stand: true,
                can_crouch: true,
                horiz_speed: 8.5,
                horiz_velocity_dir: Vec3::new(0.0, 0.0, -1.0),
                wish_dir: Vec3::new(0.0, 0.0, -1.0),
                look_forward: Vec3::new(0.0, 0.0, -1.0),
                ..Default::default()
            },
            rate,
            &scfg,
        );
        assert!(!walk_crouch.started_slide);
        assert_eq!(st.stance(), StanceKind::Crouching);

        // 3. Releasing crouch under low ceiling (can_stand = false) keeps Crouching until headroom clears
        st.step_tick(
            StanceInput {
                crouch: false,
                is_grounded: true,
                can_stand: false,
                can_crouch: true,
                ..Default::default()
            },
            rate,
            &scfg,
        );
        assert_eq!(st.stance(), StanceKind::Crouching);
        st.step_tick(
            StanceInput {
                crouch: false,
                is_grounded: true,
                can_stand: true,
                can_crouch: true,
                ..Default::default()
            },
            rate,
            &scfg,
        );
        assert_eq!(st.stance(), StanceKind::Standing);

        // 4. Sprint + Crouch -> Slide burst (> 12 m/s), tapers smoothly with low friction + lateral steering
        let slide_start = st.step_tick(
            StanceInput {
                crouch: true,
                sprint: true,
                is_grounded: true,
                can_stand: true,
                can_crouch: true,
                horiz_speed: 10.2,
                horiz_velocity_dir: Vec3::new(0.0, 0.0, -1.0),
                wish_dir: Vec3::new(0.0, 0.0, -1.0),
                look_forward: Vec3::new(0.0, 0.0, -1.0),
                ..Default::default()
            },
            rate,
            &scfg,
        );
        assert!(slide_start.started_slide);
        assert_eq!(st.stance(), StanceKind::Sliding);
        let mut vel = slide_start.slide_boost_velocity.expect("slide boost");
        assert!(PMove::horizontal_speed(vel) >= scfg.slide_boost_speed - 0.01);

        // Steer slightly right during slide for 10 ticks: velocity tapers gently and curves +X
        let steer_cmd = PlayerInputCmd {
            tick: 2,
            client_view_tick: 1,
            move_right: 1.0,
            move_forward: 0.0,
            yaw: 0.0,
            pitch: 0.0,
            buttons: InputButtons::CROUCH,
            subtick_shot: None,
            weapon_switch_slot: None,
        };
        for _ in 0..10 {
            vel = PMove::step_velocity_with_stance(
                vel,
                true,
                steer_cmd,
                dt,
                &cfg,
                WeaponMobilityFactors::default(),
                st.stance(),
                &scfg,
            );
            st.step_tick(
                StanceInput {
                    crouch: true,
                    is_grounded: true,
                    can_stand: true,
                    can_crouch: true,
                    horiz_speed: PMove::horizontal_speed(vel),
                    horiz_velocity_dir: vel.normalized_or_zero(),
                    wish_dir: Vec3::new(1.0, 0.0, 0.0),
                    look_forward: Vec3::new(0.0, 0.0, -1.0),
                    ..Default::default()
                },
                rate,
                &scfg,
            );
        }
        assert_eq!(st.stance(), StanceKind::Sliding);
        assert!(vel.x > 0.25, "expected lateral slide steering, got {vel:?}");
        let pre_jump_speed = PMove::horizontal_speed(vel);
        assert!(pre_jump_speed > 8.5 && pre_jump_speed < scfg.slide_boost_speed);

        // 5. Slide-cancel jump exits Sliding to Standing, starts slide cooldown, and preserves horizontal speed!
        let cancel_out = st.step_tick(
            StanceInput {
                crouch: true,
                jump: true,
                is_grounded: true,
                can_stand: true,
                can_crouch: true,
                horiz_speed: pre_jump_speed,
                horiz_velocity_dir: vel.normalized_or_zero(),
                ..Default::default()
            },
            rate,
            &scfg,
        );
        assert!(cancel_out.slide_cancel_jump);
        assert_eq!(st.stance(), StanceKind::Standing);
        assert!(st.slide_cooldown_ticks > 0);
        let jump_cmd = PlayerInputCmd {
            buttons: InputButtons::JUMP,
            ..steer_cmd
        };
        let post_jump = PMove::step_velocity_with_stance(
            vel,
            true,
            jump_cmd,
            dt,
            &cfg,
            WeaponMobilityFactors::default(),
            st.stance(),
            &scfg,
        );
        assert!((post_jump.y - cfg.jump_velocity).abs() < 1e-4);
        assert!(PMove::horizontal_speed(post_jump) >= pre_jump_speed - 0.05);

        // Immediate re-slide attempt during cooldown falls back to Crouching
        st.prev_crouch_held = false;
        let blocked_slide = st.step_tick(
            StanceInput {
                crouch: true,
                sprint: true,
                is_grounded: true,
                can_stand: true,
                can_crouch: true,
                horiz_speed: 10.5,
                horiz_velocity_dir: Vec3::new(0.0, 0.0, -1.0),
                ..Default::default()
            },
            rate,
            &scfg,
        );
        assert!(!blocked_slide.started_slide);
        assert_eq!(st.stance(), StanceKind::Crouching);
    }

    #[test]
    fn phase9_5_prone_quick_melee_starved_ticks_and_weapon_spread() {
        let cfg = SimConfig::DEFAULT;
        let scfg = StanceConfig::DEFAULT;
        let rate = cfg.tick_rate;
        let mut st = StanceState::new();

        // 1. Toggle Prone on rising edge; holding Prone doesn't immediately untoggle
        st.step_tick(
            StanceInput {
                prone: true,
                is_grounded: true,
                can_stand: true,
                can_crouch: true,
                ..Default::default()
            },
            rate,
            &scfg,
        );
        assert_eq!(st.stance(), StanceKind::Prone);
        st.step_tick(
            StanceInput {
                prone: true,
                is_grounded: true,
                can_stand: true,
                can_crouch: true,
                ..Default::default()
            },
            rate,
            &scfg,
        );
        assert_eq!(st.stance(), StanceKind::Prone);

        // 2. Pressing Jump while Prone under crouch-only ceiling rises to Crouching and suppresses jump launch
        let rise_out = st.step_tick(
            StanceInput {
                prone: false,
                jump: true,
                is_grounded: true,
                can_stand: false,
                can_crouch: true,
                ..Default::default()
            },
            rate,
            &scfg,
        );
        assert!(rise_out.suppress_jump);
        assert_eq!(st.stance(), StanceKind::Crouching);

        // 3. Quick melee rising-edge trigger + cooldown + starved-tick latch preservation
        let bash = st.step_tick(
            StanceInput {
                crouch: true,
                melee: true,
                is_grounded: true,
                allow_combat: true,
                can_stand: true,
                can_crouch: true,
                ..Default::default()
            },
            rate,
            &scfg,
        );
        assert!(bash.triggered_melee);
        assert!(bash.interrupt_ads);
        assert!(bash.interrupt_reload);
        assert!(st.is_melee_active());
        assert_eq!(scfg.melee_damage_for_hit(false), 55);
        assert_eq!(scfg.melee_damage_for_hit(true), 100);

        // Starved ticks while melee & crouch are held must NOT drop crouch or clear prev_melee_held
        for _ in 0..40 {
            let starved = st.step_starved_tick(true, true, true, 0.0, rate, &scfg);
            assert!(!starved.triggered_melee);
        }
        assert_eq!(st.stance(), StanceKind::Crouching);
        assert_eq!(st.melee_cooldown_ticks, 0);

        // Still holding melee after cooldown expires must NOT phantom-retrigger
        let held_after_starve = st.step_tick(
            StanceInput {
                crouch: true,
                melee: true,
                is_grounded: true,
                allow_combat: true,
                can_stand: true,
                can_crouch: true,
                ..Default::default()
            },
            rate,
            &scfg,
        );
        assert!(!held_after_starve.triggered_melee);

        // 4. Weapon spread tightens in Crouch and Prone, and sprint is suppressed outside Standing
        let ar_spec = WeaponSpec::assault_rifle();
        let mut rifle = WeaponState::new_ready(&ar_spec);
        let stand_spread = rifle.current_spread_deg_with_stance(
            &ar_spec,
            0.0,
            true,
            StanceKind::Standing,
        );
        let crouch_spread = rifle.current_spread_deg_with_stance(
            &ar_spec,
            0.0,
            true,
            StanceKind::Crouching,
        );
        let prone_spread = rifle.current_spread_deg_with_stance(
            &ar_spec,
            0.0,
            true,
            StanceKind::Prone,
        );
        assert!(prone_spread < crouch_spread && crouch_spread < stand_spread);

        rifle.step_tick(
            &ar_spec,
            1,
            1,
            WeaponInput {
                sprint: true,
                move_forward: 1.0,
                is_grounded: true,
                allow_combat: true,
                stance: StanceKind::Crouching,
                ..Default::default()
            },
            rate,
        );
        assert!(!rifle.is_sprinting, "sprinting must be blocked while crouched");
    }

    #[test]
    fn phase9_5_protocol_v8_delta_lag_comp_prediction_and_crouch_settings() {
        let cfg = SimConfig::DEFAULT;

        // 1. Protocol v8 delta snapshot encodes MASK_STANCE and interpolation exposes stance
        let mut srv_hist = SnapshotHistory::new(16);
        let mut cli_hist = SnapshotHistory::new(16);
        let base = PlayerSnapshot {
            peer_id: 2,
            server_tick: 1,
            last_processed_input_tick: 1,
            position: Vec3::new(0.0, 0.0, 0.0),
            velocity: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            is_grounded: true,
            health: 100,
            is_alive: true,
            kills: 0,
            deaths: 0,
            server_input_buffer_depth: 2,
            echoed_client_time_ms: 10,
            weapon: WeaponSnapshotState::default(),
            ability: AbilitySnapshotState::default(),
            stance: StanceSnapshotState::default(),
        };
        let sliding = PlayerSnapshot {
            server_tick: 2,
            last_processed_input_tick: 2,
            stance: StanceSnapshotState {
                stance: StanceKind::Sliding,
                slide_ticks_left: 30,
                slide_cooldown_ticks: 0,
                melee_cooldown_ticks: 12,
                ..StanceSnapshotState::default()
            },
            ..base
        };
        srv_hist.record_server_snapshot(1, &[base]);
        srv_hist.record_server_snapshot(2, &[sliding]);
        let kf = srv_hist.encode_for_peer(1, 0);
        let w1 = cli_hist.decode_and_apply(&kf).unwrap().unwrap();
        assert_eq!(w1.players[0].stance.stance, StanceKind::Standing);
        let delta = srv_hist.encode_for_peer(2, 1);
        let w2 = cli_hist.decode_and_apply(&delta).unwrap().unwrap();
        assert_eq!(w2.players[0].stance, sliding.stance);

        let mut interp = SnapshotInterpolator::new(8);
        interp.push(w1.players[0]);
        interp.push(w2.players[0]);
        assert_eq!(interp.sample(1.8).unwrap().stance, StanceKind::Sliding);

        // 2. Lag-compensated hitbox uses live stance capsule height + proportional headshot threshold
        let mut lag = LagCompensationHistory::new(cfg, 16);
        lag.record_tick(
            10,
            vec![CapsulePose {
                peer_id: 2,
                feet_position: Vec3::new(0.0, 0.0, -5.0),
                radius: StanceKind::Prone.capsule_radius(),
                height: StanceKind::Prone.capsule_height(),
                is_alive: true,
            }],
        );
        // Ray at standing chest height (y=1.2m) passes cleanly over a prone target (height=0.72m)!
        let miss_over = lag.rewind_and_raycast(
            10,
            1,
            Vec3::new(0.0, 1.2, 0.0),
            Vec3::new(0.0, 0.0, -1.0),
            50.0,
        );
        assert!(miss_over.is_none());
        // Ray at prone head height (y=0.60m >= 0.54m) registers as a prone headshot!
        let prone_hs = lag
            .rewind_and_raycast(
                10,
                1,
                Vec3::new(0.0, 0.60, 0.0),
                Vec3::new(0.0, 0.0, -1.0),
                50.0,
            )
            .expect("prone headshot hit");
        assert!(prone_hs.is_headshot);

        // 3. ClientPredictionBuffer detects stance & slide_cooldown mismatch and returns acked_stance
        let reg = WeaponRegistry::builtin_default();
        let mut pred = ClientPredictionBuffer::new(cfg);
        let cmd1 = PlayerInputCmd {
            tick: 1,
            client_view_tick: 0,
            move_right: 0.0,
            move_forward: 0.0,
            yaw: 0.0,
            pitch: 0.0,
            buttons: InputButtons::NONE,
            subtick_shot: None,
            weapon_switch_slot: None,
        };
        pred.record_with_full_state(
            cmd1,
            Vec3::ZERO,
            Vec3::ZERO,
            LoadoutState::default_loadout(&reg, 64),
            AbilityState::default(),
            StanceState::new(),
        );
        let outcome = pred.reconcile_with_full_state(
            1,
            Vec3::ZERO,
            Vec3::ZERO,
            LoadoutState::default_loadout(&reg, 64).to_snapshot_state(),
            AbilitySnapshotState::default(),
            StanceSnapshotState {
                stance: StanceKind::Crouching,
                slide_ticks_left: 0,
                slide_cooldown_ticks: 24,
                melee_cooldown_ticks: 0,
                ..StanceSnapshotState::default()
            },
        );
        assert!(matches!(
            outcome,
            ReconcileOutcome::CorrectionNeeded {
                acked_stance: Some(_),
                ..
            }
        ));

        // 4. Settings: CrouchMode defaults to Hold, persists Toggle, and Crouch/Prone/QuickMelee defaults
        let mut settings = UserSettings::default();
        assert_eq!(settings.crouch_mode, CrouchMode::Hold);
        assert_eq!(settings.keybinds.get(KeybindAction::Crouch), InputBinding::Key(KEY_CTRL));
        assert_eq!(settings.keybinds.get(KeybindAction::Prone), InputBinding::Key(b'Z' as u32));
        assert_eq!(settings.keybinds.get(KeybindAction::QuickMelee), InputBinding::Key(b'V' as u32));
        settings.crouch_mode = CrouchMode::Toggle;
        let text = settings.to_cfg_string();
        assert!(text.contains("crouch_mode = toggle"));
        let (parsed, warnings) = UserSettings::from_cfg_str(&text);
        assert!(warnings.is_empty(), "warnings: {warnings:?}");
        assert_eq!(parsed.crouch_mode, CrouchMode::Toggle);
    }

    #[test]
    fn phase9_5_review_slide_cap_grounded_cooldown_melee_rollback_and_semiauto_hold() {
        let cfg = SimConfig::DEFAULT;
        let scfg = StanceConfig::DEFAULT;
        let rate = cfg.tick_rate;

        // 1. Slide boost speed is strictly capped at slide_max_speed even after an 18.5 m/s dash
        let mut st = StanceState::new();
        let dash_slide = st.step_tick(
            StanceInput {
                crouch: true,
                sprint: true,
                is_grounded: true,
                can_stand: true,
                can_crouch: true,
                horiz_speed: 18.5,
                horiz_velocity_dir: Vec3::new(0.0, 0.0, -1.0),
                wish_dir: Vec3::new(0.0, 0.0, -1.0),
                look_forward: Vec3::new(0.0, 0.0, -1.0),
                ..Default::default()
            },
            rate,
            &scfg,
        );
        assert!(dash_slide.started_slide);
        let boost = dash_slide.slide_boost_velocity.expect("boost");
        assert!(
            PMove::horizontal_speed(boost) <= scfg.slide_max_speed + 1e-4,
            "slide boost exceeded slide_max_speed: {}",
            PMove::horizontal_speed(boost)
        );

        // 2. Slide-cancel jump -> airborne ticks do NOT decrement slide_cooldown_ticks
        let cancel = st.step_tick(
            StanceInput {
                crouch: true,
                jump: true,
                is_grounded: true,
                can_stand: true,
                can_crouch: true,
                horiz_speed: 12.0,
                ..Default::default()
            },
            rate,
            &scfg,
        );
        assert!(cancel.slide_cancel_jump);
        let initial_cd = st.slide_cooldown_ticks;
        assert!(initial_cd > 0);
        for _ in 0..60 {
            st.step_tick(
                StanceInput {
                    is_grounded: false,
                    can_stand: true,
                    can_crouch: true,
                    ..Default::default()
                },
                rate,
                &scfg,
            );
        }
        assert_eq!(
            st.slide_cooldown_ticks, initial_cd,
            "airborne ticks must not drain slide cooldown"
        );

        // Landing immediately after jump still blocks re-sliding until grounded cooldown expires
        let land_attempt = st.step_tick(
            StanceInput {
                crouch: true,
                sprint: true,
                is_grounded: true,
                can_stand: true,
                can_crouch: true,
                horiz_speed: 12.5,
                horiz_velocity_dir: Vec3::new(0.0, 0.0, -1.0),
                wish_dir: Vec3::new(0.0, 0.0, -1.0),
                ..Default::default()
            },
            rate,
            &scfg,
        );
        assert!(!land_attempt.started_slide);
        assert_eq!(st.stance(), StanceKind::Crouching);

        // 3. apply_snapshot_state restores slide_cooldown_ticks and derives melee_active_ticks accurately
        let mut rolled = StanceState::new();
        let cd_total = scfg.melee_cooldown_ticks(rate) as u8;
        let active_total = scfg.melee_active_ticks(rate);
        rolled.apply_snapshot_state(
            StanceSnapshotState {
                stance: StanceKind::Crouching,
                slide_ticks_left: 0,
                slide_cooldown_ticks: 25,
                melee_cooldown_ticks: cd_total.saturating_sub(4),
                ..StanceSnapshotState::default()
            },
            rate,
            &scfg,
        );
        assert_eq!(rolled.slide_cooldown_ticks, 25);
        assert_eq!(rolled.melee_active_ticks, active_total.saturating_sub(4));

        // 4. Holding LMB on SemiAuto Pistol through a quick-melee (allow_combat = false, fire = true)
        // must NOT fire a phantom second shot when melee_active_ticks expires!
        let pistol_spec = WeaponSpec::pistol();
        let mut pistol = WeaponState::new_ready(&pistol_spec);
        let shot1 = pistol.step_tick(
            &pistol_spec,
            1,
            1,
            WeaponInput {
                fire: true,
                is_grounded: true,
                allow_combat: true,
                ..Default::default()
            },
            rate,
        );
        assert!(shot1.fired.is_some());
        for tick in 2..=18u32 {
            let busy = pistol.step_tick(
                &pistol_spec,
                1,
                tick,
                WeaponInput {
                    fire: true,
                    is_grounded: true,
                    allow_combat: false,
                    ..Default::default()
                },
                rate,
            );
            assert!(busy.fired.is_none());
        }
        let after_melee = pistol.step_tick(
            &pistol_spec,
            1,
            19,
            WeaponInput {
                fire: true,
                is_grounded: true,
                allow_combat: true,
                ..Default::default()
            },
            rate,
        );
        assert!(
            after_melee.fired.is_none(),
            "holding fire through quick-melee must not trigger a phantom semi-auto shot"
        );
    }

    #[test]
    fn phase10_protocol_v9_hit_confirm_damage_taken_shot_fx_and_audio_settings() {
        assert_eq!(PROTOCOL_VERSION, 12);

        // 1. Enriched ShotFx round-trip (arbitrary u8 weapon_id supported for data-driven registries)
        let shot = ServerMessage::ShotFx {
            shooter_peer_id: 42,
            weapon_id: WeaponId::KNIFE,
            start: Vec3::new(1.5, 1.7, -2.0),
            end: Vec3::new(3.5, 1.7, -4.0),
            hit_player: true,
        };
        let enc_shot = ProtocolCodec::encode_server(&shot);
        assert_eq!(enc_shot.len(), 35);
        assert_eq!(ProtocolCodec::try_decode_server(&enc_shot).unwrap(), shot);

        let custom_weapon_shot = ServerMessage::ShotFx {
            shooter_peer_id: 42,
            weapon_id: WeaponId::from_u8(99),
            start: Vec3::new(1.5, 1.7, -2.0),
            end: Vec3::new(3.5, 1.7, -4.0),
            hit_player: true,
        };
        let enc_custom = ProtocolCodec::encode_server(&custom_weapon_shot);
        assert_eq!(
            ProtocolCodec::try_decode_server(&enc_custom).unwrap(),
            custom_weapon_shot
        );
        let mut bad_hit_byte = enc_shot.clone();
        bad_hit_byte[34] = 2;
        assert_eq!(
            ProtocolCodec::try_decode_server(&bad_hit_byte),
            Err(DecodeError::InvalidEnumValue(2))
        );

        // 2. HitConfirm round-trip + unknown flag bit rejection
        for (hs, kill, dmg) in [(false, false, 24), (true, false, 48), (false, true, 55), (true, true, 100)] {
            let msg = ServerMessage::HitConfirm {
                is_headshot: hs,
                is_kill: kill,
                damage: dmg,
            };
            let enc = ProtocolCodec::encode_server(&msg);
            assert_eq!(enc.len(), 4);
            assert_eq!(ProtocolCodec::try_decode_server(&enc).unwrap(), msg);
        }
        let bad_hit_flags = vec![0x8B, 0x04, 25, 0];
        assert_eq!(
            ProtocolCodec::try_decode_server(&bad_hit_flags),
            Err(DecodeError::InvalidEnumValue(0x04))
        );

        // 3. DamageTaken round-trip + NaN & invalid bool rejection
        let dmg_msg = ServerMessage::DamageTaken {
            attacker_pos: Vec3::new(12.25, 1.5, -8.75),
            damage: 36,
            is_headshot: true,
        };
        let enc_dmg = ProtocolCodec::encode_server(&dmg_msg);
        assert_eq!(enc_dmg.len(), 16);
        assert_eq!(ProtocolCodec::try_decode_server(&enc_dmg).unwrap(), dmg_msg);

        let nan_dmg = ProtocolCodec::encode_server(&ServerMessage::DamageTaken {
            attacker_pos: Vec3::new(0.0, f32::INFINITY, 0.0),
            damage: 10,
            is_headshot: false,
        });
        assert_eq!(
            ProtocolCodec::try_decode_server(&nan_dmg),
            Err(DecodeError::NonFiniteFloat)
        );
        let mut bad_hs_byte = enc_dmg.clone();
        bad_hs_byte[15] = 2;
        assert_eq!(
            ProtocolCodec::try_decode_server(&bad_hs_byte),
            Err(DecodeError::InvalidEnumValue(2))
        );

        // 4. InterpolatedPose preserves is_grounded and weapon_id
        let mut interp = SnapshotInterpolator::new(16);
        let p1 = PlayerSnapshot {
            peer_id: 7,
            server_tick: 10,
            last_processed_input_tick: 10,
            server_input_buffer_depth: 2,
            echoed_client_time_ms: 100,
            position: Vec3::ZERO,
            velocity: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            health: 100,
            kills: 0,
            deaths: 0,
            is_grounded: false,
            is_alive: true,
            weapon: WeaponSnapshotState {
                weapon_id: WeaponId::PISTOL,
                ..WeaponSnapshotState::default()
            },
            ability: AbilitySnapshotState::default(),
            stance: StanceSnapshotState::default(),
        };
        let p2 = PlayerSnapshot {
            server_tick: 11,
            position: Vec3::new(1.0, 2.0, 0.0),
            is_grounded: true,
            weapon: WeaponSnapshotState {
                weapon_id: WeaponId::KNIFE,
                ..WeaponSnapshotState::default()
            },
            ..p1
        };
        interp.push(p1);
        interp.push(p2);
        let pose = interp.sample(11.0).expect("interpolated pose");
        assert!(pose.is_grounded);
        assert_eq!(pose.weapon_id, WeaponId::KNIFE);

        // 5. AudioConfig clamping, linear_to_db, INI persistence, and legacy .cfg defaults
        let dirty = AudioConfig {
            master_volume: 1.5,
            sfx_volume: -0.2,
            ui_volume: f32::NAN,
            music_volume: 0.0,
        }
        .sanitized();
        assert_eq!(dirty.master_volume, 1.0);
        assert_eq!(dirty.sfx_volume, 0.0);
        assert_eq!(dirty.ui_volume, AudioConfig::default().ui_volume);
        assert_eq!(dirty.music_volume, 0.0);
        assert_eq!(AudioConfig::linear_to_db(0.0), -80.0);
        assert_eq!(AudioConfig::linear_to_db(f32::NAN), -80.0);
        assert!((AudioConfig::linear_to_db(1.0) - 0.0).abs() < 0.001);
        assert!((AudioConfig::linear_to_db(0.5) - (-6.0206)).abs() < 0.02);

        let custom = UserSettings {
            audio: AudioConfig {
                master_volume: 0.65,
                sfx_volume: 0.80,
                ui_volume: 0.40,
                music_volume: 0.25,
            },
            ..UserSettings::default()
        };
        let cfg_text = custom.to_cfg_string();
        assert!(cfg_text.contains("[audio]"));
        let (parsed, warnings) = UserSettings::from_cfg_str(&cfg_text);
        assert!(warnings.is_empty(), "unexpected warnings: {warnings:?}");
        assert!((parsed.audio.master_volume - 0.65).abs() < 0.005);
        assert!((parsed.audio.sfx_volume - 0.80).abs() < 0.005);
        assert!((parsed.audio.ui_volume - 0.40).abs() < 0.005);
        assert!((parsed.audio.music_volume - 0.25).abs() < 0.005);

        // Legacy config without [audio] section defaults cleanly without warnings
        let legacy = "version = 1\n[player]\nplayer_name = Legacy\n";
        let (legacy_parsed, legacy_warn) = UserSettings::from_cfg_str(legacy);
        assert!(legacy_warn.is_empty());
        assert_eq!(legacy_parsed.audio, AudioConfig::default());
    }

    #[test]
    fn phase10_5_movement_config_presets_cli_and_protocol_v10_sync() {
        assert_eq!(PROTOCOL_VERSION, 12);

        // 1. Built-in presets carry expected feature sets
        let sandbox = MovementConfig::sandbox();
        assert_eq!(sandbox.preset, MovementPreset::Sandbox);
        assert!(sandbox.features.allow_dive);
        assert!(sandbox.features.allow_supine);
        assert!(sandbox.features.allow_wall_jump);
        assert!(sandbox.features.allow_wall_run);
        assert!(sandbox.features.allow_mantle);
        assert!(sandbox.features.allow_lean);
        assert_eq!(sandbox.features.max_air_jumps, 1);

        let mut custom = MovementConfig::tactical();
        assert_eq!(custom.preset, MovementPreset::Tactical);
        assert!(custom.features.allow_lean);
        assert!(custom.features.allow_prone);
        assert!(custom.features.allow_supine);
        assert!(!custom.features.allow_wall_run);
        assert!(!custom.features.allow_dive);
        custom.features.allow_slide = true;
        custom.features.max_air_jumps = 2;
        custom.max_wall_jumps = 3;
        custom.lean_max_offset_m = 0.40;
        let custom = custom.sanitized();

        // 2. CLI flags parsing
        let args: Vec<String> = vec![
            "--movement-cfg=custom/my_move.toml".into(),
            "--movement-preset".into(),
            "arena".into(),
        ];
        let (cli, cli_warn) = parse_movement_cli_args(&args);
        assert!(cli_warn.is_empty());
        assert_eq!(cli.config_path.as_deref(), Some("custom/my_move.toml"));
        assert_eq!(cli.preset, Some(MovementPreset::Arena));

        // 3. Protocol Welcome carries authoritative MovementConfig bit-for-bit
        let welcome = ServerMessage::Welcome {
            accepted: true,
            protocol_version: PROTOCOL_VERSION,
            assigned_peer_id: 7,
            server_tick: 256,
            map_id: DEFAULT_MAP_ID.to_string(),
            reason: String::new(),
            roster: vec![(1, "Host".to_string())],
            movement: Box::new(custom),
        };
        let wire = ProtocolCodec::encode_server(&welcome);
        let decoded = ProtocolCodec::try_decode_server(&wire).expect("decode Welcome v10");
        assert_eq!(decoded, welcome);

        // Corrupting the trailing float (`lean_speed`) in Welcome movement payload to NaN must fail decode
        let mut bad_wire = wire.clone();
        let len = bad_wire.len();
        bad_wire[len - 4..len].copy_from_slice(&f32::NAN.to_le_bytes());
        assert_eq!(
            ProtocolCodec::try_decode_server(&bad_wire),
            Err(DecodeError::NonFiniteFloat)
        );
    }

    #[test]
    fn phase10_5_dive_supine_wallrun_walljump_mantle_lean_and_downhill_slide() {
        let cfg = SimConfig::DEFAULT;
        let mv = MovementConfig::sandbox();
        let rate = cfg.tick_rate;
        let dt = 1.0 / (rate as f32);

        // 1. Forward dive launches ballistic arc -> lands into Prone; backward dive -> lands into Supine!
        let mut st = StanceState::new();
        let fwd_dive = st.step_tick_with_movement(
            StanceInput {
                dive: true,
                sprint: true,
                is_grounded: true,
                can_stand: true,
                can_crouch: true,
                horiz_speed: 8.5,
                wish_dir: Vec3::new(0.0, 0.0, -1.0),
                look_forward: Vec3::new(0.0, 0.0, -1.0),
                yaw: 0.0,
                ..Default::default()
            },
            rate,
            &mv,
        );
        assert!(fwd_dive.started_dive);
        assert_eq!(st.stance(), StanceKind::Diving);
        let launch_vel = fwd_dive.dive_launch_velocity.expect("dive launch vel");
        assert!(launch_vel.y > 3.5);
        assert!(PMove::horizontal_speed(launch_vel) >= mv.dive_horiz_speed - 0.01);

        // Airborne grace ticks stay Diving, then landing transitions cleanly to Prone
        for _ in 0..5 {
            st.step_tick_with_movement(
                StanceInput {
                    is_grounded: false,
                    can_stand: true,
                    can_crouch: true,
                    yaw: 0.0,
                    ..Default::default()
                },
                rate,
                &mv,
            );
        }
        assert_eq!(st.stance(), StanceKind::Diving);
        let land = st.step_tick_with_movement(
            StanceInput {
                is_grounded: true,
                can_stand: true,
                can_crouch: true,
                yaw: 0.0,
                ..Default::default()
            },
            rate,
            &mv,
        );
        assert!(land.landed_from_dive);
        assert_eq!(st.stance(), StanceKind::Prone);

        // 2. Omnimovement Prone <-> Supine: turning camera >100 deg flips to Supine, turning back <75 deg returns to Prone
        st.step_tick_with_movement(
            StanceInput {
                is_grounded: true,
                can_stand: true,
                can_crouch: true,
                yaw: 120.0_f32.to_radians(),
                ..Default::default()
            },
            rate,
            &mv,
        );
        assert_eq!(st.stance(), StanceKind::Supine);
        // Hysteresis zone (85 deg) stays Supine (no flicker!)
        st.step_tick_with_movement(
            StanceInput {
                is_grounded: true,
                can_stand: true,
                can_crouch: true,
                yaw: 85.0_f32.to_radians(),
                ..Default::default()
            },
            rate,
            &mv,
        );
        assert_eq!(st.stance(), StanceKind::Supine);
        // Rotating back within 75 deg returns smoothly to Prone
        st.step_tick_with_movement(
            StanceInput {
                is_grounded: true,
                can_stand: true,
                can_crouch: true,
                yaw: 40.0_f32.to_radians(),
                ..Default::default()
            },
            rate,
            &mv,
        );
        assert_eq!(st.stance(), StanceKind::Prone);

        // Backward dive lands directly in Supine!
        let mut st_back = StanceState::new();
        let back_dive = st_back.step_tick_with_movement(
            StanceInput {
                dive: true,
                sprint: true,
                is_grounded: true,
                can_stand: true,
                can_crouch: true,
                horiz_speed: 8.0,
                wish_dir: Vec3::new(0.0, 0.0, 1.0), // opposite of look_forward (0, 0, -1)
                look_forward: Vec3::new(0.0, 0.0, -1.0),
                yaw: 0.0,
                ..Default::default()
            },
            rate,
            &mv,
        );
        assert!(back_dive.started_dive);
        for _ in 0..5 {
            st_back.step_tick_with_movement(
                StanceInput {
                    is_grounded: false,
                    can_stand: true,
                    can_crouch: true,
                    ..Default::default()
                },
                rate,
                &mv,
            );
        }
        st_back.step_tick_with_movement(
            StanceInput {
                is_grounded: true,
                can_stand: true,
                can_crouch: true,
                ..Default::default()
            },
            rate,
            &mv,
        );
        assert_eq!(st_back.stance(), StanceKind::Supine);

        // 3. Wall Run -> Wall Jump -> same-wall anti-cheese block -> opposite-wall jump allowed!
        let mut wst = StanceState::new();
        let wr = wst.step_tick_with_movement(
            StanceInput {
                is_grounded: false,
                can_stand: true,
                can_crouch: true,
                horiz_speed: 8.0,
                vertical_vel: 0.5,
                move_forward: 1.0,
                wish_dir: Vec3::new(0.0, 0.0, -1.0),
                look_forward: Vec3::new(0.0, 0.0, -1.0),
                wall: WallContact {
                    normal: Vec3::new(-1.0, 0.0, 0.0), // wall on right (+X), normal points -X
                    side: 1,
                },
                ..Default::default()
            },
            rate,
            &mv,
        );
        assert!(wr.started_wall_run);
        assert_eq!(wst.stance(), StanceKind::WallRunning);
        assert_eq!(wst.wall_run_side, 1);

        // PMove during WallRunning applies reduced gravity and maintains wall_run_speed
        let wr_vel = PMove::step_velocity_with_movement(
            Vec3::new(0.0, 0.0, -6.0),
            false,
            PlayerInputCmd {
                tick: 1,
                client_view_tick: 0,
                move_right: 0.0,
                move_forward: 1.0,
                yaw: 0.0,
                pitch: 0.0,
                buttons: InputButtons::NONE,
                subtick_shot: None,
                weapon_switch_slot: None,
            },
            dt,
            &cfg,
            WeaponMobilityFactors::default(),
            StanceKind::WallRunning,
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::new(-1.0, 0.0, 0.0),
            false,
            false,
            &mv,
        );
        assert!(wr_vel.z < -8.5, "wall run should propel along wall tangent: {wr_vel:?}");
        assert!(wr_vel.y > -cfg.gravity * dt * 0.5, "wall run should reduce gravity");

        // Wall jump off right wall
        let wj1 = wst.step_tick_with_movement(
            StanceInput {
                jump: true,
                is_grounded: false,
                can_stand: true,
                can_crouch: true,
                horiz_speed: 9.0,
                wish_dir: Vec3::new(0.0, 0.0, -1.0),
                look_forward: Vec3::new(0.0, 0.0, -1.0),
                wall: WallContact {
                    normal: Vec3::new(-1.0, 0.0, 0.0),
                    side: 1,
                },
                ..Default::default()
            },
            rate,
            &mv,
        );
        assert!(wj1.triggered_wall_jump);
        let wj1_vel = wj1.wall_jump_velocity.expect("wall jump velocity");
        assert!(wj1_vel.x < -6.0 && wj1_vel.y > 7.5);
        assert_eq!(wst.wall_jumps_used, 1);

        // Releasing jump then pressing jump on the SAME wall normal must be blocked (anti-cheese)
        wst.step_tick_with_movement(
            StanceInput {
                jump: false,
                is_grounded: false,
                can_stand: true,
                can_crouch: true,
                ..Default::default()
            },
            rate,
            &mv,
        );
        let same_wall = wst.step_tick_with_movement(
            StanceInput {
                jump: true,
                is_grounded: false,
                can_stand: true,
                can_crouch: true,
                wall: WallContact {
                    normal: Vec3::new(-1.0, 0.0, 0.0),
                    side: 1,
                },
                ..Default::default()
            },
            rate,
            &mv,
        );
        assert!(!same_wall.triggered_wall_jump, "cannot infinitely jump same flat wall");
        assert!(same_wall.triggered_air_jump, "falls through cleanly to air jump");

        // Opposite wall (+X normal) allows 2nd wall jump!
        wst.step_tick_with_movement(
            StanceInput {
                jump: false,
                is_grounded: false,
                can_stand: true,
                can_crouch: true,
                ..Default::default()
            },
            rate,
            &mv,
        );
        let opp_wall = wst.step_tick_with_movement(
            StanceInput {
                jump: true,
                is_grounded: false,
                can_stand: true,
                can_crouch: true,
                wall: WallContact {
                    normal: Vec3::new(1.0, 0.0, 0.0),
                    side: -1,
                },
                ..Default::default()
            },
            rate,
            &mv,
        );
        assert!(opp_wall.triggered_wall_jump);
        assert_eq!(wst.wall_jumps_used, 2);

        // 4. Ledge Mantle interpolates smoothly onto target ledge and exits to Standing
        let mut mst = StanceState::new();
        let target_ledge = Vec3::new(0.0, 1.35, -2.0);
        let m_start = mst.step_tick_with_movement(
            StanceInput {
                jump: true,
                is_grounded: false,
                can_stand: true,
                can_crouch: true,
                feet_pos: Vec3::new(0.0, 0.1, -1.2),
                ledge: LedgeProbe {
                    can_mantle: true,
                    target_feet: target_ledge,
                },
                ..Default::default()
            },
            rate,
            &mv,
        );
        assert!(m_start.started_mantle);
        assert_eq!(mst.stance(), StanceKind::Mantling);
        let mut last_pos = Vec3::ZERO;
        for _ in 0..40 {
            let out = mst.step_tick_with_movement(
                StanceInput {
                    can_stand: true,
                    can_crouch: true,
                    ..Default::default()
                },
                rate,
                &mv,
            );
            if let Some(p) = out.mantle_position {
                last_pos = p;
            }
            if mst.stance() != StanceKind::Mantling {
                break;
            }
        }
        assert_eq!(mst.stance(), StanceKind::Standing);
        assert!((last_pos.y - target_ledge.y).abs() < 0.02);
        assert!((last_pos.z - target_ledge.z).abs() < 0.02);

        // 5. Coyote time, tactical leaning, and downhill slide boost
        let mut cst = StanceState::new();
        // Grounded -> walk off ledge -> jump 3 ticks later -> coyote jump fires!
        cst.step_tick_with_movement(
            StanceInput {
                is_grounded: true,
                can_stand: true,
                can_crouch: true,
                lean_right: true,
                ..Default::default()
            },
            rate,
            &mv,
        );
        assert!(cst.lean_amount > 0.0);
        for _ in 0..3 {
            cst.step_tick_with_movement(
                StanceInput {
                    is_grounded: false,
                    can_stand: true,
                    can_crouch: true,
                    ..Default::default()
                },
                rate,
                &mv,
            );
        }
        let coyote = cst.step_tick_with_movement(
            StanceInput {
                jump: true,
                is_grounded: false,
                can_stand: true,
                can_crouch: true,
                ..Default::default()
            },
            rate,
            &mv,
        );
        assert!(coyote.triggered_buffered_or_coyote_jump);

        // Downhill slide on a 25-degree ramp accelerates above entry speed!
        let slope_angle = 25.0_f32.to_radians();
        let ramp_normal = Vec3::new(0.0, slope_angle.cos(), slope_angle.sin());
        let mut slide_vel = Vec3::new(0.0, 0.0, 10.0);
        let dummy_cmd = PlayerInputCmd {
            tick: 1,
            client_view_tick: 0,
            move_right: 0.0,
            move_forward: 0.0,
            yaw: PI,
            pitch: 0.0,
            buttons: InputButtons::CROUCH,
            subtick_shot: None,
            weapon_switch_slot: None,
        };
        for _ in 0..32 {
            slide_vel = PMove::step_velocity_with_movement(
                slide_vel,
                true,
                dummy_cmd,
                dt,
                &cfg,
                WeaponMobilityFactors::default(),
                StanceKind::Sliding,
                ramp_normal,
                Vec3::ZERO,
                false,
                false,
                &mv,
            );
        }
        assert!(
            PMove::horizontal_speed(slide_vel) > 11.0,
            "downhill slide should accelerate on ramp, got {}",
            PMove::horizontal_speed(slide_vel)
        );

        // 6. Feature gating: Classic preset blocks dive, slide, prone, lean, wall run, wall jump, and air jumps
        let classic = MovementConfig::classic();
        let mut cl_st = StanceState::new();
        let blocked = cl_st.step_tick_with_movement(
            StanceInput {
                dive: true,
                prone: true,
                sprint: true,
                lean_left: true,
                is_grounded: true,
                can_stand: true,
                can_crouch: true,
                horiz_speed: 9.0,
                wish_dir: Vec3::new(0.0, 0.0, -1.0),
                ..Default::default()
            },
            rate,
            &classic,
        );
        assert!(!blocked.started_dive);
        assert_eq!(cl_st.stance(), StanceKind::Standing);
        assert_eq!(cl_st.lean_amount, 0.0);

        // 7. Delta snapshot 8-byte StanceSnapshotState round-trip + invalid lean/wall_run_side rejection + LeanMode settings
        let mut srv_h = SnapshotHistory::new(8);
        let mut cli_h = SnapshotHistory::new(8);
        let snap1 = PlayerSnapshot {
            peer_id: 2,
            server_tick: 1,
            last_processed_input_tick: 1,
            position: Vec3::new(1.0, 2.0, 3.0),
            velocity: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            is_grounded: false,
            health: 100,
            is_alive: true,
            kills: 0,
            deaths: 0,
            server_input_buffer_depth: 1,
            echoed_client_time_ms: 10,
            weapon: WeaponSnapshotState::default(),
            ability: AbilitySnapshotState::default(),
            stance: StanceSnapshotState {
                stance: StanceKind::WallRunning,
                slide_ticks_left: 40,
                slide_cooldown_ticks: 0,
                melee_cooldown_ticks: 0,
                lean_i8: -75,
                air_jumps_used: 1,
                wall_jumps_used: 2,
                wall_run_side: -1,
            },
        };
        srv_h.record_server_snapshot(1, &[snap1]);
        let kf = srv_h.encode_for_peer(1, 0);
        let w = cli_h.decode_and_apply(&kf).unwrap().unwrap();
        assert_eq!(w.players[0].stance, snap1.stance);

        let mut settings = UserSettings::default();
        assert_eq!(settings.lean_mode, LeanMode::Hold);
        assert_eq!(settings.keybinds.get(KeybindAction::Dive), InputBinding::Key(KEY_ALT));
        assert_eq!(settings.keybinds.get(KeybindAction::LeanLeft), InputBinding::Key(b'X' as u32));
        assert_eq!(settings.keybinds.get(KeybindAction::LeanRight), InputBinding::Key(b'C' as u32));
        settings.lean_mode = LeanMode::Toggle;
        let ini = settings.to_cfg_string();
        assert!(ini.contains("lean_mode = toggle"));
        let (parsed_s, s_warn) = UserSettings::from_cfg_str(&ini);
        assert!(s_warn.is_empty(), "settings warnings: {s_warn:?}");
        assert_eq!(parsed_s.lean_mode, LeanMode::Toggle);
    }

    #[test]
    fn phase10_5_review_and_starved_tick_regressions() {
        let cfg = SimConfig::DEFAULT;
        let mv = MovementConfig::sandbox();
        let rate = cfg.tick_rate;
        let dt = 1.0 / (rate as f32);

        // H4: Starved ticks must preserve Supine, WallRunning, and held lean_amount
        let mut st = StanceState::new();
        st.stance = StanceKind::Supine;
        st.prone_anchor_yaw = PI;
        st.lean_amount = 1.0;
        for _ in 0..8 {
            st.step_starved_tick_with_movement(true, true, true, 0.0, rate, &mv);
        }
        assert_eq!(st.stance(), StanceKind::Supine);
        assert!((st.lean_amount - 1.0).abs() < 1e-4);

        let mut wr = StanceState::new();
        wr.stance = StanceKind::WallRunning;
        wr.wall_run_ticks_left = 40;
        wr.wall_run_side = -1;
        wr.wall_run_normal = Vec3::new(1.0, 0.0, 0.0);
        for _ in 0..4 {
            wr.step_starved_tick_with_movement(false, true, true, 9.0, rate, &mv);
        }
        assert_eq!(wr.stance(), StanceKind::WallRunning);
        assert_eq!(wr.wall_run_side, -1);

        // H3: WallRunning rising velocity applies full gravity + 2.5 m/s cap (prevents 10m arena escape)
        let mut vy = 8.2_f32;
        let mut max_rise = 0.0_f32;
        let mut y = 0.0_f32;
        for _ in 0..102 {
            let v = PMove::step_velocity_with_movement(
                Vec3::new(0.0, vy, -9.5),
                false,
                PlayerInputCmd {
                    tick: 1,
                    client_view_tick: 0,
                    move_right: 0.0,
                    move_forward: 1.0,
                    yaw: 0.0,
                    pitch: 0.0,
                    buttons: InputButtons::NONE,
                    subtick_shot: None,
                    weapon_switch_slot: None,
                },
                dt,
                &cfg,
                WeaponMobilityFactors::default(),
                StanceKind::WallRunning,
                Vec3::new(0.0, 1.0, 0.0),
                Vec3::new(1.0, 0.0, 0.0),
                false,
                false,
                &mv,
            );
            vy = v.y;
            y += vy * dt;
            max_rise = max_rise.max(y);
        }
        assert!(
            max_rise < 1.5,
            "wall-run rising gravity must prevent high vertical climbing, got {max_rise}"
        );

        // H2: Reconciling into Mantling without predicted mantle endpoints must NOT emit (0,0,0) teleport
        let mut m = StanceState::new();
        m.apply_snapshot_state(
            StanceSnapshotState {
                stance: StanceKind::Mantling,
                slide_ticks_left: 12,
                ..Default::default()
            },
            rate,
            &mv.stance,
        );
        let m_out = m.step_tick_with_movement(
            StanceInput {
                can_stand: true,
                can_crouch: true,
                ..Default::default()
            },
            rate,
            &mv,
        );
        assert!(m_out.mantle_position.is_none());

        // M1: Arena dive landing under low ceiling (can_crouch=false, can_stand=false) must not expand capsule
        let arena = MovementConfig::arena();
        let mut dive = StanceState::new();
        dive.stance = StanceKind::Diving;
        dive.dive_air_grace_ticks = 0;
        let d_blocked = dive.step_tick_with_movement(
            StanceInput {
                is_grounded: true,
                can_stand: false,
                can_crouch: false,
                ..Default::default()
            },
            rate,
            &arena,
        );
        assert!(!d_blocked.landed_from_dive);
        assert_eq!(dive.stance(), StanceKind::Diving);

        // M1: WallRunning exit under low ceiling falls back to Crouching
        let mut wr_low = StanceState::new();
        wr_low.stance = StanceKind::WallRunning;
        wr_low.wall_run_ticks_left = 1;
        wr_low.wall_run_side = 1;
        wr_low.wall_run_normal = Vec3::new(-1.0, 0.0, 0.0);
        wr_low.step_tick_with_movement(
            StanceInput {
                is_grounded: false,
                can_stand: false,
                can_crouch: true,
                horiz_speed: 9.0,
                wall: WallContact {
                    normal: Vec3::new(-1.0, 0.0, 0.0),
                    side: 1,
                },
                ..Default::default()
            },
            rate,
            &mv,
        );
        assert_eq!(wr_low.stance(), StanceKind::Crouching);

        // M2: Held-Jump bunny-hop consumes coyote_ticks_left so Classic (max_air_jumps=0) gets no extra mid-air jump
        let classic = MovementConfig::classic();
        let mut bhop = StanceState::new();
        bhop.prev_jump_held = true;
        bhop.step_tick_with_movement(
            StanceInput {
                jump: true,
                is_grounded: true,
                can_stand: true,
                can_crouch: true,
                ..Default::default()
            },
            rate,
            &classic,
        );
        assert_eq!(bhop.coyote_ticks_left, 0);
        // Release jump airborne then tap jump: must NOT trigger coyote or air jump
        bhop.step_tick_with_movement(
            StanceInput {
                jump: false,
                is_grounded: false,
                can_stand: true,
                can_crouch: true,
                ..Default::default()
            },
            rate,
            &classic,
        );
        let tap = bhop.step_tick_with_movement(
            StanceInput {
                jump: true,
                is_grounded: false,
                can_stand: true,
                can_crouch: true,
                ..Default::default()
            },
            rate,
            &classic,
        );
        assert!(!tap.triggered_buffered_or_coyote_jump);
        assert!(!tap.triggered_air_jump);

        // L1: MovementConfig::sanitized clamps NaN fallback into dependent bounds
        let mut bad_mv = MovementConfig::sandbox();
        bad_mv.auto_supine_angle_deg = 70.0;
        bad_mv.prone_return_angle_deg = f32::NAN;
        let clean_mv = bad_mv.sanitized();
        assert!(clean_mv.prone_return_angle_deg <= clean_mv.auto_supine_angle_deg - 10.0);

        // L2: delta_snapshot rejects air_jumps_used > MAX_AIR_JUMPS_CAP
        let mut srv_h = SnapshotHistory::new(8);
        let mut cli_h = SnapshotHistory::new(8);
        let snap_ok = PlayerSnapshot {
            peer_id: 1,
            server_tick: 1,
            last_processed_input_tick: 1,
            position: Vec3::ZERO,
            velocity: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            is_grounded: true,
            is_alive: true,
            health: 100,
            kills: 0,
            deaths: 0,
            server_input_buffer_depth: 1,
            echoed_client_time_ms: 0,
            weapon: WeaponSnapshotState::default(),
            ability: AbilitySnapshotState::default(),
            stance: StanceSnapshotState {
                stance: StanceKind::Standing,
                air_jumps_used: MAX_AIR_JUMPS_CAP,
                ..Default::default()
            },
        };
        srv_h.record_server_snapshot(1, &[snap_ok]);
        let mut wire = srv_h.encode_for_peer(1, 0);
        // Corrupt air_jumps_used byte (3rd byte from end of 8-byte MASK_STANCE payload)
        let wlen = wire.len();
        wire[wlen - 3] = MAX_AIR_JUMPS_CAP + 1;
        assert_eq!(
            cli_h.decode_and_apply(&wire),
            Err(DecodeError::InvalidEnumValue(MAX_AIR_JUMPS_CAP + 1))
        );

        // L3: Disabling allow_omni_sprint blocks backward slides even when allow_slide = true
        let mut no_omni = MovementConfig::sandbox();
        no_omni.features.allow_omni_sprint = false;
        let mut slide_st = StanceState::new();
        let back_out = slide_st.step_tick_with_movement(
            StanceInput {
                crouch: true,
                sprint: true,
                is_grounded: true,
                can_stand: true,
                can_crouch: true,
                horiz_speed: 9.0,
                move_forward: -1.0,
                wish_dir: Vec3::new(0.0, 0.0, 1.0),
                ..Default::default()
            },
            rate,
            &no_omni,
        );
        assert!(!back_out.started_slide);
        assert_eq!(slide_st.stance(), StanceKind::Crouching);
    }

    #[test]
    fn phase11_unit1_weapon_registry_sorted_ids_hash_validation_and_cli() {
        // 1. WeaponRegistry::new sorts specs deterministically by slug regardless of input order
        let reg_a = WeaponRegistry::new(
            vec![
                WeaponSpec::pistol(),
                WeaponSpec::knife(),
                WeaponSpec::assault_rifle(),
            ],
            &[
                "assault_rifle".to_string(),
                "pistol".to_string(),
                "knife".to_string(),
            ],
        )
        .expect("valid registry A");

        let reg_b = WeaponRegistry::new(
            vec![
                WeaponSpec::assault_rifle(),
                WeaponSpec::pistol(),
                WeaponSpec::knife(),
            ],
            &[
                "assault_rifle".to_string(),
                "pistol".to_string(),
                "knife".to_string(),
            ],
        )
        .expect("valid registry B");

        assert_eq!(reg_a, reg_b);
        assert_eq!(reg_a.id_by_slug("assault_rifle"), Some(WeaponId(0)));
        assert_eq!(reg_a.id_by_slug("knife"), Some(WeaponId(1)));
        assert_eq!(reg_a.id_by_slug("pistol"), Some(WeaponId(2)));
        assert_eq!(
            reg_a.default_loadout(),
            &[WeaponId::ASSAULT_RIFLE, WeaponId::PISTOL, WeaponId::KNIFE]
        );
        assert_eq!(reg_a, WeaponRegistry::builtin_default());

        // 2. Canonical sim bytes are non-empty and content_hash is non-zero and sensitive to sim edits
        assert!(!reg_a.canonical_sim_bytes().is_empty());
        assert_ne!(reg_a.content_hash(), 0);
        assert_eq!(reg_a.content_hash(), reg_b.content_hash());

        let mut tweaked_ar = WeaponSpec::assault_rifle();
        tweaked_ar.ballistics.damage_per_bullet += 1;
        let reg_tweaked = WeaponRegistry::new(
            vec![tweaked_ar, WeaponSpec::pistol(), WeaponSpec::knife()],
            &[
                "assault_rifle".to_string(),
                "pistol".to_string(),
                "knife".to_string(),
            ],
        )
        .expect("tweaked registry");
        assert_ne!(reg_a.content_hash(), reg_tweaked.content_hash());

        // Reordering default_loadout also changes content_hash (affects spawn state)
        let reg_reordered_loadout = WeaponRegistry::new(
            vec![
                WeaponSpec::assault_rifle(),
                WeaponSpec::pistol(),
                WeaponSpec::knife(),
            ],
            &["pistol".to_string(), "assault_rifle".to_string()],
        )
        .expect("reordered loadout");
        assert_ne!(reg_a.content_hash(), reg_reordered_loadout.content_hash());

        // 3. Validation rejects empty registry, invalid/duplicate slugs, bad loadouts, and invalid sim invariants
        assert_eq!(
            WeaponRegistry::new(vec![], &["assault_rifle".to_string()]).unwrap_err(),
            WeaponRegistryError::EmptyRegistry
        );
        assert_eq!(
            WeaponRegistry::new(
                vec![WeaponSpec::assault_rifle(), WeaponSpec::assault_rifle()],
                &["assault_rifle".to_string()],
            )
            .unwrap_err(),
            WeaponRegistryError::DuplicateSlug("assault_rifle".to_string())
        );
        let mut bad_slug = WeaponSpec::pistol();
        bad_slug.slug = "Bad Slug!".to_string();
        assert_eq!(
            WeaponRegistry::new(vec![bad_slug], &["Bad Slug!".to_string()]).unwrap_err(),
            WeaponRegistryError::InvalidSlug("Bad Slug!".to_string())
        );
        assert_eq!(
            WeaponRegistry::new(vec![WeaponSpec::pistol()], &[]).unwrap_err(),
            WeaponRegistryError::EmptyLoadout
        );
        assert_eq!(
            WeaponRegistry::new(vec![WeaponSpec::pistol()], &["ghost_gun".to_string()]).unwrap_err(),
            WeaponRegistryError::UnknownLoadoutSlug("ghost_gun".to_string())
        );

        let mut bad_rpm = WeaponSpec::pistol();
        bad_rpm.fire.rpm = 0;
        assert!(matches!(
            WeaponRegistry::new(vec![bad_rpm], &["pistol".to_string()]).unwrap_err(),
            WeaponRegistryError::InvalidSpec { ref slug, .. } if slug == "pistol"
        ));

        let mut bad_pattern = WeaponSpec::pistol();
        bad_pattern.recoil = RecoilModel::Pattern {
            points: vec![],
            reset_ticks: 10,
            centerspeed_deg_per_sec: 10.0,
            visual_kick_z_m: 0.01,
            visual_kick_pitch_deg: 1.0,
        };
        assert!(matches!(
            WeaponRegistry::new(vec![bad_pattern], &["pistol".to_string()]).unwrap_err(),
            WeaponRegistryError::InvalidSpec { ref slug, .. } if slug == "pistol"
        ));

        // 4. Out-of-bounds wire WeaponId is safely ignored by LoadoutState::apply_active_snapshot
        let mut loadout = LoadoutState::default_loadout(&reg_a, 64);
        let bad_wire_snap = WeaponSnapshotState {
            weapon_id: WeaponId::from_u8(99),
            active_slot: 0,
            ammo_in_mag: 1,
            ammo_reserve: 1,
            phase_kind: WEAPON_PHASE_READY,
            phase_ticks_left: 0,
            ads_q: 0,
        };
        loadout.apply_active_snapshot(bad_wire_snap, &reg_a, 64);
        assert_eq!(loadout.active().weapon_id, WeaponId::ASSAULT_RIFLE);
        assert_eq!(loadout.active().ammo_in_mag, 30);

        // 5. CLI flag parsing supports --weapons-dir and --movement-config (plus legacy --movement-cfg)
        let cli_args: Vec<String> = vec![
            "--weapons-dir=res://custom/weapons".into(),
            "--movement-config".into(),
            "res://custom/movement.toml".into(),
        ];
        assert_eq!(
            parse_weapons_dir_cli_arg(&cli_args).as_deref(),
            Some("res://custom/weapons")
        );
        let (mv_cli, mv_warn) = parse_movement_cli_args(&cli_args);
        assert!(mv_warn.is_empty());
        assert_eq!(
            mv_cli.config_path.as_deref(),
            Some("res://custom/movement.toml")
        );
    }

    #[test]
    fn phase11_unit2_protocol_v11_demo_v2_weapon_content_hash_sync() {
        assert_eq!(PROTOCOL_VERSION, 12);
        assert_eq!(DEMO_FORMAT_VERSION, 2);

        let cfg = SimConfig::DEFAULT;
        let reg = WeaponRegistry::builtin_default();
        let expected_hash = reg.content_hash();
        let wrong_hash = expected_hash ^ 0xDEAD_BEEF_CAFE_BABEu64;

        // 1. Hello round-trip preserves weapon_content_hash bit-for-bit
        let hello = ClientMessage::Hello {
            protocol_version: PROTOCOL_VERSION,
            sim_tick_rate: 64,
            weapon_content_hash: expected_hash,
            player_name: "Tester".to_string(),
            join_ticket: String::new(),
        };
        let wire = ProtocolCodec::encode_client(&hello);
        assert_eq!(ProtocolCodec::try_decode_client(&wire, &cfg).unwrap(), hello);

        // 2. PeerGuard rejects mismatched weapon_content_hash with a plain actionable reason
        let mut guard = PeerGuard::new(0, PeerGuardConfig::DEFAULT);
        match guard.handle_hello(
            2,
            PROTOCOL_VERSION,
            64,
            wrong_hash,
            "Tester",
            "",
            0,
            16,
            64,
            expected_hash,
            None,
        ) {
            HandshakeResult::Rejected { reason } => {
                assert!(
                    reason.contains("Weapon config mismatch"),
                    "unexpected rejection reason: {reason}"
                );
                assert!(reason.contains(&format!("{expected_hash:016x}")));
                assert!(reason.contains(&format!("{wrong_hash:016x}")));
            }
            other => panic!("expected Rejected on weapon hash mismatch, got {other:?}"),
        }
        assert!(!guard.is_authenticated());

        // Matching hash succeeds
        assert_eq!(
            guard.handle_hello(
                2,
                PROTOCOL_VERSION,
                64,
                expected_hash,
                "Tester",
                "",
                0,
                16,
                64,
                expected_hash,
                None,
            ),
            HandshakeResult::Accepted {
                display_name: "Tester".to_string(),
                account_id: None,
                team_hint: None,
                is_guest: false,
            }
        );

        // 3. DemoHeader v2 encodes weapon_content_hash and validates against active registry
        let header = DemoHeader {
            format_version: DEMO_FORMAT_VERSION,
            protocol_version: PROTOCOL_VERSION,
            tick_rate: 64,
            weapon_content_hash: expected_hash,
            server_name: "HashDemo".to_string(),
            map_id: DEFAULT_MAP_ID.to_string(),
            match_config: MatchConfig::DEFAULT,
        };
        let demo_bytes = DemoEncoder::encode_recording(
            &header,
            &[DemoFrame {
                tick: 1,
                event: DemoEvent::Killfeed("hash check".to_string()),
            }],
        );
        let rec = DemoRecording::decode_bytes_with_weapon_hash(&demo_bytes, expected_hash)
            .expect("matching demo hash should decode");
        assert_eq!(rec.header.weapon_content_hash, expected_hash);
        assert_eq!(
            DemoRecording::decode_bytes_with_weapon_hash(&demo_bytes, wrong_hash).unwrap_err(),
            DemoError::WeaponConfigMismatch {
                expected: wrong_hash,
                actual: expected_hash,
            }
        );
    }

    #[test]
    fn phase11_unit1_sha256_hmac_rfc_vectors_and_join_tickets() {
        // FIPS 180-4 SHA-256 test vectors
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );

        // RFC 4231 Test Case 2: key = "Jefe", data = "what do ya want for nothing?"
        let mac = hmac_sha256(b"Jefe", b"what do ya want for nothing?");
        let mac_hex: String = mac.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(
            mac_hex,
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
        assert!(constant_time_eq(&mac, &mac));
        let mut flipped = mac;
        flipped[31] ^= 0x01;
        assert!(!constant_time_eq(&mac, &flipped));

        // Base64url round-trip for every remainder length (0, 1, 2)
        for sample in [b"".as_slice(), b"a", b"ab", b"abc", b"hello-world!"] {
            let enc = base64url_encode(sample);
            assert!(!enc.contains('='));
            assert_eq!(base64url_decode(&enc).as_deref(), Some(sample));
        }

        // Join ticket signing, ±30s skew leeway, tamper rejection, and lobby vs matchmade shape
        let secret = b"0123456789abcdef0123456789abcdef";
        let claims = JoinTicketClaims {
            ticket_id: "tkt_001".to_string(),
            kind: TicketKind::Matchmade,
            account_id: "acc_alice".to_string(),
            display_name: "Alice".to_string(),
            server_id: "srv-na-1".to_string(),
            match_id: "match_42".to_string(),
            map_id: "arena".to_string(),
            mode_id: MODE_TEAM_DEATHMATCH,
            team_hint: TEAM_ALPHA,
            is_guest: false,
            iat_unix: 1_000,
            exp_unix: 1_090,
        };
        let token = sign_join_ticket(&claims, secret).expect("valid claims sign cleanly");
        assert!(token.len() <= MAX_JOIN_TICKET_BYTES);
        assert_eq!(verify_join_ticket(&token, secret, 1_050).unwrap(), claims);
        // Within ±30s clock-skew leeway
        assert_eq!(verify_join_ticket(&token, secret, 970).unwrap(), claims);
        assert_eq!(verify_join_ticket(&token, secret, 1_120).unwrap(), claims);
        // Beyond ±30s skew rejected
        assert_eq!(
            verify_join_ticket(&token, secret, 969).unwrap_err(),
            TicketError::NotYetValid
        );
        assert_eq!(
            verify_join_ticket(&token, secret, 1_121).unwrap_err(),
            TicketError::Expired
        );
        // Wrong secret and tampered payload rejected
        assert_eq!(
            verify_join_ticket(&token, b"wrong-secret-wrong-secret-wrong!", 1_050).unwrap_err(),
            TicketError::InvalidSignature
        );
        let mut tampered = token.clone().into_bytes();
        tampered[2] = if tampered[2] == b'A' { b'B' } else { b'A' };
        assert_eq!(
            verify_join_ticket(&String::from_utf8(tampered).unwrap(), secret, 1_050).unwrap_err(),
            TicketError::InvalidSignature
        );

        // Lobby ticket requires empty match_id; Matchmade ticket requires non-empty match_id
        let mut bad_lobby = claims.clone();
        bad_lobby.kind = TicketKind::Lobby;
        assert!(matches!(
            sign_join_ticket(&bad_lobby, secret),
            Err(TicketError::InvalidClaims(_))
        ));
        bad_lobby.match_id.clear();
        let lobby_token = sign_join_ticket(&bad_lobby, secret).unwrap();
        assert_eq!(
            verify_join_ticket(&lobby_token, secret, 1_050).unwrap().kind,
            TicketKind::Lobby
        );
    }

    #[test]
    fn phase11_unit1_protocol_v12_and_peer_guard_ticket_enforcement() {
        let cfg = SimConfig::DEFAULT;
        let hash = WeaponRegistry::builtin_default().content_hash();
        let secret = b"super-secret-ticket-key-32-bytes!";

        let mm_claims = JoinTicketClaims {
            ticket_id: "tkt_mm".to_string(),
            kind: TicketKind::Matchmade,
            account_id: "acc_1".to_string(),
            display_name: "VerifiedAlice".to_string(),
            server_id: "srv-1".to_string(),
            match_id: "m_100".to_string(),
            map_id: "arena".to_string(),
            mode_id: MODE_TEAM_DEATHMATCH,
            team_hint: TEAM_BRAVO,
            is_guest: false,
            iat_unix: 2_000,
            exp_unix: 2_090,
        };
        let mm_token = sign_join_ticket(&mm_claims, secret).unwrap();

        // Protocol v12 Hello round-trip preserves weapon_content_hash and join_ticket
        let hello = ClientMessage::Hello {
            protocol_version: PROTOCOL_VERSION,
            sim_tick_rate: 64,
            weapon_content_hash: hash,
            player_name: "SpoofedName".to_string(),
            join_ticket: mm_token.clone(),
        };
        let wire = ProtocolCodec::encode_client(&hello);
        assert_eq!(ProtocolCodec::try_decode_client(&wire, &cfg).unwrap(), hello);

        // Non-printable ASCII ticket rejected at codec boundary
        let bad_hello = ProtocolCodec::encode_client(&ClientMessage::Hello {
            protocol_version: PROTOCOL_VERSION,
            sim_tick_rate: 64,
            weapon_content_hash: hash,
            player_name: "Alice".to_string(),
            join_ticket: "bad ticket\n".to_string(),
        });
        assert_eq!(
            ProtocolCodec::try_decode_client(&bad_hello, &cfg).unwrap_err(),
            DecodeError::InvalidUtf8
        );

        // PeerGuard enforces missing ticket, wrong server, wrong account, lobby ticket during match
        let expected_accounts = vec!["acc_1".to_string(), "acc_2".to_string()];
        let ctx = TicketValidationContext {
            ticket_secret: secret,
            server_id: "srv-1",
            expected_match_id: Some("m_100"),
            expected_accounts: Some(&expected_accounts),
            connected_account_ids: &[],
            allow_lobby_tickets: true,
            now_unix: 2_010,
        };

        let mut g = PeerGuard::new(0, PeerGuardConfig::DEFAULT);
        assert!(matches!(
            g.handle_hello(2, PROTOCOL_VERSION, 64, hash, "Spoof", "", 0, 16, 64, hash, Some(&ctx)),
            HandshakeResult::Rejected { reason } if reason.contains("join ticket")
        ));

        let lobby_token = sign_join_ticket(
            &JoinTicketClaims {
                kind: TicketKind::Lobby,
                match_id: String::new(),
                ..mm_claims.clone()
            },
            secret,
        )
        .unwrap();
        assert!(matches!(
            g.handle_hello(2, PROTOCOL_VERSION, 64, hash, "Spoof", &lobby_token, 0, 16, 64, hash, Some(&ctx)),
            HandshakeResult::Rejected { reason } if reason.contains("active match")
        ));

        let wrong_acc_token = sign_join_ticket(
            &JoinTicketClaims {
                account_id: "acc_intruder".to_string(),
                ..mm_claims.clone()
            },
            secret,
        )
        .unwrap();
        assert!(matches!(
            g.handle_hello(2, PROTOCOL_VERSION, 64, hash, "Spoof", &wrong_acc_token, 0, 16, 64, hash, Some(&ctx)),
            HandshakeResult::Rejected { reason } if reason.contains("not assigned")
        ));

        // Valid matchmade ticket binds authoritative display_name, account_id, and team_hint
        assert_eq!(
            g.handle_hello(2, PROTOCOL_VERSION, 64, hash, "SpoofedName", &mm_token, 0, 16, 64, hash, Some(&ctx)),
            HandshakeResult::Accepted {
                display_name: "VerifiedAlice".to_string(),
                account_id: Some("acc_1".to_string()),
                team_hint: Some(TEAM_BRAVO),
                is_guest: false,
            }
        );

        // H6: Full server (2/2) still accepts duplicate-account reconnect when account is already connected
        let connected = vec!["acc_1".to_string(), "acc_2".to_string()];
        let full_ctx = TicketValidationContext {
            connected_account_ids: &connected,
            ..ctx
        };
        let mut g_dup = PeerGuard::new(0, PeerGuardConfig::DEFAULT);
        assert!(matches!(
            g_dup.handle_hello(9, PROTOCOL_VERSION, 64, hash, "Alice", &mm_token, 2, 2, 64, hash, Some(&full_ctx)),
            HandshakeResult::Accepted { account_id: Some(ref id), .. } if id == "acc_1"
        ));
        let mut g_full_new = PeerGuard::new(0, PeerGuardConfig::DEFAULT);
        let acc3_token = sign_join_ticket(
            &JoinTicketClaims {
                account_id: "acc_3".to_string(),
                ..mm_claims.clone()
            },
            secret,
        )
        .unwrap();
        let expected_3 = vec!["acc_1".to_string(), "acc_2".to_string(), "acc_3".to_string()];
        let full_ctx3 = TicketValidationContext {
            expected_accounts: Some(&expected_3),
            connected_account_ids: &connected,
            ..ctx
        };
        assert!(matches!(
            g_full_new.handle_hello(10, PROTOCOL_VERSION, 64, hash, "C", &acc3_token, 2, 2, 64, hash, Some(&full_ctx3)),
            HandshakeResult::Rejected { reason } if reason.contains("Server is full")
        ));

        // Open public lobby server (no active match) accepts Lobby ticket and rejects Matchmade ticket
        let lobby_ctx = TicketValidationContext {
            ticket_secret: secret,
            server_id: "srv-1",
            expected_match_id: None,
            expected_accounts: None,
            connected_account_ids: &[],
            allow_lobby_tickets: true,
            now_unix: 2_010,
        };
        let mut g2 = PeerGuard::new(0, PeerGuardConfig::DEFAULT);
        assert!(matches!(
            g2.handle_hello(3, PROTOCOL_VERSION, 64, hash, "A", &mm_token, 0, 16, 64, hash, Some(&lobby_ctx)),
            HandshakeResult::Rejected { .. }
        ));
        assert!(matches!(
            g2.handle_hello(3, PROTOCOL_VERSION, 64, hash, "A", &lobby_token, 0, 16, 64, hash, Some(&lobby_ctx)),
            HandshakeResult::Accepted { account_id: Some(ref id), .. } if id == "acc_1"
        ));
    }

    #[test]
    fn phase11_unit1_reconnect_grace_1v1_and_restore_peer_stats() {
        let cfg = MatchConfig {
            mode_id: MODE_FFA_DEATHMATCH,
            score_limit: 2,
            min_players: 2,
            warmup_duration_sec: 1,
            countdown_duration_sec: 1,
            match_duration_sec: 60,
            post_match_duration_sec: 2,
        };
        let mut mc = MatchController::for_mode(cfg, 1);
        mc.add_peer_with_team(10, PeerRole::Active, TEAM_FFA);
        mc.add_peer_with_team(20, PeerRole::Active, TEAM_FFA);
        mc.set_peer_ready(10, true);
        mc.set_peer_ready(20, true);
        assert_eq!(mc.step_tick(), MatchTransition::EnteredCountdown);
        assert_eq!(mc.step_tick(), MatchTransition::EnteredLive);

        // Peer 20 scores 1 kill (score = 1 / 2)
        assert_eq!(
            mc.record_event(MatchEvent::Elimination {
                killer_id: 20,
                victim_id: 10,
                is_headshot: false,
            }),
            MatchTransition::None
        );
        let saved = *mc.peer(20).unwrap();
        assert_eq!((saved.kills, saved.deaths, saved.score), (1, 0, 1));

        // Peer 20 disconnects in a 1v1 while reconnect grace window is open -> match stays Live!
        assert_eq!(mc.set_pending_reconnect_slots(1), MatchTransition::None);
        assert_eq!(mc.remove_peer(20), MatchTransition::None);
        assert_eq!(mc.phase(), MatchPhase::Live);
        assert_eq!(mc.step_tick(), MatchTransition::None);

        // Peer 20 rejoins on a new peer_id (25) within grace -> stats restored, next kill wins!
        mc.add_peer_with_team(25, PeerRole::Active, TEAM_FFA);
        assert!(mc.restore_peer_stats(25, saved.kills, saved.deaths, saved.score));
        assert_eq!(mc.set_pending_reconnect_slots(0), MatchTransition::None);
        assert_eq!(mc.peer(25).unwrap().score, 1);
        assert_eq!(
            mc.record_event(MatchEvent::Elimination {
                killer_id: 25,
                victim_id: 10,
                is_headshot: true,
            }),
            MatchTransition::EnteredPostMatch {
                outcome: MatchOutcome::PlayerWin { peer_id: 25 },
                reason: MatchEndReason::ScoreLimit,
            }
        );

        // Separate 1v1: grace expires without rejoin -> MatchEndReason::Forfeit
        let mut mc2 = MatchController::for_mode(cfg, 1);
        mc2.add_peer_with_team(10, PeerRole::Active, TEAM_FFA);
        mc2.add_peer_with_team(20, PeerRole::Active, TEAM_FFA);
        mc2.set_peer_ready(10, true);
        mc2.set_peer_ready(20, true);
        mc2.step_tick();
        mc2.step_tick();
        assert_eq!(mc2.set_pending_reconnect_slots(1), MatchTransition::None);
        assert_eq!(mc2.remove_peer(20), MatchTransition::None);
        assert_eq!(
            mc2.set_pending_reconnect_slots(0),
            MatchTransition::EnteredPostMatch {
                outcome: MatchOutcome::PlayerWin { peer_id: 10 },
                reason: MatchEndReason::Forfeit,
            }
        );

        // H3: Both players disconnect and their graces expire simultaneously -> EnteredPostMatch(Draw, Forfeit)
        let mut mc3 = MatchController::for_mode(cfg, 1);
        mc3.add_peer_with_team(10, PeerRole::Active, TEAM_FFA);
        mc3.add_peer_with_team(20, PeerRole::Active, TEAM_FFA);
        mc3.set_peer_ready(10, true);
        mc3.set_peer_ready(20, true);
        mc3.step_tick();
        mc3.step_tick();
        assert_eq!(mc3.set_pending_reconnect_slots(2), MatchTransition::None);
        assert_eq!(mc3.remove_peer(10), MatchTransition::None);
        assert_eq!(mc3.remove_peer(20), MatchTransition::None);
        assert_eq!(
            mc3.set_pending_reconnect_slots(0),
            MatchTransition::EnteredPostMatch {
                outcome: MatchOutcome::Draw,
                reason: MatchEndReason::Forfeit,
            }
        );
    }

    #[test]
    fn phase11_unit1_control_plane_server_and_user_config() {
        let mut sc = ServerConfig::default();
        let warns = sc.apply_cli_args([
            "--backend-url=https://api.example.com/",
            "--backend-ca-file=/etc/trigger/ca.pem",
            "--public-host=203.0.113.10",
            "--public-port=27777",
            "--region=US-East",
            "--server-id=srv-edge-1",
            "--require-ticket",
            "--public-lobby",
            "--reconnect-grace-sec=45",
            "--match-start-deadline-sec=75",
        ]);
        assert!(warns.is_empty(), "unexpected warnings: {warns:?}");
        assert_eq!(sc.backend_url.as_deref(), Some("https://api.example.com"));
        assert_eq!(sc.backend_ca_file.as_deref(), Some("/etc/trigger/ca.pem"));
        assert_eq!(sc.public_host.as_deref(), Some("203.0.113.10"));
        assert_eq!(sc.effective_public_port(), 27777);
        assert_eq!(sc.region, "us-east");
        assert_eq!(sc.server_id.as_deref(), Some("srv-edge-1"));
        assert!(sc.require_ticket);
        assert!(sc.public_lobby);
        assert_eq!(sc.reconnect_grace_sec, 45);
        assert_eq!(sc.match_start_deadline_sec, 75);

        let serialized = sc.to_cfg_string();
        let (parsed, p_warns) = ServerConfig::from_cfg_str(&serialized);
        assert!(p_warns.is_empty(), "unexpected cfg warnings: {p_warns:?}");
        assert_eq!(parsed, sc);
        assert_eq!(AdminCommand::parse("drain").unwrap(), AdminCommand::Drain);

        // UserSettings backend_url round-trip and plaintext non-loopback HTTP detector (including M2 edge cases)
        let us = UserSettings {
            backend_url: "https://play.triggerfps.net/".to_string(),
            ..UserSettings::default()
        };
        let (us_rt, us_warns) = UserSettings::from_cfg_str(&us.to_cfg_string());
        assert!(us_warns.is_empty(), "unexpected settings warnings: {us_warns:?}");
        assert_eq!(us_rt.backend_url, "https://play.triggerfps.net");
        assert!(!is_insecure_non_loopback_http("https://play.triggerfps.net"));
        assert!(!is_insecure_non_loopback_http("http://127.0.0.1:8080"));
        assert!(!is_insecure_non_loopback_http("http://127.0.0.2:8080"));
        assert!(!is_insecure_non_loopback_http("http://localhost:8080"));
        assert!(!is_insecure_non_loopback_http("http://[::1]:8080"));
        assert!(is_insecure_non_loopback_http("http://203.0.113.5:8080"));
        assert!(is_insecure_non_loopback_http("http://play.triggerfps.net"));
        assert!(is_insecure_non_loopback_http("http://127.evil.com:8080"));
        assert!(is_insecure_non_loopback_http("HTTP://play.triggerfps.net"));
        assert!(!is_insecure_non_loopback_http("éééé"));
    }
}
