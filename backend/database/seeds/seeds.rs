//! Dev dataset for the local CRM database.
//!
//! Every account uses the same password, printed at the end: `WizeDev!2026`.
//! Destructive development-only seed: requires ALLOW_DESTRUCTIVE_DEV_SEED=1; never run against production.
//! Finance simulates a real year: each client is billed a deposit (Jan), a balance (May)
//! and occasional add-on services every month from 1 Jan 2026 up to today. Payments follow
//! invoices with realistic delays, instalments, failed card attempts, unpaid invoices and refunds.

#[path = "admin.rs"]
mod admin;
#[path = "../../crates/app/config.rs"]
mod config;
#[path = "../../crates/app/db_events.rs"]
mod db_events;

use std::error::Error;
use std::time::Instant;

use sqlx::{
    postgres::{PgConnectOptions, PgPoolOptions},
    PgConnection, PgPool,
};

const DEV_PASSWORD: &str = "WizeDev!2026";
const SEED_YEAR: i32 = 2026;
/// Percent of clients that receive an add-on service invoice each month.
const ADDON_PCT: i32 = 30;

#[derive(sqlx::FromRow)]
struct Counts {
    admins: i64,
    managers: i64,
    officers: i64,
    staff: i64,
    leads: i64,
    clients: i64,
    portals: i64,
    payments: i64,
    invoices: i64,
    months: i64,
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
        db_events::target(&cfg.database)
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
    seed_people(&mut conn, &hash).await?;
    seed_client_activity(&mut conn).await?;
    seed_leads_activity(&mut conn).await?;
    seed_proposals(&mut conn).await?;
    let through = seed_finance(&mut conn).await?;
    seed_messaging(&mut conn).await?;
    seed_work(&mut conn).await?;
    seed_platform(&mut conn).await?;
    verify(&mut conn, through).await?;

    db_events::log(&format!(
        "seed finished on {} in {:.1}s",
        db_events::target(&cfg.database),
        started.elapsed().as_secs_f64()
    ));

    println!("dev password for every account: {DEV_PASSWORD}");
    println!("super admins: admin_1@wizeworkspace.local, admin_2@wizeworkspace.local, admin_3@wizeworkspace.local");
    println!("managers: manager_marketing@wizeworkspace.local, manager_sales@wizeworkspace.local, manager_accounting@wizeworkspace.local, manager_documentation@wizeworkspace.local");
    println!("officers: marketing_1..3@wizeworkspace.local, sales_1..3@wizeworkspace.local, accounting_1..3@wizeworkspace.local, documentation_1..3@wizeworkspace.local");
    println!("portal users: user_001@wizeworkspace.local through user_500@wizeworkspace.local");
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
            "{}.{}@wizeworkspace.local",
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
    let mut out = Vec::with_capacity(19);

    add_staff(
        &mut out,
        "Elena",
        "Cruz",
        "admin",
        "sales",
        "MNL",
        Some("admin_1@wizeworkspace.local"),
    );
    add_staff(
        &mut out,
        "Marco",
        "Santos",
        "admin",
        "sales",
        "MNL",
        Some("admin_2@wizeworkspace.local"),
    );
    add_staff(
        &mut out,
        "Amina",
        "Reyes",
        "admin",
        "sales",
        "MNL",
        Some("admin_3@wizeworkspace.local"),
    );

    add_staff(
        &mut out,
        "Nora",
        "Cruz",
        "marketing_manager",
        "marketing",
        "MNL",
        Some("manager_marketing@wizeworkspace.local"),
    );
    add_staff(
        &mut out,
        "Liza",
        "Bautista",
        "sales_manager",
        "sales",
        "MNL",
        Some("manager_sales@wizeworkspace.local"),
    );
    add_staff(
        &mut out,
        "Paolo",
        "Reyes",
        "accounting_manager",
        "accounting",
        "MNL",
        Some("manager_accounting@wizeworkspace.local"),
    );
    add_staff(
        &mut out,
        "Elena",
        "Santos",
        "documentation_manager",
        "documentation",
        "MNL",
        Some("manager_documentation@wizeworkspace.local"),
    );

    for (first, last, email) in [
        ("Maya", "Cruz", "marketing_1@wizeworkspace.local"),
        ("Ada", "Lim", "marketing_2@wizeworkspace.local"),
        ("Nico", "Mercado", "marketing_3@wizeworkspace.local"),
    ] {
        add_staff(
            &mut out,
            first,
            last,
            "marketing_officer",
            "marketing",
            "MNL",
            Some(email),
        );
    }
    for (first, last, email) in [
        ("Luis", "Tan", "sales_1@wizeworkspace.local"),
        ("Rita", "Cruz", "sales_2@wizeworkspace.local"),
        ("Dante", "Flores", "sales_3@wizeworkspace.local"),
    ] {
        add_staff(
            &mut out,
            first,
            last,
            "case_officer",
            "sales",
            "MNL",
            Some(email),
        );
    }
    for (first, last, email) in [
        ("Mia", "Garcia", "accounting_1@wizeworkspace.local"),
        ("Cora", "Tan", "accounting_2@wizeworkspace.local"),
        ("Emilio", "Reyes", "accounting_3@wizeworkspace.local"),
    ] {
        add_staff(
            &mut out,
            first,
            last,
            "accountant",
            "accounting",
            "MNL",
            Some(email),
        );
    }
    for (first, last, email) in [
        ("Leo", "Flores", "documentation_1@wizeworkspace.local"),
        ("Yana", "Bautista", "documentation_2@wizeworkspace.local"),
        ("Lila", "Aquino", "documentation_3@wizeworkspace.local"),
    ] {
        add_staff(
            &mut out,
            first,
            last,
            "documentation_officer",
            "documentation",
            "MNL",
            Some(email),
        );
    }

    assert_eq!(
        out.len(),
        19,
        "staff roster must contain exactly 19 accounts"
    );
    let mut emails: Vec<_> = out.iter().map(|s| s.email.clone()).collect();
    emails.sort();
    let total = emails.len();
    emails.dedup();
    assert_eq!(emails.len(), total, "staff emails must be unique");
    assert_eq!(out.iter().filter(|s| s.role == "admin").count(), 3);
    assert_eq!(
        out.iter().filter(|s| s.role.ends_with("_manager")).count(),
        4
    );
    assert_eq!(
        out.iter()
            .filter(|s| matches!(
                s.role,
                "marketing_officer" | "case_officer" | "accountant" | "documentation_officer"
            ))
            .count(),
        12
    );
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
    step(conn, "events", EVENTS).await
}

async fn seed_people(conn: &mut PgConnection, hash: &str) -> Result<(), Box<dyn Error>> {
    let firsts: Vec<String> = FIRST_NAMES.iter().map(|name| (*name).to_string()).collect();
    let lasts: Vec<String> = LAST_NAMES.iter().map(|name| (*name).to_string()).collect();
    let started = Instant::now();
    sqlx::query(LEADS)
        .bind(&firsts)
        .bind(&lasts)
        .execute(&mut *conn)
        .await
        .map_err(|e| format!("leads: {e}"))?;
    println!("  leads ({:.1}s)", started.elapsed().as_secs_f64());
    step(conn, "clients", CLIENTS).await?;
    step(conn, "converted leads", LINK_LEADS).await?;
    let started = Instant::now();
    sqlx::query(
        "INSERT INTO portal_users (client_id, email, password_hash, preferred_language, status)
         SELECT id, email, $1, preferred_language, 'active' FROM clients",
    )
    .bind(hash)
    .execute(&mut *conn)
    .await
    .map_err(|e| format!("portal users: {e}"))?;
    println!("  portal users ({:.1}s)", started.elapsed().as_secs_f64());
    Ok(())
}

async fn seed_client_activity(conn: &mut PgConnection) -> Result<(), Box<dyn Error>> {
    step(conn, "applicants", APPLICANTS).await?;
    step(conn, "client notes and engagements", NOTES_AND_ENGAGEMENTS).await?;
    step(
        conn,
        "stage history and assignments",
        HISTORY_AND_ASSIGNMENTS,
    )
    .await?;
    step(conn, "endorsements", ENDORSEMENTS).await?;
    step(conn, "documents", DOCUMENTS).await?;
    step(conn, "channel consents", CONSENTS).await
}

async fn seed_leads_activity(conn: &mut PgConnection) -> Result<(), Box<dyn Error>> {
    step(conn, "lead comments and assignments", LEAD_FOLLOWUP).await?;
    step(conn, "lead engagements", LEAD_ENGAGEMENTS).await?;
    step(conn, "event registrations", REGISTRATIONS).await?;
    step(conn, "lead schedules", SCHEDULES).await?;
    step(conn, "staff absences", STAFF_ABSENCES).await
}

