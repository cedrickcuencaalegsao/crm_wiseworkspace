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

    // Reference rows the dropdowns read (branches, departments, roles).
    // Inserted only when missing; nothing is deleted.
    sqlx::raw_sql(REFERENCE_DATA)
        .execute(&mut *tx)
        .await
        .map_err(|e| format!("cannot add reference data (run migrations first): {e}"))?;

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
            "an administrator already exists; admin seed only added missing reference rows and left accounts unchanged",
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
        crate::db_events::target(&cfg.database.host, cfg.database.port, &cfg.database.name),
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

const REFERENCE_DATA: &str = r#"
INSERT INTO branches (code, name, country_code, timezone) VALUES
  ('MNL', 'Manila', 'PH', 'Asia/Manila'),
  ('CEB', 'Cebu', 'PH', 'Asia/Manila'),
  ('DVO', 'Davao', 'PH', 'Asia/Manila')
ON CONFLICT (code) DO NOTHING;
INSERT INTO departments (code, name) VALUES
  ('marketing', 'Marketing'),
  ('sales', 'Sales'),
  ('accounting', 'Accounting'),
  ('documentation', 'Documentation')
ON CONFLICT (code) DO NOTHING;
INSERT INTO roles (code, name, description, is_system) VALUES
  ('admin', 'Administrator', 'Full access to every module', TRUE),
  ('sales_manager', 'Sales manager', 'Leads, proposals, and team targets', FALSE),
  ('case_officer', 'Case officer', 'Client files, documents, and follow-up', FALSE),
  ('accountant', 'Accountant', 'Invoices, payments, and refunds', FALSE),
  ('documentation_officer', 'Documentation officer', 'Document collection and contracts', FALSE),
  ('marketing_officer', 'Marketing officer', 'Campaigns, events, and new leads', FALSE),
  ('marketing_manager', 'Marketing manager', 'Marketing team, campaigns, and lead assignment', FALSE),
  ('accounting_manager', 'Accounting manager', 'Invoices, payments, and finance reports', FALSE),
  ('documentation_manager', 'Documentation manager', 'Document collection, contracts, and team reports', FALSE)
ON CONFLICT (code) DO NOTHING;
INSERT INTO lookup_options (kind, code, name, sort_order) VALUES
  ('language', 'English', 'English', 10),
  ('language', 'Tagalog', 'Tagalog', 20),
  ('language', 'Cebuano', 'Cebuano', 30),
  ('language', 'Korean', 'Korean', 40),
  ('language', 'Japanese', 'Japanese', 50),
  ('language', 'Chinese', 'Chinese', 60),
  ('timezone', 'Asia/Manila', 'Asia/Manila', 10),
  ('timezone', 'Asia/Seoul', 'Asia/Seoul', 20),
  ('timezone', 'Asia/Tokyo', 'Asia/Tokyo', 30),
  ('timezone', 'Asia/Dubai', 'Asia/Dubai', 40),
  ('timezone', 'Australia/Sydney', 'Australia/Sydney', 50),
  ('timezone', 'Europe/London', 'Europe/London', 60),
  ('timezone', 'America/Toronto', 'America/Toronto', 70),
  ('timezone', 'America/Vancouver', 'America/Vancouver', 80),
  ('currency', 'PHP', 'PHP', 10),
  ('currency', 'USD', 'USD', 20),
  ('currency', 'CAD', 'CAD', 30),
  ('currency', 'AUD', 'AUD', 40),
  ('currency', 'KRW', 'KRW', 50),
  ('currency', 'EUR', 'EUR', 60),
  ('portal_currency', 'PHP', 'PHP (₱)', 10),
  ('portal_currency', 'USD', 'USD ($)', 20),
  ('portal_currency', 'AUD', 'AUD (A$)', 30),
  ('portal_currency', 'CAD', 'CAD (C$)', 40),
  ('portal_currency', 'NZD', 'NZD (NZ$)', 50),
  ('portal_currency', 'GBP', 'GBP (£)', 60),
  ('portal_currency', 'EUR', 'EUR (€)', 70),
  ('portal_language', 'en', 'English (EN)', 10),
  ('portal_language', 'fil', 'Filipino (FIL)', 20),
  ('date_format', 'locale', 'Regional (Dec 27, 2026 / 27 Dis 2026)', 10),
  ('date_format', 'iso', 'ISO (2026-12-27)', 20),
  ('date_format', 'dmy', 'DD/MM/YYYY (27/12/2026)', 30),
  ('date_format', 'mdy', 'MM/DD/YYYY (12/27/2026)', 40),
  ('interest', 'Student Visa', 'Student Visa', 10),
  ('interest', 'Tourist Visa', 'Tourist Visa', 20),
  ('interest', 'Work Permit', 'Work Permit', 30),
  ('interest', 'Study Program', 'Study Program', 40),
  ('interest', 'Permanent Residence', 'Permanent Residence', 50),
  ('inquiry_type', 'student', 'Student', 10),
  ('inquiry_type', 'tourist', 'Tourist', 20),
  ('inquiry_type', 'owp', 'OWP', 30),
  ('inquiry_type', 'eeprofile', 'EE Profile', 40),
  ('inquiry_type', 'other', 'Others, please specify', 50),
  ('engagement_kind', 'call', 'Call', 10),
  ('engagement_kind', 'meeting', 'Meeting', 20),
  ('engagement_kind', 'email', 'Email', 30),
  ('engagement_kind', 'chat', 'Chat', 40),
  ('engagement_kind', 'visit', 'Visit', 50),
  ('engagement_kind', 'other', 'Other', 60),
  ('lead_engagement_kind', 'call', 'Call', 10),
  ('lead_engagement_kind', 'meeting', 'Meeting', 20),
  ('lead_engagement_kind', 'email', 'Email', 30),
  ('document_kind', 'passport', 'Passport', 10),
  ('document_kind', 'permit', 'Permit', 20),
  ('document_kind', 'test', 'Test result', 30),
  ('document_kind', 'other', 'Other', 40),
  ('contract_kind', 'initial_consultation', 'Initial consultation', 10),
  ('contract_kind', 'moa_education', 'MOA education services', 20),
  ('contract_kind', 'moa_generic', 'MOA generic services', 30),
  ('contract_kind', 'retainer', 'Retainer', 40),
  ('lead_schedule', 'Mon 09:00', 'Mon 09:00', 10),
  ('lead_schedule', 'Tue 11:00', 'Tue 11:00', 20),
  ('lead_schedule', 'Wed 14:00', 'Wed 14:00', 30),
  ('lead_schedule', 'Thu 16:00', 'Thu 16:00', 40),
  ('lead_schedule', 'Fri 10:00', 'Fri 10:00', 50),
  ('partner_kind', 'school', 'School', 10),
  ('partner_kind', 'company', 'Company', 20),
  ('message_channel', 'whatsapp', 'whatsapp', 10),
  ('message_channel', 'messenger', 'messenger', 20),
  ('message_channel', 'email', 'email', 30),
  ('message_channel', 'sms', 'sms', 40)
ON CONFLICT (kind, code) DO NOTHING;

INSERT INTO proposal_templates (name, category)
SELECT v.name, 'service'
FROM (VALUES ('Student pathway'), ('FSW pathway'), ('Tourist path')) AS v(name)
WHERE NOT EXISTS (SELECT 1 FROM proposal_templates t WHERE t.name = v.name);
"#;
