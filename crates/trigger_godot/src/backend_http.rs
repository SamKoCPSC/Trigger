use std::collections::VecDeque;
use std::fs;
use std::sync::{Arc, Mutex};

use godot::classes::http_client::Method as HttpMethod;
use godot::classes::http_request::Result as HttpReqResult;
use godot::classes::{HttpRequest, Node, TlsOptions, X509Certificate};
use godot::global::Error;
use godot::prelude::*;
use serde::{Deserialize, Serialize};
use trigger_core::TeamId;

use crate::server_ops_runtime::resolve_godot_path;

pub const DEFAULT_AUTH_CFG_PATH: &str = "user://auth.cfg";

/// Result emitted asynchronously by a Godot `HttpRequest` slot.
#[derive(Debug, Clone)]
pub struct HttpOutcome {
    pub tag: String,
    pub transport_ok: bool,
    pub status_code: i64,
    pub body: String,
    pub error_detail: String,
}

impl HttpOutcome {
    pub fn is_ok(&self) -> bool {
        self.transport_ok && (200..300).contains(&self.status_code)
    }

    pub fn is_unauthorized(&self) -> bool {
        self.transport_ok && self.status_code == 401
    }
}

/// Non-blocking single-flight Godot `HttpRequest` wrapper with native TLS and optional custom CA bundle.
pub struct HttpSlot {
    node: Gd<HttpRequest>,
    in_flight: Arc<Mutex<Option<String>>>,
    completed: Arc<Mutex<VecDeque<HttpOutcome>>>,
}

impl HttpSlot {
    pub fn attach(parent: &mut Gd<Node>, name: &str, ca_file: Option<&str>) -> Self {
        let mut req = HttpRequest::new_alloc();
        req.set_name(name);
        req.set_timeout(10.0);
        if let Some(ca_path) = ca_file.map(str::trim).filter(|s| !s.is_empty()) {
            let resolved = resolve_godot_path(ca_path);
            match fs::read_to_string(&resolved) {
                Ok(pem) => {
                    let mut cert = X509Certificate::new_gd();
                    if cert.load_from_string(&pem) == Error::OK {
                        let tls = TlsOptions::client_ex().trusted_chain(&cert).done();
                        if let Some(opts) = tls {
                            req.set_tls_options(&opts);
                        }
                    } else {
                        godot_warn!(
                            "[HTTP] Failed to parse CA PEM from '{}' for {name}.",
                            resolved.display()
                        );
                    }
                }
                Err(err) => {
                    godot_warn!(
                        "[HTTP] Failed to read --backend-ca-file '{}': {err}",
                        resolved.display()
                    );
                }
            }
        }
        parent.add_child(&req);

        let in_flight: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
        let completed: Arc<Mutex<VecDeque<HttpOutcome>>> = Arc::new(Mutex::new(VecDeque::new()));
        let flight_cb = Arc::clone(&in_flight);
        let done_cb = Arc::clone(&completed);

        req.signals()
            .request_completed()
            .connect(move |result: i64, response_code: i64, _headers: PackedStringArray, body: PackedByteArray| {
                let tag = flight_cb
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .take()
                    .unwrap_or_default();
                let transport_ok = result == HttpReqResult::SUCCESS.ord() as i64;
                let body_str = String::from_utf8_lossy(body.as_slice()).to_string();
                let error_detail = if transport_ok {
                    String::new()
                } else {
                    format!("HTTP transport error code {result}")
                };
                done_cb
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .push_back(HttpOutcome {
                        tag,
                        transport_ok,
                        status_code: response_code,
                        body: body_str,
                        error_detail,
                    });
            });

        Self {
            node: req,
            in_flight,
            completed,
        }
    }

    pub fn is_busy(&self) -> bool {
        self.in_flight
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_some()
    }

    pub fn send(
        &mut self,
        tag: impl Into<String>,
        method: HttpMethod,
        url: &str,
        headers: &[(&str, &str)],
        body: &str,
    ) -> Result<(), String> {
        if self.is_busy() {
            return Err("HTTP slot is already busy".to_string());
        }
        let mut hdrs = PackedStringArray::new();
        hdrs.push("Content-Type: application/json");
        for (k, v) in headers {
            hdrs.push(&format!("{k}: {v}"));
        }
        let tag_str = tag.into();
        *self.in_flight.lock().unwrap_or_else(|e| e.into_inner()) = Some(tag_str);

        let err = self
            .node
            .request_ex(url)
            .custom_headers(&hdrs)
            .method(method)
            .request_data(body)
            .done();
        if err != Error::OK {
            *self.in_flight.lock().unwrap_or_else(|e| e.into_inner()) = None;
            return Err(format!("HTTPRequest::request failed: {err:?}"));
        }
        Ok(())
    }

    pub fn cancel(&mut self) {
        self.node.cancel_request();
        *self.in_flight.lock().unwrap_or_else(|e| e.into_inner()) = None;
        self.completed
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
    }

    pub fn drain(&self) -> Vec<HttpOutcome> {
        let mut q = self.completed.lock().unwrap_or_else(|e| e.into_inner());
        q.drain(..).collect()
    }
}