async fn seed_proposals(conn: &mut PgConnection) -> Result<(), Box<dyn Error>> {
    step(conn, "proposal templates", PROPOSAL_TEMPLATES).await?;
    step(conn, "proposals", PROPOSALS).await?;
    step(conn, "lead proposal (sales pipeline)", LEAD_PROPOSALS).await?;
    step(conn, "proposal versions", PROPOSAL_VERSIONS).await?;
    step(conn, "proposal current version", PROPOSAL_CURRENT).await?;
    step(conn, "proposal items and milestones", PROPOSAL_LINES).await?;
    step(
        conn,
        "proposal approvals, events, comments",
        PROPOSAL_ACTIVITY,
    )
    .await?;
    step(conn, "contracts and signatures", CONTRACTS).await?;
    step(conn, "contract documents", CONTRACT_DOCUMENTS).await
}

/// Seeds invoices and payments month by month, from 1 Jan of `SEED_YEAR` up to today
/// (Asia/Manila). Returns the last month that was seeded.
async fn seed_finance(conn: &mut PgConnection) -> Result<i32, Box<dyn Error>> {
    let (year, now_month): (i32, i32) = sqlx::query_as(TODAY)
        .fetch_one(&mut *conn)
        .await
        .map_err(|e| format!("today: {e}"))?;
    let through = if year == SEED_YEAR {
        now_month
    } else if year > SEED_YEAR {
        12
    } else {
        return Err(format!("system clock year {year} is before the seed year {SEED_YEAR}").into());
    };

    for month in 1..=through {
        let started = Instant::now();
        let result = sqlx::query(FINANCE)
            .bind(month)
            .bind(ADDON_PCT)
            .execute(&mut *conn)
            .await
            .map_err(|e| format!("payments {SEED_YEAR}-{month:02}: {e}"))?;
        let rows = result.rows_affected();
        // The current month can legitimately be empty on its first morning.
        if rows == 0 && month < through {
            return Err(format!("payments {SEED_YEAR}-{month:02} inserted no rows").into());
        }
        println!(
            "  payments {SEED_YEAR}-{month:02}: {rows} ({:.1}s)",
            started.elapsed().as_secs_f64()
        );
    }
    step(conn, "refunds", REFUNDS).await?;
    step(conn, "stripe webhooks", STRIPE).await?;
    Ok(through)
}

async fn seed_messaging(conn: &mut PgConnection) -> Result<(), Box<dyn Error>> {
    step(conn, "message templates", TEMPLATES).await?;
    step(conn, "conversations", CONVERSATIONS).await?;
    step(conn, "messages", MESSAGES).await
}

async fn seed_work(conn: &mut PgConnection) -> Result<(), Box<dyn Error>> {
    step(conn, "tasks and calendar", TASKS_AND_CALENDAR).await?;
    step(conn, "notifications", NOTIFICATIONS).await
}

async fn seed_platform(conn: &mut PgConnection) -> Result<(), Box<dyn Error>> {
    step(conn, "jobs", JOBS).await?;
    step(conn, "audit logs", AUDIT).await?;
    step(conn, "error reports and metrics", ERRORS_AND_METRICS).await?;
    step(conn, "sessions and mfa", SESSIONS).await?;
    step(conn, "archive records", ARCHIVE).await
}

async fn verify(conn: &mut PgConnection, through: i32) -> Result<(), Box<dyn Error>> {
    let counts = sqlx::query_as::<_, Counts>(COUNTS)
        .fetch_one(&mut *conn)
        .await
        .map_err(|e| format!("count query: {e}"))?;
    println!(
        "admins={} managers={} officers={} staff={} leads={} clients={} portal_users={} invoices={} payments={} months_with_payments={}/{}",
        counts.admins,
        counts.managers,
        counts.officers,
        counts.staff,
        counts.leads,
        counts.clients,
        counts.portals,
        counts.invoices,
        counts.payments,
        counts.months,
        through
    );
    if counts.admins != 3
        || counts.managers != 4
        || counts.officers != 12
        || counts.staff != 19
        || counts.leads != 1_000_000
        || counts.clients != 500
        || counts.portals != 500
        || counts.invoices == 0
        || counts.payments == 0
        // every month must have payments (the current month may still be empty early on)
        || counts.months < i64::from(through) - 1
    {
        return Err("seed counts are outside the expected ranges (expected 3 admins, 4 managers, 12 officers, 19 staff, 1,000,000 leads, and 500 clients)".into());
    }
    step(conn, "verify tables", VERIFY).await
}

const FIRST_NAMES: &[&str] = &[
    "Juan", "Maria", "Jose", "Ana", "Pedro", "Rosa", "Carlo", "Liza", "Miguel", "Sofia", "Andre",
    "Hanna", "Luis", "Pia", "Enzo", "Lara", "Hugo", "Maya", "Felix", "Rhea", "Ivan", "Tess", "Gio",
    "Nia", "Allan", "Grace", "Victor", "Edith", "Hector", "Winnie", "Raul", "Celia", "Simon",
    "Irene", "Benito", "Aya",
];

const LAST_NAMES: &[&str] = &[
    "Reyes",
    "Garcia",
    "Cruz",
    "Santos",
    "Flores",
    "Torres",
    "Castillo",
    "Gomez",
    "Salazar",
    "Fernandez",
    "Domingo",
    "Aguilar",
    "Pineda",
    "Santiago",
    "Velasco",
    "Mariano",
    "Quinto",
    "Ocampo",
    "Bautista",
    "Mendoza",
    "Gutierrez",
    "Ramos",
    "Lim",
    "Aquino",
    "Navarro",
    "Villanueva",
    "Mercado",
    "Pascual",
    "DelaRosa",
    "Villamor",
    "Castro",
    "Delos",
    "Magno",
    "Soriano",
    "Tan",
    "Uy",
];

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

const EVENTS: &str = r#"
INSERT INTO events (branch_id, name, venue, starts_at, ends_at, capacity, created_by)
SELECT b.id,
       'Education fair ' || b.code || ' ' || m.month,
       b.name || ' office',
       make_timestamptz(2026, m.month, 15, 1, 0, 0, 'UTC'),
       make_timestamptz(2026, m.month, 15, 6, 0, 0, 'UTC'),
       200,
       (SELECT id FROM staff_users WHERE email = 'admin_1@wizeworkspace.local')
FROM branches b
CROSS JOIN (VALUES (2), (5), (8), (11)) AS m(month)
"#;

const LEADS: &str = r#"
INSERT INTO leads (
  branch_id, lead_no, first_name, last_name, email, phone,
  nationality_country_id, residence_country_id, preferred_language, timezone,
  source_id, stage_id, status, is_fsw, rank_score, assigned_to, created_by, created_at
)
SELECT
  officer.branch_id,
  'LD-2026-' || lpad(n::text, 7, '0'),
  $1[((n - 1) % array_length($1, 1)) + 1],
  $2[(((n - 1) / array_length($1, 1)) % array_length($2, 1)) + 1],
  'lead_' || lpad(n::text, 7, '0') || '@leads.wizeworkspace.local',
  '+639' || lpad((170000000 + n)::text, 9, '0'),
  CASE WHEN n % 5 = 0 THEN dest.id ELSE ph.id END,
  ph.id,
  CASE WHEN n % 4 = 0 THEN 'fil' ELSE 'en' END,
  'Asia/Manila',
  src.id,
  st.id,
  CASE
    WHEN n <= 500 THEN 'converted'
    WHEN n % 100 < 45 THEN 'new'
    WHEN n % 100 < 75 THEN 'contacted'
    WHEN n % 100 < 95 THEN 'qualified'
    ELSE 'lost'
  END,
  n % 7 = 0,
  (n % 100)::int,
  officer.id,
  creator.id,
  timestamptz '2025-01-01 00:00+00' + ((n % 700) || ' days')::interval
FROM generate_series(1, 1000000) AS gs(n)
JOIN countries ph ON ph.iso2 = 'PH'
JOIN LATERAL (
  SELECT id FROM countries WHERE is_destination ORDER BY iso2
  OFFSET (n % (SELECT count(*)::int FROM countries WHERE is_destination))
  LIMIT 1
) dest ON TRUE
JOIN LATERAL (
  SELECT id FROM lead_sources ORDER BY code
  OFFSET (n % (SELECT count(*)::int FROM lead_sources))
  LIMIT 1
) src ON TRUE
JOIN LATERAL (
  SELECT id FROM stages
  WHERE scope = 'lead'
    AND code = CASE
      WHEN n <= 500 THEN 'converted'
      WHEN n % 100 < 45 THEN 'new'
      WHEN n % 100 < 75 THEN 'contacted'
      WHEN n % 100 < 95 THEN 'qualified'
      ELSE 'lost'
    END
  LIMIT 1
) st ON TRUE
JOIN LATERAL (
  SELECT s.id, a.branch_id
  FROM staff_users s
  JOIN staff_assignments a ON a.staff_id = s.id AND a.is_primary
  JOIN roles r ON r.id = a.role_id
  WHERE r.code = 'case_officer'
  ORDER BY s.email
  OFFSET ((n - 1) % 3)
  LIMIT 1
) officer ON TRUE
JOIN LATERAL (
  SELECT s.id
  FROM staff_users s
  JOIN staff_assignments a ON a.staff_id = s.id AND a.is_primary
  JOIN roles r ON r.id = a.role_id
  WHERE r.code = 'marketing_officer'
  ORDER BY s.email
  OFFSET ((n - 1) % 3)
  LIMIT 1
) creator ON TRUE
"#;

