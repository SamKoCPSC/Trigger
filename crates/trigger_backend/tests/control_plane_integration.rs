use std::collections::HashSet;
use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream};
use std::sync::Arc;

use serde_json::{Value, json};
use trigger_backend::{
    AssignmentState, BackendApp, BackendConfig, RunningBackend, ServerAllocator,
    ServerRegisterRequest, StatsStore, is_globally_routable_ip, resolve_client_ip,
    verify_hs256_jwt,
};
use trigger_core::{
    MODE_FFA_DEATHMATCH, MODE_TEAM_DEATHMATCH, PROTOCOL_VERSION, TicketKind, WeaponRegistry,
    format_content_hash_hex, verify_join_ticket,
};

const TEST_JWT_SECRET: &str = "test-jwt-secret-0123456789abcdef0123456789";
const TEST_TICKET_SECRET: &str = "test-ticket-secret-0123456789abcdef012345";
const TEST_SERVER_SECRET: &str = "test-server-secret-0123456789abcdef012345";

fn test_config(db_path: &str, rate_limit: usize) -> BackendConfig {
    let mut trusted = HashSet::new();
    trusted.insert("127.0.0.1".parse::<IpAddr>().unwrap());
    trusted.insert("::1".parse::<IpAddr>().unwrap());
    BackendConfig {
        bind_addr: "127.0.0.1:0".parse::<SocketAddr>().unwrap(),
        db_path: db_path.to_string(),
        jwt_secret: TEST_JWT_SECRET.to_string(),
        ticket_secret: TEST_TICKET_SECRET.to_string(),
        server_secret: TEST_SERVER_SECRET.to_string(),
        trusted_proxies: trusted,
        http_workers: 4,
        max_argon2_concurrency: 4,
        auth_rate_limit_per_min: rate_limit,
        mm_min_players: 2,
        mm_fill_wait_sec: 0,
        queue_poll_ttl_sec: 10,
        server_heartbeat_timeout_sec: 15,
        pending_timeout_sec: 10,
        reserved_timeout_sec: 45,
        ticket_ttl_sec: 90,
    }
}

fn raw_http(
    addr: SocketAddr,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &str,
) -> (u16, Value) {
    let mut stream = TcpStream::connect(addr).expect("connect to test backend");
    let mut req = format!(
        "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nContent-Length: {}\r\nConnection: close\r\n",
        body.len()
    );
    for (k, v) in headers {
        req.push_str(&format!("{k}: {v}\r\n"));
    }
    req.push_str("\r\n");
    req.push_str(body);
    stream.write_all(req.as_bytes()).unwrap();
    stream.flush().unwrap();

    let mut raw_resp = Vec::new();
    stream.read_to_end(&mut raw_resp).unwrap();
    let text = String::from_utf8_lossy(&raw_resp);
    let (head, body_part) = text.split_once("\r\n\r\n").expect("valid HTTP response");
    let status: u16 = head
        .lines()
        .next()
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap()
        .parse()
        .unwrap();
    let json: Value = serde_json::from_str(body_part.trim()).unwrap_or(json!({ "raw": body_part }));
    (status, json)
}

fn start_test_backend(db_path: &str, rate_limit: usize) -> RunningBackend {
    let mut app = Arc::try_unwrap(BackendApp::open(test_config(db_path, rate_limit)).unwrap())
        .ok()
        .unwrap();
    app.log_requests = false;
    RunningBackend::start(Arc::new(app)).unwrap()
}

