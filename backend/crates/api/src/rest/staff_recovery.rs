//! Staff sign-in helpers: request access, forgot password, OTP check and password reset.
//!
//! Staff accounts only (staff_users). Client portal accounts are never read or changed here.
//! Reset codes are 6 digits, stored hashed in staff_password_otps, and expire 5 minutes
//! after they are created. The code is emailed over SMTP with the app's [mail] settings.

use std::sync::Arc;

use argon2::password_hash::{rand_core::OsRng, rand_core::RngCore, PasswordHasher, SaltString};
use axum::{extract::State, http::StatusCode, routing::post, Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::Row;

use crate::ApiState;

const OTP_LEN: usize = 6;
const MAX_OTP_ATTEMPTS: i32 = 5;
/// Minimum seconds between two reset emails for the same account.
const RESEND_COOLDOWN_SECS: f64 = 60.0;
const MIN_PASSWORD_LEN: usize = 8;

pub(super) fn routes() -> Router<Arc<ApiState>> {
    Router::new()
        .route("/request-access", post(request_access))
        .route("/forgot-password", post(forgot_password))
        .route("/verify-otp", post(verify_otp))
        .route("/reset-password", post(reset_password))
        .route("/reset-password-link", post(reset_password_with_link))
}

type Reply = Result<Json<Value>, (StatusCode, Json<Value>)>;

fn fail(status: StatusCode, error: &str, message: &str) -> (StatusCode, Json<Value>) {
    (status, Json(json!({ "error": error, "message": message })))
}

fn db_error(error: sqlx::Error, what: &str) -> (StatusCode, Json<Value>) {
    tracing::error!(%error, "{what}");
    fail(
        StatusCode::INTERNAL_SERVER_ERROR,
        "unexpected",
        "Something went wrong. Please try again.",
    )
}

fn text(value: &Option<String>) -> String {
    value.as_deref().unwrap_or("").trim().to_owned()
}

fn is_valid_email(email: &str) -> bool {
    if email.len() > 254 || email.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    match email.split_once('@') {
        Some((user, domain)) => {
            !user.is_empty()
                && !domain.contains('@')
                && domain.contains('.')
                && !domain.starts_with('.')
                && !domain.ends_with('.')
        }
        None => false,
    }
}

fn optional(value: String, max: usize) -> Option<String> {
    let trimmed: String = value.chars().take(max).collect();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

// ---------------------------------------------------------------------
// Request access
// ---------------------------------------------------------------------

#[derive(Deserialize)]
struct RequestAccessBody {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    email: Option<String>,
    #[serde(default)]
    team: Option<String>,
    #[serde(default)]
    reason: Option<String>,
}

async fn request_access(
    State(state): State<Arc<ApiState>>,
    Json(body): Json<RequestAccessBody>,
) -> Reply {
    let name: String = text(&body.name).chars().take(200).collect();
    let email = text(&body.email).to_lowercase();
    let team = optional(text(&body.team), 200);
    let reason = optional(text(&body.reason), 2000);

    if name.is_empty() || email.is_empty() {
        return Err(fail(
            StatusCode::UNPROCESSABLE_ENTITY,
            "missing_fields",
            "Please enter your name and work email.",
        ));
    }
    if !is_valid_email(&email) {
        return Err(fail(
            StatusCode::UNPROCESSABLE_ENTITY,
            "invalid_email",
            "Please enter a valid email address.",
        ));
    }

    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM staff_users WHERE email = $1::citext)
             OR EXISTS (SELECT 1 FROM staff_access_requests WHERE email = $1::citext AND status = 'pending')",
    )
    .bind(&email)
    .fetch_one(&state.db)
    .await
    .map_err(|e| db_error(e, "request access lookup failed"))?;
    if exists {
        return Err(fail(
            StatusCode::CONFLICT,
            "already_requested",
            "There's already an account or a pending request for this email.",
        ));
    }

    let inserted: Result<String, sqlx::Error> = sqlx::query_scalar(
        "INSERT INTO staff_access_requests (full_name, email, team, reason) VALUES ($1, $2::citext, $3, $4)
         RETURNING id::text",
    )
    .bind(&name)
    .bind(&email)
    .bind(&team)
    .bind(&reason)
    .fetch_one(&state.db)
    .await;
    match inserted {
        Ok(request_id) => {
            tracing::info!(request_id = %request_id, "staff access request saved");
            // Tell the administrators by email. This runs in the background, so a slow
            // or failing mail server never delays or fails the person's submission.
            let mail_state = state.clone();
            let notice = AccessRequestNotice {
                request_id,
                name,
                email,
                team: team.unwrap_or_default(),
                reason: reason.unwrap_or_default(),
            };
            tokio::spawn(async move {
                notify_admins_of_access_request(&mail_state, notice).await;
            });
            Ok(Json(json!({ "status": "pending" })))
        }
        // Two requests for the same email at the same moment: the unique index catches the second.
        Err(sqlx::Error::Database(e)) if e.is_unique_violation() => Err(fail(
            StatusCode::CONFLICT,
            "already_requested",
            "There's already an account or a pending request for this email.",
        )),
        Err(e) => Err(db_error(e, "request access insert failed")),
    }
}