const CLIENTS: &str = r#"
INSERT INTO clients (
  branch_id, client_no, lead_id, first_name, last_name, email, phone,
  date_of_birth, nationality_country_id, residence_country_id, destination_country_id,
  preferred_language, timezone, stage_id, status, case_officer_id, created_by, created_at
)
SELECT
  l.branch_id,
  'CL-2026-' || lpad(n::text, 5, '0'),
  l.id,
  l.first_name,
  l.last_name,
  'user_' || lpad(n::text, 3, '0') || '@wizeworkspace.local',
  l.phone,
  DATE '1984-03-15' + (n * 17),
  l.nationality_country_id,
  l.residence_country_id,
  dest.id,
  l.preferred_language,
  l.timezone,
  st.id,
  CASE
    WHEN n % 20 = 0 THEN 'on_hold'
    WHEN n % 20 = 1 THEN 'completed'
    WHEN n % 20 = 2 THEN 'closed'
    ELSE 'active'
  END,
  l.assigned_to,
  l.created_by,
  l.created_at + INTERVAL '3 days'
FROM generate_series(1, 500) AS gs(n)
JOIN leads l ON l.lead_no = 'LD-2026-' || lpad(n::text, 7, '0')
JOIN LATERAL (
  SELECT id FROM countries WHERE is_destination ORDER BY iso2
  OFFSET (n % (SELECT count(*)::int FROM countries WHERE is_destination))
  LIMIT 1
) dest ON TRUE
JOIN stages st ON st.scope = 'client' AND st.code = (
  CASE
    WHEN n % 20 = 0 THEN 'intake'
    WHEN n % 20 IN (1, 2) THEN 'completed'
    WHEN n % 2 = 0 THEN 'application'
    ELSE 'document_collection'
  END
)
"#;

const LINK_LEADS: &str = r#"
UPDATE leads l
SET converted_client_id = c.id
FROM clients c
WHERE c.lead_id = l.id
"#;

const APPLICANTS: &str = r#"
INSERT INTO client_applicants (client_id, relationship, first_name, last_name, date_of_birth, nationality_country_id)
SELECT id, 'principal', first_name, last_name, date_of_birth, nationality_country_id FROM clients;
INSERT INTO client_applicants (client_id, relationship, first_name, last_name, date_of_birth, nationality_country_id)
SELECT id, 'spouse', 'Alex', last_name, date_of_birth + 400, nationality_country_id
FROM clients
WHERE (substring(client_no FROM '([0-9]+)$'))::int % 2 = 0;
INSERT INTO client_applicants (client_id, relationship, first_name, last_name, date_of_birth, nationality_country_id)
SELECT id,
       CASE (substring(client_no FROM '([0-9]+)$'))::int % 3
         WHEN 0 THEN 'child' WHEN 1 THEN 'parent' ELSE 'other' END,
       'Jamie', last_name, date_of_birth + 2000, nationality_country_id
FROM clients
WHERE (substring(client_no FROM '([0-9]+)$'))::int % 10 IN (0, 1, 2)
"#;

const NOTES_AND_ENGAGEMENTS: &str = r#"
INSERT INTO client_notes (client_id, department_id, author_id, body)
SELECT c.id, d.id, c.case_officer_id, 'Intake call completed.'
FROM clients c JOIN departments d ON d.code = 'sales'
UNION ALL
SELECT c.id, d.id, c.case_officer_id, 'Documents requested from the client.'
FROM clients c JOIN departments d ON d.code = 'documentation';
INSERT INTO client_engagements (client_id, staff_id, kind, summary, occurred_at)
SELECT id, case_officer_id, 'call', 'Discussed destination options.', timestamptz '2026-02-01 02:00+00' FROM clients
UNION ALL
SELECT id, case_officer_id, 'email', 'Sent the document checklist.', timestamptz '2026-02-03 02:00+00' FROM clients
UNION ALL
SELECT id, case_officer_id,
       (ARRAY['meeting','chat','visit','other'])[1 + (((substring(client_no FROM '([0-9]+)$'))::int / 6) % 4)],
       'Follow-up on the application.',
       timestamptz '2026-04-01 02:00+00'
FROM clients
WHERE (substring(client_no FROM '([0-9]+)$'))::int % 6 = 0
"#;

const HISTORY_AND_ASSIGNMENTS: &str = r#"
INSERT INTO client_stage_history (client_id, stage_id, changed_by, notes, changed_at)
SELECT c.id, s.id, c.case_officer_id, 'Opened the file.', timestamptz '2026-01-20 02:00+00'
FROM clients c JOIN stages s ON s.scope = 'client' AND s.code = 'intake'
UNION ALL
SELECT c.id, c.stage_id, c.case_officer_id, 'Moved to the current stage.', timestamptz '2026-03-01 02:00+00'
FROM clients c WHERE c.stage_id IS NOT NULL;
INSERT INTO client_assignments (client_id, staff_id, department_id, assignment_role, assigned_by, assigned_at)
SELECT c.id, c.case_officer_id, d.id, 'case_officer', admin.id, timestamptz '2026-01-20 02:00+00'
FROM clients c
JOIN departments d ON d.code = 'sales'
JOIN staff_users admin ON admin.email = 'admin_1@wizeworkspace.local';
INSERT INTO client_assignments (client_id, staff_id, department_id, assignment_role, assigned_by, assigned_at)
SELECT c.id, doc.id, d.id, 'processing', admin.id, timestamptz '2026-02-01 02:00+00'
FROM clients c
JOIN departments d ON d.code = 'documentation'
JOIN staff_users admin ON admin.email = 'admin_1@wizeworkspace.local'
JOIN LATERAL (
  SELECT s.id
  FROM staff_assignments a
  JOIN staff_users s ON s.id = a.staff_id
  JOIN roles r ON r.id = a.role_id AND r.code = 'documentation_officer'
  WHERE a.branch_id = c.branch_id AND a.is_primary
  ORDER BY s.email
  OFFSET ((substring(c.client_no FROM '([0-9]+)$'))::int % 2)
  LIMIT 1
) doc ON TRUE
WHERE (substring(c.client_no FROM '([0-9]+)$'))::int % 3 = 0
"#;

const ENDORSEMENTS: &str = r#"
INSERT INTO client_endorsements (
  client_id, from_department_id, to_department_id, endorsed_by, status, note,
  endorsed_at, resolved_by, resolved_at
)
SELECT
  c.id, sales.id, docs.id, owner.id,
  CASE
    WHEN (substring(c.client_no FROM '([0-9]+)$'))::int % 15 = 0 THEN 'pending'
    WHEN (substring(c.client_no FROM '([0-9]+)$'))::int % 15 = 5 THEN 'returned'
    ELSE 'accepted'
  END,
  'Handing the file to documentation.',
  timestamptz '2026-02-10 02:00+00',
  CASE
    WHEN (substring(c.client_no FROM '([0-9]+)$'))::int % 15 = 0 THEN NULL
    ELSE officer.id
  END,
  CASE
    WHEN (substring(c.client_no FROM '([0-9]+)$'))::int % 15 = 0 THEN NULL
    ELSE timestamptz '2026-02-12 02:00+00'
  END
FROM clients c
JOIN departments sales ON sales.code = 'sales'
JOIN departments docs ON docs.code = 'documentation'
JOIN LATERAL (
  SELECT s.id
  FROM staff_assignments a
  JOIN staff_users s ON s.id = a.staff_id
  JOIN roles r ON r.id = a.role_id AND r.code = 'sales_manager'
  WHERE a.branch_id = c.branch_id AND a.is_primary
  ORDER BY s.email LIMIT 1
) owner ON TRUE
JOIN LATERAL (
  SELECT s.id
  FROM staff_assignments a
  JOIN staff_users s ON s.id = a.staff_id
  JOIN roles r ON r.id = a.role_id AND r.code = 'documentation_officer'
  WHERE a.branch_id = c.branch_id AND a.is_primary
  ORDER BY s.email LIMIT 1
) officer ON TRUE
WHERE (substring(c.client_no FROM '([0-9]+)$'))::int % 5 = 0
"#;

const DOCUMENTS: &str = r#"
INSERT INTO client_documents (
  client_id, applicant_id, document_type_id, file_name, storage_key, mime_type,
  size_bytes, checksum_sha256, status, expires_on, uploader_type, uploader_id
)
SELECT
  c.id, a.id, dt.id, 'passport.pdf',
  'clients/' || c.client_no || '/passport.pdf',
  'application/pdf', 240000,
  md5('clients/' || c.client_no || '/passport.pdf') || md5(c.client_no || 'passport'),
  'stored', DATE '2030-01-01', 'staff', c.case_officer_id
