pub use crate::domain::staff_recovery_rules::*;
use platform::Failure;
use runtime::ApiState;

// Staff sign-in helpers: request access, forgot password, OTP check and password reset.
//
// Staff accounts only (staff_users). Client portal accounts are never read or changed here.
// Reset codes are 6 digits, stored hashed in staff_password_otps, and expire 5 minutes
// after they are created. The code is emailed over SMTP with the app's [mail] settings.

use std::sync::Arc;

use argon2::password_hash::{rand_core::OsRng, PasswordHasher, SaltString};
use serde_json::json;
use sqlx::Row;

const OTP_LEN: usize = 6;
const MAX_OTP_ATTEMPTS: i32 = 5;
/// Minimum seconds between two reset emails for the same account.
const RESEND_COOLDOWN_SECS: f64 = 60.0;
const MIN_PASSWORD_LEN: usize = 8;

pub fn db_error(error: sqlx::Error, what: &str) -> Failure {
    tracing::error!(%error, "{what}");
    fail(500, "unexpected", "Something went wrong. Please try again.")
}

pub async fn request_access(state: &Arc<ApiState>, body: RequestAccessBody) -> RecoveryReply {
    let name: String = text(&body.name).chars().take(200).collect();
    let email = text(&body.email).to_lowercase();
    let team = optional(text(&body.team), 200);
    let reason = optional(text(&body.reason), 2000);

    if name.is_empty() || email.is_empty() {
        return Err(fail(
            422,
            "missing_fields",
            "Please enter your name and work email.",
        ));
    }
    if !is_valid_email(&email) {
        return Err(fail(
            422,
            "invalid_email",
            "Please enter a valid email address.",
        ));
    }

    let exists: bool = crate::infrastructure::staff_recovery_queries::staff_recovery_1(&state.db, &email).await
    .map_err(|e| db_error(e, "request access lookup failed"))?;
    if exists {
        return Err(fail(
            409,
            "already_requested",
            "There's already an account or a pending request for this email.",
        ));
    }

    let inserted: Result<String, sqlx::Error> = crate::infrastructure::staff_recovery_queries::staff_recovery_2(&state.db, &name, &email, &team, &reason).await;
    match inserted {
        Ok(request_id) => {
            tracing::info!(request_id = %request_id, "staff access request saved");
            // Tell the administrators by email. This runs in the background, so a slow
            // or failing mail server never delays or fails the person's submission.
            let mail_state = Arc::clone(state);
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
            Ok(json!({ "status": "pending" }))
        }
        // Two requests for the same email at the same moment: the unique index catches the second.
        Err(sqlx::Error::Database(e)) if e.is_unique_violation() => Err(fail(
            409,
            "already_requested",
            "There's already an account or a pending request for this email.",
        )),
        Err(e) => Err(db_error(e, "request access insert failed")),
    }
}

