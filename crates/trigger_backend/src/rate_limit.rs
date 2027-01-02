use std::collections::{HashMap, HashSet, VecDeque};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::Mutex;

/// Sliding-window per-IP rate limiter for `/api/v1/auth/*` endpoints.
pub struct IpRateLimiter {
    max_requests: usize,
    window_sec: u64,
    buckets: Mutex<HashMap<String, VecDeque<u64>>>,
}

impl IpRateLimiter {
    pub fn new(max_requests: usize, window_sec: u64) -> Self {
        Self {
            max_requests: max_requests.max(1),
            window_sec: window_sec.max(1),
            buckets: Mutex::new(HashMap::new()),
        }
    }

    /// Returns `true` if the request is allowed, or `false` if the IP exceeded the window limit.
    pub fn check_and_record(&self, client_ip: &str, now_unix: u64) -> bool {
        let mut map = self.buckets.lock().unwrap_or_else(|e| e.into_inner());
        let cutoff = now_unix.saturating_sub(self.window_sec);
        let entry = map.entry(client_ip.to_string()).or_default();
        while entry.front().is_some_and(|&ts| ts <= cutoff) {
            entry.pop_front();
        }
        if entry.len() >= self.max_requests {
            return false;
        }
        entry.push_back(now_unix);
        // Periodic compaction to keep memory bounded under distributed scans.
        if map.len() > 4096 {
            map.retain(|_, q| q.back().is_some_and(|&ts| ts > cutoff));
        }
        true
    }
}

/// Resolves the effective client IP from TCP peer address and `X-Forwarded-For`, trusting
/// `X-Forwarded-For` **only** when the direct TCP peer IP is in `trusted_proxies`.
pub fn resolve_client_ip(
    tcp_peer_ip: Option<IpAddr>,
    x_forwarded_for: Option<&str>,
    trusted_proxies: &HashSet<IpAddr>,
) -> String {
    let Some(peer) = tcp_peer_ip else {
        return "unknown".to_string();
    };
    if trusted_proxies.contains(&peer)
        && let Some(xff) = x_forwarded_for
    {
        // Walk from right to left (closest proxy first) picking the first non-trusted IP.
        for candidate in xff.rsplit(',') {
            let trimmed = candidate.trim();
            if let Ok(ip) = trimmed.parse::<IpAddr>()
                && !trusted_proxies.contains(&ip)
            {
                return ip.to_string();
            }
        }
        // Fallback to leftmost valid IP if every hop was trusted.
        if let Some(first) = xff.split(',').next().and_then(|s| s.trim().parse::<IpAddr>().ok()) {
            return first.to_string();
        }
    }
    peer.to_string()
}

/// Returns `true` iff `ip` is a globally routable public IP address (not loopback, RFC 1918
/// private, link-local, CGNAT, ULA, multicast, or unspecified).
pub fn is_globally_routable_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_globally_routable_v4(v4),
        IpAddr::V6(v6) => is_globally_routable_v6(v6),
    }
}

fn is_globally_routable_v4(ip: Ipv4Addr) -> bool {
    let [a, b, _, _] = ip.octets();
    let is_cgnat = a == 100 && (64..=127).contains(&b);
    let is_benchmark = a == 198 && (18..=19).contains(&b);
    let is_reserved = a >= 240;
    !(ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_documentation()
        || ip.is_unspecified()
        || ip.is_multicast()
        || a == 0
        || is_cgnat
        || is_benchmark
        || is_reserved)
}

fn is_globally_routable_v6(ip: Ipv6Addr) -> bool {
    if let Some(v4) = ip.to_ipv4_mapped() {
        return is_globally_routable_v4(v4);
    }
    let seg0 = ip.segments()[0];
    let is_ula = (seg0 & 0xfe00) == 0xfc00;
    let is_link_local = (seg0 & 0xffc0) == 0xfe80;
    let is_doc = seg0 == 0x2001 && ip.segments()[1] == 0x0db8;
    !(ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_multicast()
        || is_ula
        || is_link_local
        || is_doc)
}

/// Validates a host string (`public_host`) when running on a non-loopback backend:
/// accepts valid DNS names (excluding `localhost`) or globally routable IP addresses.
pub fn is_valid_public_host(host: &str, allow_loopback: bool) -> bool {
    let trimmed = host.trim();
    if trimmed.is_empty() || trimmed.len() > 128 || trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    if let Ok(ip) = trimmed.parse::<IpAddr>() {
        return is_globally_routable_ip(ip) || (allow_loopback && ip.is_loopback());
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower == "localhost" || lower.ends_with(".localhost") || lower.ends_with(".local") {
        return allow_loopback;
    }
    // Basic DNS hostname check (labels of ASCII alphanumerics & hyphens).
    trimmed.split('.').all(|label| {
        !label.is_empty()
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    })
}