FROM clients c
JOIN client_applicants a ON a.client_id = c.id AND a.relationship = 'principal'
JOIN document_types dt ON dt.code = 'passport';
INSERT INTO client_documents (
  client_id, document_type_id, file_name, storage_key, mime_type,
  size_bytes, checksum_sha256, status, uploader_type, uploader_id
)
SELECT
  c.id, dt.id, 'transcript.pdf',
  'clients/' || c.client_no || '/transcript.pdf',
  'application/pdf', 180000,
  md5('clients/' || c.client_no || '/transcript.pdf') || md5(c.client_no || 'transcript'),
  CASE
    WHEN (substring(c.client_no FROM '([0-9]+)$'))::int % 25 = 0 THEN 'uploading'
    WHEN (substring(c.client_no FROM '([0-9]+)$'))::int % 25 = 1 THEN 'failed'
    ELSE 'stored'
  END,
  CASE WHEN (substring(c.client_no FROM '([0-9]+)$'))::int % 5 = 0 THEN 'portal' ELSE 'staff' END,
  CASE
    WHEN (substring(c.client_no FROM '([0-9]+)$'))::int % 5 = 0 THEN pu.id
    ELSE c.case_officer_id
  END
FROM clients c
JOIN document_types dt ON dt.code = 'transcript'
JOIN portal_users pu ON pu.client_id = c.id
"#;

const CONSENTS: &str = r#"
INSERT INTO channel_consents (subject_type, subject_id, channel, status, source)
SELECT 'client', id, 'email', 'opted_in', 'intake form' FROM clients
UNION ALL
SELECT 'client', id, 'sms', 'opted_in', 'intake form' FROM clients
UNION ALL
SELECT 'client', id, 'whatsapp',
       CASE WHEN (substring(client_no FROM '([0-9]+)$'))::int % 4 = 0 THEN 'opted_out' ELSE 'opted_in' END,
       'intake form'
FROM clients
UNION ALL
SELECT 'lead', id, 'email', 'opted_in', 'event form'
FROM leads WHERE status <> 'converted'
"#;

const LEAD_FOLLOWUP: &str = r#"
INSERT INTO lead_comments (lead_id, author_id, body, created_at)
SELECT id, assigned_to, 'First contact logged.', created_at
FROM leads WHERE assigned_to IS NOT NULL
  AND lead_no <= 'LD-2026-0005000';
INSERT INTO lead_assignments (lead_id, to_staff_id, reason, assigned_by, assigned_at)
SELECT id, assigned_to, 'Initial assignment', assigned_to, created_at
FROM leads
WHERE assigned_to IS NOT NULL
  AND lead_no <= 'LD-2026-0005000'
"#;

const LEAD_ENGAGEMENTS: &str = r#"
INSERT INTO lead_engagements (lead_id, staff_id, kind, summary, occurred_at)
SELECT id, assigned_to,
       (ARRAY['call','meeting','email','chat','visit','other'])[1 + ((substring(lead_no FROM '([0-9]+)$'))::int % 6)],
       'Follow-up with the lead.',
       created_at + INTERVAL '1 day'
FROM leads
WHERE assigned_to IS NOT NULL
  AND lead_no <= 'LD-2026-0005000'
"#;

const STAFF_ABSENCES: &str = r#"
INSERT INTO staff_absences (staff_id, absent_on, created_by)
SELECT s.id,
       DATE '2026-11-02' + (row_number() OVER (ORDER BY s.id))::int,
       (SELECT id FROM staff_users ORDER BY email LIMIT 1)
FROM staff_users s
ORDER BY s.id
LIMIT 5
ON CONFLICT (staff_id, absent_on) DO NOTHING
"#;

const REGISTRATIONS: &str = r#"
INSERT INTO lead_event_registrations (lead_id, event_id, registered_at, attended)
SELECT l.id, e.id, e.starts_at - INTERVAL '14 days',
       (substring(l.lead_no FROM '([0-9]+)$'))::int % 2 = 0
FROM leads l
JOIN events e ON e.branch_id = l.branch_id
WHERE (substring(l.lead_no FROM '([0-9]+)$'))::int <= 5000
  AND (substring(l.lead_no FROM '([0-9]+)$'))::int % 3 = 0
"#;

const SCHEDULES: &str = r#"
INSERT INTO lead_schedules (lead_id, staff_id, starts_at, ends_at, location, status, notes)
SELECT lead_id, staff_id,
       timestamptz '2026-11-02 01:00:00+00' + (slot * INTERVAL '2 hours'),
       timestamptz '2026-11-02 01:00:00+00' + (slot * INTERVAL '2 hours') + INTERVAL '1 hour',
       'Branch office', 'scheduled', 'Initial consultation'
FROM (
  SELECT id AS lead_id, assigned_to AS staff_id,
         row_number() OVER (PARTITION BY assigned_to ORDER BY lead_no) AS slot
  FROM leads
  WHERE status <> 'converted'
    AND assigned_to IS NOT NULL
    AND lead_no <= 'LD-2026-0005000'
) open_leads
"#;

const PROPOSAL_TEMPLATES: &str = r#"
INSERT INTO proposal_templates (name, category, content, version_no, created_by)
SELECT 'Student pathway', 'education', '{"sections":[{"title":"Scope of work"}]}'::jsonb, 1, id
FROM staff_users WHERE email = 'admin_1@wizeworkspace.local'
UNION ALL
SELECT 'FSW pathway', 'migration', '{"sections":[{"title":"FSW filing"}]}'::jsonb, 1, id
FROM staff_users WHERE email = 'admin_1@wizeworkspace.local'
"#;

const PROPOSALS: &str = r#"
INSERT INTO proposals (
  proposal_no, client_id, branch_id, template_id, owner_id, status,
  currency, total_minor, valid_until, sent_at, accepted_at
)
SELECT
  'PR-2026-' || lpad(row_number() OVER (ORDER BY c.client_no)::text, 5, '0'),
  c.id, c.branch_id, t.id, owner.id, 'accepted', 'PHP', 5000000,
  DATE '2026-12-31',
  timestamptz '2026-01-10 02:00+00',
  timestamptz '2026-01-12 02:00+00'
FROM clients c
JOIN LATERAL (
  SELECT s.id
  FROM staff_assignments a
  JOIN staff_users s ON s.id = a.staff_id
  JOIN roles r ON r.id = a.role_id AND r.code = 'sales_manager'
  WHERE a.branch_id = c.branch_id AND a.is_primary
  ORDER BY s.email LIMIT 1
) owner ON TRUE
JOIN proposal_templates t ON t.name = CASE
  WHEN (substring(c.client_no FROM '([0-9]+)$'))::int % 2 = 0 THEN 'Student pathway'
  ELSE 'FSW pathway' END
"#;

