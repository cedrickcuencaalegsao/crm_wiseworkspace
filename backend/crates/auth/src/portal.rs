//! Client portal authentication: login, refresh, logout, invite verification,
//! password setup, and portal-scoped JWT verification.
//!
//! Portal JWTs carry `aud = "portal"` so they can never be accepted by staff/admin
//! endpoints (which require `aud IN ("staff", "admin")`), and staff JWTs can never
//! be accepted by client portal endpoints.

use argon2::password_hash::rand_core::OsRng as ArgonOsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, SaltString};
use argon2::{Argon2, PasswordVerifier as _};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use std::sync::OnceLock;
use uuid::Uuid;

const ACCESS_TTL_SECS: i64 = 15 * 60;
const REFRESH_TTL_DAYS: i64 = 14;
const INVITE_TTL_DAYS: i64 = 7;
const MAX_FAILED_LOGINS: i32 = 5;
const LOCKOUT_MINUTES: i64 = 15;
const MIN_PASSWORD_LEN: usize = 8;
const MAX_PASSWORD_LEN: usize = 128;

/// Verified client portal identity extracted from a `Bearer` access token.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PortalIdentity {
    pub portal_user_id: Uuid,
    pub client_id: Uuid,
    pub email: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PortalUserDto {
    pub id: Uuid,
    pub client_id: Uuid,
    pub email: String,
    pub first_name: String,
    pub last_name: String,
    pub client_no: String,
    pub preferred_language: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PortalLoginResponse {
    pub access_token: String,
    pub token_type: &'static str,
    pub expires_in: i64,
    pub refresh_token: String,
    pub portal_user: PortalUserDto,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PortalInvitePreview {
    pub email: String,
    pub first_name: String,
    pub client_no: String,
}

#[derive(Clone, Debug)]
pub enum PortalAuthError {
    BadRequest(&'static str),
    InvalidCredentials,
    Locked,
    Suspended,
    Unauthorized,
    InviteInvalid,
    Internal,
}

impl PortalAuthError {
    pub fn status_code(&self) -> u16 {
        match self {
            Self::BadRequest(_) => 400,
            Self::InvalidCredentials | Self::Unauthorized => 401,
            Self::Suspended => 403,
            Self::InviteInvalid => 410,
            Self::Locked => 429,
            Self::Internal => 500,
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Self::BadRequest(_) => "invalid_request",
            Self::InvalidCredentials => "invalid_credentials",
            Self::Locked => "account_locked",
            Self::Suspended => "account_suspended",
            Self::Unauthorized => "unauthorized",
            Self::InviteInvalid => "invite_invalid",
            Self::Internal => "internal_error",
        }
    }

    pub fn message(&self) -> &'static str {
        match self {
            Self::BadRequest(msg) => msg,
            Self::InvalidCredentials => {
                "Invalid email or password. If you were just invited, use the set-password link in your welcome email."
            }
            Self::Locked => "Too many failed sign-in attempts. Please wait 15 minutes and try again.",
            Self::Suspended => "Your client portal account is suspended. Please contact your consultant.",
            Self::Unauthorized => "Your session has expired. Please sign in again.",
            Self::InviteInvalid => {
                "This setup link is invalid or has already expired. Please contact your consultant for a new invite."
            }
            Self::Internal => "Something went wrong. Please try again.",
        }
    }
}

#[derive(Clone)]
pub struct PortalAuth {
    db: PgPool,
    jwt_secret: String,
}

#[derive(sqlx::FromRow)]
struct PortalUserRow {
    id: Uuid,
    client_id: Uuid,
    email: String,
    password_hash: String,
    status: String,
    failed_login_count: i32,
    is_locked: bool,
    preferred_language: Option<String>,
    first_name: String,
    last_name: String,
    client_no: String,
}

#[derive(sqlx::FromRow)]
struct InviteRow {
    email: String,
    first_name: String,
    client_no: String,
}

#[derive(Serialize)]
struct PortalJwtBody<'a> {
    sub: String,
    client_id: String,
    aud: &'static str,
    email: &'a str,
    iat: i64,
    exp: i64,
}

#[derive(Deserialize)]
struct PortalJwtClaims {
    sub: String,
    client_id: String,
    email: String,
}

impl PortalAuth {
    pub fn new(db: PgPool, jwt_secret: String) -> Self {
        Self { db, jwt_secret }
    }

    pub async fn login(
        &self,
        email: Option<String>,
        password: Option<String>,
        ip: Option<String>,
        user_agent: Option<String>,
    ) -> Result<PortalLoginResponse, PortalAuthError> {
        let email = email.unwrap_or_default().trim().to_lowercase();
        let password = password.unwrap_or_default();
        if email.is_empty() || password.is_empty() {
            return Err(PortalAuthError::BadRequest(
                "Please enter your email and password.",
            ));
        }

        let row: Option<PortalUserRow> = sqlx::query_as(
            r#"
            SELECT pu.id,
                   pu.client_id,
                   pu.email::text AS email,
                   pu.password_hash,
                   pu.status,
                   pu.failed_login_count,
                   (pu.locked_until IS NOT NULL AND pu.locked_until > now()) AS is_locked,
                   COALESCE(pu.preferred_language, c.preferred_language) AS preferred_language,
                   c.first_name,
                   c.last_name,
                   c.client_no
            FROM portal_users pu
            JOIN clients c ON c.id = pu.client_id
            WHERE pu.email = $1::citext
            "#,
        )
        .bind(&email)
        .fetch_optional(&self.db)
        .await
        .map_err(|error| {
            tracing::error!(%error, "portal login lookup failed");
            PortalAuthError::Internal
        })?;

        let Some(user) = row else {
            // Constant-time work so unknown emails don't return measurably faster.
            let _ = verify_password_async(password, dummy_hash().to_owned()).await;
            return Err(PortalAuthError::InvalidCredentials);
        };

        if user.status == "suspended" {
            let _ = verify_password_async(password, dummy_hash().to_owned()).await;
            return Err(PortalAuthError::Suspended);
        }

        if user.is_locked {
            return Err(PortalAuthError::Locked);
        }

        if user.status != "active" {
            let _ = verify_password_async(password, dummy_hash().to_owned()).await;
            return Err(PortalAuthError::InvalidCredentials);
        }

        let matched = verify_password_async(password, user.password_hash.clone()).await;
        if !matched {
            let next_count = user.failed_login_count.saturating_add(1);
            let should_lock = next_count >= MAX_FAILED_LOGINS;
            let update_res = if should_lock {
                sqlx::query(
                    r#"
                    UPDATE portal_users
                    SET failed_login_count = $2,
                        locked_until = now() + make_interval(mins => $3)
                    WHERE id = $1
                    "#,
                )
                .bind(user.id)
                .bind(next_count)
                .bind(LOCKOUT_MINUTES as i32)
                .execute(&self.db)
                .await
            } else {
                sqlx::query("UPDATE portal_users SET failed_login_count = $2 WHERE id = $1")
                    .bind(user.id)
                    .bind(next_count)
                    .execute(&self.db)
                    .await
            };
            if let Err(error) = update_res {
                tracing::error!(%error, portal_user_id = %user.id, "portal failed login update failed");
            }
            return Err(if should_lock {
                PortalAuthError::Locked
            } else {
                PortalAuthError::InvalidCredentials
            });
        }

        let (refresh_token, refresh_hash) = generate_opaque_token();
        let mut tx = self.db.begin().await.map_err(|error| {
            tracing::error!(%error, "portal login tx start failed");
            PortalAuthError::Internal
        })?;

        sqlx::query(
            r#"
            UPDATE portal_users
            SET failed_login_count = 0,
                locked_until = NULL,
                last_login_at = now()
            WHERE id = $1
            "#,
        )
        .bind(user.id)
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "portal login user update failed");
            PortalAuthError::Internal
        })?;

        insert_portal_session(
            &mut tx,
            user.id,
            &refresh_hash,
            ip.as_deref(),
            user_agent.as_deref(),
        )
        .await?;

        tx.commit().await.map_err(|error| {
            tracing::error!(%error, "portal login commit failed");
            PortalAuthError::Internal
        })?;

        let access_token = self.issue_access_token(user.id, user.client_id, &user.email)?;
        tracing::info!(portal_user_id = %user.id, client_id = %user.client_id, "portal login succeeded");
        Ok(PortalLoginResponse {
            access_token,
            token_type: "Bearer",
            expires_in: ACCESS_TTL_SECS,
            refresh_token,
            portal_user: PortalUserDto {
                id: user.id,
                client_id: user.client_id,
                email: user.email,
                first_name: user.first_name,
                last_name: user.last_name,
                client_no: user.client_no,
                preferred_language: user.preferred_language,
            },
        })
    }

    pub async fn refresh(
        &self,
        refresh_token: String,
        ip: Option<String>,
        user_agent: Option<String>,
    ) -> Result<PortalLoginResponse, PortalAuthError> {
        let trimmed = refresh_token.trim();
        if trimmed.is_empty() {
            return Err(PortalAuthError::Unauthorized);
        }
        let token_hash = hash_token(trimmed);

        let mut tx = self.db.begin().await.map_err(|error| {
            tracing::error!(%error, "portal refresh tx start failed");
            PortalAuthError::Internal
        })?;

        let session_row: Option<(Uuid, Uuid)> = sqlx::query_as(
            r#"
            UPDATE portal_sessions
            SET revoked_at = now()
            WHERE refresh_token_hash = $1
              AND revoked_at IS NULL
              AND expires_at > now()
            RETURNING id, portal_user_id
            "#,
        )
        .bind(&token_hash)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "portal refresh lookup failed");
            PortalAuthError::Internal
        })?;

        let Some((_session_id, portal_user_id)) = session_row else {
            return Err(PortalAuthError::Unauthorized);
        };

        let user: Option<PortalUserRow> = sqlx::query_as(
            r#"
            SELECT pu.id,
                   pu.client_id,
                   pu.email::text AS email,
                   pu.password_hash,
                   pu.status,
                   pu.failed_login_count,
                   (pu.locked_until IS NOT NULL AND pu.locked_until > now()) AS is_locked,
                   COALESCE(pu.preferred_language, c.preferred_language) AS preferred_language,
                   c.first_name,
                   c.last_name,
                   c.client_no
            FROM portal_users pu
            JOIN clients c ON c.id = pu.client_id
            WHERE pu.id = $1
            "#,
        )
        .bind(portal_user_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "portal refresh user lookup failed");
            PortalAuthError::Internal
        })?;

        let Some(user) = user else {
            return Err(PortalAuthError::Unauthorized);
        };
        if user.status != "active" {
            return Err(PortalAuthError::Unauthorized);
        }

        let (new_refresh, new_hash) = generate_opaque_token();
        insert_portal_session(
            &mut tx,
            user.id,
            &new_hash,
            ip.as_deref(),
            user_agent.as_deref(),
        )
        .await?;

        tx.commit().await.map_err(|error| {
            tracing::error!(%error, "portal refresh commit failed");
            PortalAuthError::Internal
        })?;

        let access_token = self.issue_access_token(user.id, user.client_id, &user.email)?;
        Ok(PortalLoginResponse {
            access_token,
            token_type: "Bearer",
            expires_in: ACCESS_TTL_SECS,
            refresh_token: new_refresh,
            portal_user: PortalUserDto {
                id: user.id,
                client_id: user.client_id,
                email: user.email,
                first_name: user.first_name,
                last_name: user.last_name,
                client_no: user.client_no,
                preferred_language: user.preferred_language,
            },
        })
    }

    pub async fn logout(&self, refresh_token: String) -> Result<(), PortalAuthError> {
        let trimmed = refresh_token.trim();
        if trimmed.is_empty() {
            return Ok(());
        }
        let token_hash = hash_token(trimmed);
        sqlx::query(
            r#"
            UPDATE portal_sessions
            SET revoked_at = now()
            WHERE refresh_token_hash = $1
              AND revoked_at IS NULL
            "#,
        )
        .bind(&token_hash)
        .execute(&self.db)
        .await
        .map_err(|error| {
            tracing::error!(%error, "portal logout update failed");
            PortalAuthError::Internal
        })?;
        Ok(())
    }

    /// Validates an invite token without consuming it, returning minimal info for the UI.
    pub async fn preview_invite(
        &self,
        token: &str,
    ) -> Result<PortalInvitePreview, PortalAuthError> {
        let trimmed = token.trim();
        if trimmed.len() < 32 {
            return Err(PortalAuthError::InviteInvalid);
        }
        let token_hash = hash_token(trimmed);
        let row: Option<InviteRow> = sqlx::query_as(
            r#"
            SELECT pu.email::text AS email,
                   c.first_name,
                   c.client_no
            FROM portal_invites pi
            JOIN portal_users pu ON pu.id = pi.portal_user_id
            JOIN clients c ON c.id = pu.client_id
            WHERE pi.token_hash = $1
              AND pi.used_at IS NULL
              AND pi.expires_at > now()
              AND pu.status != 'suspended'
            "#,
        )
        .bind(&token_hash)
        .fetch_optional(&self.db)
        .await
        .map_err(|error| {
            tracing::error!(%error, "portal invite preview failed");
            PortalAuthError::Internal
        })?;

        let Some(row) = row else {
            return Err(PortalAuthError::InviteInvalid);
        };
        Ok(PortalInvitePreview {
            email: row.email,
            first_name: row.first_name,
            client_no: row.client_no,
        })
    }

    /// Consumes a valid invite token, sets the client's Argon2 password hash, activates
    /// the `portal_users` account, and signs them in immediately.
    pub async fn accept_invite(
        &self,
        token: &str,
        password: &str,
        ip: Option<String>,
        user_agent: Option<String>,
    ) -> Result<PortalLoginResponse, PortalAuthError> {
        let trimmed = token.trim();
        if trimmed.len() < 32 {
            return Err(PortalAuthError::InviteInvalid);
        }
        validate_password_strength(password)?;

        let token_hash = hash_token(trimmed);
        let password_owned = password.to_owned();
        let password_hash = hash_password_async(password_owned).await?;

        let mut tx = self.db.begin().await.map_err(|error| {
            tracing::error!(%error, "portal accept_invite tx start failed");
            PortalAuthError::Internal
        })?;

        let portal_user_id: Option<Uuid> = sqlx::query_scalar(
            r#"
            UPDATE portal_invites
            SET used_at = now()
            WHERE token_hash = $1
              AND used_at IS NULL
              AND expires_at > now()
            RETURNING portal_user_id
            "#,
        )
        .bind(&token_hash)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "portal invite claim failed");
            PortalAuthError::Internal
        })?;

        let Some(portal_user_id) = portal_user_id else {
            return Err(PortalAuthError::InviteInvalid);
        };

        let updated: Option<PortalUserRow> = sqlx::query_as(
            r#"
            UPDATE portal_users pu
            SET password_hash = $2,
                status = 'active',
                failed_login_count = 0,
                locked_until = NULL,
                last_login_at = now()
            FROM clients c
            WHERE pu.id = $1
              AND c.id = pu.client_id
              AND pu.status != 'suspended'
            RETURNING pu.id,
                      pu.client_id,
                      pu.email::text AS email,
                      pu.password_hash,
                      pu.status,
                      pu.failed_login_count,
                      false AS is_locked,
                      COALESCE(pu.preferred_language, c.preferred_language) AS preferred_language,
                      c.first_name,
                      c.last_name,
                      c.client_no
            "#,
        )
        .bind(portal_user_id)
        .bind(&password_hash)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "portal password update failed");
            PortalAuthError::Internal
        })?;

        let Some(user) = updated else {
            return Err(PortalAuthError::Suspended);
        };

        // Invalidate any other unused invites for this portal user.
        sqlx::query(
            "UPDATE portal_invites SET used_at = now() WHERE portal_user_id = $1 AND used_at IS NULL",
        )
        .bind(user.id)
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "portal invite cleanup failed");
            PortalAuthError::Internal
        })?;

        let (refresh_token, refresh_hash) = generate_opaque_token();
        insert_portal_session(
            &mut tx,
            user.id,
            &refresh_hash,
            ip.as_deref(),
            user_agent.as_deref(),
        )
        .await?;

        tx.commit().await.map_err(|error| {
            tracing::error!(%error, "portal accept_invite commit failed");
            PortalAuthError::Internal
        })?;

        let access_token = self.issue_access_token(user.id, user.client_id, &user.email)?;
        tracing::info!(portal_user_id = %user.id, client_id = %user.client_id, "portal account activated");
        Ok(PortalLoginResponse {
            access_token,
            token_type: "Bearer",
            expires_in: ACCESS_TTL_SECS,
            refresh_token,
            portal_user: PortalUserDto {
                id: user.id,
                client_id: user.client_id,
                email: user.email,
                first_name: user.first_name,
                last_name: user.last_name,
                client_no: user.client_no,
                preferred_language: user.preferred_language,
            },
        })
    }

    /// Verifies a portal `Bearer` access token (`aud = "portal"`).
    pub fn verify_access(&self, token: &str) -> Result<PortalIdentity, PortalAuthError> {
        verify_portal_jwt(&self.jwt_secret, token)
    }

    fn issue_access_token(
        &self,
        portal_user_id: Uuid,
        client_id: Uuid,
        email: &str,
    ) -> Result<String, PortalAuthError> {
        issue_portal_jwt(&self.jwt_secret, portal_user_id, client_id, email)
    }
}

