//! Dev dataset for the local CRM database: staff accounts and reference data only.
//!
//! Accounts: 1 administrator only.
//! No leads, clients, portal users, invoices, payments, or other generated records.
//!
//! Every account uses the same password, printed at the end: `WiseDev!2026`.
//! Destructive development-only seed: requires ALLOW_DESTRUCTIVE_DEV_SEED=1; never run against production.

#[path = "admin.rs"]
mod admin;
#[path = "../../crates/app/config.rs"]
mod config;
use infrastructure::database::db_events;

use std::error::Error;
use std::time::Instant;

use sqlx::{
    postgres::{PgConnectOptions, PgPoolOptions},
    PgConnection, PgPool,
};

const DEV_PASSWORD: &str = "WiseDev!2026";

#[derive(sqlx::FromRow)]
struct Counts {
    admins: i64,
    managers: i64,
    officers: i64,
    staff: i64,
    leads: i64,
    clients: i64,
    portals: i64,
}

struct Staff {
    first: &'static str,
    last: &'static str,
    email: String,
    role: &'static str,
    dept: &'static str,
    branch: &'static str,
    phone: String,
}

#[tokio::main]
async fn main() {
    if let Err(err) = run().await {
        eprintln!("seed failed: {err}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), Box<dyn Error>> {
    if std::env::args().any(|arg: String| arg == "--admin-only") {
        return admin::run().await;
    }
    let cfg = config::Config::load().map_err(|e| format!("failed to load config: {e}"))?;

    // This seed truncates CRM tables. Require an explicit opt-in and reject production-like DB names.
    let db_name = cfg.database.name.to_ascii_lowercase();
    if db_name.contains("prod") || db_name.contains("live") {
        return Err(format!(
            "refusing to run destructive dev seed against database '{}'",
            cfg.database.name
        )
        .into());
    }
    if std::env::var("ALLOW_DESTRUCTIVE_DEV_SEED").as_deref() != Ok("1") {
        return Err("destructive dev seed blocked; set ALLOW_DESTRUCTIVE_DEV_SEED=1 only for a disposable development database".into());
    }
    let started = Instant::now();
    db_events::log("seed started");
    db_events::log(&format!(
        "target database: {}",
        db_events::target(&cfg.database.host, cfg.database.port, &cfg.database.name)
    ));

    let pool = connect(&cfg.database).await?;
    let mut conn = pool.acquire().await?;

    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT tablename::text FROM pg_tables WHERE schemaname = 'public' AND tablename <> '_sqlx_migrations' ORDER BY tablename",
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(|e| format!("cannot list tables: {e}"))?;
    if tables.is_empty() {
        return Err("no tables to seed; run migrations first".into());
    }
    db_events::log(&format!(
        "WARNING: seed will TRUNCATE {} tables (all rows deleted, identities restarted): {}",
        tables.len(),
        tables.join(", ")
    ));
    db_events::confirm("truncate and reseed this database", &cfg.database.name)
        .map_err(|e: String| -> Box<dyn Error> { e.into() })?;
    let pool = connect(&cfg.database).await?;
    let mut conn = pool.acquire().await?;

    step(&mut conn, "session", "SET TIME ZONE 'UTC'").await?;
    step(&mut conn, "session", "SET statement_timeout = 0").await?;
    step(&mut conn, "session", "SET work_mem = '64MB'").await?;
    step(&mut conn, "truncate", TRUNCATE).await?;

    let hash = password_hash()?;
    seed_org(&mut conn).await?;
    seed_staff(&mut conn, &hash).await?;
    seed_master(&mut conn).await?;
    verify(&mut conn).await?;

    db_events::log(&format!(
        "seed finished on {} in {:.1}s",
        db_events::target(&cfg.database.host, cfg.database.port, &cfg.database.name),
        started.elapsed().as_secs_f64()
    ));

    println!("dev password for every account: {DEV_PASSWORD}");
    println!("admin: admin_1@wiseworkspace.local");
    Ok(())
}

async fn connect(db: &config::DatabaseConfig) -> Result<PgPool, Box<dyn Error>> {
    PgPoolOptions::new()
        .max_connections(2)
        .connect_with(
            PgConnectOptions::new()
                .host(&db.host)
                .port(db.port)
                .username(&db.user)
                .password(&db.password)
                .database(&db.name),
        )
        .await
        .map_err(|e| format!("cannot connect to PostgreSQL: {e}").into())
}

async fn step(
    conn: &mut PgConnection,
    name: &str,
    sql: &'static str,
) -> Result<(), Box<dyn Error>> {
    let started = Instant::now();
    sqlx::raw_sql(sql)
        .execute(&mut *conn)
        .await
        .map_err(|e| -> Box<dyn Error> { format!("{name}: {e}").into() })?;
    println!("  {name} ({:.1}s)", started.elapsed().as_secs_f64());
    Ok(())
}

fn password_hash() -> Result<String, Box<dyn Error>> {
    use argon2::password_hash::{PasswordHasher, SaltString};
    use argon2::Argon2;

    // Fixed salt so every account shares one hash and seeding does not need OS randomness.
    let salt = SaltString::from_b64("c2VlZHNhbHRmb3J3aXplZGV2")
        .map_err(|e| format!("password salt failed: {e}"))?;
    Argon2::default()
        .hash_password(DEV_PASSWORD.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|e| format!("password hash failed: {e}").into())
}

fn add_staff(
    out: &mut Vec<Staff>,
    first: &'static str,
    last: &'static str,
    role: &'static str,
    dept: &'static str,
    branch: &'static str,
    email: Option<&'static str>,
) {
    let email = email.map(str::to_string).unwrap_or_else(|| {
        format!(
            "{}.{}@wiseworkspace.local",
            first.to_lowercase(),
            last.to_lowercase()
        )
    });
    let phone = format!("+63917{:07}", out.len() + 1);
    out.push(Staff {
        first,
        last,
        email,
        role,
        dept,
        branch,
        phone,
    });
}

fn roster() -> Vec<Staff> {
    let mut out = Vec::with_capacity(1);

    add_staff(
        &mut out,
        "Elena",
        "Cruz",
        "admin",
        "sales",
        "MNL",
        Some("admin_1@wiseworkspace.local"),
    );

    assert_eq!(
        out.len(),
        1,
        "staff roster must contain only the admin account"
    );
    assert_eq!(out.iter().filter(|s| s.role == "admin").count(), 1);
    out
}

async fn seed_org(conn: &mut PgConnection) -> Result<(), Box<dyn Error>> {
    step(conn, "branches, departments, roles", ORG).await?;
    step(conn, "permissions", PERMISSIONS).await?;
    step(conn, "role permissions", ROLE_PERMISSIONS).await
}

async fn seed_staff(conn: &mut PgConnection, hash: &str) -> Result<(), Box<dyn Error>> {
    let roster = roster();
    let emails: Vec<String> = roster.iter().map(|s| s.email.clone()).collect();
    let firsts: Vec<String> = roster.iter().map(|s| s.first.to_string()).collect();
    let lasts: Vec<String> = roster.iter().map(|s| s.last.to_string()).collect();
    let phones: Vec<String> = roster.iter().map(|s| s.phone.clone()).collect();
    let roles: Vec<String> = roster.iter().map(|s| s.role.to_string()).collect();
    let depts: Vec<String> = roster.iter().map(|s| s.dept.to_string()).collect();
    let branches: Vec<String> = roster.iter().map(|s| s.branch.to_string()).collect();

    let started = Instant::now();
    sqlx::query(
        "INSERT INTO staff_users (email, password_hash, first_name, last_name, phone, status)
         SELECT email, $1, first_name, last_name, phone, 'active'
         FROM UNNEST($2::text[], $3::text[], $4::text[], $5::text[])
           AS t(email, first_name, last_name, phone)",
    )
    .bind(hash)
    .bind(&emails)
    .bind(&firsts)
    .bind(&lasts)
    .bind(&phones)
    .execute(&mut *conn)
    .await
    .map_err(|e| format!("staff users: {e}"))?;

    sqlx::query(
        "INSERT INTO staff_assignments (staff_id, department_id, role_id, branch_id, is_primary)
         SELECT s.id, d.id, r.id, b.id, TRUE
         FROM UNNEST($1::text[], $2::text[], $3::text[], $4::text[])
           AS t(email, role_code, dept_code, branch_code)
         JOIN staff_users s ON s.email = t.email
         JOIN roles r ON r.code = t.role_code
         JOIN departments d ON d.code = t.dept_code
         JOIN branches b ON b.code = t.branch_code",
    )
    .bind(&emails)
    .bind(&roles)
    .bind(&depts)
    .bind(&branches)
    .execute(&mut *conn)
    .await
    .map_err(|e| format!("staff assignments: {e}"))?;
    println!("  staff ({:.1}s)", started.elapsed().as_secs_f64());
    Ok(())
}

async fn seed_master(conn: &mut PgConnection) -> Result<(), Box<dyn Error>> {
    step(conn, "countries and document types", COUNTRIES_AND_DOCS).await?;
    step(conn, "stages and lead sources", STAGES_AND_SOURCES).await?;
    step(conn, "schools and programs", SCHOOLS_AND_PROGRAMS).await?;
    step(conn, "partner institutions", PARTNER_INSTITUTIONS).await?;
    step(conn, "services and packages", SERVICES_AND_PACKAGES).await?;
    step(conn, "exchange rates", EXCHANGE_RATES).await?;
    step(conn, "dropdown choices", DROPDOWN_CHOICES).await
}

async fn verify(conn: &mut PgConnection) -> Result<(), Box<dyn Error>> {
    let counts = sqlx::query_as::<_, Counts>(COUNTS)
        .fetch_one(&mut *conn)
        .await
        .map_err(|e| format!("count query: {e}"))?;
    println!(
        "admins={} managers={} officers={} staff={} leads={} clients={} portal_users={}",
        counts.admins,
        counts.managers,
        counts.officers,
        counts.staff,
        counts.leads,
        counts.clients,
        counts.portals,
    );
    if counts.admins != 1
        || counts.managers != 0
        || counts.officers != 0
        || counts.staff != 1
        || counts.leads != 0
        || counts.clients != 0
        || counts.portals != 0
    {
        return Err("seed counts are outside the expected values (expected 1 admin, no managers, no department staff, 1 staff in total, and no leads, clients, or portal users)".into());
    }
    Ok(())
}

const TRUNCATE: &str = r#"
DO $$
DECLARE tables text;
BEGIN
  SELECT string_agg(format('%I.%I', schemaname, tablename), ', ' ORDER BY tablename)
    INTO tables
  FROM pg_tables
  WHERE schemaname = 'public' AND tablename <> '_sqlx_migrations';
  IF tables IS NULL THEN
    RAISE EXCEPTION 'no tables to seed; run migrations first';
  END IF;
  EXECUTE 'TRUNCATE TABLE ' || tables || ' RESTART IDENTITY CASCADE';
END $$
"#;

const ORG: &str = r#"
INSERT INTO branches (code, name, country_code, timezone) VALUES
  ('MNL', 'Manila', 'PH', 'Asia/Manila'),
  ('CEB', 'Cebu', 'PH', 'Asia/Manila'),
  ('DVO', 'Davao', 'PH', 'Asia/Manila');
INSERT INTO departments (code, name) VALUES
  ('marketing', 'Marketing'),
  ('sales', 'Sales'),
  ('accounting', 'Accounting'),
  ('documentation', 'Documentation');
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
"#;

const PERMISSIONS: &str = r#"
INSERT INTO permissions (code, module, description) VALUES
  ('lead.read', 'lead', 'View leads'),
  ('lead.create', 'lead', 'Create leads'),
  ('lead.update', 'lead', 'Update leads'),
  ('lead.assign', 'lead', 'Assign leads'),
  ('client.read', 'client', 'View clients'),
  ('client.create', 'client', 'Create clients'),
  ('client.update', 'client', 'Update clients'),
  ('client.assign', 'client', 'Assign clients'),
  ('document.read', 'document', 'View documents'),
  ('document.upload', 'document', 'Upload documents'),
  ('proposal.read', 'proposal', 'View proposals'),
  ('proposal.create', 'proposal', 'Create proposals'),
  ('proposal.update', 'proposal', 'Update proposals'),
  ('proposal.approve', 'proposal', 'Approve proposals'),
  ('proposal.send', 'proposal', 'Send proposals'),
  ('contract.read', 'contract', 'View contracts'),
  ('contract.create', 'contract', 'Create contracts'),
  ('contract.sign', 'contract', 'Sign contracts'),
  ('invoice.read', 'invoice', 'View invoices'),
  ('invoice.create', 'invoice', 'Create invoices'),
  ('invoice.issue', 'invoice', 'Issue invoices'),
  ('payment.read', 'payment', 'View payments'),
  ('payment.record', 'payment', 'Record payments'),
  ('payment.refund', 'payment', 'Refund payments'),
  ('message.read', 'message', 'View messages'),
  ('message.send', 'message', 'Send messages'),
  ('task.read', 'task', 'View tasks'),
  ('task.create', 'task', 'Create tasks'),
  ('task.update', 'task', 'Update tasks'),
  ('calendar.read', 'calendar', 'View the calendar'),
  ('calendar.create', 'calendar', 'Create calendar events'),
  ('staff.read', 'staff', 'View staff'),
  ('staff.manage', 'staff', 'Manage staff'),
  ('report.read', 'report', 'View reports')
"#;

const ROLE_PERMISSIONS: &str = r#"
INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
JOIN permissions p ON
  r.code = 'admin'
  OR (r.code = 'sales_manager' AND p.code = ANY(ARRAY[
    'lead.read','lead.create','lead.update','lead.assign','client.read',
    'proposal.read','proposal.create','proposal.update','proposal.approve','proposal.send',
    'message.read','message.send','task.read','task.create','task.update',
    'calendar.read','calendar.create','report.read']))
  OR (r.code = 'case_officer' AND p.code = ANY(ARRAY[
    'lead.read','lead.create','lead.update','client.read','client.create','client.update','client.assign',
    'document.read','document.upload','proposal.read','contract.read',
    'message.read','message.send','task.read','task.create','task.update',
    'calendar.read','calendar.create']))
  OR (r.code = 'accountant' AND p.code = ANY(ARRAY[
    'client.read','invoice.read','invoice.create','invoice.issue',
    'payment.read','payment.record','payment.refund','proposal.read',
    'report.read','task.read','task.update']))
  OR (r.code = 'documentation_officer' AND p.code = ANY(ARRAY[
    'client.read','document.read','document.upload','contract.read',
    'task.read','task.update','calendar.read','calendar.create']))
  OR (r.code = 'marketing_officer' AND p.code = ANY(ARRAY[
    'lead.read','lead.create','lead.update','message.read','message.send',
    'calendar.read','calendar.create','report.read']))
  OR (r.code = 'marketing_manager' AND p.code = ANY(ARRAY[
    'lead.read','lead.create','lead.update','lead.assign','message.read','message.send',
    'calendar.read','calendar.create','report.read']))
  OR (r.code = 'accounting_manager' AND p.code = ANY(ARRAY[
    'client.read','invoice.read','invoice.create','invoice.issue',
    'payment.read','payment.record','payment.refund','proposal.read',
    'report.read','task.read','task.update']))
  OR (r.code = 'documentation_manager' AND p.code = ANY(ARRAY[
    'client.read','document.read','document.upload','contract.read',
    'task.read','task.update','calendar.read','calendar.create','report.read']))
"#;

const COUNTRIES_AND_DOCS: &str = r#"
INSERT INTO countries (iso2, name, dial_code, is_destination) VALUES
  ('PH', 'Philippines', '+63', FALSE),
  ('CA', 'Canada', '+1', TRUE),
  ('AU', 'Australia', '+61', TRUE),
  ('NZ', 'New Zealand', '+64', TRUE),
  ('GB', 'United Kingdom', '+44', TRUE),
  ('US', 'United States', '+1', TRUE),
  ('JP', 'Japan', '+81', TRUE),
  ('KR', 'South Korea', '+82', TRUE),
  ('SG', 'Singapore', '+65', TRUE),
  ('AE', 'United Arab Emirates', '+971', TRUE),
  ('DE', 'Germany', '+49', TRUE),
  ('IE', 'Ireland', '+353', TRUE);
INSERT INTO document_types (code, name, requires_expiry, is_sensitive) VALUES
  ('passport', 'Passport', TRUE, TRUE),
  ('visa_permit', 'Visa or permit', TRUE, TRUE),
  ('ielts', 'IELTS result', TRUE, FALSE),
  ('birth_certificate', 'Birth certificate', FALSE, TRUE),
  ('transcript', 'Transcript', FALSE, FALSE),
  ('photo', 'Passport photo', FALSE, FALSE),
  ('bank_statement', 'Bank statement', FALSE, TRUE),
  ('police_clearance', 'Police clearance', TRUE, TRUE)
"#;

const STAGES_AND_SOURCES: &str = r#"
INSERT INTO stages (scope, code, name, sort_order, department_id) VALUES
  ('lead', 'new', 'New', 10, (SELECT id FROM departments WHERE code = 'sales')),
  ('lead', 'contacted', 'Contacted', 20, (SELECT id FROM departments WHERE code = 'sales')),
  ('lead', 'qualified', 'Under Internal Review', 30, (SELECT id FROM departments WHERE code = 'sales')),
  ('lead', 'converted', 'Converted', 40, (SELECT id FROM departments WHERE code = 'sales')),
  ('lead', 'lost', 'Lost', 50, (SELECT id FROM departments WHERE code = 'sales')),
  ('client', 'intake', 'Intake', 10, (SELECT id FROM departments WHERE code = 'documentation')),
  ('client', 'document_collection', 'Document collection', 20, (SELECT id FROM departments WHERE code = 'documentation')),
  ('client', 'application', 'Application', 30, (SELECT id FROM departments WHERE code = 'documentation')),
  ('client', 'visa', 'Visa', 40, (SELECT id FROM departments WHERE code = 'documentation')),
  ('client', 'completed', 'Completed', 50, (SELECT id FROM departments WHERE code = 'documentation'));
INSERT INTO lead_sources (code, name) VALUES
  ('facebook', 'Facebook'),
  ('walk_in', 'Walk-in'),
  ('education_fair', 'Education fair'),
  ('referral', 'Referral'),
  ('website', 'Website'),
  ('tiktok', 'TikTok'),
  ('partner_school', 'Partner school'),
  ('seminar', 'Seminar'),
  ('event_registration', 'Event Registration'),
  ('social_media', 'Social media'),
  ('instagram', 'Instagram'),
  ('campaign', 'Campaign')
"#;

const SCHOOLS_AND_PROGRAMS: &str = r#"
INSERT INTO schools (name, country_id, city, website)
SELECT v.name, c.id, v.city, v.website
FROM (VALUES
  ('University of Toronto', 'CA', 'Toronto', 'https://www.utoronto.ca'),
  ('University of British Columbia', 'CA', 'Vancouver', 'https://www.ubc.ca'),
  ('Seneca Polytechnic', 'CA', 'Toronto', 'https://www.senecapolytechnic.ca'),
  ('University of Melbourne', 'AU', 'Melbourne', 'https://www.unimelb.edu.au'),
  ('Monash University', 'AU', 'Melbourne', 'https://www.monash.edu'),
  ('TAFE NSW', 'AU', 'Sydney', 'https://www.tafensw.edu.au'),
  ('University of Auckland', 'NZ', 'Auckland', 'https://www.auckland.ac.nz'),
  ('University of Manchester', 'GB', 'Manchester', 'https://www.manchester.ac.uk')
) AS v(name, iso2, city, website)
JOIN countries c ON c.iso2 = v.iso2;
INSERT INTO programs (school_id, name, level, duration_months, tuition_minor, currency)
SELECT s.id, p.name, p.level, p.months, p.tuition, p.currency
FROM (VALUES
  ('University of Toronto', 'Bachelor of Computer Science', 'bachelor', 48, 6200000::bigint, 'CAD'),
  ('University of Toronto', 'Master of Information', 'master', 24, 4800000::bigint, 'CAD'),
  ('University of British Columbia', 'Bachelor of Commerce', 'bachelor', 48, 5800000::bigint, 'CAD'),
  ('Seneca Polytechnic', 'Diploma in Business', 'diploma', 24, 1800000::bigint, 'CAD'),
  ('University of Melbourne', 'Bachelor of Science', 'bachelor', 36, 4500000::bigint, 'AUD'),
  ('Monash University', 'Master of Data Science', 'master', 24, 4200000::bigint, 'AUD'),
  ('TAFE NSW', 'Diploma of Nursing', 'diploma', 18, 1600000::bigint, 'AUD'),
  ('University of Auckland', 'Bachelor of Engineering', 'bachelor', 48, 4700000::bigint, 'NZD'),
  ('University of Manchester', 'MSc Management', 'master', 12, 3200000::bigint, 'GBP')
) AS p(school, name, level, months, tuition, currency)
JOIN schools s ON s.name = p.school
"#;

const PARTNER_INSTITUTIONS: &str = r#"
INSERT INTO partner_institutions (kind, name, country_id, city, website)
SELECT v.kind, v.name, c.id, v.city, v.website
FROM (VALUES
  ('school', 'University of Toronto', 'CA', 'Toronto', 'https://www.utoronto.ca'),
  ('school', 'University of Melbourne', 'AU', 'Melbourne', 'https://www.unimelb.edu.au'),
  ('school', 'University of Auckland', 'NZ', 'Auckland', 'https://www.auckland.ac.nz'),
  ('school', 'University of Manchester', 'GB', 'Manchester', 'https://www.manchester.ac.uk'),
  ('school', 'University of the Philippines Diliman', 'PH', 'Quezon City', 'https://upd.edu.ph'),
  ('school', 'Ateneo de Manila University', 'PH', 'Quezon City', 'https://www.ateneo.edu'),
  ('school', 'De La Salle University', 'PH', 'Manila', 'https://www.dlsu.edu.ph'),
  ('school', 'University of British Columbia', 'CA', 'Vancouver', 'https://www.ubc.ca'),
  ('school', 'Seneca Polytechnic', 'CA', 'Toronto', 'https://www.senecapolytechnic.ca'),
  ('school', 'Monash University', 'AU', 'Melbourne', 'https://www.monash.edu'),
  ('school', 'National University of Singapore', 'SG', 'Singapore', 'https://www.nus.edu.sg'),
  ('school', 'University of Tokyo', 'JP', 'Tokyo', 'https://www.u-tokyo.ac.jp'),
  ('company', 'Shopify', 'CA', 'Ottawa', 'https://www.shopify.com'),
  ('company', 'Commonwealth Bank', 'AU', 'Sydney', 'https://www.commbank.com.au'),
  ('company', 'DBS Bank', 'SG', 'Singapore', 'https://www.dbs.com'),
  ('company', 'Emirates Group', 'AE', 'Dubai', 'https://www.emiratesgroup.com'),
  ('company', 'Google', 'US', 'Mountain View', 'https://www.google.com'),
  ('company', 'Samsung Electronics', 'KR', 'Seoul', 'https://www.samsung.com'),
  ('company', 'Toyota Motor', 'JP', 'Toyota', 'https://www.toyota-global.com'),
  ('company', 'Siemens', 'DE', 'Munich', 'https://www.siemens.com')
) AS v(kind, name, iso2, city, website)
JOIN countries c ON c.iso2 = v.iso2
"#;

const SERVICES_AND_PACKAGES: &str = r#"
INSERT INTO services (code, name, description, default_price_minor, currency) VALUES
  ('initial_consultation', 'Initial consultation', 'First planning session', 500000, 'PHP'),
  ('document_processing', 'Document processing', 'Checklist, review, and filing prep', 1500000, 'PHP'),
  ('visa_filing', 'Visa filing', 'Application lodgement and follow-up', 2500000, 'PHP'),
  ('admission_support', 'Admission support', 'School applications and offers', 2000000, 'PHP'),
  ('ielts_coaching', 'IELTS coaching', 'Language test preparation', 800000, 'PHP'),
  ('settlement_briefing', 'Settlement briefing', 'Arrival and first-month guidance', 600000, 'PHP');
INSERT INTO packages (code, name, description, price_minor, currency) VALUES
  ('student_pathway', 'Student pathway', 'Consultation, documents, and admission', 4500000, 'PHP'),
  ('fsw_pathway', 'FSW pathway', 'Federal skilled worker filing package', 6500000, 'PHP'),
  ('family_sponsorship', 'Family sponsorship', 'Family sponsorship filing package', 8000000, 'PHP');
INSERT INTO package_services (package_id, service_id)
SELECT p.id, s.id
FROM packages p
JOIN services s ON
  (p.code = 'student_pathway' AND s.code IN ('initial_consultation', 'document_processing', 'admission_support'))
  OR (p.code = 'fsw_pathway' AND s.code IN ('initial_consultation', 'document_processing', 'visa_filing'))
  OR (p.code = 'family_sponsorship' AND s.code IN ('initial_consultation', 'document_processing', 'visa_filing', 'settlement_briefing'))
"#;

const EXCHANGE_RATES: &str = r#"
INSERT INTO exchange_rates (base_currency, quote_currency, rate, as_of, source)
SELECT pair.base, 'PHP', pair.rate + (m * 0.05),
       make_timestamptz(2026, m, 1, 0, 0, 0, 'UTC'),
       'seed'
FROM generate_series(1, 12) AS gs(m)
CROSS JOIN (VALUES
  ('USD'::char(3), 56.20::numeric),
  ('AUD', 36.80),
  ('CAD', 41.10),
  ('GBP', 74.50)
) AS pair(base, rate)
"#;

const COUNTS: &str = r#"
SELECT
  (SELECT count(*) FROM staff_users s
   JOIN staff_assignments a ON a.staff_id = s.id AND a.is_primary
   JOIN roles r ON r.id = a.role_id
   WHERE r.code = 'admin') AS admins,
  (SELECT count(*) FROM staff_users s
   JOIN staff_assignments a ON a.staff_id = s.id AND a.is_primary
   JOIN roles r ON r.id = a.role_id
   WHERE r.code IN ('sales_manager','marketing_manager','accounting_manager','documentation_manager')) AS managers,
  (SELECT count(*) FROM staff_users s
   JOIN staff_assignments a ON a.staff_id = s.id AND a.is_primary
   JOIN roles r ON r.id = a.role_id
   WHERE r.code IN ('marketing_officer','case_officer','accountant','documentation_officer')) AS officers,
  (SELECT count(*) FROM staff_users) AS staff,
  (SELECT count(*) FROM leads) AS leads,
  (SELECT count(*) FROM clients) AS clients,
  (SELECT count(*) FROM portal_users) AS portals
"#;

const DROPDOWN_CHOICES: &str = r#"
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
