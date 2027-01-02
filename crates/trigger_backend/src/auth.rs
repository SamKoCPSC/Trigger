use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use serde::{Deserialize, Serialize};
use trigger_core::{
    base64url_decode, base64url_encode, clean_player_name, constant_time_eq, hmac_sha256,
    sha256_hex,
};

use crate::traits::{
    AccountStore, AuthError, AuthProvider, AuthSession, JwtClaims, LoginRequest, NewAccount,
    RefreshConsumeOutcome, RefreshTokenRecord, RegisterRequest, StoreError,
};

pub const ACCESS_TOKEN_TTL_SEC: u64 = 3_600; // 1 hour
pub const REFRESH_TOKEN_TTL_SEC: u64 = 30 * 86_400; // 30 days
pub const GUEST_REFRESH_TOKEN_TTL_SEC: u64 = 86_400; // 24 hours (in-memory only)

const JWT_HEADER_HS256_B64: &str = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9";

#[derive(Deserialize)]
struct JwtHeader {
    alg: String,
    #[serde(default)]
    typ: String,
}

/// Non-blocking bounded semaphore isolating CPU-intensive Argon2id hashing from HTTP workers.
pub struct Argon2Semaphore {
    active: AtomicUsize,
    max_concurrent: usize,
}

impl Argon2Semaphore {
    pub fn new(max_concurrent: usize) -> Self {
        Self {
            active: AtomicUsize::new(0),
            max_concurrent: max_concurrent.max(1),
        }
    }

    pub fn try_acquire(&self) -> Option<Argon2Permit<'_>> {
        loop {
            let cur = self.active.load(Ordering::Acquire);
            if cur >= self.max_concurrent {
                return None;
            }
            if self
                .active
                .compare_exchange(cur, cur + 1, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
            {
                return Some(Argon2Permit { sem: self });
            }
        }
    }
}

pub struct Argon2Permit<'a> {
    sem: &'a Argon2Semaphore,
}

impl Drop for Argon2Permit<'_> {
    fn drop(&mut self) {
        self.sem.active.fetch_sub(1, Ordering::AcqRel);
    }
}

