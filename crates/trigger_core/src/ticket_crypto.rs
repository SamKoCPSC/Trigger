use crate::TeamId;

/// Maximum wire length (in ASCII bytes) of a signed join ticket carried in `ClientMessage::Hello`.
pub const MAX_JOIN_TICKET_BYTES: usize = 512;

/// Clock-skew leeway in seconds applied when verifying `iat_unix` and `exp_unix` on join tickets.
pub const TICKET_CLOCK_SKEW_LEEWAY_SEC: u64 = 30;

const TICKET_FORMAT_VERSION: u8 = 1;

const SHA256_K: [u32; 64] = [
    0x428a_2f98, 0x7137_4491, 0xb5c0_fbcf, 0xe9b5_dba5, 0x3956_c25b, 0x59f1_11f1, 0x923f_82a4,
    0xab1c_5ed5, 0xd807_aa98, 0x1283_5b01, 0x2431_85be, 0x550c_7dc3, 0x72be_5d74, 0x80de_b1fe,
    0x9bdc_06a7, 0xc19b_f174, 0xe49b_69c1, 0xefbe_4786, 0x0fc1_9dc6, 0x240c_a1cc, 0x2de9_2c6f,
    0x4a74_84aa, 0x5cb0_a9dc, 0x76f9_88da, 0x983e_5152, 0xa831_c66d, 0xb003_27c8, 0xbf59_7fc7,
    0xc6e0_0bf3, 0xd5a7_9147, 0x06ca_6351, 0x1429_2967, 0x27b7_0a85, 0x2e1b_2138, 0x4d2c_6dfc,
    0x5338_0d13, 0x650a_7354, 0x766a_0abb, 0x81c2_c92e, 0x9272_2c85, 0xa2bf_e8a1, 0xa81a_664b,
    0xc24b_8b70, 0xc76c_51a3, 0xd192_e819, 0xd699_0624, 0xf40e_3585, 0x106a_a070, 0x19a4_c116,
    0x1e37_6c08, 0x2748_774c, 0x34b0_bcb5, 0x391c_0cb3, 0x4ed8_aa4a, 0x5b9c_ca4f, 0x682e_6ff3,
    0x748f_82ee, 0x78a5_636f, 0x84c8_7814, 0x8cc7_0208, 0x90be_fffa, 0xa450_6ceb, 0xbef9_a3f7,
    0xc671_78f2,
];

const SHA256_H0: [u32; 8] = [
    0x6a09_e667, 0xbb67_ae85, 0x3c6e_f372, 0xa54f_f53a, 0x510e_527f, 0x9b05_688c, 0x1f83_d9ab,
    0x5be0_cd19,
];

/// Pure-Rust FIPS 180-4 SHA-256 digest.
pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h = SHA256_H0;
    let bit_len = (data.len() as u64).wrapping_mul(8);

    let (blocks, rem) = data.as_chunks::<64>();
    for block in blocks {
        sha256_compress(&mut h, block);
    }

    let mut pad = [0u8; 128];
    pad[..rem.len()].copy_from_slice(rem);
    pad[rem.len()] = 0x80;
    let pad_len = if rem.len() < 56 { 64 } else { 128 };
    pad[pad_len - 8..pad_len].copy_from_slice(&bit_len.to_be_bytes());
    for block in pad[..pad_len].as_chunks::<64>().0 {
        sha256_compress(&mut h, block);
    }

    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

fn sha256_compress(state: &mut [u32; 8], block: &[u8; 64]) {
    let mut w = [0u32; 64];
    for i in 0..16 {
        w[i] = u32::from_be_bytes([
            block[i * 4],
            block[i * 4 + 1],
            block[i * 4 + 2],
            block[i * 4 + 3],
        ]);
    }
    for i in 16..64 {
        let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
        let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
        w[i] = w[i - 16]
            .wrapping_add(s0)
            .wrapping_add(w[i - 7])
            .wrapping_add(s1);
    }

    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = *state;
    for i in 0..64 {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let ch = (e & f) ^ ((!e) & g);
        let temp1 = hh
            .wrapping_add(s1)
            .wrapping_add(ch)
            .wrapping_add(SHA256_K[i])
            .wrapping_add(w[i]);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let maj = (a & b) ^ (a & c) ^ (b & c);
        let temp2 = s0.wrapping_add(maj);

        hh = g;
        g = f;
        f = e;
        e = d.wrapping_add(temp1);
        d = c;
        c = b;
        b = a;
        a = temp1.wrapping_add(temp2);
    }

    state[0] = state[0].wrapping_add(a);
    state[1] = state[1].wrapping_add(b);
    state[2] = state[2].wrapping_add(c);
    state[3] = state[3].wrapping_add(d);
    state[4] = state[4].wrapping_add(e);
    state[5] = state[5].wrapping_add(f);
    state[6] = state[6].wrapping_add(g);
    state[7] = state[7].wrapping_add(hh);
}