struct AccessRequestNotice {
    request_id: String,
    name: String,
    email: String,
    team: String,
    reason: String,
}

/// Emails every active administrator that a new staff access request is waiting.
/// An administrator is an active staff account whose primary role is admin,
/// the same rule the admin pages use. Problems are only logged.
async fn notify_admins_of_access_request(state: &ApiState, notice: AccessRequestNotice) {
    let request_id = notice.request_id.as_str();
    let Some(mailer) = state.staff_mail.as_ref() else {
        tracing::warn!(request_id = %request_id, "access request saved, but no SMTP mail settings are loaded; administrators were not emailed");
        return;
    };

    let admins = sqlx::query(
        "SELECT DISTINCT u.email::text AS email, u.first_name
           FROM staff_users u
           JOIN staff_assignments a ON a.staff_id = u.id AND a.is_primary
           JOIN roles r ON r.id = a.role_id
          WHERE u.status = 'active' AND lower(r.code) = 'admin'
          ORDER BY email",
    )
    .fetch_all(&state.db)
    .await;
    let admins = match admins {
        Ok(rows) => rows,
        Err(e) => {
            tracing::error!(request_id = %request_id, error = %e, "access request saved, but administrators could not be looked up for email");
            return;
        }
    };
    if admins.is_empty() {
        tracing::warn!(request_id = %request_id, "access request saved, but there is no active administrator to email");
        return;
    }

    let base = state.public_base_url.trim().trim_end_matches('/');
    let base = if base.is_empty() { "http://localhost:8080" } else { base };
    let link = format!("{base}/admin/access-requests?request={request_id}");

    let mut sent = 0usize;
    for row in &admins {
        let admin_email: String = row.get("email");
        let admin_name: String = row.get("first_name");
        match mailer
            .send_access_request_notice(
                &admin_email,
                &admin_name,
                &notice.name,
                &notice.email,
                &notice.team,
                &notice.reason,
                &link,
            )
            .await
        {
            Ok(()) => {
                sent += 1;
                tracing::info!(request_id = %request_id, "new access request emailed to an administrator over SMTP");
            }
            Err(message) => {
                tracing::error!(request_id = %request_id, error = %message, "access request email to an administrator failed");
            }
        }
    }
    tracing::info!(request_id = %request_id, sent, administrators = admins.len(), "access request administrator emails finished");
}

// ---------------------------------------------------------------------
// Forgot password: create a code and email it
// ---------------------------------------------------------------------

#[derive(Deserialize)]
struct EmailBody {
    #[serde(default)]
    email: Option<String>,
}

/// Looks up an active staff account by email. Returns (id, email, first name).
async fn active_staff(
    state: &ApiState,
    email: &str,
) -> Result<Option<(String, String, String)>, (StatusCode, Json<Value>)> {
    let row = sqlx::query(
        "SELECT id::text AS id, email::text AS email, first_name
           FROM staff_users
          WHERE email = $1::citext AND status = 'active'",
    )
    .bind(email)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| db_error(e, "staff lookup for password reset failed"))?;
    Ok(row.map(|r| (r.get("id"), r.get("email"), r.get("first_name"))))
}