// Lead proposals for the sales pipeline (Open Pipeline, Pipeline by Stage, Open Pipeline by Product).
// 18 proposals per month, January up to the current month (Asia/Manila). Each one belongs to a real
// open lead (contacted/qualified, never converted) and uses that lead's branch and the branch sales manager as owner, a proposal template, and catalog packages/services. Per month: 6 to 12 stay open (at least one in each of
// draft, pending_approval, approved, sent, viewed, negotiation; more in later months), the rest are
// rejected or expired (recent ones whose 30-day validity has not passed yet are rejected).
// client_id stays NULL, so contracts, invoices and payments (joined on client_id) are not affected.
const LEAD_PROPOSALS: &str = r#"
WITH clock AS (
  SELECT (now() AT TIME ZONE 'Asia/Manila')::date AS today,
         EXTRACT(MONTH FROM now() AT TIME ZONE 'Asia/Manila')::int AS cur_month
),
slots AS (
  SELECT m.m, k.k, row_number() OVER (ORDER BY m.m, k.k) AS seq
  FROM clock c
  CROSS JOIN generate_series(1, c.cur_month) AS m(m)
  CROSS JOIN generate_series(0, 17) AS k(k)
),
days AS (
  SELECT s.*,
         c.today,
         -- varies the package mix and deal count from month to month
         s.m * 5 + s.k * 7 AS h,
         make_date(2026, s.m, 1)
           + CASE WHEN s.m = c.cur_month
                  THEN (s.k * (EXTRACT(DAY FROM c.today)::int - 1)) / 18
                  ELSE (s.k * EXTRACT(DAY FROM (make_date(2026, s.m, 1) + INTERVAL '1 month' - INTERVAL '1 day'))::int) / 18
             END AS day
  FROM slots s CROSS JOIN clock c
),
picked AS (
  SELECT d.*, l.id AS lead_id, l.branch_id, l.assigned_to
  FROM days d
  -- deterministic open lead: n > 500 is never converted, and n % 100 in 45..94 is contacted/qualified
  JOIN leads l ON l.lead_no = 'LD-2026-' || lpad((700 * (100 + d.seq) + 45 + (d.seq * 7) % 50)::text, 7, '0')
  WHERE l.status IN ('qualified', 'contacted')
    AND l.converted_client_id IS NULL
),
plan AS (
  SELECT p.seq, p.m, p.day, p.h, p.lead_id, p.branch_id,
         -- k 0..5: one proposal in each open status; k 6..11: extra open proposals, more in later months;
         -- the rest are rejected, or expired once their 30-day validity has passed
         CASE WHEN p.k < 6 OR (p.k < 12 AND p.k - 6 < (p.m * 5) % 7)
                THEN (ARRAY['draft','pending_approval','approved','sent','viewed','negotiation'])[1 + p.k % 6]
              WHEN p.k < 15 OR p.day + 30 >= p.today THEN 'rejected'
              ELSE 'expired' END AS status,
         LEAST(
           (p.day::timestamp + TIME '09:00' + ((p.seq * 37) % 480) * INTERVAL '1 minute') AT TIME ZONE 'Asia/Manila',
           now() - INTERVAL '1 hour'
         ) AS created_ts,
         COALESCE(mgr.id, p.assigned_to) AS owner_id,
         t.id AS template_id,
         pk.price_minor + CASE WHEN (p.h / 2) % 3 <> 0 THEN sv.default_price_minor ELSE 0 END AS total_minor
  FROM picked p
  JOIN proposal_templates t
    ON t.name = CASE WHEN p.seq % 3 = 1 THEN 'FSW pathway' ELSE 'Student pathway' END
  JOIN packages pk
    ON pk.code = (ARRAY['student_pathway','fsw_pathway','family_sponsorship'])[1 + p.h % 3]
  JOIN LATERAL (
    SELECT s.default_price_minor FROM services s
    ORDER BY s.code
    OFFSET ((p.h / 3) % (SELECT count(*)::int FROM services))
    LIMIT 1
  ) sv ON TRUE
  LEFT JOIN LATERAL (
    SELECT s.id
    FROM staff_assignments a
    JOIN staff_users s ON s.id = a.staff_id
    JOIN roles r ON r.id = a.role_id AND r.code = 'sales_manager'
    WHERE a.branch_id = p.branch_id AND a.is_primary
    ORDER BY s.email LIMIT 1
  ) mgr ON TRUE
)
INSERT INTO proposals (
  proposal_no, lead_id, client_id, branch_id, template_id, owner_id, status,
  currency, total_minor, valid_until, sent_at, created_at, updated_at
)
SELECT
  'PR-2026-' || lpad((500 + seq)::text, 5, '0'),
  lead_id, NULL, branch_id, template_id, owner_id, status,
  'PHP', total_minor,
  day + 30,
  CASE WHEN status IN ('sent','viewed','negotiation','expired')
         OR (status = 'rejected' AND seq % 2 = 0)
       THEN LEAST(created_ts + INTERVAL '1 day', now()) END,
  created_ts, created_ts
FROM plan
"#;

const PROPOSAL_VERSIONS: &str = r#"
INSERT INTO proposal_versions (
  proposal_id, version_no, content, subtotal_minor, discount_minor, tax_minor,
  total_minor, currency, is_locked, created_by, created_at
)
SELECT id, 1,
       CASE WHEN client_id IS NOT NULL THEN '{"title":"Accepted pathway"}'::jsonb
            ELSE '{"title":"Pathway proposal"}'::jsonb END,
       total_minor, 0, 0, total_minor, currency,
       status NOT IN ('draft','pending_approval'), owner_id, created_at
FROM proposals
"#;

const PROPOSAL_CURRENT: &str = r#"
UPDATE proposals p
SET current_version_id = v.id
FROM proposal_versions v
WHERE v.proposal_id = p.id AND v.version_no = 1
"#;

const PROPOSAL_LINES: &str = r#"
INSERT INTO proposal_items (
  version_id, kind, package_id, description, quantity, unit_price_minor, discount_minor, sort_order
)
SELECT v.id, 'package', p.id, p.name, 1, 4500000, 0, 0
FROM proposal_versions v
JOIN proposals pr ON pr.id = v.proposal_id AND pr.client_id IS NOT NULL
JOIN packages p ON p.code = 'student_pathway';
INSERT INTO proposal_items (
  version_id, kind, service_id, description, quantity, unit_price_minor, discount_minor, sort_order
)
SELECT v.id, 'service', s.id, s.name, 1, 500000, 0, 1
FROM proposal_versions v
JOIN proposals pr ON pr.id = v.proposal_id AND pr.client_id IS NOT NULL
JOIN services s ON s.code = 'initial_consultation';
INSERT INTO proposal_payment_milestones (version_id, label, amount_minor, due_on, sort_order)
SELECT v.id, 'Deposit', 2000000, DATE '2026-02-01', 0
FROM proposal_versions v JOIN proposals pr ON pr.id = v.proposal_id AND pr.client_id IS NOT NULL
UNION ALL
SELECT v.id, 'Balance', 3000000, DATE '2026-06-01', 1
FROM proposal_versions v JOIN proposals pr ON pr.id = v.proposal_id AND pr.client_id IS NOT NULL;
-- Lead proposals: package and optional add-on service chosen the same way as total_minor.
INSERT INTO proposal_items (
  version_id, kind, package_id, description, quantity, unit_price_minor, discount_minor, sort_order
)
SELECT v.id, 'package', pk.id, pk.name, 1, pk.price_minor, 0, 0
FROM proposal_versions v
JOIN proposals pr ON pr.id = v.proposal_id AND pr.lead_id IS NOT NULL
CROSS JOIN LATERAL (
  SELECT EXTRACT(MONTH FROM pr.created_at)::int * 5
       + (((substring(pr.proposal_no FROM '([0-9]+)$'))::int - 501) % 18) * 7 AS h
) h
JOIN packages pk
  ON pk.code = (ARRAY['student_pathway','fsw_pathway','family_sponsorship'])[1 + h.h % 3];
INSERT INTO proposal_items (
  version_id, kind, service_id, description, quantity, unit_price_minor, discount_minor, sort_order
)
SELECT v.id, 'service', sv.id, sv.name, 1, sv.default_price_minor, 0, 1
FROM proposal_versions v
JOIN proposals pr ON pr.id = v.proposal_id AND pr.lead_id IS NOT NULL
CROSS JOIN LATERAL (
  SELECT EXTRACT(MONTH FROM pr.created_at)::int * 5
       + (((substring(pr.proposal_no FROM '([0-9]+)$'))::int - 501) % 18) * 7 AS h
) h
JOIN LATERAL (
  SELECT s.id, s.name, s.default_price_minor FROM services s
  ORDER BY s.code
  OFFSET ((h.h / 3) % (SELECT count(*)::int FROM services))
  LIMIT 1
) sv ON TRUE
WHERE (h.h / 2) % 3 <> 0;
INSERT INTO proposal_payment_milestones (version_id, label, amount_minor, due_on, sort_order)
SELECT v.id, 'Deposit', v.total_minor * 4 / 10, (pr.created_at AT TIME ZONE 'Asia/Manila')::date + 14, 0
FROM proposal_versions v JOIN proposals pr ON pr.id = v.proposal_id AND pr.lead_id IS NOT NULL
UNION ALL
SELECT v.id, 'Balance', v.total_minor - v.total_minor * 4 / 10, (pr.created_at AT TIME ZONE 'Asia/Manila')::date + 60, 1
FROM proposal_versions v JOIN proposals pr ON pr.id = v.proposal_id AND pr.lead_id IS NOT NULL
"#;

const PROPOSAL_ACTIVITY: &str = r#"
INSERT INTO proposal_approvals (
  proposal_id, version_id, level_no, approver_id, status, comment, decided_at
)
SELECT id, current_version_id, 1, owner_id, 'approved', 'Approved for sending', accepted_at
FROM proposals WHERE current_version_id IS NOT NULL AND client_id IS NOT NULL;
INSERT INTO proposal_events (proposal_id, version_id, event_type, actor_type, actor_id, occurred_at)
SELECT id, current_version_id, 'sent', 'staff', owner_id, sent_at FROM proposals WHERE client_id IS NOT NULL
UNION ALL
SELECT p.id, p.current_version_id, 'accepted', 'portal', pu.id, p.accepted_at
FROM proposals p JOIN portal_users pu ON pu.client_id = p.client_id;
INSERT INTO proposal_comments (proposal_id, version_id, author_type, author_id, body)
SELECT id, current_version_id, 'staff', owner_id, 'Sent the accepted pathway proposal.'
FROM proposals WHERE client_id IS NOT NULL
UNION ALL
SELECT p.id, p.current_version_id, 'portal', pu.id, 'Please proceed with the pathway.'
FROM proposals p
JOIN portal_users pu ON pu.client_id = p.client_id
WHERE (substring(p.proposal_no FROM '([0-9]+)$'))::int <= 50;
-- Lead proposals: approval state follows the proposal status.
INSERT INTO proposal_approvals (
  proposal_id, version_id, level_no, approver_id, status, comment, decided_at, created_at
)
SELECT p.id, p.current_version_id, 1, COALESCE(mgr.id, p.owner_id),
       CASE p.status WHEN 'pending_approval' THEN 'pending'
                     WHEN 'draft' THEN 'revision_requested'
                     WHEN 'rejected' THEN 'rejected'
                     ELSE 'approved' END,
       CASE p.status WHEN 'pending_approval' THEN NULL
                     WHEN 'draft' THEN 'Please revise the pricing before approval'
                     WHEN 'rejected' THEN 'Discount too high'
                     ELSE 'Approved for sending' END,
       CASE WHEN p.status = 'pending_approval' THEN NULL
            ELSE LEAST(p.created_at + INTERVAL '12 hours', now()) END,
       p.created_at