/// Emails every active administrator that a new staff access request is waiting.
/// An administrator is an active staff account whose primary role is admin,
/// the same rule the admin pages use. Problems are only logged.
pub async fn notify_admins_of_access_request(state: &ApiState, notice: AccessRequestNotice) {
    let request_id = notice.request_id.as_str();
    let Some(mailer) = state.staff_mail.as_ref() else {
        tracing::warn!(request_id = %request_id, "access request saved, but no SMTP mail settings are loaded; administrators were not emailed");
        return;
    };

    let admins = crate::infrastructure::staff_recovery_queries::staff_recovery_3(&state.db).await;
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
    let base = if base.is_empty() {
        "http://localhost:8080"
    } else {
        base
    };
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

/// Looks up an active staff account by email. Returns (id, email, first name).
pub async fn active_staff(
    state: &ApiState,
    email: &str,
) -> Result<Option<(String, String, String)>, Failure> {
    let row = crate::infrastructure::staff_recovery_queries::staff_recovery_4(&state.db, email).await
    .map_err(|e| db_error(e, "staff lookup for password reset failed"))?;
    Ok(row.map(|r| (r.get("id"), r.get("email"), r.get("first_name"))))
}

pub async fn forgot_password(state: &ApiState, body: EmailBody) -> RecoveryReply {
    let email = text(&body.email).to_lowercase();
    if !is_valid_email(&email) {
        return Err(fail(
            422,
            "invalid_email",
            "Please enter a valid email address.",
        ));
    }

    // Same answer whether or not the account exists, so the form cannot be used
    // to find out which emails are registered.
    let generic = Ok(json!({
        "status": "sent",
        "message": "If that email belongs to a staff account, a code has been sent.",
        "expires_in_seconds": 300,
    }));

    let Some((staff_id, staff_email, first_name)) = active_staff(state, &email).await? else {
        return generic;
    };

    let recent: bool = crate::infrastructure::staff_recovery_queries::staff_recovery_5(&state.db, &staff_id, RESEND_COOLDOWN_SECS).await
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
    crate::infrastructure::staff_recovery_queries::staff_recovery_6(&mut *tx, &staff_id).await
    .map_err(|e| db_error(e, "password reset code retire failed"))?;
    let otp_id: String = crate::infrastructure::staff_recovery_queries::staff_recovery_7(&mut *tx, &staff_id, &hash).await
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
            let _ = crate::infrastructure::staff_recovery_queries::staff_recovery_8(&state.db, &otp_id).await;
        }
    }

    generic
}

/// Finds the newest usable code for the email and checks it.
/// require_verified is true for the reset step, which must follow the OTP page.
pub async fn check_code(
    state: &ApiState,
    email: &str,
    code: &str,
    require_verified: bool,
) -> Result<CheckedOtp, Failure> {
    if code.len() != OTP_LEN || !code.bytes().all(|b| b.is_ascii_digit()) {
        return Err(invalid_code());
    }
    let Some((staff_id, _, _)) = active_staff(state, email).await? else {
        return Err(invalid_code());
    };

    let row = crate::infrastructure::staff_recovery_queries::staff_recovery_9(&state.db, &staff_id).await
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
            429,
            "too_many_attempts",
            "Too many attempts. Please request a new code.",
        ));
    }
    if !hashes_equal(&stored, &code_hash(&staff_id, code)) {
        crate::infrastructure::staff_recovery_queries::staff_recovery_10(&state.db, &otp_id).await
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

pub async fn verify_otp(state: &ApiState, body: VerifyBody) -> RecoveryReply {
    let email = text(&body.email).to_lowercase();
    let code = read_code(&body.code);
    let checked = check_code(state, &email, &code, false).await?;
    if !checked.verified {
        crate::infrastructure::staff_recovery_queries::staff_recovery_11(&state.db, &checked.otp_id).await
            .map_err(|e| db_error(e, "password reset verify update failed"))?;
    }
    Ok(json!({ "status": "verified" }))
}

pub async fn reset_password(state: &ApiState, body: ResetBody) -> RecoveryReply {
    let email = text(&body.email).to_lowercase();
    let code = read_code(&body.code);
    let password = body.password.clone().unwrap_or_default();

    let long_enough = password.chars().count() >= MIN_PASSWORD_LEN;
    let has_letter = password.chars().any(char::is_alphabetic);
    let has_number = password.chars().any(|c| c.is_ascii_digit());
    if !(long_enough && has_letter && has_number) || password.len() > 256 {
        return Err(fail(
            422,
            "weak_password",
            "Use at least 8 characters, with a letter and a number.",
        ));
    }

    let checked = check_code(state, &email, &code, true).await?;

    let salt = SaltString::generate(&mut OsRng);
    let password_hash = argon2::Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|_| fail(500, "unexpected", "The password could not be saved."))?;

    let mut tx = state
        .db
        .begin()
        .await
        .map_err(|e| db_error(e, "password reset transaction failed"))?;
    // Use the code only once, and only while it is still inside its 5 minutes.
    let used = crate::infrastructure::staff_recovery_queries::staff_recovery_12(&mut *tx, &checked.otp_id).await
    .map_err(|e| db_error(e, "password reset code consume failed"))?;
    if used.rows_affected() != 1 {
        return Err(invalid_code());
    }
    crate::infrastructure::staff_recovery_queries::staff_recovery_13(&mut *tx, &checked.staff_id, &password_hash).await
    .map_err(|e| db_error(e, "password reset update failed"))?;
    // Sign out other sessions of this account.
    crate::infrastructure::staff_recovery_queries::staff_recovery_14(&mut *tx, &checked.staff_id).await
    .map_err(|e| db_error(e, "password reset session revoke failed"))?;
    tx.commit()
        .await
        .map_err(|e| db_error(e, "password reset commit failed"))?;

    tracing::info!(staff_id = %checked.staff_id, "staff password reset completed");
    Ok(json!({ "status": "updated" }))
}