fn new_code() -> String {
    // Uniform 6-digit code from a cryptographic RNG (rejection sampling avoids modulo bias).
    loop {
        let mut bytes = [0u8; 4];
        OsRng.fill_bytes(&mut bytes);
        let value = u32::from_le_bytes(bytes);
        let limit = u32::MAX - (u32::MAX % 1_000_000);
        if value < limit {
            return format!("{:06}", value % 1_000_000);
        }
    }
}

fn code_hash(staff_id: &str, code: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(staff_id.as_bytes());
    hasher.update(b":");
    hasher.update(code.as_bytes());
    hex::encode(hasher.finalize())
}

fn hashes_equal(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0u8, |acc, (x, y)| acc | (x ^ y))
            == 0
}

async fn forgot_password(
    State(state): State<Arc<ApiState>>,
    Json(body): Json<EmailBody>,
) -> Reply {
    let email = text(&body.email).to_lowercase();
    if !is_valid_email(&email) {
        return Err(fail(
            StatusCode::UNPROCESSABLE_ENTITY,
            "invalid_email",
            "Please enter a valid email address.",
        ));
    }

    // Same answer whether or not the account exists, so the form cannot be used
    // to find out which emails are registered.
    let generic = Ok(Json(json!({
        "status": "sent",
        "message": "If that email belongs to a staff account, a code has been sent.",
        "expires_in_seconds": 300,
    })));

    let Some((staff_id, staff_email, first_name)) = active_staff(&state, &email).await? else {
        return generic;
    };

    let recent: bool = sqlx::query_scalar(
        "SELECT EXISTS (
            SELECT 1 FROM staff_password_otps
             WHERE staff_id = $1::uuid
               AND consumed_at IS NULL
               AND created_at > now() - make_interval(secs => $2))",
    )
    .bind(&staff_id)
    .bind(RESEND_COOLDOWN_SECS)
    .fetch_one(&state.db)
    .await
    .map_err(|e| db_error(e, "password reset cooldown check failed"))?;
    if recent {
        return generic;
    }

    let Some(mailer) = state.staff_mail.as_ref() else {
        tracing::error!("password reset requested but [mail] is not configured; no code was sent");
        return generic;
    };

    let code = new_code();
    let hash = code_hash(&staff_id, &code);

    let mut tx = state
        .db
        .begin()
        .await
        .map_err(|e| db_error(e, "password reset transaction failed"))?;
    // Older codes for this account stop working when a new one is issued.
    sqlx::query(
        "UPDATE staff_password_otps SET consumed_at = now()
          WHERE staff_id = $1::uuid AND consumed_at IS NULL",
    )
    .bind(&staff_id)
    .execute(&mut *tx)
    .await
    .map_err(|e| db_error(e, "password reset code retire failed"))?;
    let otp_id: String = sqlx::query_scalar(
        "INSERT INTO staff_password_otps (staff_id, code_hash, expires_at)
         VALUES ($1::uuid, $2, now() + interval '5 minutes')
         RETURNING id::text",
    )
    .bind(&staff_id)
    .bind(&hash)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| db_error(e, "password reset code insert failed"))?;
    tx.commit()
        .await
        .map_err(|e| db_error(e, "password reset commit failed"))?;

    match mailer
        .send_password_reset_code(&staff_email, &first_name, &code)
        .await
    {
        Ok(()) => tracing::info!(staff_id = %staff_id, "password reset code emailed over SMTP"),
        Err(message) => {
            tracing::error!(staff_id = %staff_id, error = %message, "password reset email failed");
            // Retire the code nobody received so the person can ask again right away.
            let _ = sqlx::query(
                "UPDATE staff_password_otps SET consumed_at = now() WHERE id = $1::uuid",
            )
            .bind(&otp_id)
            .execute(&state.db)
            .await;
        }
    }

    generic
}

// ---------------------------------------------------------------------
// OTP check and reset
// ---------------------------------------------------------------------

