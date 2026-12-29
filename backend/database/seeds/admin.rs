//! Non-destructive server seed: one administrator and only the reference rows
//! required to give that administrator access. Existing data is never deleted.

use std::error::Error;

const ADMIN_EMAIL: &str = "admin_1@wiseworkspace.local";
const MIN_PASSWORD_LEN: usize = 8;

pub async fn run() -> Result<(), Box<dyn Error>> {
    let cfg = crate::config::Config::load().map_err(|e| format!("failed to load config: {e}"))?;
    let pool = crate::connect(&cfg.database).await?;
    let mut tx = pool.begin().await?;

    // Serialize concurrent runs so only one administrator can be created.
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext('crm_seed_admin'))")
        .execute(&mut *tx)
        .await?;

    let admin_exists: bool = sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1 FROM staff_assignments a
             JOIN roles r ON r.id = a.role_id
             WHERE r.code = 'admin'
         )",
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| format!("cannot check administrator accounts (run migrations first): {e}"))?;

    if admin_exists {
        tx.commit().await?;
        crate::db_events::log(
            "an administrator already exists; admin seed left all existing data unchanged",
        );
        return Ok(());
    }

    let email_exists: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM staff_users WHERE email = $1)")
            .bind(ADMIN_EMAIL)
            .fetch_one(&mut *tx)
            .await?;
    if email_exists {
        return Err(format!(
            "{ADMIN_EMAIL} already exists but is not an administrator; no data was changed"
        )
        .into());
    }

    let (hash, custom_password) = match std::env::var("ADMIN_SEED_PASSWORD") {
        Ok(password) => (custom_password_hash(&password)?, true),
        Err(std::env::VarError::NotPresent) => (crate::password_hash()?, false),
        Err(std::env::VarError::NotUnicode(_)) => {
            return Err("ADMIN_SEED_PASSWORD must be valid UTF-8".into())
        }
    };

    sqlx::raw_sql(
        "INSERT INTO branches (code, name, country_code, timezone)
         VALUES ('MNL', 'Manila', 'PH', 'Asia/Manila')
         ON CONFLICT (code) DO NOTHING;
         INSERT INTO departments (code, name)
         VALUES ('sales', 'Sales')
         ON CONFLICT (code) DO NOTHING;
         INSERT INTO roles (code, name, description, is_system)
         VALUES ('admin', 'Administrator', 'Full access to every module', TRUE)
         ON CONFLICT (code) DO NOTHING;",
    )
    .execute(&mut *tx)
    .await?;

    let admin = crate::roster()
        .into_iter()
        .find(|staff: &crate::Staff| staff.email == ADMIN_EMAIL)
        .ok_or("administrator is missing from the seed roster")?;

    sqlx::query(
        "INSERT INTO staff_users (email, password_hash, first_name, last_name, status)
         VALUES ($1, $2, $3, $4, 'active')",
    )
    .bind(&admin.email)
    .bind(&hash)
    .bind("System")
    .bind("Administrator")
    .execute(&mut *tx)
    .await?;

    let assigned = sqlx::query(
        "INSERT INTO staff_assignments (staff_id, department_id, role_id, branch_id, is_primary)
         SELECT s.id, d.id, r.id, b.id, TRUE
         FROM staff_users s
         JOIN roles r ON r.code = $2
         JOIN departments d ON d.code = $3
         JOIN branches b ON b.code = $4
         WHERE s.email = $1",
    )
    .bind(&admin.email)
    .bind(admin.role)
    .bind(admin.dept)
    .bind(admin.branch)
    .execute(&mut *tx)
    .await?;
    if assigned.rows_affected() != 1 {
        return Err("cannot assign the administrator role; no data was changed".into());
    }

    tx.commit().await?;
    crate::db_events::log(&format!(
        "admin seed finished on {}: created administrator {}",
        crate::db_events::target(&cfg.database),
        ADMIN_EMAIL
    ));
    if !custom_password {
        eprintln!(
            "WARNING: the administrator uses the development seed password. Change it after the first login."
        );
    }
    Ok(())
}

fn custom_password_hash(password: &str) -> Result<String, Box<dyn Error>> {
    use argon2::password_hash::{rand_core::OsRng, PasswordHasher, SaltString};
    use argon2::Argon2;

    if password.chars().count() < MIN_PASSWORD_LEN {
        return Err(format!(
            "ADMIN_SEED_PASSWORD must contain at least {MIN_PASSWORD_LEN} characters"
        )
        .into());
    }
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|e| format!("password hash failed: {e}").into())
}