/// Creates a new password link (valid 5 minutes, single use) for an active staff
/// account and emails it over SMTP. Older unused links for the account stop working.
/// Returns Err with a short reason when the email could not be sent.
pub async fn send_access_approved_reset(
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
    crate::infrastructure::staff_recovery_queries::staff_recovery_15(&mut *tx, staff_id).await
    .map_err(|e| {
        tracing::error!(error = %e, "access approval link retire failed");
        "the password link could not be saved".to_owned()
    })?;
    let link_id: String = crate::infrastructure::staff_recovery_queries::staff_recovery_16(&mut *tx, staff_id, &hash).await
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

    match mailer
        .send_access_approved_link(email, first_name, &link)
        .await
    {
        Ok(()) => {
            tracing::info!(staff_id = %staff_id, "access approval password link emailed over SMTP");
            Ok(())
        }
        Err(message) => {
            tracing::error!(staff_id = %staff_id, error = %message, "access approval email failed");
            let _ = crate::infrastructure::staff_recovery_queries::staff_recovery_17(&state.db, &link_id).await;
            Err(message)
        }
    }
}

/// Creates a new password link (valid 5 minutes, single use) for an approved
/// access request that has no staff account yet, and emails it. The staff account
/// is created when the person sets the password. Older unused links for the
/// request stop working.
pub async fn send_access_request_setup_link(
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
    crate::infrastructure::staff_recovery_queries::staff_recovery_18(&mut *tx, request_id).await
    .map_err(|e| {
        tracing::error!(error = %e, "access request link retire failed");
        "the password link could not be saved".to_owned()
    })?;
    let link_id: String = crate::infrastructure::staff_recovery_queries::staff_recovery_19(&mut *tx, request_id, &hash).await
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

    match mailer
        .send_access_approved_link(email, first_name, &link)
        .await
    {
        Ok(()) => {
            tracing::info!(request_id = %request_id, "access approval password link emailed over SMTP");
            Ok(())
        }
        Err(message) => {
            tracing::error!(request_id = %request_id, error = %message, "access approval email failed");
            let _ = crate::infrastructure::staff_recovery_queries::staff_recovery_20(&state.db, &link_id).await;
            Err(message)
        }
    }
}