/// Generates `n` cryptographically random bytes encoded as lowercase hex using OS CSPRNG.
pub fn random_hex(n_bytes: usize) -> Result<String, AuthError> {
    let mut buf = vec![0u8; n_bytes];
    getrandom::fill(&mut buf)
        .map_err(|e| AuthError::Internal(format!("OS CSPRNG failure: {e}")))?;
    let mut out = String::with_capacity(n_bytes * 2);
    const HEX: &[u8; 16] = b"0123456789abcdef";
    for b in buf {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    Ok(out)
}

/// Signs an HS256 JWT reusing `trigger_core::hmac_sha256` + base64url.
pub fn sign_hs256_jwt<T: Serialize>(claims: &T, secret: &[u8]) -> Result<String, AuthError> {
    if secret.is_empty() {
        return Err(AuthError::Internal("JWT secret is empty".to_string()));
    }
    let payload_json =
        serde_json::to_vec(claims).map_err(|e| AuthError::Internal(e.to_string()))?;
    let payload_b64 = base64url_encode(&payload_json);
    let signing_input = format!("{JWT_HEADER_HS256_B64}.{payload_b64}");
    let mac = hmac_sha256(secret, signing_input.as_bytes());
    let sig_b64 = base64url_encode(&mac);
    Ok(format!("{signing_input}.{sig_b64}"))
}

/// Verifies an HS256 JWT strictly enforcing `header.alg == "HS256"` before checking HMAC & expiry.
pub fn verify_hs256_jwt(token: &str, secret: &[u8], now_unix: u64) -> Result<JwtClaims, AuthError> {
    if secret.is_empty() {
        return Err(AuthError::Internal("JWT secret is empty".to_string()));
    }
    let mut parts = token.split('.');
    let Some(header_b64) = parts.next() else {
        return Err(AuthError::Unauthorized("Malformed JWT.".to_string()));
    };
    let Some(payload_b64) = parts.next() else {
        return Err(AuthError::Unauthorized("Malformed JWT.".to_string()));
    };
    let Some(sig_b64) = parts.next() else {
        return Err(AuthError::Unauthorized("Malformed JWT.".to_string()));
    };
    if parts.next().is_some() {
        return Err(AuthError::Unauthorized("Malformed JWT.".to_string()));
    }

    let header_bytes = base64url_decode(header_b64)
        .ok_or_else(|| AuthError::Unauthorized("Malformed JWT header.".to_string()))?;
    let header: JwtHeader = serde_json::from_slice(&header_bytes)
        .map_err(|_| AuthError::Unauthorized("Malformed JWT header JSON.".to_string()))?;
    if header.alg != "HS256" || (!header.typ.is_empty() && !header.typ.eq_ignore_ascii_case("JWT"))
    {
        return Err(AuthError::Unauthorized(
            "Unsupported JWT algorithm; expected HS256.".to_string(),
        ));
    }

    let sig_bytes = base64url_decode(sig_b64)
        .ok_or_else(|| AuthError::Unauthorized("Malformed JWT signature.".to_string()))?;
    if sig_bytes.len() != 32 {
        return Err(AuthError::Unauthorized("Invalid JWT signature.".to_string()));
    }
    let signing_input = format!("{header_b64}.{payload_b64}");
    let expected = hmac_sha256(secret, signing_input.as_bytes());
    if !constant_time_eq(&sig_bytes, &expected) {
        return Err(AuthError::Unauthorized("Invalid JWT signature.".to_string()));
    }

    let payload_bytes = base64url_decode(payload_b64)
        .ok_or_else(|| AuthError::Unauthorized("Malformed JWT payload.".to_string()))?;
    let claims: JwtClaims = serde_json::from_slice(&payload_bytes)
        .map_err(|_| AuthError::Unauthorized("Malformed JWT claims.".to_string()))?;
    if claims.exp <= now_unix {
        return Err(AuthError::Unauthorized("Access token expired.".to_string()));
    }
    Ok(claims)
}

pub struct LocalAuthProvider<S: AccountStore> {
    store: Arc<S>,
    jwt_secret: Vec<u8>,
    argon2_sem: Arc<Argon2Semaphore>,
}

impl<S: AccountStore> LocalAuthProvider<S> {
    pub fn new(store: Arc<S>, jwt_secret: impl Into<Vec<u8>>, max_argon2_concurrency: usize) -> Self {
        Self {
            store,
            jwt_secret: jwt_secret.into(),
            argon2_sem: Arc::new(Argon2Semaphore::new(max_argon2_concurrency)),
        }
    }

    fn hash_password(&self, password: &str) -> Result<String, AuthError> {
        let _permit = self.argon2_sem.try_acquire().ok_or(AuthError::Busy)?;
        let mut salt_bytes = [0u8; 16];
        getrandom::fill(&mut salt_bytes)
            .map_err(|e| AuthError::Internal(format!("OS CSPRNG failure: {e}")))?;
        let salt = SaltString::encode_b64(&salt_bytes)
            .map_err(|e| AuthError::Internal(format!("salt encode failed: {e}")))?;
        Argon2::default()
            .hash_password(password.as_bytes(), &salt)
            .map(|h| h.to_string())
            .map_err(|e| AuthError::Internal(format!("argon2 hash failed: {e}")))
    }

    fn verify_password(&self, password: &str, encoded_hash: &str) -> Result<bool, AuthError> {
        let _permit = self.argon2_sem.try_acquire().ok_or(AuthError::Busy)?;
        let parsed = PasswordHash::new(encoded_hash)
            .map_err(|e| AuthError::Internal(format!("stored hash corrupt: {e}")))?;
        Ok(Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok())
    }

    fn issue_registered_session(
        &self,
        account_id: &str,
        username: &str,
        display_name: &str,
        family_id: String,
        now_unix: u64,
    ) -> Result<AuthSession, AuthError> {
        let access_exp = now_unix.saturating_add(ACCESS_TOKEN_TTL_SEC);
        let access_claims = JwtClaims {
            sub: account_id.to_string(),
            username: username.to_string(),
            display_name: display_name.to_string(),
            is_guest: false,
            typ: "access".to_string(),
            iat: now_unix,
            exp: access_exp,
        };
        let access_token = sign_hs256_jwt(&access_claims, &self.jwt_secret)?;

        let refresh_plain = format!("rt_{}", random_hex(32)?);
        let refresh_hash = sha256_hex(refresh_plain.as_bytes());
        let refresh_exp = now_unix.saturating_add(REFRESH_TOKEN_TTL_SEC);
        self.store
            .store_refresh_token(RefreshTokenRecord {
                token_hash: refresh_hash,
                family_id,
                account_id: account_id.to_string(),
                expires_at: refresh_exp,
                rotated_at: None,
                revoked: false,
            })
            .map_err(|e| AuthError::Internal(e.to_string()))?;

        Ok(AuthSession {
            account_id: account_id.to_string(),
            username: username.to_string(),
            display_name: display_name.to_string(),
            is_guest: false,
            access_token,
            access_expires_at: access_exp,
            refresh_token: Some(refresh_plain),
            refresh_expires_at: Some(refresh_exp),
        })
    }
}

fn validate_username(raw: &str) -> Result<String, AuthError> {
    let trimmed = raw.trim().to_ascii_lowercase();
    if trimmed.len() < 3 || trimmed.len() > 24 {
        return Err(AuthError::InvalidInput(
            "Username must be 3-24 characters.".to_string(),
        ));
    }
    if !trimmed
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
    {
        return Err(AuthError::InvalidInput(
            "Username may only contain letters, digits, '_' and '-'.".to_string(),
        ));
    }
    if trimmed.starts_with("guest_") {
        return Err(AuthError::InvalidInput(
            "Usernames starting with 'guest_' are reserved.".to_string(),
        ));
    }
    Ok(trimmed)
}

fn validate_password(raw: &str) -> Result<(), AuthError> {
    if raw.len() < 8 || raw.len() > 128 {
        return Err(AuthError::InvalidInput(
            "Password must be between 8 and 128 characters.".to_string(),
        ));
    }
    Ok(())
}

impl<S: AccountStore> AuthProvider for LocalAuthProvider<S> {
    fn register(&self, req: RegisterRequest, now_unix: u64) -> Result<AuthSession, AuthError> {
        let username = validate_username(&req.username)?;
        validate_password(&req.password)?;
        let display_name = req
            .display_name
            .as_deref()
            .map(clean_player_name)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| clean_player_name(&req.username));
        let display_name = if display_name.is_empty() {
            username.clone()
        } else {
            display_name
        };

        let password_hash = self.hash_password(&req.password)?;
        let account_id = format!("acc_{}", random_hex(12)?);
        let account = self
            .store
            .create_account(NewAccount {
                id: account_id,
                username,
                display_name,
                password_hash,
                created_at: now_unix,
            })
            .map_err(|e| match e {
                StoreError::DuplicateUsername => AuthError::UsernameTaken,
                other => AuthError::Internal(other.to_string()),
            })?;

        let family_id = format!("fam_{}", random_hex(12)?);
        self.issue_registered_session(
            &account.id,
            &account.username,
            &account.display_name,
            family_id,
            now_unix,
        )
    }

    fn login(&self, req: LoginRequest, now_unix: u64) -> Result<AuthSession, AuthError> {
        let username = req.username.trim().to_ascii_lowercase();
        if username.is_empty() || req.password.is_empty() || req.password.len() > 128 {
            return Err(AuthError::InvalidCredentials);
        }
        let account = self
            .store
            .find_by_username(&username)
            .map_err(|e| AuthError::Internal(e.to_string()))?
            .ok_or(AuthError::InvalidCredentials)?;

        if !self.verify_password(&req.password, &account.password_hash)? {
            return Err(AuthError::InvalidCredentials);
        }
        let family_id = format!("fam_{}", random_hex(12)?);
        self.issue_registered_session(
            &account.id,
            &account.username,
            &account.display_name,
            family_id,
            now_unix,
        )
    }

    fn refresh(&self, refresh_token: &str, now_unix: u64) -> Result<AuthSession, AuthError> {
        let trimmed = refresh_token.trim();
        if trimmed.is_empty() {
            return Err(AuthError::Unauthorized("Missing refresh token.".to_string()));
        }
        let token_hash = sha256_hex(trimmed.as_bytes());
        match self
            .store
            .consume_refresh_token(&token_hash, now_unix)
            .map_err(|e| AuthError::Internal(e.to_string()))?
        {
            RefreshConsumeOutcome::Valid(rec) => {
                let account = self
                    .store
                    .find_by_id(&rec.account_id)
                    .map_err(|e| AuthError::Internal(e.to_string()))?
                    .ok_or_else(|| {
                        AuthError::Unauthorized("Account no longer exists.".to_string())
                    })?;
                self.issue_registered_session(
                    &account.id,
                    &account.username,
                    &account.display_name,
                    rec.family_id,
                    now_unix,
                )
            }
            RefreshConsumeOutcome::Reused { .. } => Err(AuthError::Unauthorized(
                "Refresh token reuse detected; session family revoked.".to_string(),
            )),
            RefreshConsumeOutcome::InvalidOrExpired => Err(AuthError::Unauthorized(
                "Invalid or expired refresh token.".to_string(),
            )),
        }
    }

    fn logout(
        &self,
        account_id: &str,
        refresh_token: Option<&str>,
        all_sessions: bool,
    ) -> Result<(), AuthError> {
        if all_sessions {
            self.store
                .revoke_refresh_tokens_for_account(account_id)
                .map_err(|e| AuthError::Internal(e.to_string()))?;
        } else if let Some(rt) = refresh_token.map(str::trim).filter(|s| !s.is_empty()) {
            let hash = sha256_hex(rt.as_bytes());
            self.store
                .revoke_refresh_token(&hash)
                .map_err(|e| AuthError::Internal(e.to_string()))?;
        }
        Ok(())
    }

    fn create_guest(
        &self,
        display_name: Option<&str>,
        now_unix: u64,
    ) -> Result<AuthSession, AuthError> {
        let suffix = random_hex(4)?;
        let account_id = format!("guest_{}", random_hex(10)?);
        let username = format!("guest_{suffix}");
        let clean = display_name
            .map(clean_player_name)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("Guest_{}", suffix[..4].to_ascii_uppercase()));
        self.issue_guest_session(&account_id, &username, &clean, now_unix)
    }

    fn refresh_guest(
        &self,
        guest_refresh_token: &str,
        now_unix: u64,
    ) -> Result<AuthSession, AuthError> {
        let claims = verify_hs256_jwt(guest_refresh_token.trim(), &self.jwt_secret, now_unix)?;
        if !claims.is_guest || claims.typ != "guest_refresh" {
            return Err(AuthError::Unauthorized(
                "Invalid guest refresh token.".to_string(),
            ));
        }
        self.issue_guest_session(&claims.sub, &claims.username, &claims.display_name, now_unix)
    }

    fn verify_access_token(
        &self,
        bearer_token: &str,
        now_unix: u64,
    ) -> Result<JwtClaims, AuthError> {
        let claims = verify_hs256_jwt(bearer_token.trim(), &self.jwt_secret, now_unix)?;
        if claims.typ != "access" {
            return Err(AuthError::Unauthorized(
                "Token is not an access token.".to_string(),
            ));
        }
        Ok(claims)
    }
}

