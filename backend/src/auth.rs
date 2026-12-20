use std::time::{Duration, Instant};

use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use axum::http::{header, HeaderMap, HeaderValue};
use chrono::{Duration as ChronoDuration, Utc};
use rand::RngCore;
use sha2::{Digest, Sha256};

use crate::{error::ApiError, state::AppState};

pub const SESSION_COOKIE: &str = "ymtv_session";
const SESSION_DAYS: i64 = 30;

#[derive(Debug, Clone)]
pub struct AuthUser {
    pub member_id: String,
    pub role: String,
    pub csrf_token: String,
}

pub fn random_hex(bytes: usize) -> String {
    let mut buffer = vec![0_u8; bytes];
    OsRng.fill_bytes(&mut buffer);
    hex::encode(buffer)
}

pub fn hash_token(token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    hex::encode(hasher.finalize())
}

pub fn hash_password(password: &str) -> Result<String, ApiError> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|error| ApiError::Internal(error.to_string()))
}

pub fn verify_password(password: &str, encoded: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(encoded) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

pub fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|part| {
            let mut pieces = part.trim().splitn(2, '=');
            let key = pieces.next()?.trim();
            let value = pieces.next()?.trim();
            (key == name).then(|| value.to_string())
        })
        .next()
}

pub async fn current_auth(
    pool: &sqlx::SqlitePool,
    headers: &HeaderMap,
) -> Result<Option<AuthUser>, ApiError> {
    let Some(token) = cookie_value(headers, SESSION_COOKIE) else {
        return Ok(None);
    };
    let token_hash = hash_token(&token);
    let now = Utc::now().to_rfc3339();
    let row: Option<(String, String, String)> = sqlx::query_as(
        "SELECT s.member_id, s.csrf_token, m.role
         FROM sessions s
         JOIN members m ON m.id = s.member_id
         WHERE s.token_hash = ? AND s.expires_at > ? AND m.approval_status = 'approved'",
    )
    .bind(token_hash)
    .bind(now)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|(member_id, csrf_token, role)| AuthUser {
        member_id,
        role,
        csrf_token,
    }))
}

pub async fn has_permission(
    pool: &sqlx::SqlitePool,
    user: &AuthUser,
    permission: &str,
) -> Result<bool, ApiError> {
    if user.role == "super_admin" && matches!(permission, "admin.access" | "role.manage") {
        return Ok(true);
    }
    let row: Option<(String,)> =
        sqlx::query_as("SELECT permission_ids FROM role_permissions WHERE role = ?")
            .bind(&user.role)
            .fetch_optional(pool)
            .await?;
    let perms: Vec<String> = row
        .and_then(|(raw,)| serde_json::from_str(&raw).ok())
        .unwrap_or_else(|| {
            crate::seed::default_role_permissions()
                .remove(&user.role)
                .unwrap_or_default()
        });
    Ok(perms.iter().any(|item| item == permission))
}

pub async fn require_permission(
    pool: &sqlx::SqlitePool,
    headers: &HeaderMap,
    permission: &str,
) -> Result<AuthUser, ApiError> {
    let user = require_auth(pool, headers).await?;
    if !has_permission(pool, &user, permission).await? {
        return Err(ApiError::Forbidden);
    }
    Ok(user)
}

pub async fn require_auth(
    pool: &sqlx::SqlitePool,
    headers: &HeaderMap,
) -> Result<AuthUser, ApiError> {
    current_auth(pool, headers)
        .await?
        .ok_or(ApiError::Unauthorized)
}