#[test]
fn fail_closed_config_and_routable_ip_validation() {
    // Non-loopback bind without 32-byte secrets refuses to start
    let mut cfg = test_config(":memory:", 30);
    cfg.bind_addr = "0.0.0.0:8080".parse().unwrap();
    cfg.jwt_secret = "too-short".to_string();
    assert!(cfg.validate().is_err());

    cfg.jwt_secret = TEST_JWT_SECRET.to_string();
    assert!(cfg.validate().is_ok());

    // Public IP classification
    assert!(is_globally_routable_ip("8.8.8.8".parse().unwrap()));
    assert!(!is_globally_routable_ip("127.0.0.1".parse().unwrap()));
    assert!(!is_globally_routable_ip("10.0.0.5".parse().unwrap()));
    assert!(!is_globally_routable_ip("172.16.0.1".parse().unwrap()));
    assert!(!is_globally_routable_ip("192.168.1.10".parse().unwrap()));
    assert!(!is_globally_routable_ip("100.64.0.1".parse().unwrap()));
    assert!(!is_globally_routable_ip("::1".parse().unwrap()));
    assert!(!is_globally_routable_ip("fe80::1".parse().unwrap()));

    // Non-loopback allocator rejects omitted/private public_host (N8)
    let app = BackendApp::open(cfg).unwrap();
    let hash_hex = format_content_hash_hex(WeaponRegistry::builtin_default().content_hash());
    let private_req = ServerRegisterRequest {
        server_id: "srv-priv".to_string(),
        server_name: "Private".to_string(),
        region: "us-east".to_string(),
        public_host: None,
        public_port: 7777,
        map_id: "arena".to_string(),
        mode_id: MODE_FFA_DEATHMATCH,
        max_players: 8,
        protocol_version: PROTOCOL_VERSION,
        weapon_content_hash_hex: hash_hex.clone(),
        require_ticket: true,
        public_lobby: true,
    };
    assert!(app.allocator.register_server(private_req.clone(), "172.17.0.2", 1_000).is_err());
    assert!(app.allocator.register_server(private_req.clone(), "127.0.0.1", 1_000).is_err());
    let mut public_req = private_req;
    public_req.public_host = Some("play.example.com".to_string());
    assert!(app.allocator.register_server(public_req, "172.17.0.2", 1_000).is_ok());

    // Trusted proxy X-Forwarded-For resolution
    let mut trusted = HashSet::new();
    trusted.insert("127.0.0.1".parse().unwrap());
    assert_eq!(
        resolve_client_ip(
            Some("127.0.0.1".parse().unwrap()),
            Some("203.0.113.42, 127.0.0.1"),
            &trusted
        ),
        "203.0.113.42"
    );
    // Untrusted TCP peer cannot spoof X-Forwarded-For
    assert_eq!(
        resolve_client_ip(
            Some("198.51.100.9".parse().unwrap()),
            Some("203.0.113.42"),
            &trusted
        ),
        "198.51.100.9"
    );
}