/// Lowercase hexadecimal SHA-256 digest (64 chars).
pub fn sha256_hex(data: &[u8]) -> String {
    let digest = sha256(data);
    let mut out = String::with_capacity(64);
    const HEX: &[u8; 16] = b"0123456789abcdef";
    for byte in digest {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}

/// Pure-Rust RFC 2104 HMAC-SHA256.
pub fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    let mut key_block = [0u8; 64];
    if key.len() > 64 {
        let hashed = sha256(key);
        key_block[..32].copy_from_slice(&hashed);
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }

    let mut ipad = [0x36u8; 64];
    let mut opad = [0x5cu8; 64];
    for i in 0..64 {
        ipad[i] ^= key_block[i];
        opad[i] ^= key_block[i];
    }

    let mut inner = Vec::with_capacity(64 + message.len());
    inner.extend_from_slice(&ipad);
    inner.extend_from_slice(message);
    let inner_hash = sha256(&inner);

    let mut outer = [0u8; 96];
    outer[..64].copy_from_slice(&opad);
    outer[64..].copy_from_slice(&inner_hash);
    sha256(&outer)
}

/// Constant-time equality comparison for fixed or equal-length secrets and MACs.
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

const B64URL_TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// RFC 4648 base64url encoding without `=` padding.
pub fn base64url_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity((input.len() * 4).div_ceil(3));
    let mut i = 0;
    while i + 3 <= input.len() {
        let n = (u32::from(input[i]) << 16)
            | (u32::from(input[i + 1]) << 8)
            | u32::from(input[i + 2]);
        out.push(B64URL_TABLE[((n >> 18) & 0x3f) as usize] as char);
        out.push(B64URL_TABLE[((n >> 12) & 0x3f) as usize] as char);
        out.push(B64URL_TABLE[((n >> 6) & 0x3f) as usize] as char);
        out.push(B64URL_TABLE[(n & 0x3f) as usize] as char);
        i += 3;
    }
    match input.len() - i {
        1 => {
            let n = u32::from(input[i]) << 16;
            out.push(B64URL_TABLE[((n >> 18) & 0x3f) as usize] as char);
            out.push(B64URL_TABLE[((n >> 12) & 0x3f) as usize] as char);
        }
        2 => {
            let n = (u32::from(input[i]) << 16) | (u32::from(input[i + 1]) << 8);
            out.push(B64URL_TABLE[((n >> 18) & 0x3f) as usize] as char);
            out.push(B64URL_TABLE[((n >> 12) & 0x3f) as usize] as char);
            out.push(B64URL_TABLE[((n >> 6) & 0x3f) as usize] as char);
        }
        _ => {}
    }
    out
}

/// RFC 4648 base64url decoding without padding.
pub fn base64url_decode(input: &str) -> Option<Vec<u8>> {
    if input.len() % 4 == 1 {
        return None;
    }
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity((bytes.len() * 3) / 4);
    let mut i = 0;
    while i < bytes.len() {
        let rem = bytes.len() - i;
        let v0 = b64url_val(bytes[i])?;
        let v1 = b64url_val(bytes[i + 1])?;
        match rem {
            2 => {
                if (v1 & 0x0f) != 0 {
                    return None;
                }
                out.push((v0 << 2) | (v1 >> 4));
                break;
            }
            3 => {
                let v2 = b64url_val(bytes[i + 2])?;
                if (v2 & 0x03) != 0 {
                    return None;
                }
                out.push((v0 << 2) | (v1 >> 4));
                out.push((v1 << 4) | (v2 >> 2));
                break;
            }
            _ => {
                let v2 = b64url_val(bytes[i + 2])?;
                let v3 = b64url_val(bytes[i + 3])?;
                out.push((v0 << 2) | (v1 >> 4));
                out.push((v1 << 4) | (v2 >> 2));
                out.push((v2 << 6) | v3);
                i += 4;
            }
        }
    }
    Some(out)
}