#[allow(dead_code)]
pub async fn require_admin(
    pool: &sqlx::SqlitePool,
    headers: &HeaderMap,
) -> Result<AuthUser, ApiError> {
    let user = require_auth(pool, headers).await?;
    if user.role != "super_admin" {
        return Err(ApiError::Forbidden);
    }
    Ok(user)
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0_u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub fn require_csrf(headers: &HeaderMap, user: &AuthUser) -> Result<(), ApiError> {
    let token = headers
        .get("x-csrf-token")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("");
    if token.is_empty() || !constant_time_eq(token.as_bytes(), user.csrf_token.as_bytes()) {
        return Err(ApiError::Forbidden);
    }
    Ok(())
}

pub async fn create_session(
    pool: &sqlx::SqlitePool,
    member_id: &str,
) -> Result<(String, String), ApiError> {
    let token = random_hex(32);
    let csrf_token = random_hex(24);
    let now = Utc::now();
    let expires_at = (now + ChronoDuration::days(SESSION_DAYS)).to_rfc3339();
    sqlx::query(
        "INSERT INTO sessions (token_hash, member_id, csrf_token, expires_at, created_at)
         VALUES (?, ?, ?, ?, ?)",
    )
    .bind(hash_token(&token))
    .bind(member_id)
    .bind(&csrf_token)
    .bind(expires_at)
    .bind(now.to_rfc3339())
    .execute(pool)
    .await?;
    Ok((token, csrf_token))
}

pub async fn delete_session(
    pool: &sqlx::SqlitePool,
    headers: &HeaderMap,
) -> Result<(), ApiError> {
    if let Some(token) = cookie_value(headers, SESSION_COOKIE) {
        sqlx::query("DELETE FROM sessions WHERE token_hash = ?")
            .bind(hash_token(&token))
            .execute(pool)
            .await?;
    }
    Ok(())
}

fn cookie_flag(secure: bool) -> &'static str {
    if secure {
        "; Secure"
    } else {
        ""
    }
}

pub fn session_cookie_headers(token: &str, secure: bool) -> HeaderMap {
    let mut headers = HeaderMap::new();
    let value = format!(
        "{SESSION_COOKIE}={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={}{}",
        SESSION_DAYS * 24 * 60 * 60,
        cookie_flag(secure)
    );
    headers.append(header::SET_COOKIE, HeaderValue::from_str(&value).unwrap());
    headers
}

pub fn clear_cookie_headers() -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.append(
        header::SET_COOKIE,
        HeaderValue::from_static(
            "ymtv_session=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0; Expires=Thu, 01 Jan 1970 00:00:00 GMT",
        ),
    );
    headers
}

const LOGIN_LIMIT_WINDOW: Duration = Duration::from_secs(600);
const LOGIN_MAX_FAILURES: u32 = 5;
const LOGIN_MAX_TRACKED_KEYS: usize = 10_000;

pub fn login_is_limited(state: &AppState, key: &str) -> bool {
    let mut attempts = state.login_attempts.lock().unwrap_or_else(|p| p.into_inner());
    match attempts.get(key) {
        Some(attempt) => {
            if attempt.first_failure.elapsed() >= LOGIN_LIMIT_WINDOW {
                attempts.remove(key);
                false
            } else {
                attempt.failures >= LOGIN_MAX_FAILURES
            }
        }
        None => false,
    }
}

pub fn record_login_failure(state: &AppState, key: &str) {
    let mut attempts = state.login_attempts.lock().unwrap_or_else(|p| p.into_inner());
    if attempts.len() >= LOGIN_MAX_TRACKED_KEYS {
        attempts.retain(|_, v| v.first_failure.elapsed() < LOGIN_LIMIT_WINDOW);
        if attempts.len() >= LOGIN_MAX_TRACKED_KEYS {
            return;
        }
    }
    let entry = attempts.entry(key.to_string()).or_insert(crate::state::LoginAttempt {
        failures: 0,
        first_failure: Instant::now(),
    });
    if entry.first_failure.elapsed() >= LOGIN_LIMIT_WINDOW {
        entry.failures = 0;
        entry.first_failure = Instant::now();
    }
    entry.failures += 1;
}

pub fn clear_login_failures(state: &AppState, key: &str) {
    state
        .login_attempts
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .remove(key);
}