#[derive(Deserialize)]
struct VerifyBody {
    #[serde(default)]
    email: Option<String>,
    #[serde(default)]
    code: Option<String>,
}

#[derive(Deserialize)]
struct ResetBody {
    #[serde(default)]
    email: Option<String>,
    #[serde(default)]
    code: Option<String>,
    #[serde(default)]
    password: Option<String>,
}

struct CheckedOtp {
    staff_id: String,
    otp_id: String,
    verified: bool,
}

fn invalid_code() -> (StatusCode, Json<Value>) {
    fail(
        StatusCode::BAD_REQUEST,
        "invalid_code",
        "That code is incorrect or has expired.",
    )
}

/// Finds the newest usable code for the email and checks it.
/// require_verified is true for the reset step, which must follow the OTP page.
async fn check_code(
    state: &ApiState,
    email: &str,
    code: &str,
    require_verified: bool,
) -> Result<CheckedOtp, (StatusCode, Json<Value>)> {
    if code.len() != OTP_LEN || !code.bytes().all(|b| b.is_ascii_digit()) {
        return Err(invalid_code());
    }
    let Some((staff_id, _, _)) = active_staff(state, email).await? else {
        return Err(invalid_code());
    };

    let row = sqlx::query(
        "SELECT id::text AS id, code_hash, attempts, verified_at IS NOT NULL AS verified,
                expires_at <= now() AS expired
           FROM staff_password_otps
          WHERE staff_id = $1::uuid AND consumed_at IS NULL
          ORDER BY created_at DESC
          LIMIT 1",
    )
    .bind(&staff_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| db_error(e, "password reset code lookup failed"))?;
    let Some(row) = row else {
        return Err(invalid_code());
    };
    let otp_id: String = row.get("id");
    let stored: String = row.get("code_hash");
    let attempts: i32 = row.get("attempts");
    let verified: bool = row.get("verified");
    let expired: bool = row.get("expired");

    if expired {
        return Err(invalid_code());
    }
    if attempts >= MAX_OTP_ATTEMPTS {
        return Err(fail(
            StatusCode::TOO_MANY_REQUESTS,
            "too_many_attempts",
            "Too many attempts. Please request a new code.",
        ));
    }
    if !hashes_equal(&stored, &code_hash(&staff_id, code)) {
        sqlx::query("UPDATE staff_password_otps SET attempts = attempts + 1 WHERE id = $1::uuid")
            .bind(&otp_id)
            .execute(&state.db)
            .await
            .map_err(|e| db_error(e, "password reset attempt update failed"))?;
        return Err(invalid_code());
    }
    if require_verified && !verified {
        return Err(invalid_code());
    }
    Ok(CheckedOtp {
        staff_id,
        otp_id,
        verified,
    })
}

fn read_code(value: &Option<String>) -> String {
    value.as_deref().unwrap_or("").trim().to_owned()
}

async fn verify_otp(State(state): State<Arc<ApiState>>, Json(body): Json<VerifyBody>) -> Reply {
    let email = text(&body.email).to_lowercase();
    let code = read_code(&body.code);
    let checked = check_code(&state, &email, &code, false).await?;
    if !checked.verified {
        sqlx::query("UPDATE staff_password_otps SET verified_at = now() WHERE id = $1::uuid")
            .bind(&checked.otp_id)
            .execute(&state.db)
            .await
            .map_err(|e| db_error(e, "password reset verify update failed"))?;
    }
    Ok(Json(json!({ "status": "verified" })))
}