#[test]
fn auth_refresh_reuse_revocation_guest_rate_limit_and_http_guards() {
    let backend = start_test_backend(":memory:", 20);
    let addr = backend.addr();

    // 1. /healthz and /readyz
    let (st, j) = raw_http(addr, "GET", "/healthz", &[], "");
    assert_eq!(st, 200);
    assert_eq!(j["ok"], true);
    let (st, j) = raw_http(addr, "GET", "/readyz", &[], "");
    assert_eq!(st, 200);
    assert_eq!(j["ready"], true);

    // 2. Register, login, rotate refresh token, and verify reuse revokes whole family
    let (st, reg) = raw_http(
        addr,
        "POST",
        "/api/v1/auth/register",
        &[],
        &json!({
            "username": "alice_1",
            "password": "correct-horse-battery",
            "display_name": "Alice"
        })
        .to_string(),
    );
    assert_eq!(st, 200, "register failed: {reg}");
    let rt1 = reg["refresh_token"].as_str().unwrap().to_string();
    let at1 = reg["access_token"].as_str().unwrap().to_string();

    // Duplicate username -> 409
    let (st, _) = raw_http(
        addr,
        "POST",
        "/api/v1/auth/register",
        &[],
        &json!({"username": "ALICE_1", "password": "correct-horse-battery"}).to_string(),
    );
    assert_eq!(st, 409);

    // alg:none JWT rejected strictly
    let alg_none = "eyJhbGciOiJub25lIiwidHlwIjoiSldUIn0.eyJzdWIiOiJhY2NfMSIsInVzZXJuYW1lIjoiYSIsImRpc3BsYXlfbmFtZSI6IkEiLCJpc19ndWVzdCI6ZmFsc2UsInR5cCI6ImFjY2VzcyIsImlhdCI6MCwiZXhwIjo5OTk5OTk5OTk5fQ.AAAA";
    assert!(verify_hs256_jwt(alg_none, TEST_JWT_SECRET.as_bytes(), 100).is_err());

    // Valid refresh rotates rt1 -> rt2
    let (st, ref1) = raw_http(
        addr,
        "POST",
        "/api/v1/auth/refresh",
        &[],
        &json!({ "refresh_token": rt1 }).to_string(),
    );
    assert_eq!(st, 200);
    let rt2 = ref1["refresh_token"].as_str().unwrap().to_string();
    assert_ne!(rt1, rt2);

    // Replaying rt1 detects reuse and revokes the entire family (so rt2 also stops working!)
    let (st, _) = raw_http(
        addr,
        "POST",
        "/api/v1/auth/refresh",
        &[],
        &json!({ "refresh_token": rt1 }).to_string(),
    );
    assert_eq!(st, 401);
    let (st, _) = raw_http(
        addr,
        "POST",
        "/api/v1/auth/refresh",
        &[],
        &json!({ "refresh_token": rt2 }).to_string(),
    );
    assert_eq!(st, 401);

    // Single-device logout revokes only presented refresh token, leaving a second login intact
    let (st, log_a) = raw_http(
        addr,
        "POST",
        "/api/v1/auth/login",
        &[],
        &json!({"username": "alice_1", "password": "correct-horse-battery"}).to_string(),
    );
    assert_eq!(st, 200);
    let (st, log_b) = raw_http(
        addr,
        "POST",
        "/api/v1/auth/login",
        &[],
        &json!({"username": "alice_1", "password": "correct-horse-battery"}).to_string(),
    );
    assert_eq!(st, 200);
    let rt_a = log_a["refresh_token"].as_str().unwrap().to_string();
    let rt_b = log_b["refresh_token"].as_str().unwrap().to_string();
    let bearer = format!("Bearer {at1}");
    let (st, _) = raw_http(
        addr,
        "POST",
        "/api/v1/auth/logout",
        &[("Authorization", &bearer)],
        &json!({ "refresh_token": rt_a, "all_sessions": false }).to_string(),
    );
    assert_eq!(st, 200);
    // rt_a revoked, rt_b still valid!
    let (st, _) = raw_http(
        addr,
        "POST",
        "/api/v1/auth/refresh",
        &[],
        &json!({ "refresh_token": rt_a }).to_string(),
    );
    assert_eq!(st, 401);
    let (st, _) = raw_http(
        addr,
        "POST",
        "/api/v1/auth/refresh",
        &[],
        &json!({ "refresh_token": rt_b }).to_string(),
    );
    assert_eq!(st, 200);

    // 3. Stateless guest creation & guest refresh preserving account_id (zero DB row)
    let (st, guest) = raw_http(
        addr,
        "POST",
        "/api/v1/auth/guest",
        &[],
        &json!({ "display_name": "GuestOne" }).to_string(),
    );
    assert_eq!(st, 200);
    let guest_id = guest["account_id"].as_str().unwrap().to_string();
    let guest_rt = guest["refresh_token"].as_str().unwrap().to_string();
    assert!(backend.app().store.get_profile_stats(&guest_id, 5).unwrap().is_none());

    let (st, guest_refreshed) = raw_http(
        addr,
        "POST",
        "/api/v1/auth/guest/refresh",
        &[],
        &json!({ "refresh_token": guest_rt }).to_string(),
    );
    assert_eq!(st, 200);
    assert_eq!(guest_refreshed["account_id"].as_str().unwrap(), guest_id);

    // 4. Oversized body (> 64 KiB) -> 413, Transfer-Encoding -> 400
    let big_body = "x".repeat(70_000);
    let (st, _) = raw_http(addr, "POST", "/api/v1/auth/guest", &[], &big_body);
    assert_eq!(st, 413);

    let mut stream = TcpStream::connect(addr).unwrap();
    stream
        .write_all(
            b"POST /api/v1/auth/guest HTTP/1.1\r\nHost: 127.0.0.1\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n0\r\n\r\n",
        )
        .unwrap();
    let mut te_resp = String::new();
    stream.read_to_string(&mut te_resp).unwrap();
    assert!(te_resp.starts_with("HTTP/1.1 400"), "expected 400 on TE, got: {te_resp}");

    // 5. Brute-force rate limiting -> 429 without starving /healthz, including dual-XFF spoofing (H4)
    let limited = start_test_backend(":memory:", 3);
    let laddr = limited.addr();
    for idx in 0..3 {
        let spoofed = format!("203.0.113.{}", idx + 1);
        let (code, _) = raw_http(
            laddr,
            "POST",
            "/api/v1/auth/login",
            &[
                ("X-Forwarded-For", &spoofed),
                ("X-Forwarded-For", "198.51.100.77"),
            ],
            &json!({"username": "nobody", "password": "wrongpassword"}).to_string(),
        );
        assert_eq!(code, 401);
    }
    let (code, _) = raw_http(
        laddr,
        "POST",
        "/api/v1/auth/login",
        &[
            ("X-Forwarded-For", "203.0.113.99"),
            ("X-Forwarded-For", "198.51.100.77"),
        ],
        &json!({"username": "nobody", "password": "wrongpassword"}).to_string(),
    );
    assert_eq!(code, 429);
    let (hz, _) = raw_http(laddr, "GET", "/healthz", &[], "");
    assert_eq!(hz, 200);
}