FROM proposals p
LEFT JOIN LATERAL (
  SELECT s.id
  FROM staff_assignments a
  JOIN staff_users s ON s.id = a.staff_id
  JOIN roles r ON r.id = a.role_id AND r.code = 'sales_manager'
  WHERE a.branch_id = p.branch_id AND a.is_primary
  ORDER BY s.email LIMIT 1
) mgr ON TRUE
WHERE p.lead_id IS NOT NULL AND p.status <> 'draft';
INSERT INTO proposal_events (proposal_id, version_id, event_type, actor_type, actor_id, occurred_at)
SELECT id, current_version_id, 'created', 'staff', owner_id, created_at
FROM proposals WHERE lead_id IS NOT NULL
UNION ALL
SELECT id, current_version_id, 'sent', 'staff', owner_id, sent_at
FROM proposals WHERE lead_id IS NOT NULL AND sent_at IS NOT NULL
UNION ALL
SELECT id, current_version_id, status, 'staff', owner_id,
       LEAST(COALESCE(sent_at, created_at) + INTERVAL '3 days', now())
FROM proposals WHERE lead_id IS NOT NULL AND status IN ('viewed','negotiation','rejected','expired');
INSERT INTO proposal_comments (proposal_id, version_id, author_type, author_id, body, created_at)
SELECT id, current_version_id, 'staff', owner_id,
       CASE status WHEN 'negotiation' THEN 'Lead asked for a lower package price.'
                   WHEN 'rejected' THEN 'Lead chose another agency.'
                   WHEN 'expired' THEN 'No reply from the lead before the proposal expired.'
                   ELSE 'Pathway proposal prepared for the lead.' END,
       created_at
FROM proposals WHERE lead_id IS NOT NULL
"#;

const CONTRACTS: &str = r#"
INSERT INTO contracts (
  contract_no, client_id, proposal_id, kind, status, version_no, content,
  starts_on, expires_on, signed_at, created_by
)
SELECT
  'CT-2026-' || lpad(row_number() OVER (ORDER BY c.client_no)::text, 5, '0'),
  c.id, p.id,
  (ARRAY['moa_education','moa_generic','retainer','initial_consultation'])[
    1 + ((substring(c.client_no FROM '([0-9]+)$'))::int % 4)
  ],
  'signed', 1, '{"title":"Memorandum of agreement"}'::jsonb,
  DATE '2026-01-15', DATE '2027-01-15', timestamptz '2026-01-15 04:00+00', p.owner_id
FROM clients c
JOIN proposals p ON p.client_id = c.id AND p.status = 'accepted';
INSERT INTO contract_signatures (
  contract_id, signer_type, signer_id, signed_at, ip_address, user_agent, evidence_hash
)
SELECT k.id, 'staff', c.case_officer_id, k.signed_at, '127.0.0.1'::inet, 'seed',
       md5(k.contract_no || k.content::text)
FROM contracts k JOIN clients c ON c.id = k.client_id
UNION ALL
SELECT k.id, 'portal', pu.id, k.signed_at, '127.0.0.1'::inet, 'seed',
       md5(k.contract_no || k.content::text)
FROM contracts k JOIN portal_users pu ON pu.client_id = k.client_id
"#;

const CONTRACT_DOCUMENTS: &str = r#"
UPDATE contracts k
SET document_id = d.id
FROM client_documents d
JOIN document_types t ON t.id = d.document_type_id AND t.code = 'passport'
WHERE d.client_id = k.client_id
"#;

// Current year and month in the company's time zone. Decides how far the finance seed runs.
const TODAY: &str = r#"
SELECT EXTRACT(YEAR  FROM now() AT TIME ZONE 'Asia/Manila')::int4,
       EXTRACT(MONTH FROM now() AT TIME ZONE 'Asia/Manila')::int4
"#;

// Realistic billing for one month. $1 = month (1-12), $2 = add-on percentage.
//
// Charges per client:
//   seq 1  deposit (20,000 PHP) invoiced 15 Jan, due 1 Feb
//   seq 2  balance (30,000 PHP) invoiced 15 May, due 1 Jun
//   seq 3  add-on service, for $2 percent of clients each month, on a random day
//
// Payment scenario per invoice (r = 0..99, derived from a stable hash):
//   0-69   paid in full, usually within two weeks, sometimes late
//   70-84  paid in two instalments (60% then 40%)
//   85-89  failed Stripe attempt, then a successful retry two days later
//   90-94  never paid (overdue, stays `issued`)
//   95-97  paid, then partially refunded
//   98-99  paid, then fully refunded (invoice becomes `void`)
// Anything dated after now() is not created, so recent invoices are still open.
const FINANCE: &str = r#"
WITH bounds AS (
  SELECT make_date(2026, $1::int, 1) AS first_day,
         EXTRACT(DAY FROM (make_date(2026, $1::int, 1) + INTERVAL '1 month' - INTERVAL '1 day'))::int AS dim
),
roster AS (
  SELECT c.id AS client_id, c.case_officer_id, p.id AS proposal_id, k.id AS contract_id,
         row_number() OVER (ORDER BY c.client_no) AS client_n
  FROM clients c
  JOIN proposals p ON p.client_id = c.id
  JOIN contracts k ON k.client_id = c.id
),
slots AS (
  SELECT r.*, 1 AS seq FROM roster r WHERE $1::int = 1
  UNION ALL
  SELECT r.*, 2 FROM roster r WHERE $1::int = 5
  UNION ALL
  SELECT r.*, 3 FROM roster r
  WHERE ('x' || substr(md5(r.client_id::text || '|addon|' || $1::text), 1, 8))::bit(32)::bigint % 100 < $2::int
),
hashed AS (
  SELECT s.*,
         ('x' || substr(md5(s.client_id::text || '|' || s.seq::text || '|' || $1::text), 1, 8))::bit(32)::bigint AS h
  FROM slots s
),
charges AS (
  SELECT hd.*,
    CASE hd.seq WHEN 1 THEN 'Deposit for accepted proposal'
                WHEN 2 THEN 'Balance for accepted proposal'
                ELSE cat.descr END AS descr,
    CASE hd.seq WHEN 1 THEN 2000000::bigint
                WHEN 2 THEN 3000000::bigint
                ELSE cat.amount END AS amount,
    CASE hd.seq WHEN 1 THEN make_date(2026, 1, 15)
                WHEN 2 THEN make_date(2026, 5, 15)
                ELSE b.first_day + ((hd.h / 7) % b.dim)::int END AS issue_on
  FROM hashed hd
  CROSS JOIN bounds b
  LEFT JOIN (VALUES
    (0, 'Document processing',          1500000::bigint),
    (1, 'Visa filing',                  2500000::bigint),
    (2, 'Admission support',            2000000::bigint),
    (3, 'IELTS coaching',                800000::bigint),
    (4, 'Settlement briefing',           600000::bigint),
    (5, 'Embassy and courier fees',      350000::bigint),
    (6, 'Translation and notarization',  450000::bigint)
  ) AS cat(idx, descr, amount) ON hd.seq = 3 AND cat.idx = hd.h % 7
),
plan AS (
  SELECT c.*,
    ((c.h / 100) % 100)::int AS r,
    CASE c.seq WHEN 1 THEN make_date(2026, 2, 1)
               WHEN 2 THEN make_date(2026, 6, 1)
               ELSE c.issue_on + 14 END AS due_on,
    ((c.issue_on::timestamp + INTERVAL '9 hours' + ((c.h % 480) * INTERVAL '1 minute'))
       AT TIME ZONE 'Asia/Manila') AS issue_ts,
    'INV-' || to_char(c.issue_on, 'YYYYMM') || '-' || lpad(c.client_n::text, 4, '0') || '-' || c.seq::text AS invoice_no
  FROM charges c
),
timed AS (
  SELECT p.*,
    p.issue_ts
      + (((p.h / 10000) % 15)::int + CASE WHEN (p.h / 150000) % 6 = 0 THEN 15 ELSE 0 END) * INTERVAL '1 day'
      + INTERVAL '2 hours' AS pay1_ts
  FROM plan p
  WHERE p.issue_ts <= now()
),
final AS (
  SELECT t.*,
    CASE WHEN t.r BETWEEN 70 AND 84 THEN t.pay1_ts + (10 + t.h % 15)::int * INTERVAL '1 day'
         WHEN t.r BETWEEN 85 AND 89 THEN t.pay1_ts + INTERVAL '2 days'
         ELSE t.pay1_ts END AS done_ts
  FROM timed t
),
new_invoices AS (
  INSERT INTO invoices (
    invoice_no, client_id, proposal_id, contract_id, status, currency,
    total_minor, issued_on, due_on, created_by, created_at, updated_at
  )
  SELECT
    f.invoice_no, f.client_id, f.proposal_id, f.contract_id,
    CASE
      WHEN f.r BETWEEN 90 AND 94 THEN 'issued'
      WHEN f.done_ts <= now() THEN CASE WHEN f.r >= 98 THEN 'void' ELSE 'paid' END
      WHEN f.r BETWEEN 70 AND 84 AND f.pay1_ts <= now() THEN 'partially_paid'
      ELSE 'issued'
    END,
    'PHP', f.amount,
    (f.issue_ts AT TIME ZONE 'Asia/Manila')::date, f.due_on,
    f.case_officer_id, f.issue_ts, f.issue_ts
  FROM final f
  RETURNING id, invoice_no
),
new_items AS (
  INSERT INTO invoice_items (invoice_id, description, quantity, unit_price_minor, sort_order)
  SELECT ni.id, f.descr, 1, f.amount, 0
  FROM new_invoices ni JOIN final f ON f.invoice_no = ni.invoice_no
  RETURNING invoice_id
),
parts AS (
  SELECT f.invoice_no, f.client_id, f.proposal_id, f.case_officer_id, f.r, f.h,
         pt.part_no, pt.amount_minor, pt.paid_ts, pt.failed
  FROM final f
  CROSS JOIN LATERAL (VALUES
    (1, CASE WHEN f.r BETWEEN 70 AND 84 THEN f.amount * 6 / 10 ELSE f.amount END,
        f.pay1_ts, f.r BETWEEN 85 AND 89),
    (2, CASE WHEN f.r BETWEEN 70 AND 84 THEN f.amount - f.amount * 6 / 10 ELSE f.amount END,
        f.done_ts, FALSE)
  ) AS pt(part_no, amount_minor, paid_ts, failed)
  WHERE f.r NOT BETWEEN 90 AND 94
    AND (pt.part_no = 1 OR f.r BETWEEN 70 AND 89)
    AND pt.paid_ts <= now()
)
INSERT INTO payments (
  payment_no, client_id, invoice_id, proposal_id, method, status, currency,
  amount_minor, stripe_payment_intent_id, reference_no, received_at, recorded_by,
  created_at, updated_at
)
SELECT
  m.payment_no, p.client_id, ni.id, p.proposal_id, m.method,
  CASE WHEN p.failed THEN 'failed'
       WHEN p.r BETWEEN 95 AND 97 THEN 'partially_refunded'
       WHEN p.r >= 98 THEN 'refunded'
       ELSE 'succeeded' END,
  'PHP', p.amount_minor,
  CASE WHEN m.method = 'stripe' THEN 'pi_' || m.payment_no END,
  CASE WHEN m.method = 'bank_transfer' THEN 'REF-' || m.payment_no END,
  CASE WHEN p.failed THEN NULL ELSE p.paid_ts END,
  CASE WHEN m.method = 'stripe' THEN NULL ELSE p.case_officer_id END,
  p.paid_ts, p.paid_ts