/// Mints a fresh 7-day single-use invite token for `portal_user_id`, invalidating any
/// prior unused invites. Only the SHA-256 hash is stored in PostgreSQL; the raw token
/// is returned solely so the mail worker can place it in the outgoing email link.
pub async fn issue_invite_token(db: &PgPool, portal_user_id: &str) -> Result<String, sqlx::Error> {
    let (raw_token, token_hash) = generate_opaque_token();
    let mut tx = db.begin().await?;
    sqlx::query(
        "UPDATE portal_invites SET used_at = now() WHERE portal_user_id = $1::uuid AND used_at IS NULL",
    )
    .bind(portal_user_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        r#"
        INSERT INTO portal_invites (portal_user_id, token_hash, expires_at)
        VALUES ($1::uuid, $2, now() + make_interval(days => $3))
        "#,
    )
    .bind(portal_user_id)
    .bind(&token_hash)
    .bind(INVITE_TTL_DAYS as i32)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(raw_token)
}

pub fn validate_password_strength(password: &str) -> Result<(), PortalAuthError> {
    let count = password.chars().count();
    if count < MIN_PASSWORD_LEN {
        return Err(PortalAuthError::BadRequest(
            "Password must be at least 8 characters long.",
        ));
    }
    if count > MAX_PASSWORD_LEN {
        return Err(PortalAuthError::BadRequest(
            "Password must be 128 characters or fewer.",
        ));
    }
    if !password.chars().any(|c| c.is_alphabetic()) || !password.chars().any(|c| c.is_ascii_digit())
    {
        return Err(PortalAuthError::BadRequest(
            "Password must include at least one letter and one number.",
        ));
    }
    Ok(())
}