async fn reset_password(State(state): State<Arc<ApiState>>, Json(body): Json<ResetBody>) -> Reply {
    let email = text(&body.email).to_lowercase();
    let code = read_code(&body.code);
    let password = body.password.clone().unwrap_or_default();

    let long_enough = password.chars().count() >= MIN_PASSWORD_LEN;
    let has_letter = password.chars().any(char::is_alphabetic);
    let has_number = password.chars().any(|c| c.is_ascii_digit());
    if !(long_enough && has_letter && has_number) || password.len() > 256 {
        return Err(fail(
            StatusCode::UNPROCESSABLE_ENTITY,
            "weak_password",
            "Use at least 8 characters, with a letter and a number.",
        ));
    }

    let checked = check_code(&state, &email, &code, true).await?;

    let salt = SaltString::generate(&mut OsRng);
    let password_hash = argon2::Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|_| {
            fail(
                StatusCode::INTERNAL_SERVER_ERROR,
                "unexpected",
                "The password could not be saved.",
            )
        })?;

    let mut tx = state
        .db
        .begin()
        .await
        .map_err(|e| db_error(e, "password reset transaction failed"))?;
    // Use the code only once, and only while it is still inside its 5 minutes.
    let used = sqlx::query(
        "UPDATE staff_password_otps SET consumed_at = now()
          WHERE id = $1::uuid AND consumed_at IS NULL AND expires_at > now()",
    )
    .bind(&checked.otp_id)
    .execute(&mut *tx)
    .await
    .map_err(|e| db_error(e, "password reset code consume failed"))?;
    if used.rows_affected() != 1 {
        return Err(invalid_code());
    }
    sqlx::query(
        "UPDATE staff_users
            SET password_hash = $2, failed_login_count = 0, locked_until = NULL
          WHERE id = $1::uuid",
    )
    .bind(&checked.staff_id)
    .bind(&password_hash)
    .execute(&mut *tx)
    .await
    .map_err(|e| db_error(e, "password reset update failed"))?;
    // Sign out other sessions of this account.
    sqlx::query(
        "UPDATE staff_sessions SET revoked_at = now()
          WHERE staff_id = $1::uuid AND revoked_at IS NULL",
    )
    .bind(&checked.staff_id)
    .execute(&mut *tx)
    .await
    .map_err(|e| db_error(e, "password reset session revoke failed"))?;
    tx.commit()
        .await
        .map_err(|e| db_error(e, "password reset commit failed"))?;

    tracing::info!(staff_id = %checked.staff_id, "staff password reset completed");
    Ok(Json(json!({ "status": "updated" })))
}

// ---------------------------------------------------------------------
// Used by the admin access-request approval to email a link to set a new password.
// ---------------------------------------------------------------------

/// A random link token: 32 bytes from a cryptographic RNG, as 64 hex characters.
fn new_link_token() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

/// SHA-256 of the link token, as hex. Only this hash is stored.
fn link_token_hash(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

/// Link tokens are sent as "set-<64 hex characters>". The "set-" prefix tells the
/// reset-password page apart from the forgot-password flow, which puts a 64-character
/// email hash in the same `token` query value.
const LINK_TOKEN_PREFIX: &str = "set-";

fn looks_like_link_token(token: &str) -> bool {
    token
        .strip_prefix(LINK_TOKEN_PREFIX)
        .is_some_and(|hex| hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// Creates a new password link (valid 5 minutes, single use) for an active staff
/// account and emails it over SMTP. Older unused links for the account stop working.
/// Returns Err with a short reason when the email could not be sent.
pub(crate) async fn send_access_approved_reset(
    state: &ApiState,
    staff_id: &str,
    email: &str,
    first_name: &str,
) -> Result<(), String> {
    let Some(mailer) = state.staff_mail.as_ref() else {
        return Err("email is not configured on the server ([mail] settings)".to_owned());
    };

    let token = format!("{LINK_TOKEN_PREFIX}{}", new_link_token());
    let hash = link_token_hash(&token);

    let mut tx = state.db.begin().await.map_err(|e| {
        tracing::error!(error = %e, "access approval link transaction failed");
        "the password link could not be saved".to_owned()
    })?;
    sqlx::query(
        "UPDATE staff_password_setup_links SET consumed_at = now()
          WHERE staff_id = $1::uuid AND consumed_at IS NULL",
    )
    .bind(staff_id)
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "access approval link retire failed");
        "the password link could not be saved".to_owned()
    })?;
    let link_id: String = sqlx::query_scalar(
        "INSERT INTO staff_password_setup_links (staff_id, token_hash, expires_at)
         VALUES ($1::uuid, $2, now() + interval '5 minutes')
         RETURNING id::text",
    )
    .bind(staff_id)
    .bind(&hash)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "access approval link insert failed");
        "the password link could not be saved".to_owned()
    })?;
    tx.commit().await.map_err(|e| {
        tracing::error!(error = %e, "access approval link commit failed");
        "the password link could not be saved".to_owned()
    })?;

    let link = format!(
        "{}/auth/staff/reset-password?token={token}",
        state.public_base_url.trim_end_matches('/'),
    );

    match mailer.send_access_approved_link(email, first_name, &link).await {
        Ok(()) => {
            tracing::info!(staff_id = %staff_id, "access approval password link emailed over SMTP");
            Ok(())
        }
        Err(message) => {
            tracing::error!(staff_id = %staff_id, error = %message, "access approval email failed");
            let _ = sqlx::query(
                "UPDATE staff_password_setup_links SET consumed_at = now() WHERE id = $1::uuid",
            )
            .bind(&link_id)
            .execute(&state.db)
            .await;
            Err(message)
        }
    }
}