fn b64url_val(b: u8) -> Option<u8> {
    match b {
        b'A'..=b'Z' => Some(b - b'A'),
        b'a'..=b'z' => Some(b - b'a' + 26),
        b'0'..=b'9' => Some(b - b'0' + 52),
        b'-' => Some(62),
        b'_' => Some(63),
        _ => None,
    }
}

/// Discriminates matchmade tickets (bound to a backend-issued `match_id`) from open public lobby tickets.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TicketKind {
    Matchmade = 1,
    Lobby = 2,
}

impl TicketKind {
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            1 => Some(Self::Matchmade),
            2 => Some(Self::Lobby),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Matchmade => "matchmade",
            Self::Lobby => "lobby",
        }
    }
}

/// Verified claims embedded inside a signed ENet join ticket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinTicketClaims {
    pub ticket_id: String,
    pub kind: TicketKind,
    pub account_id: String,
    pub display_name: String,
    pub server_id: String,
    pub match_id: String,
    pub map_id: String,
    pub mode_id: u8,
    pub team_hint: TeamId,
    pub is_guest: bool,
    pub iat_unix: u64,
    pub exp_unix: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TicketError {
    EmptySecret,
    TooLarge,
    Malformed,
    InvalidSignature,
    NotYetValid,
    Expired,
    InvalidClaims(&'static str),
}

impl std::fmt::Display for TicketError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptySecret => f.write_str("ticket signing secret is empty"),
            Self::TooLarge => f.write_str("join ticket exceeds maximum wire length"),
            Self::Malformed => f.write_str("join ticket is malformed"),
            Self::InvalidSignature => f.write_str("join ticket signature is invalid"),
            Self::NotYetValid => f.write_str("join ticket is not yet valid"),
            Self::Expired => f.write_str("join ticket has expired"),
            Self::InvalidClaims(msg) => write!(f, "invalid join ticket claims: {msg}"),
        }
    }
}

impl std::error::Error for TicketError {}

fn validate_claims_shape(claims: &JoinTicketClaims) -> Result<(), TicketError> {
    if claims.ticket_id.is_empty() || claims.ticket_id.len() > 64 {
        return Err(TicketError::InvalidClaims("ticket_id length"));
    }
    if claims.account_id.is_empty() || claims.account_id.len() > 64 {
        return Err(TicketError::InvalidClaims("account_id length"));
    }
    if claims.display_name.is_empty() || claims.display_name.len() > 64 {
        return Err(TicketError::InvalidClaims("display_name length"));
    }
    if claims.server_id.is_empty() || claims.server_id.len() > 64 {
        return Err(TicketError::InvalidClaims("server_id length"));
    }
    if claims.map_id.len() > 64 {
        return Err(TicketError::InvalidClaims("map_id length"));
    }
    match claims.kind {
        TicketKind::Matchmade => {
            if claims.match_id.is_empty() || claims.match_id.len() > 64 {
                return Err(TicketError::InvalidClaims(
                    "matchmade ticket requires non-empty match_id",
                ));
            }
        }
        TicketKind::Lobby => {
            if !claims.match_id.is_empty() {
                return Err(TicketError::InvalidClaims(
                    "lobby ticket must have empty match_id",
                ));
            }
        }
    }
    if claims.exp_unix < claims.iat_unix {
        return Err(TicketError::InvalidClaims("exp_unix precedes iat_unix"));
    }
    Ok(())
}

fn push_len_str(out: &mut Vec<u8>, s: &str) -> Result<(), TicketError> {
    let bytes = s.as_bytes();
    if bytes.len() > u8::MAX as usize {
        return Err(TicketError::TooLarge);
    }
    out.push(bytes.len() as u8);
    out.extend_from_slice(bytes);
    Ok(())
}

fn read_len_str(data: &[u8], pos: &mut usize) -> Result<String, TicketError> {
    let len = usize::from(*data.get(*pos).ok_or(TicketError::Malformed)?);
    *pos += 1;
    let end = pos.checked_add(len).ok_or(TicketError::Malformed)?;
    let slice = data.get(*pos..end).ok_or(TicketError::Malformed)?;
    *pos = end;
    let s = std::str::from_utf8(slice).map_err(|_| TicketError::Malformed)?;
    Ok(s.to_string())
}