fn issue_portal_jwt(
    secret: &str,
    portal_user_id: Uuid,
    client_id: Uuid,
    email: &str,
) -> Result<String, PortalAuthError> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| PortalAuthError::Internal)?
        .as_secs() as i64;
    let body = PortalJwtBody {
        sub: portal_user_id.to_string(),
        client_id: client_id.to_string(),
        aud: "portal",
        email,
        iat: now,
        exp: now + ACCESS_TTL_SECS,
    };
    jsonwebtoken::encode(
        &jsonwebtoken::Header::new(jsonwebtoken::Algorithm::HS256),
        &body,
        &jsonwebtoken::EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(|error| {
        tracing::error!(%error, "failed to sign portal access token");
        PortalAuthError::Internal
    })
}

fn verify_portal_jwt(secret: &str, token: &str) -> Result<PortalIdentity, PortalAuthError> {
    let token = token.trim();
    if token.is_empty() {
        return Err(PortalAuthError::Unauthorized);
    }
    let mut validation = jsonwebtoken::Validation::new(jsonwebtoken::Algorithm::HS256);
    validation.set_audience(&["portal"]);
    let data = jsonwebtoken::decode::<PortalJwtClaims>(
        token,
        &jsonwebtoken::DecodingKey::from_secret(secret.as_bytes()),
        &validation,
    )
    .map_err(|_| PortalAuthError::Unauthorized)?;
    let portal_user_id =
        Uuid::parse_str(&data.claims.sub).map_err(|_| PortalAuthError::Unauthorized)?;
    let client_id =
        Uuid::parse_str(&data.claims.client_id).map_err(|_| PortalAuthError::Unauthorized)?;
    Ok(PortalIdentity {
        portal_user_id,
        client_id,
        email: data.claims.email,
    })
}