/// Registered-account session credentials persisted in `user://auth.cfg` (separate from `settings.cfg`).
/// Guest sessions are never written to disk.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StoredAuthSession {
    pub account_id: String,
    pub username: String,
    pub display_name: String,
    pub is_guest: bool,
    pub access_token: String,
    pub access_expires_at: u64,
    #[serde(default)]
    pub refresh_token: Option<String>,
    #[serde(default)]
    pub refresh_expires_at: Option<u64>,
}

impl StoredAuthSession {
    pub fn load_from_disk(path: &str) -> Option<Self> {
        let resolved = resolve_godot_path(path);
        let raw = fs::read_to_string(&resolved).ok()?;
        let parsed: Self = serde_json::from_str(&raw).ok()?;
        if parsed.is_guest || parsed.access_token.is_empty() {
            return None;
        }
        Some(parsed)
    }

    pub fn save_to_disk(&self, path: &str) {
        if self.is_guest {
            // Guest tokens remain strictly in memory.
            return;
        }
        let resolved = resolve_godot_path(path);
        if let Some(parent) = resolved.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(text) = serde_json::to_string_pretty(self)
            && let Err(err) = fs::write(&resolved, text)
        {
            godot_warn!("[Auth] Failed to write '{}': {err}", resolved.display());
        }
    }

    pub fn clear_from_disk(path: &str) {
        let resolved = resolve_godot_path(path);
        let _ = fs::remove_file(&resolved);
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct ApiErrorBody {
    #[serde(default)]
    pub error: String,
}

pub fn extract_error_message(outcome: &HttpOutcome) -> String {
    if !outcome.transport_ok {
        return format!("Cannot reach backend ({})", outcome.error_detail);
    }
    if let Ok(parsed) = serde_json::from_str::<ApiErrorBody>(&outcome.body)
        && !parsed.error.is_empty()
    {
        return parsed.error;
    }
    format!("Backend returned HTTP {}", outcome.status_code)
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProfileStatsResponse {
    pub display_name: String,
    pub wins: u32,
    pub losses: u32,
    pub abandons: u32,
    pub kills: u32,
    pub deaths: u32,
    pub matches_played: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MatchmakingStatusResponse {
    pub state: String,
    #[serde(default)]
    pub queued_count: usize,
    #[serde(default)]
    pub wait_sec: u64,
    #[serde(default)]
    pub match_id: Option<String>,
    #[serde(default)]
    pub public_host: Option<String>,
    #[serde(default)]
    pub public_port: Option<u16>,
    #[serde(default)]
    pub map_id: Option<String>,
    #[serde(default)]
    pub join_ticket: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ServerBrowserEntry {
    pub server_id: String,
    pub server_name: String,
    pub region: String,
    pub public_host: String,
    pub public_port: u16,
    pub status: String,
    pub map_id: String,
    pub mode_id: u8,
    pub player_count: u8,
    pub max_players: u8,
    pub protocol_version: u16,
    pub weapon_content_hash_hex: String,
    pub requires_ticket: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ServerListResponse {
    #[serde(default)]
    pub servers: Vec<ServerBrowserEntry>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LobbyJoinTicketDto {
    pub public_host: String,
    pub public_port: u16,
    pub join_ticket: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ServerRegisterPayload {
    pub server_id: String,
    pub server_name: String,
    pub region: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub public_host: Option<String>,
    pub public_port: u16,
    pub map_id: String,
    pub mode_id: u8,
    pub max_players: u8,
    pub protocol_version: u16,
    pub weapon_content_hash_hex: String,
    pub require_ticket: bool,
    pub public_lobby: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ServerRegisterReply {
    pub server_id: String,
    pub server_token: String,
    pub public_host: String,
    pub public_port: u16,
}

#[derive(Debug, Clone, Serialize)]
pub struct ServerHeartbeatPayload {
    pub server_id: String,
    pub status: String,
    pub map_id: String,
    pub mode_id: u8,
    pub player_count: u8,
    pub max_players: u8,
    pub protocol_version: u16,
    pub weapon_content_hash_hex: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_match_id: Option<String>,
    pub require_ticket: bool,
    pub public_lobby: bool,
    pub server_name: String,
    pub region: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub public_host: Option<String>,
    pub public_port: u16,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ServerAssignmentPayload {
    pub match_id: String,
    pub map_id: String,
    pub mode_id: u8,
    pub expected_accounts: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ServerHeartbeatReply {
    #[serde(default)]
    pub assignment: Option<ServerAssignmentPayload>,
    #[serde(default)]
    pub cancel_match_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MatchParticipantPayload {
    pub account_id: String,
    pub display_name: String,
    pub is_guest: bool,
    pub team_id: TeamId,
    pub kills: u16,
    pub deaths: u16,
    pub score: i32,
    pub won: bool,
    pub abandoned: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct MatchResultPayload {
    pub match_id: String,
    pub server_id: String,
    pub map_id: String,
    pub mode_id: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub winner_account_id: Option<String>,
    pub winner_team_id: TeamId,
    pub duration_sec: u32,
    pub end_reason: String,
    pub participants: Vec<MatchParticipantPayload>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MatchCancelPayload {
    pub present_accounts: Vec<String>,
}