#[test]
fn two_phase_matchmaking_restart_persistence_forfeit_and_abuse_guards() {
    let tmp_db = std::env::temp_dir().join(format!(
        "trigger_backend_it_{}.db",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&tmp_db);
    let db_str = tmp_db.to_string_lossy().to_string();

    let hash_hex = format_content_hash_hex(WeaponRegistry::builtin_default().content_hash());
    let wrong_hash_hex = format_content_hash_hex(WeaponRegistry::builtin_default().content_hash() ^ 0xFF);

    let backend = start_test_backend(&db_str, 50);
    let addr = backend.addr();

    // 1. Register two players (Alice registered, Bob guest)
    let (st, alice) = raw_http(
        addr,
        "POST",
        "/api/v1/auth/register",
        &[],
        &json!({"username": "alice_mm", "password": "strong-password-1"}).to_string(),
    );
    assert_eq!(st, 200);
    let alice_id = alice["account_id"].as_str().unwrap().to_string();
    let alice_auth = format!("Bearer {}", alice["access_token"].as_str().unwrap());

    let (st, bob) = raw_http(
        addr,
        "POST",
        "/api/v1/auth/guest",
        &[],
        &json!({"display_name": "BobGuest"}).to_string(),
    );
    assert_eq!(st, 200);
    let bob_id = bob["account_id"].as_str().unwrap().to_string();
    let bob_auth = format!("Bearer {}", bob["access_token"].as_str().unwrap());

    // 2. Register dedicated server (returns per-server token) and verify Server Browser + Lobby join ticket
    let (st, srv_reg) = raw_http(
        addr,
        "POST",
        "/api/v1/servers/register",
        &[("X-Trigger-Server-Secret", TEST_SERVER_SECRET)],
        &json!({
            "server_id": "srv-1",
            "server_name": "Local Arena 1",
            "region": "local",
            "public_host": "127.0.0.1",
            "public_port": 17791,
            "map_id": "arena",
            "mode_id": MODE_TEAM_DEATHMATCH,
            "max_players": 8,
            "protocol_version": PROTOCOL_VERSION,
            "weapon_content_hash_hex": hash_hex,
            "require_ticket": true,
            "public_lobby": true
        })
        .to_string(),
    );
    assert_eq!(st, 200, "server register failed: {srv_reg}");
    let srv_token = srv_reg["server_token"].as_str().unwrap().to_string();

    // Server browser lists srv-1 & issues Lobby join ticket
    let (st, list) = raw_http(addr, "GET", "/api/v1/servers", &[], "");
    assert_eq!(st, 200);
    assert_eq!(list["servers"].as_array().unwrap().len(), 1);
    let (st, lobby_tkt) = raw_http(
        addr,
        "POST",
        "/api/v1/servers/srv-1/join",
        &[("Authorization", &alice_auth)],
        "",
    );
    assert_eq!(st, 200);
    let verified_lobby = verify_join_ticket(
        lobby_tkt["join_ticket"].as_str().unwrap(),
        TEST_TICKET_SECRET.as_bytes(),
        trigger_backend::unix_now(),
    )
    .unwrap();
    assert_eq!(verified_lobby.kind, TicketKind::Lobby);
    assert!(verified_lobby.match_id.is_empty());

    // 3. Version/weapon-hash mismatch does NOT pair incompatible player
    let (st, mismatch_q) = raw_http(
        addr,
        "POST",
        "/api/v1/matchmaking/queue",
        &[("Authorization", &bob_auth)],
        &json!({
            "mode_id": MODE_TEAM_DEATHMATCH,
            "region": "local",
            "protocol_version": PROTOCOL_VERSION,
            "weapon_content_hash_hex": wrong_hash_hex
        })
        .to_string(),
    );
    assert_eq!(st, 200);
    assert_eq!(mismatch_q["state"], "queued");

    // Now both queue with matching protocol + weapon_content_hash -> Phase 1: Preparing!
    let (st, _) = raw_http(
        addr,
        "POST",
        "/api/v1/matchmaking/queue",
        &[("Authorization", &alice_auth)],
        &json!({
            "mode_id": MODE_TEAM_DEATHMATCH,
            "region": "local",
            "protocol_version": PROTOCOL_VERSION,
            "weapon_content_hash_hex": hash_hex
        })
        .to_string(),
    );
    assert_eq!(st, 200);
    let (st, q2) = raw_http(
        addr,
        "POST",
        "/api/v1/matchmaking/queue",
        &[("Authorization", &bob_auth)],
        &json!({
            "mode_id": MODE_TEAM_DEATHMATCH,
            "region": "local",
            "protocol_version": PROTOCOL_VERSION,
            "weapon_content_hash_hex": hash_hex
        })
        .to_string(),
    );
    assert_eq!(st, 200);
    assert_eq!(q2["state"], "preparing");
    assert!(q2["join_ticket"].is_null());
    let match_id = q2["match_id"].as_str().unwrap().to_string();

    // Server polls Idle heartbeat -> receives assignment
    let (st, hb1) = raw_http(
        addr,
        "POST",
        "/api/v1/servers/heartbeat",
        &[
            ("X-Trigger-Server-Id", "srv-1"),
            ("X-Trigger-Server-Token", &srv_token),
        ],
        &json!({
            "server_id": "srv-1",
            "status": "idle",
            "map_id": "arena",
            "mode_id": MODE_TEAM_DEATHMATCH,
            "player_count": 0,
            "max_players": 8,
            "protocol_version": PROTOCOL_VERSION,
            "weapon_content_hash_hex": hash_hex,
            "require_ticket": true,
            "public_lobby": true
        })
        .to_string(),
    );
    assert_eq!(st, 200);
    assert_eq!(hb1["assignment"]["match_id"], match_id);

    // Phase 2: Server confirms Reserved -> clients now receive Matched + signed tickets!
    let (st, _) = raw_http(
        addr,
        "POST",
        "/api/v1/servers/heartbeat",
        &[
            ("X-Trigger-Server-Id", "srv-1"),
            ("X-Trigger-Server-Token", &srv_token),
        ],
        &json!({
            "server_id": "srv-1",
            "status": "reserved",
            "map_id": "arena",
            "mode_id": MODE_TEAM_DEATHMATCH,
            "player_count": 0,
            "max_players": 8,
            "protocol_version": PROTOCOL_VERSION,
            "weapon_content_hash_hex": hash_hex,
            "active_match_id": match_id,
            "require_ticket": true,
            "public_lobby": true
        })
        .to_string(),
    );
    assert_eq!(st, 200);

    let (st, alice_matched) = raw_http(
        addr,
        "GET",
        "/api/v1/matchmaking/status",
        &[("Authorization", &alice_auth)],
        "",
    );
    assert_eq!(st, 200);
    assert_eq!(alice_matched["state"], "matched");
    assert_eq!(alice_matched["public_port"], 17791);
    let alice_ticket = verify_join_ticket(
        alice_matched["join_ticket"].as_str().unwrap(),
        TEST_TICKET_SECRET.as_bytes(),
        trigger_backend::unix_now(),
    )
    .unwrap();
    assert_eq!(alice_ticket.kind, TicketKind::Matchmade);
    assert_eq!(alice_ticket.match_id, match_id);

    // Server transitions Reserved -> InMatch on first connect -> rejoin ticket issued via status!
    let (st, _) = raw_http(
        addr,
        "POST",
        "/api/v1/servers/heartbeat",
        &[
            ("X-Trigger-Server-Id", "srv-1"),
            ("X-Trigger-Server-Token", &srv_token),
        ],
        &json!({
            "server_id": "srv-1",
            "status": "in_match",
            "map_id": "arena",
            "mode_id": MODE_TEAM_DEATHMATCH,
            "player_count": 1,
            "max_players": 8,
            "protocol_version": PROTOCOL_VERSION,
            "weapon_content_hash_hex": hash_hex,
            "active_match_id": match_id,
            "require_ticket": true,
            "public_lobby": true
        })
        .to_string(),
    );
    assert_eq!(st, 200);
    let (st, rejoin) = raw_http(
        addr,
        "GET",
        "/api/v1/matchmaking/status",
        &[("Authorization", &alice_auth)],
        "",
    );
    assert_eq!(st, 200);
    assert_eq!(rejoin["state"], "in_match_rejoin");
    assert!(rejoin["join_ticket"].as_str().is_some());

    // 4. Restart trigger_backend mid-match! Persisted registered_servers + match_assignments survive!
    backend.shutdown();
    let backend2 = start_test_backend(&db_str, 50);
    let addr2 = backend2.addr();

    // M6: Re-registering live srv-1 immediately after backend restart is rejected with 409 Conflict!
    let (st, _) = raw_http(
        addr2,
        "POST",
        "/api/v1/servers/register",
        &[("X-Trigger-Server-Secret", TEST_SERVER_SECRET)],
        &json!({
            "server_id": "srv-1",
            "server_name": "Hijacker",
            "region": "local",
            "public_host": "127.0.0.1",
            "public_port": 17799,
            "map_id": "arena",
            "mode_id": MODE_TEAM_DEATHMATCH,
            "max_players": 8,
            "protocol_version": PROTOCOL_VERSION,
            "weapon_content_hash_hex": hash_hex,
            "require_ticket": true,
            "public_lobby": true
        })
        .to_string(),
    );
    assert_eq!(st, 409, "M6: live srv-1 must not be hijackable after restart");

    // Abuse checks: fake match_id -> 404, unissued participant -> 400, duplicate participant -> 400 (L3)
    let (st, _) = raw_http(
        addr2,
        "POST",
        "/api/v1/matches/fake_match_999/result",
        &[
            ("X-Trigger-Server-Id", "srv-1"),
            ("X-Trigger-Server-Token", &srv_token),
        ],
        &json!({
            "match_id": "fake_match_999",
            "server_id": "srv-1",
            "map_id": "arena",
            "mode_id": MODE_TEAM_DEATHMATCH,
            "winner_account_id": alice_id,
            "winner_team_id": 1,
            "duration_sec": 120,
            "end_reason": "score_limit",
            "participants": []
        })
        .to_string(),
    );
    assert_eq!(st, 404);

    let (st, _) = raw_http(
        addr2,
        "POST",
        &format!("/api/v1/matches/{match_id}/result"),
        &[
            ("X-Trigger-Server-Id", "srv-1"),
            ("X-Trigger-Server-Token", &srv_token),
        ],
        &json!({
            "match_id": match_id,
            "server_id": "srv-1",
            "map_id": "arena",
            "mode_id": MODE_TEAM_DEATHMATCH,
            "winner_account_id": alice_id,
            "winner_team_id": 1,
            "duration_sec": 120,
            "end_reason": "score_limit",
            "participants": [{
                "account_id": "acc_uninvited",
                "display_name": "Evil",
                "is_guest": false,
                "team_id": 1,
                "kills": 99,
                "deaths": 0,
                "score": 99,
                "won": true,
                "abandoned": false
            }]
        })
        .to_string(),
    );
    assert_eq!(st, 400);

    // L3: Duplicate participant account_id -> 400 (not 500)
    let (st, _) = raw_http(
        addr2,
        "POST",
        &format!("/api/v1/matches/{match_id}/result"),
        &[
            ("X-Trigger-Server-Id", "srv-1"),
            ("X-Trigger-Server-Token", &srv_token),
        ],
        &json!({
            "match_id": match_id,
            "server_id": "srv-1",
            "map_id": "arena",
            "mode_id": MODE_TEAM_DEATHMATCH,
            "winner_account_id": alice_id,
            "winner_team_id": 1,
            "duration_sec": 120,
            "end_reason": "score_limit",
            "participants": [
                {
                    "account_id": alice_id,
                    "display_name": "alice_mm",
                    "is_guest": false,
                    "team_id": 1,
                    "kills": 5,
                    "deaths": 2,
                    "score": 5,
                    "won": true,
                    "abandoned": false
                },
                {
                    "account_id": alice_id,
                    "display_name": "alice_mm",
                    "is_guest": false,
                    "team_id": 1,
                    "kills": 5,
                    "deaths": 2,
                    "score": 5,
                    "won": true,
                    "abandoned": false
                }
            ]
        })
        .to_string(),
    );
    assert_eq!(st, 400);

    // Legitimate result post after backend restart succeeds (and duplicate post is idempotent 200)!
    let result_body = json!({
        "match_id": match_id,
        "server_id": "srv-1",
        "map_id": "arena",
        "mode_id": MODE_TEAM_DEATHMATCH,
        "winner_account_id": alice_id,
        "winner_team_id": 1,
        "duration_sec": 120,
        "end_reason": "score_limit",
        "participants": [
            {
                "account_id": alice_id,
                "display_name": "alice_mm",
                "is_guest": false,
                "team_id": 1,
                "kills": 5,
                "deaths": 2,
                "score": 5,
                "won": true,
                "abandoned": false
            },
            {
                "account_id": bob_id,
                "display_name": "BobGuest",
                "is_guest": true,
                "team_id": 2,
                "kills": 2,
                "deaths": 5,
                "score": 2,
                "won": false,
                "abandoned": false
            }
        ]
    })
    .to_string();

    let (st, res1) = raw_http(
        addr2,
        "POST",
        &format!("/api/v1/matches/{match_id}/result"),
        &[
            ("X-Trigger-Server-Id", "srv-1"),
            ("X-Trigger-Server-Token", &srv_token),
        ],
        &result_body,
    );
    assert_eq!(st, 200, "post-restart result failed: {res1}");
    assert_eq!(res1["recorded"], true);

    // H1: A late in-flight InMatch heartbeat for the finalized match MUST NOT reopen it!
    let (st, _) = raw_http(
        addr2,
        "POST",
        "/api/v1/servers/heartbeat",
        &[
            ("X-Trigger-Server-Id", "srv-1"),
            ("X-Trigger-Server-Token", &srv_token),
        ],
        &json!({
            "server_id": "srv-1",
            "status": "in_match",
            "map_id": "arena",
            "mode_id": MODE_TEAM_DEATHMATCH,
            "player_count": 2,
            "max_players": 8,
            "protocol_version": PROTOCOL_VERSION,
            "weapon_content_hash_hex": hash_hex,
            "active_match_id": match_id,
            "require_ticket": true,
            "public_lobby": true
        })
        .to_string(),
    );
    assert_eq!(st, 200);
    assert_eq!(
        backend2
            .app()
            .store
            .get_assignment(&match_id)
            .unwrap()
            .unwrap()
            .state,
        AssignmentState::Finalized
    );

    let (st, res_dup) = raw_http(
        addr2,
        "POST",
        &format!("/api/v1/matches/{match_id}/result"),
        &[
            ("X-Trigger-Server-Id", "srv-1"),
            ("X-Trigger-Server-Token", &srv_token),
        ],
        &result_body,
    );
    assert_eq!(st, 200);
    assert_eq!(res_dup["duplicate"], true);

    // Alice's profile stats reflect exactly 1 win, 5 kills, 2 deaths (not double counted)
    let (st, prof) = raw_http(
        addr2,
        "GET",
        "/api/v1/profile/me",
        &[("Authorization", &alice_auth)],
        "",
    );
    assert_eq!(st, 200);
    assert_eq!(prof["wins"], 1);
    assert_eq!(prof["losses"], 0);
    assert_eq!(prof["kills"], 5);
    assert_eq!(prof["deaths"], 2);
    assert_eq!(prof["matches_played"], 1);

    // 5. Forfeit anti-farming rule (N4): leaver takes abandon/loss, stayer gets NO forfeit win!
    let forfeit_match_id = "match_forfeit_test".to_string();
    backend2
        .app()
        .store
        .create_match_assignment(&trigger_backend::PersistedAssignment {
            match_id: forfeit_match_id.clone(),
            server_id: "srv-1".to_string(),
            map_id: "arena".to_string(),
            mode_id: MODE_FFA_DEATHMATCH,
            expected_accounts: vec![alice_id.clone(), bob_id.clone()],
            state: AssignmentState::InMatch,
            created_at: 1000,
            updated_at: 1000,
        })
        .unwrap();
    let (st, _) = raw_http(
        addr2,
        "POST",
        &format!("/api/v1/matches/{forfeit_match_id}/result"),
        &[
            ("X-Trigger-Server-Id", "srv-1"),
            ("X-Trigger-Server-Token", &srv_token),
        ],
        &json!({
            "match_id": forfeit_match_id,
            "server_id": "srv-1",
            "map_id": "arena",
            "mode_id": MODE_FFA_DEATHMATCH,
            "winner_account_id": alice_id,
            "winner_team_id": 0,
            "duration_sec": 45,
            "end_reason": "forfeit",
            "participants": [
                {
                    "account_id": alice_id,
                    "display_name": "alice_mm",
                    "is_guest": false,
                    "team_id": 0,
                    "kills": 0,
                    "deaths": 0,
                    "score": 0,
                    "won": true,
                    "abandoned": false
                },
                {
                    "account_id": bob_id,
                    "display_name": "BobGuest",
                    "is_guest": true,
                    "team_id": 0,
                    "kills": 0,
                    "deaths": 0,
                    "score": 0,
                    "won": false,
                    "abandoned": true
                }
            ]
        })
        .to_string(),
    );
    assert_eq!(st, 200);
    let (st, prof2) = raw_http(
        addr2,
        "GET",
        "/api/v1/profile/me",
        &[("Authorization", &alice_auth)],
        "",
    );
    assert_eq!(st, 200);
    // Wins stayed at 1 (no farmable forfeit win!), losses stayed at 0
    assert_eq!(prof2["wins"], 1);
    assert_eq!(prof2["losses"], 0);

    // 6. N5 Unreported cleanup: an InMatch assignment becomes Unreported when server heartbeats Idle
    let unreported_id = "match_unreported_test".to_string();
    backend2
        .app()
        .store
        .create_match_assignment(&trigger_backend::PersistedAssignment {
            match_id: unreported_id.clone(),
            server_id: "srv-1".to_string(),
            map_id: "arena".to_string(),
            mode_id: MODE_FFA_DEATHMATCH,
            expected_accounts: vec![alice_id.clone(), bob_id.clone()],
            state: AssignmentState::InMatch,
            created_at: 2000,
            updated_at: 2000,
        })
        .unwrap();
    let (st, _) = raw_http(
        addr2,
        "POST",
        "/api/v1/servers/heartbeat",
        &[
            ("X-Trigger-Server-Id", "srv-1"),
            ("X-Trigger-Server-Token", &srv_token),
        ],
        &json!({
            "server_id": "srv-1",
            "status": "idle",
            "map_id": "arena",
            "mode_id": MODE_FFA_DEATHMATCH,
            "player_count": 0,
            "max_players": 8,
            "protocol_version": PROTOCOL_VERSION,
            "weapon_content_hash_hex": hash_hex,
            "require_ticket": true,
            "public_lobby": true
        })
        .to_string(),
    );
    assert_eq!(st, 200);
    assert_eq!(
        backend2
            .app()
            .store
            .get_assignment(&unreported_id)
            .unwrap()
            .unwrap()
            .state,
        AssignmentState::Unreported
    );

    backend2.shutdown();
    let _ = std::fs::remove_file(&tmp_db);
    let _ = std::fs::remove_file(format!("{db_str}-wal"));
    let _ = std::fs::remove_file(format!("{db_str}-shm"));
}