FROM parts p
JOIN new_invoices ni ON ni.invoice_no = p.invoice_no
CROSS JOIN LATERAL (
  SELECT
    'PAY-' || substr(p.invoice_no, 5) || '-' || p.part_no::text AS payment_no,
    CASE WHEN p.r BETWEEN 85 AND 89 THEN 'stripe'
         ELSE (ARRAY['bank_transfer','stripe','e_wallet','cash','bank_transfer','other'])[1 + ((p.h / 17) % 6)::int]
    END AS method
) m
"#;

const REFUNDS: &str = r#"
INSERT INTO refunds (payment_id, amount_minor, reason, status, stripe_refund_id, created_by, created_at)
SELECT
  p.id,
  CASE WHEN p.status = 'refunded' THEN p.amount_minor ELSE p.amount_minor / 2 END,
  CASE WHEN p.status = 'refunded' THEN 'Full refund' ELSE 'Partial refund of service fee' END,
  CASE WHEN rf.created_at > now() - INTERVAL '3 days' THEN 'pending' ELSE 'succeeded' END,
  CASE WHEN p.method = 'stripe' THEN 're_' || p.payment_no ELSE NULL END,
  p.recorded_by,
  rf.created_at
FROM payments p
CROSS JOIN LATERAL (SELECT LEAST(now(), p.created_at + INTERVAL '4 days') AS created_at) rf
WHERE p.status IN ('refunded', 'partially_refunded')
"#;

const STRIPE: &str = r#"
INSERT INTO stripe_webhook_events (id, event_type, payload, received_at, processed_at)
SELECT
  'evt_' || payment_no,
  CASE WHEN status = 'failed' THEN 'payment_intent.payment_failed' ELSE 'payment_intent.succeeded' END,
  jsonb_build_object('payment_no', payment_no, 'amount_minor', amount_minor),
  COALESCE(received_at, created_at),
  COALESCE(received_at, created_at)
FROM payments
WHERE method = 'stripe'
ORDER BY payment_no
"#;

const TEMPLATES: &str = r#"
INSERT INTO message_templates (name, channel, body, provider_template_id, approval_status) VALUES
  ('Follow up', 'email', 'Hello {{first_name}}, following up on your application.', NULL, 'approved'),
  ('Document reminder', 'sms', 'Please send {{document}} when you can.', NULL, 'approved'),
  ('Welcome', 'whatsapp', 'Welcome to Wise Workspace.', 'wa_welcome_1', 'approved'),
  ('Fair invite', 'email', 'Join us at {{event}}.', NULL, 'draft'),
  ('Visa update', 'sms', 'Your visa update: {{status}}.', NULL, 'pending'),
  ('Old promo', 'whatsapp', 'This template was rejected.', 'wa_old_1', 'rejected')
"#;

const CONVERSATIONS: &str = r#"
INSERT INTO conversations (
  branch_id, subject_type, subject_id, channel, external_id, assigned_to, status, last_message_at
)
SELECT c.branch_id, 'client', c.id, 'email', 'email-' || c.client_no, c.case_officer_id,
       CASE WHEN (substring(c.client_no FROM '([0-9]+)$'))::int % 2 = 0 THEN 'closed' ELSE 'open' END,
       timestamptz '2026-04-01 02:00+00'
FROM clients c
WHERE (substring(c.client_no FROM '([0-9]+)$'))::int <= 200;
INSERT INTO conversations (
  branch_id, subject_type, subject_id, channel, external_id, assigned_to, status, last_message_at
)
SELECT l.branch_id, 'lead', l.id, ch.channel, ch.channel || '-' || l.lead_no, l.assigned_to, 'open',
       timestamptz '2026-05-01 02:00+00'
FROM (
  SELECT leads.*, row_number() OVER (ORDER BY lead_no) AS n
  FROM leads WHERE status = 'new'
) l
JOIN (VALUES (1, 'sms'), (2, 'whatsapp'), (3, 'messenger'), (4, 'instagram'), (5, 'other'))
  AS ch(n, channel) ON ch.n = ((l.n - 1) % 5) + 1
WHERE l.n <= 25
"#;

const MESSAGES: &str = r#"
INSERT INTO messages (
  conversation_id, direction, body, template_id, status, external_message_id, sent_by, created_at
)
SELECT
  c.id,
  CASE WHEN gs.g % 2 = 1 THEN 'inbound' ELSE 'outbound' END,
  'Seed message ' || gs.g,
  CASE WHEN gs.g % 2 = 0 THEN t.id ELSE NULL END,
  CASE
    WHEN gs.g % 2 = 1 THEN 'received'
    WHEN gs.g = 2 THEN 'queued'
    WHEN gs.g = 4 THEN 'sent'
    WHEN gs.g = 6 THEN 'delivered'
    WHEN gs.g = 8 THEN 'read'
    ELSE 'failed'
  END,
  c.external_id || '-' || gs.g,
  CASE WHEN gs.g % 2 = 0 THEN c.assigned_to ELSE NULL END,
  c.created_at + (gs.g * INTERVAL '1 hour')
FROM conversations c
CROSS JOIN generate_series(1, 10) AS gs(g)
LEFT JOIN message_templates t ON t.name = 'Follow up' AND t.channel = c.channel
"#;

const TASKS_AND_CALENDAR: &str = r#"
INSERT INTO tasks (
  title, description, assignee_id, related_type, related_id, status, priority,
  due_at, completed_at, created_by
)
SELECT
  'Follow up ' || n,
  'Seed task for the client file.',
  c.case_officer_id,
  'client',
  c.id,
  (ARRAY['open','in_progress','done','cancelled'])[1 + (n % 4)],
  (ARRAY['low','normal','high','urgent'])[1 + (n % 4)],
  timestamptz '2026-06-01 00:00+00' + (n || ' hours')::interval,
  CASE WHEN n % 4 = 2 THEN timestamptz '2026-06-02 00:00+00' ELSE NULL END,
  c.case_officer_id