/// Sets a new password for the staff account named by an emailed link token.
/// The link must be unused and inside its 5 minutes.
pub async fn reset_password_with_link(state: &ApiState, body: LinkResetBody) -> RecoveryReply {
    let token = text(&body.token);
    let password = body.password.clone().unwrap_or_default();

    let long_enough = password.chars().count() >= MIN_PASSWORD_LEN;
    let has_letter = password.chars().any(char::is_alphabetic);
    let has_number = password.chars().any(|c| c.is_ascii_digit());
    if !(long_enough && has_letter && has_number) || password.len() > 256 {
        return Err(fail(
            422,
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
        .map_err(|_| fail(500, "unexpected", "The password could not be saved."))?;

    let mut tx = state
        .db
        .begin()
        .await
        .map_err(|e| db_error(e, "password link transaction failed"))?;
    // Use the link only once, only while it is still inside its 5 minutes,
    // and only for an account that is still active.
    // Use the link only once, and only while it is still inside its 5 minutes.
    let consumed = crate::infrastructure::staff_recovery_queries::staff_recovery_21(&mut *tx, link_token_hash(&token)).await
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
            let active: bool = crate::infrastructure::staff_recovery_queries::staff_recovery_22(&mut *tx, &staff_id).await
            .map_err(|e| db_error(e, "password link account check failed"))?;
            if !active {
                return Err(invalid_link());
            }
            staff_id
        }
        (None, None) => return Err(invalid_link()),
    };

    crate::infrastructure::staff_recovery_queries::staff_recovery_23(&mut *tx, &staff_id, &password_hash).await
    .map_err(|e| db_error(e, "password link update failed"))?;
    // Any unused forgot-password codes for this account stop working too.
    crate::infrastructure::staff_recovery_queries::staff_recovery_24(&mut *tx, &staff_id).await
    .map_err(|e| db_error(e, "password link code retire failed"))?;
    // Sign out other sessions of this account.
    crate::infrastructure::staff_recovery_queries::staff_recovery_25(&mut *tx, &staff_id).await
    .map_err(|e| db_error(e, "password link session revoke failed"))?;
    tx.commit()
        .await
        .map_err(|e| db_error(e, "password link commit failed"))?;

    tracing::info!(staff_id = %staff_id, "staff password set from emailed link");
    Ok(json!({ "status": "updated" }))
}

/// Creates the staff account for an approved access request when the person sets
/// their password from the emailed link. Uses the details the administrator saved.
/// If a staff account with that email appeared meanwhile, that account gets the password.
pub async fn create_staff_from_access_request(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    request_id: &str,
    password_hash: &str,
) -> Result<String, Failure> {
    let row = crate::infrastructure::staff_recovery_queries::staff_recovery_26(&mut **tx, request_id).await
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
    let first_name = if saved_first.is_empty() {
        split_first
    } else {
        saved_first
    };
    let last_name = if saved_last.is_empty() {
        split_last
    } else {
        saved_last
    };
    let middle_name: Option<String> = row.get("middle_name");
    let phone: Option<String> = row.get("phone");
    let role_id: Option<String> = row.get("role_id");
    let department_id: Option<String> = row.get("department_id");
    let branch_id: Option<String> = row.get("branch_id");

    let existing = crate::infrastructure::staff_recovery_queries::staff_recovery_27(&mut **tx, &email).await
    .map_err(|e| db_error(e, "password link account lookup failed"))?;

    let staff_id: String = match existing {
        Some(account) => {
            let account_status: String = account.get("status");
            if account_status == "suspended" {
                return Err(invalid_link());
            }
            let id: String = account.get("id");
            crate::infrastructure::staff_recovery_queries::staff_recovery_28(&mut **tx, &id, password_hash).await
            .map_err(|e| db_error(e, "password link account update failed"))?;
            id
        }
        None => {
            let (Some(role_id), Some(department_id), Some(branch_id)) =
                (&role_id, &department_id, &branch_id)
            else {
                tracing::error!(request_id = %request_id, "approved access request has no role, department or branch");
                return Err(invalid_link());
            };
            let id: String = crate::infrastructure::staff_recovery_queries::staff_recovery_29(&mut **tx, &email, password_hash, &first_name, &middle_name, &last_name, &phone).await
            .map_err(|e| db_error(e, "password link account create failed"))?;
            crate::infrastructure::staff_recovery_queries::staff_recovery_30(&mut **tx, &id, department_id, role_id, branch_id).await
            .map_err(|e| db_error(e, "password link assignment failed"))?;
            tracing::info!(request_id = %request_id, staff_id = %id, "staff account created from approved access request");
            id
        }
    };

    crate::infrastructure::staff_recovery_queries::staff_recovery_31(&mut **tx, request_id).await
    .map_err(|e| db_error(e, "password link request update failed"))?;
    Ok(staff_id)
}