async fn insert_portal_session(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    portal_user_id: Uuid,
    refresh_hash: &str,
    ip: Option<&str>,
    user_agent: Option<&str>,
) -> Result<(), PortalAuthError> {
    sqlx::query(
        r#"
        INSERT INTO portal_sessions (portal_user_id, refresh_token_hash, ip_address, user_agent, expires_at)
        VALUES ($1, $2, NULLIF($3, '')::inet, NULLIF($4, ''), now() + make_interval(days => $5))
        "#,
    )
    .bind(portal_user_id)
    .bind(refresh_hash)
    .bind(ip.unwrap_or(""))
    .bind(user_agent.unwrap_or(""))
    .bind(REFRESH_TTL_DAYS as i32)
    .execute(&mut **tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "portal session insert failed");
        PortalAuthError::Internal
    })?;
    Ok(())
}

async fn verify_password_async(password: String, encoded_hash: String) -> bool {
    tokio::task::spawn_blocking(move || {
        let Ok(parsed) = PasswordHash::new(&encoded_hash) else {
            return false;
        };
        Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok()
    })
    .await
    .unwrap_or(false)
}

async fn hash_password_async(password: String) -> Result<String, PortalAuthError> {
    tokio::task::spawn_blocking(move || {
        let salt = SaltString::generate(&mut ArgonOsRng);
        Argon2::default()
            .hash_password(password.as_bytes(), &salt)
            .map(|h| h.to_string())
    })
    .await
    .map_err(|_| PortalAuthError::Internal)?
    .map_err(|_| PortalAuthError::Internal)
}