FROM generate_series(1, 400) AS gs(n)
JOIN clients c ON c.client_no = 'CL-2026-' || lpad(((n % 500) + 1)::text, 5, '0');
INSERT INTO calendar_events (
  owner_id, kind, title, starts_at, ends_at, timezone, related_type, related_id
)
SELECT
  c.case_officer_id,
  (ARRAY['meeting','reminder','deadline','follow_up'])[1 + (n % 4)],
  'Client follow-up ' || n,
  timestamptz '2026-03-01 01:00+00' + (n || ' hours')::interval,
  timestamptz '2026-03-01 02:00+00' + (n || ' hours')::interval,
  'Asia/Manila',
  'client',
  c.id
FROM generate_series(1, 300) AS gs(n)
JOIN clients c ON c.client_no = 'CL-2026-' || lpad(((n % 500) + 1)::text, 5, '0')
"#;

const NOTIFICATIONS: &str = r#"
INSERT INTO notifications (recipient_type, recipient_id, kind, title, body, link, read_at)
SELECT 'staff', s.id, 'task', 'New assignment', 'A client file needs attention.', '/clients',
       CASE WHEN n % 2 = 0 THEN timestamptz '2026-07-01 00:00+00' ELSE NULL END
FROM generate_series(1, 400) AS gs(n)
JOIN staff_users s ON s.email = (
  SELECT email FROM staff_users ORDER BY email OFFSET ((n - 1) % 19) LIMIT 1
);
INSERT INTO notifications (recipient_type, recipient_id, kind, title, body, link, read_at)
SELECT 'portal', pu.id, 'proposal', 'Proposal accepted', 'Your pathway proposal was accepted.',
       '/proposals', NULL
FROM portal_users pu
WHERE (substring(pu.email FROM 'user_([0-9]+)'))::int <= 100
"#;

const JOBS: &str = r#"
INSERT INTO jobs (
  queue, kind, payload, status, run_at, attempts, max_attempts, locked_at, locked_by, last_error
)
SELECT
  'default',
  (ARRAY['send_email','send_sms','send_message','generate_pdf','remind','backup'])[1 + (n % 6)],
  jsonb_build_object('seed', n),
  (ARRAY['queued','running','succeeded','failed','dead'])[1 + (n % 5)],
  timestamptz '2026-08-01 00:00+00' + (n || ' hours')::interval,
  CASE WHEN n % 5 = 0 THEN 0 ELSE 1 END,
  5,
  CASE WHEN n % 5 = 1 THEN timestamptz '2026-08-01 01:00+00' ELSE NULL END,
  CASE WHEN n % 5 = 1 THEN 'worker-seed' ELSE NULL END,
  CASE WHEN n % 5 IN (3, 4) THEN 'seed failure' ELSE NULL END
FROM generate_series(0, 39) AS gs(n)
"#;

const AUDIT: &str = r#"
INSERT INTO audit_logs (
  actor_type, actor_id, action, entity_type, entity_id, branch_id, ip_address, meta, created_at
)
SELECT
  CASE WHEN n % 10 = 0 THEN 'system' WHEN n % 10 = 1 THEN 'portal' ELSE 'staff' END,
  CASE
    WHEN n % 10 = 0 THEN NULL
    WHEN n % 10 = 1 THEN pu.id
    ELSE admin.id
  END,
  (ARRAY['view','create','update','download','login'])[1 + (n % 5)],
  'client',
  c.id,
  c.branch_id,
  '10.0.0.8'::inet,
  '{}'::jsonb,
  timestamptz '2026-01-01 00:00+00' + (n || ' hours')::interval
FROM generate_series(1, 2000) AS gs(n)
JOIN clients c ON c.client_no = 'CL-2026-' || lpad(((n % 500) + 1)::text, 5, '0')
JOIN staff_users admin ON admin.email = 'admin_1@wizeworkspace.local'
JOIN portal_users pu ON pu.client_id = c.id
"#;

const ERRORS_AND_METRICS: &str = r#"
INSERT INTO error_reports (
  source, severity, status_code, route, request_id, message, detail, email_sent_at, created_at
)
SELECT
  (ARRAY['backend','frontend','worker','provider'])[1 + (n % 4)],
  (ARRAY['warning','error','critical'])[1 + (n % 3)],
  500, '/api/health', 'seed-' || n, 'Seeded error ' || n, 'stack seed',
  CASE WHEN n % 2 = 0 THEN timestamptz '2026-09-01 00:00+00' ELSE NULL END,
  timestamptz '2026-09-01 00:00+00' + (n || ' hours')::interval
FROM generate_series(1, 50) AS gs(n);
INSERT INTO system_metrics (
  captured_at, requests_per_second, queued_requests, pending_requests, error_rate, success_rate
)
SELECT
  timestamptz '2026-09-16 00:00+00' + (n || ' days')::interval,
  12.50 + (n % 10),
  n % 4,
  n % 6,
  1.25,
  98.75
FROM generate_series(0, 89) AS gs(n)
"#;

const SESSIONS: &str = r#"
INSERT INTO staff_sessions (
  staff_id, refresh_token_hash, active_department_id, ip_address, user_agent, expires_at
)
SELECT s.id, 'seed-staff-refresh-' || s.email::text, a.department_id, '127.0.0.1'::inet, 'seed',
       timestamptz '2026-12-28 00:00+00'
FROM staff_users s
JOIN staff_assignments a ON a.staff_id = s.id AND a.is_primary
WHERE s.email IN (
  'admin_1@wizeworkspace.local',
  'admin_2@wizeworkspace.local',
  'admin_3@wizeworkspace.local'
);
INSERT INTO portal_sessions (portal_user_id, refresh_token_hash, ip_address, user_agent, expires_at)
SELECT id, 'seed-portal-refresh-' || email::text, '127.0.0.1'::inet, 'seed',
       timestamptz '2026-12-28 00:00+00'
FROM portal_users
WHERE email IN (
  'user_001@wizeworkspace.local',
  'user_002@wizeworkspace.local',
  'user_003@wizeworkspace.local',
  'user_004@wizeworkspace.local',
  'user_005@wizeworkspace.local'
);
INSERT INTO staff_mfa_factors (staff_id, kind, secret_encrypted, verified_at)
SELECT id, 'totp', convert_to('seed-totp-' || email::text, 'UTF8'), timestamptz '2026-01-02 00:00+00'
FROM staff_users WHERE email LIKE 'admin_%@wizeworkspace.local'
UNION ALL
SELECT id, 'recovery_code', convert_to('seed-recovery-admin-1', 'UTF8'), timestamptz '2026-01-02 00:00+00'
FROM staff_users WHERE email = 'admin_1@wizeworkspace.local'
UNION ALL
SELECT id, 'webauthn', convert_to('seed-webauthn-admin-2', 'UTF8'), timestamptz '2026-01-02 00:00+00'
FROM staff_users WHERE email = 'admin_2@wizeworkspace.local'
"#;

const ARCHIVE: &str = r#"
INSERT INTO archive_records (source_table, source_id, payload, deleted_by, deleted_at)
SELECT 'client_notes', gen_random_uuid(), jsonb_build_object('body', 'Archived note ' || n),
       s.id, timestamptz '2026-06-01 00:00+00' + (n || ' days')::interval
FROM generate_series(1, 3) AS gs(n)
JOIN staff_users s ON s.email = 'admin_1@wizeworkspace.local'
"#;

const COUNTS: &str = r#"
SELECT
  (SELECT count(*) FROM staff_users WHERE email IN (
    'admin_1@wizeworkspace.local',
    'admin_2@wizeworkspace.local',
    'admin_3@wizeworkspace.local'
  )) AS admins,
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
  (SELECT count(*) FROM portal_users) AS portals,
  (SELECT count(*) FROM payments) AS payments,
  (SELECT count(*) FROM invoices) AS invoices,
  (SELECT count(DISTINCT date_trunc('month', created_at AT TIME ZONE 'Asia/Manila')) FROM payments) AS months
"#;

const VERIFY: &str = r#"
DO $$
DECLARE
  n bigint;
  tbl text;
BEGIN
  IF (SELECT min(created_at AT TIME ZONE 'Asia/Manila') FROM payments) < timestamp '2026-01-01'
     OR (SELECT max(created_at) FROM payments) > now() THEN
    RAISE EXCEPTION 'payment dates fall before 1 Jan 2026 or in the future';
  END IF;
  FOR tbl IN
    SELECT tablename FROM pg_tables
    WHERE schemaname = 'public' AND tablename <> '_sqlx_migrations'
  LOOP
    EXECUTE format('SELECT count(*) FROM %I', tbl) INTO n;
    IF n = 0 THEN
      RAISE EXCEPTION 'table % is empty', tbl;
    END IF;
  END LOOP;
END $$
"#;