impl<S: AccountStore> LocalAuthProvider<S> {
    fn issue_guest_session(
        &self,
        account_id: &str,
        username: &str,
        display_name: &str,
        now_unix: u64,
    ) -> Result<AuthSession, AuthError> {
        let access_exp = now_unix.saturating_add(ACCESS_TOKEN_TTL_SEC);
        let access_claims = JwtClaims {
            sub: account_id.to_string(),
            username: username.to_string(),
            display_name: display_name.to_string(),
            is_guest: true,
            typ: "access".to_string(),
            iat: now_unix,
            exp: access_exp,
        };
        let access_token = sign_hs256_jwt(&access_claims, &self.jwt_secret)?;

        let refresh_exp = now_unix.saturating_add(GUEST_REFRESH_TOKEN_TTL_SEC);
        let refresh_claims = JwtClaims {
            sub: account_id.to_string(),
            username: username.to_string(),
            display_name: display_name.to_string(),
            is_guest: true,
            typ: "guest_refresh".to_string(),
            iat: now_unix,
            exp: refresh_exp,
        };
        let guest_refresh = sign_hs256_jwt(&refresh_claims, &self.jwt_secret)?;

        Ok(AuthSession {
            account_id: account_id.to_string(),
            username: username.to_string(),
            display_name: display_name.to_string(),
            is_guest: true,
            access_token,
            access_expires_at: access_exp,
            refresh_token: Some(guest_refresh),
            refresh_expires_at: Some(refresh_exp),
        })
    }
}