/// Signs `JoinTicketClaims` into a compact `<base64url(payload)>.<base64url(hmac_sha256)>` token.
pub fn sign_join_ticket(claims: &JoinTicketClaims, secret: &[u8]) -> Result<String, TicketError> {
    if secret.is_empty() {
        return Err(TicketError::EmptySecret);
    }
    validate_claims_shape(claims)?;

    let mut payload = Vec::with_capacity(192);
    payload.push(TICKET_FORMAT_VERSION);
    payload.push(claims.kind as u8);
    payload.push(claims.mode_id);
    payload.push(claims.team_hint);
    payload.push(u8::from(claims.is_guest));
    payload.extend_from_slice(&claims.iat_unix.to_le_bytes());
    payload.extend_from_slice(&claims.exp_unix.to_le_bytes());
    push_len_str(&mut payload, &claims.ticket_id)?;
    push_len_str(&mut payload, &claims.account_id)?;
    push_len_str(&mut payload, &claims.display_name)?;
    push_len_str(&mut payload, &claims.server_id)?;
    push_len_str(&mut payload, &claims.match_id)?;
    push_len_str(&mut payload, &claims.map_id)?;

    let payload_b64 = base64url_encode(&payload);
    let mac = hmac_sha256(secret, payload_b64.as_bytes());
    let sig_b64 = base64url_encode(&mac);
    let token = format!("{payload_b64}.{sig_b64}");
    if token.len() > MAX_JOIN_TICKET_BYTES {
        return Err(TicketError::TooLarge);
    }
    Ok(token)
}

/// Verifies a signed join ticket's HMAC-SHA256 signature, shape, and timestamps with `±30 s` skew leeway.
pub fn verify_join_ticket(
    token: &str,
    secret: &[u8],
    now_unix: u64,
) -> Result<JoinTicketClaims, TicketError> {
    if secret.is_empty() {
        return Err(TicketError::EmptySecret);
    }
    if token.is_empty() || token.len() > MAX_JOIN_TICKET_BYTES {
        return Err(if token.is_empty() {
            TicketError::Malformed
        } else {
            TicketError::TooLarge
        });
    }
    let (payload_b64, sig_b64) = token.split_once('.').ok_or(TicketError::Malformed)?;
    if payload_b64.is_empty() || sig_b64.is_empty() || sig_b64.contains('.') {
        return Err(TicketError::Malformed);
    }
    let sig_bytes = base64url_decode(sig_b64).ok_or(TicketError::Malformed)?;
    if sig_bytes.len() != 32 {
        return Err(TicketError::InvalidSignature);
    }
    let expected_mac = hmac_sha256(secret, payload_b64.as_bytes());
    if !constant_time_eq(&sig_bytes, &expected_mac) {
        return Err(TicketError::InvalidSignature);
    }

    let payload = base64url_decode(payload_b64).ok_or(TicketError::Malformed)?;
    if payload.len() < 21 {
        return Err(TicketError::Malformed);
    }
    if payload[0] != TICKET_FORMAT_VERSION {
        return Err(TicketError::Malformed);
    }
    let kind = TicketKind::from_u8(payload[1]).ok_or(TicketError::Malformed)?;
    let mode_id = payload[2];
    let team_hint = payload[3];
    let is_guest = match payload[4] {
        0 => false,
        1 => true,
        _ => return Err(TicketError::Malformed),
    };
    let iat_unix = u64::from_le_bytes(payload[5..13].try_into().map_err(|_| TicketError::Malformed)?);
    let exp_unix =
        u64::from_le_bytes(payload[13..21].try_into().map_err(|_| TicketError::Malformed)?);

    let mut pos = 21;
    let ticket_id = read_len_str(&payload, &mut pos)?;
    let account_id = read_len_str(&payload, &mut pos)?;
    let display_name = read_len_str(&payload, &mut pos)?;
    let server_id = read_len_str(&payload, &mut pos)?;
    let match_id = read_len_str(&payload, &mut pos)?;
    let map_id = read_len_str(&payload, &mut pos)?;
    if pos != payload.len() {
        return Err(TicketError::Malformed);
    }

    let claims = JoinTicketClaims {
        ticket_id,
        kind,
        account_id,
        display_name,
        server_id,
        match_id,
        map_id,
        mode_id,
        team_hint,
        is_guest,
        iat_unix,
        exp_unix,
    };
    validate_claims_shape(&claims)?;

    if claims.iat_unix > now_unix.saturating_add(TICKET_CLOCK_SKEW_LEEWAY_SEC) {
        return Err(TicketError::NotYetValid);
    }
    if now_unix > claims.exp_unix.saturating_add(TICKET_CLOCK_SKEW_LEEWAY_SEC) {
        return Err(TicketError::Expired);
    }

    Ok(claims)
}