/// Creates a new password link (valid 5 minutes, single use) for an approved
/// access request that has no staff account yet, and emails it. The staff account
/// is created when the person sets the password. Older unused links for the
/// request stop working.
pub(crate) async fn send_access_request_setup_link(
    state: &ApiState,
    request_id: &str,
    email: &str,
    first_name: &str,
) -> Result<(), String> {
    let Some(mailer) = state.staff_mail.as_ref() else {
        return Err("email is not configured on the server ([mail] settings)".to_owned());
    };

    let token = format!("{LINK_TOKEN_PREFIX}{}", new_link_token());
    let hash = link_token_hash(&token);

    let mut tx = state.db.begin().await.map_err(|e| {
        tracing::error!(error = %e, "access request link transaction failed");
        "the password link could not be saved".to_owned()
    })?;
    sqlx::query(
        "UPDATE staff_password_setup_links SET consumed_at = now()
          WHERE access_request_id = $1::uuid AND consumed_at IS NULL",
    )
    .bind(request_id)
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "access request link retire failed");
        "the password link could not be saved".to_owned()
    })?;
    let link_id: String = sqlx::query_scalar(
        "INSERT INTO staff_password_setup_links (access_request_id, token_hash, expires_at)
         VALUES ($1::uuid, $2, now() + interval '5 minutes')
         RETURNING id::text",
    )
    .bind(request_id)
    .bind(&hash)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "access request link insert failed");
        "the password link could not be saved".to_owned()
    })?;
    tx.commit().await.map_err(|e| {
        tracing::error!(error = %e, "access request link commit failed");
        "the password link could not be saved".to_owned()
    })?;

    let link = format!(
        "{}/auth/staff/reset-password?token={token}",
        state.public_base_url.trim_end_matches('/'),
    );

    match mailer.send_access_approved_link(email, first_name, &link).await {
        Ok(()) => {
            tracing::info!(request_id = %request_id, "access approval password link emailed over SMTP");
            Ok(())
        }
        Err(message) => {
            tracing::error!(request_id = %request_id, error = %message, "access approval email failed");
            let _ = sqlx::query(
                "UPDATE staff_password_setup_links SET consumed_at = now() WHERE id = $1::uuid",
            )
            .bind(&link_id)
            .execute(&state.db)
            .await;
            Err(message)
        }
    }
}

// ---------------------------------------------------------------------
// Set a new password from an emailed link (no code needed)
// ---------------------------------------------------------------------

#[derive(Deserialize)]
struct LinkResetBody {
    #[serde(default)]
    token: Option<String>,
    #[serde(default)]
    password: Option<String>,
}

fn invalid_link() -> (StatusCode, Json<Value>) {
    fail(
        StatusCode::BAD_REQUEST,
        "invalid_link",
        "This password link is invalid, has expired, or was already used.",
    )
}