fn dummy_hash() -> &'static str {
    static DUMMY: OnceLock<String> = OnceLock::new();
    DUMMY.get_or_init(|| {
        let salt = SaltString::from_b64("c2VlZHNhbHRmb3J3aXplZGV2").expect("dummy salt");
        Argon2::default()
            .hash_password(b"dummy-portal-timing", &salt)
            .expect("dummy hash")
            .to_string()
    })
}

fn generate_opaque_token() -> (String, String) {
    let mut bytes = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    let token = hex_encode(&bytes);
    let hash = hash_token(&token);
    (token, hash)
}

fn hash_token(token: &str) -> String {
    hex_encode(&Sha256::digest(token.as_bytes()))
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::JwtIssuer;

    #[test]
    fn password_rules_reject_weak_passwords() {
        assert!(validate_password_strength("short1").is_err());
        assert!(validate_password_strength("allletters").is_err());
        assert!(validate_password_strength("12345678").is_err());
        assert!(validate_password_strength("WisePortal2026").is_ok());
    }

    #[test]
    fn portal_jwt_roundtrips_and_is_isolated_from_staff_jwt() {
        let secret = "test-secret-key-for-portal-isolation";
        let pu_id = Uuid::from_u128(0x1111_2222_3333_4444_5555_6666_7777_8888);
        let client_id = Uuid::from_u128(0x9999_aaaa_bbbb_cccc_dddd_eeee_ffff_0001);

        let token = issue_portal_jwt(secret, pu_id, client_id, "client@example.com").unwrap();
        let verified = verify_portal_jwt(secret, &token).unwrap();
        assert_eq!(verified.portal_user_id, pu_id);
        assert_eq!(verified.client_id, client_id);
        assert_eq!(verified.email, "client@example.com");

        // A portal JWT must never pass staff access verification.
        let staff_verifier = JwtIssuer::new(secret.to_owned());
        assert!(staff_verifier.verify_access(&token).is_err());
    }
}