/// Sets a new password for the staff account named by an emailed link token.
/// The link must be unused and inside its 5 minutes.
async fn reset_password_with_link(
    State(state): State<Arc<ApiState>>,
    Json(body): Json<LinkResetBody>,
) -> Reply {
    let token = text(&body.token);
    let password = body.password.clone().unwrap_or_default();

    let long_enough = password.chars().count() >= MIN_PASSWORD_LEN;
    let has_letter = password.chars().any(char::is_alphabetic);
    let has_number = password.chars().any(|c| c.is_ascii_digit());
    if !(long_enough && has_letter && has_number) || password.len() > 256 {
        return Err(fail(
            StatusCode::UNPROCESSABLE_ENTITY,
            "weak_password",
            "Use at least 8 characters, with a letter and a number.",
        ));
    }
    if !looks_like_link_token(&token) {
        return Err(invalid_link());
    }

    let salt = SaltString::generate(&mut OsRng);
    let password_hash = argon2::Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|_| {
            fail(
                StatusCode::INTERNAL_SERVER_ERROR,
                "unexpected",
                "The password could not be saved.",
            )
        })?;

    let mut tx = state
        .db
        .begin()
        .await
        .map_err(|e| db_error(e, "password link transaction failed"))?;
    // Use the link only once, only while it is still inside its 5 minutes,
    // and only for an account that is still active.
    // Use the link only once, and only while it is still inside its 5 minutes.
    let consumed = sqlx::query(
        "UPDATE staff_password_setup_links l SET consumed_at = now()
          WHERE l.token_hash = $1 AND l.consumed_at IS NULL AND l.expires_at > now()
          RETURNING l.staff_id::text AS staff_id, l.access_request_id::text AS access_request_id",
    )
    .bind(link_token_hash(&token))
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| db_error(e, "password link consume failed"))?;
    let Some(consumed) = consumed else {
        return Err(invalid_link());
    };
    let link_staff_id: Option<String> = consumed.get("staff_id");
    let link_request_id: Option<String> = consumed.get("access_request_id");

    let staff_id: String = match (link_staff_id, link_request_id) {
        // Link for an approved access request: create the staff account now,
        // with the details the administrator saved on the request.
        (None, Some(request_id)) => {
            create_staff_from_access_request(&mut tx, &request_id, &password_hash).await?
        }
        (Some(staff_id), _) => {
            let active: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM staff_users WHERE id = $1::uuid AND status = 'active')",
            )
            .bind(&staff_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| db_error(e, "password link account check failed"))?;
            if !active {
                return Err(invalid_link());
            }
            staff_id
        }
        (None, None) => return Err(invalid_link()),
    };

    sqlx::query(
        "UPDATE staff_users
            SET password_hash = $2, failed_login_count = 0, locked_until = NULL
          WHERE id = $1::uuid",
    )
    .bind(&staff_id)
    .bind(&password_hash)
    .execute(&mut *tx)
    .await
    .map_err(|e| db_error(e, "password link update failed"))?;
    // Any unused forgot-password codes for this account stop working too.
    sqlx::query(
        "UPDATE staff_password_otps SET consumed_at = now()
          WHERE staff_id = $1::uuid AND consumed_at IS NULL",
    )
    .bind(&staff_id)
    .execute(&mut *tx)
    .await
    .map_err(|e| db_error(e, "password link code retire failed"))?;
    // Sign out other sessions of this account.
    sqlx::query(
        "UPDATE staff_sessions SET revoked_at = now()
          WHERE staff_id = $1::uuid AND revoked_at IS NULL",
    )
    .bind(&staff_id)
    .execute(&mut *tx)
    .await
    .map_err(|e| db_error(e, "password link session revoke failed"))?;
    tx.commit()
        .await
        .map_err(|e| db_error(e, "password link commit failed"))?;

    tracing::info!(staff_id = %staff_id, "staff password set from emailed link");
    Ok(Json(json!({ "status": "updated" })))
}

/// Creates the staff account for an approved access request when the person sets
/// their password from the emailed link. Uses the details the administrator saved.
/// If a staff account with that email appeared meanwhile, that account gets the password.
async fn create_staff_from_access_request(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    request_id: &str,
    password_hash: &str,
) -> Result<String, (StatusCode, Json<Value>)> {
    let row = sqlx::query(
        "SELECT status, email::text AS email, full_name,
                COALESCE(first_name, '') AS first_name, middle_name, COALESCE(last_name, '') AS last_name,
                phone, role_id::text AS role_id, department_id::text AS department_id, branch_id::text AS branch_id
           FROM staff_access_requests WHERE id = $1::uuid FOR UPDATE",
    )
    .bind(request_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|e| db_error(e, "password link request load failed"))?;
    let Some(row) = row else {
        return Err(invalid_link());
    };
    let status: String = row.get("status");
    if status != "approved" {
        return Err(invalid_link());
    }
    let email: String = row.get("email");
    let full_name: String = row.get("full_name");
    let parts: Vec<&str> = full_name.split_whitespace().collect();
    let (split_first, split_last) = match parts.len() {
        0 => ("Staff".to_owned(), "-".to_owned()),
        1 => (parts[0].to_owned(), parts[0].to_owned()),
        _ => (parts[0].to_owned(), parts[1..].join(" ")),
    };
    let saved_first: String = row.get("first_name");
    let saved_last: String = row.get("last_name");
    let first_name = if saved_first.is_empty() { split_first } else { saved_first };
    let last_name = if saved_last.is_empty() { split_last } else { saved_last };
    let middle_name: Option<String> = row.get("middle_name");
    let phone: Option<String> = row.get("phone");
    let role_id: Option<String> = row.get("role_id");
    let department_id: Option<String> = row.get("department_id");
    let branch_id: Option<String> = row.get("branch_id");

    let existing = sqlx::query("SELECT id::text AS id, status FROM staff_users WHERE email = $1::citext FOR UPDATE")
        .bind(&email)
        .fetch_optional(&mut **tx)
        .await
        .map_err(|e| db_error(e, "password link account lookup failed"))?;

    let staff_id: String = match existing {
        Some(account) => {
            let account_status: String = account.get("status");
            if account_status == "suspended" {
                return Err(invalid_link());
            }
            let id: String = account.get("id");
            sqlx::query(
                "UPDATE staff_users
                    SET password_hash = $2, status = 'active', failed_login_count = 0, locked_until = NULL
                  WHERE id = $1::uuid",
            )
            .bind(&id)
            .bind(password_hash)
            .execute(&mut **tx)
            .await
            .map_err(|e| db_error(e, "password link account update failed"))?;
            id
        }
        None => {
            let (Some(role_id), Some(department_id), Some(branch_id)) = (&role_id, &department_id, &branch_id) else {
                tracing::error!(request_id = %request_id, "approved access request has no role, department or branch");
                return Err(invalid_link());
            };
            let id: String = sqlx::query_scalar(
                "INSERT INTO staff_users (email, password_hash, first_name, middle_name, last_name, phone, status)
                 VALUES ($1::citext, $2, $3, $4, $5, $6, 'active') RETURNING id::text",
            )
            .bind(&email)
            .bind(password_hash)
            .bind(&first_name)
            .bind(&middle_name)
            .bind(&last_name)
            .bind(&phone)
            .fetch_one(&mut **tx)
            .await
            .map_err(|e| db_error(e, "password link account create failed"))?;
            sqlx::query(
                "INSERT INTO staff_assignments (staff_id, department_id, role_id, branch_id, is_primary)
                 VALUES ($1::uuid, $2::uuid, $3::uuid, $4::uuid, TRUE)",
            )
            .bind(&id)
            .bind(department_id)
            .bind(role_id)
            .bind(branch_id)
            .execute(&mut **tx)
            .await
            .map_err(|e| db_error(e, "password link assignment failed"))?;
            tracing::info!(request_id = %request_id, staff_id = %id, "staff account created from approved access request");
            id
        }
    };

    sqlx::query(
        "UPDATE staff_access_requests SET account_created_at = COALESCE(account_created_at, now()), updated_at = now()
          WHERE id = $1::uuid",
    )
    .bind(request_id)
    .execute(&mut **tx)
    .await
    .map_err(|e| db_error(e, "password link request update failed"))?;
    Ok(staff_id)
}
