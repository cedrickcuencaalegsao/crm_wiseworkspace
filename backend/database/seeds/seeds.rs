//! Dev dataset for the local CRM database.
//!
//! Every account uses the same password, printed at the end: `WizeDev!2026`.
//! Re-running truncates CRM tables (not `_sqlx_migrations`) and loads them again.
//! Payments are one row per transaction: each of 500 clients gets 10–300 payments
//! in every month of 2026, each with a matching invoice and line.

#[path = "../../crates/app/config.rs"]
mod config;

use std::error::Error;
use std::time::Instant;

use sqlx::{
    postgres::{PgConnectOptions, PgPoolOptions},
    PgConnection, PgPool,
};

const DEV_PASSWORD: &str = "WizeDev!2026";

#[derive(sqlx::FromRow)]
struct Counts {
    admins: i64,
    staff: i64,
    clients: i64,
    portals: i64,
    payments: i64,
    groups: i64,
    min_per_month: i64,
    max_per_month: i64,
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
    let cfg = config::Config::load().map_err(|e| format!("failed to load config: {e}"))?;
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
    seed_finance(&mut conn).await?;
    seed_messaging(&mut conn).await?;
    seed_work(&mut conn).await?;
    seed_platform(&mut conn).await?;
    verify(&mut conn).await?;

    println!("dev password for every account: {DEV_PASSWORD}");
    println!("admins: admin_1@wizeworkspace.local through admin_3@wizeworkspace.local");
    println!(
        "departments: marketing_1@wizeworkspace.local, sales_1@wizeworkspace.local, finance_1@wizeworkspace.local, documentation_1@wizeworkspace.local"
    );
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
    let mut out = Vec::with_capacity(53);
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
        "Maya",
        "Cruz",
        "marketing_officer",
        "marketing",
        "MNL",
        Some("marketing_1@wizeworkspace.local"),
    );
    add_staff(
        &mut out,
        "Luis",
        "Tan",
        "sales_manager",
        "sales",
        "MNL",
        Some("sales_1@wizeworkspace.local"),
    );
    add_staff(
        &mut out,
        "Mia",
        "Garcia",
        "accountant",
        "accounting",
        "MNL",
        Some("finance_1@wizeworkspace.local"),
    );
    add_staff(
        &mut out,
        "Leo",
        "Flores",
        "documentation_officer",
        "documentation",
        "MNL",
        Some("documentation_1@wizeworkspace.local"),
    );

    for (first, last, branch) in [
        ("Isla", "Navarro", "MNL"),
        ("Theo", "Villanueva", "MNL"),
        ("Bea", "Mercado", "CEB"),
        ("Omar", "Pascual", "DVO"),
    ] {
        add_staff(
            &mut out,
            first,
            last,
            "marketing_officer",
            "marketing",
            branch,
            None,
        );
    }
    for (first, last, branch) in [
        ("Liza", "Bautista", "MNL"),
        ("Carlo", "Mendoza", "MNL"),
        ("Nina", "Gutierrez", "CEB"),
        ("Paolo", "Ramos", "CEB"),
        ("Sofia", "Lim", "DVO"),
        ("Diego", "Aquino", "DVO"),
    ] {
        add_staff(
            &mut out,
            first,
            last,
            "sales_manager",
            "sales",
            branch,
            None,
        );
    }
    for (first, last, branch) in [
        ("Hanna", "Flores", "MNL"),
        ("Miguel", "Torres", "MNL"),
        ("Jana", "Castillo", "MNL"),
        ("Andre", "Gomez", "MNL"),
        ("Pia", "Salazar", "MNL"),
        ("Luis", "Fernandez", "MNL"),
        ("Cara", "Domingo", "MNL"),
        ("Noel", "Aguilar", "MNL"),
        ("Rhea", "Pineda", "CEB"),
        ("Ivan", "Cruz", "CEB"),
        ("Maya", "Santiago", "CEB"),
        ("Enzo", "Navarro", "CEB"),
        ("Lara", "Velasco", "CEB"),
        ("Hugo", "Mariano", "CEB"),
        ("Tess", "Quinto", "CEB"),
        ("Felix", "Ocampo", "CEB"),
        ("Aya", "Bautista", "DVO"),
        ("Rico", "Mendoza", "DVO"),
        ("Lena", "Gutierrez", "DVO"),
        ("Sam", "Ramos", "DVO"),
        ("Vera", "Lim", "DVO"),
        ("Gio", "Aquino", "DVO"),
        ("Nia", "Flores", "DVO"),
        ("Pete", "Torres", "DVO"),
    ] {
        add_staff(&mut out, first, last, "case_officer", "sales", branch, None);
    }
    for (first, last, branch) in [
        ("Irene", "Salazar", "MNL"),
        ("Benito", "Fernandez", "MNL"),
        ("Celia", "Domingo", "CEB"),
        ("Raul", "Aguilar", "CEB"),
        ("Winnie", "Pineda", "DVO"),
        ("Hector", "Santiago", "DVO"),
    ] {
        add_staff(
            &mut out,
            first,
            last,
            "accountant",
            "accounting",
            branch,
            None,
        );
    }
    for (first, last, branch) in [
        ("Grace", "Velasco", "MNL"),
        ("Simon", "Mariano", "MNL"),
        ("Edith", "Quinto", "CEB"),
        ("Victor", "Ocampo", "CEB"),
        ("Rosa", "Castillo", "DVO"),
        ("Allan", "Gomez", "DVO"),
    ] {
        add_staff(
            &mut out,
            first,
            last,
            "documentation_officer",
            "documentation",
            branch,
            None,
        );
    }

    assert_eq!(
        out.len(),
        53,
        "staff roster must be 3 admins + 4 department logins + 46 staff"
    );
    let mut emails: Vec<_> = out.iter().map(|s| s.email.clone()).collect();
    emails.sort();
    let total = emails.len();
    emails.dedup();
    assert_eq!(emails.len(), total, "staff emails must be unique");
    assert_eq!(out.iter().filter(|s| s.role == "case_officer").count(), 24);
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
    step(conn, "event registrations", REGISTRATIONS).await?;
    step(conn, "lead schedules", SCHEDULES).await
}

async fn seed_proposals(conn: &mut PgConnection) -> Result<(), Box<dyn Error>> {
    step(conn, "proposal templates", PROPOSAL_TEMPLATES).await?;
    step(conn, "proposals", PROPOSALS).await?;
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

async fn seed_finance(conn: &mut PgConnection) -> Result<(), Box<dyn Error>> {
    for month in 1..=12 {
        let started = Instant::now();
        let result = sqlx::query(FINANCE)
            .bind(month)
            .execute(&mut *conn)
            .await
            .map_err(|e| format!("payments 2026-{month:02}: {e}"))?;
        let rows = result.rows_affected();
        if rows == 0 {
            return Err(format!("payments 2026-{month:02} inserted no rows").into());
        }
        println!(
            "  payments 2026-{month:02}: {rows} ({:.1}s)",
            started.elapsed().as_secs_f64()
        );
    }
    step(conn, "refunds", REFUNDS).await?;
    step(conn, "stripe webhooks", STRIPE).await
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

async fn verify(conn: &mut PgConnection) -> Result<(), Box<dyn Error>> {
    let counts = sqlx::query_as::<_, Counts>(COUNTS)
        .fetch_one(&mut *conn)
        .await
        .map_err(|e| format!("count query: {e}"))?;
    println!(
        "admins={} staff={} clients={} portal_users={} payments={} months_per_client_groups={} min_per_month={} max_per_month={}",
        counts.admins,
        counts.staff,
        counts.clients,
        counts.portals,
        counts.payments,
        counts.groups,
        counts.min_per_month,
        counts.max_per_month
    );
    if counts.admins != 3
        || counts.staff != 53
        || counts.clients != 500
        || counts.portals != 500
        || counts.groups != 6000
        || counts.min_per_month < 10
        || counts.max_per_month > 300
    {
        return Err("seed counts are outside the expected ranges".into());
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
  ('marketing_officer', 'Marketing officer', 'Campaigns, events, and new leads', FALSE)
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
    'lead.read','client.read','client.create','client.update','client.assign',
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
  ('lead', 'qualified', 'Qualified', 30, (SELECT id FROM departments WHERE code = 'sales')),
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
  ('seminar', 'Seminar')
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
  'LD-2026-' || lpad(n::text, 5, '0'),
  $1[((n - 1) % array_length($1, 1)) + 1],
  $2[(((n - 1) / array_length($1, 1)) % array_length($2, 1)) + 1],
  'lead_' || lpad(n::text, 3, '0') || '@wizeworkspace.local',
  '+639' || lpad((170000000 + n)::text, 9, '0'),
  CASE WHEN n % 5 = 0 THEN dest.id ELSE ph.id END,
  ph.id,
  CASE WHEN n % 4 = 0 THEN 'fil' ELSE 'en' END,
  'Asia/Manila',
  src.id,
  st.id,
  CASE
    WHEN n <= 500 THEN 'converted'
    WHEN n > 600 THEN 'lost'
    WHEN n % 3 = 0 THEN 'new'
    WHEN n % 3 = 1 THEN 'contacted'
    ELSE 'qualified'
  END,
  n % 7 = 0,
  (n % 100)::int,
  officer.id,
  officer.id,
  timestamptz '2025-05-01 00:00+00' + (n || ' days')::interval
FROM generate_series(1, 650) AS gs(n)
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
JOIN stages st ON st.scope = 'lead' AND st.code = (
  CASE
    WHEN n <= 500 THEN 'converted'
    WHEN n > 600 THEN 'lost'
    WHEN n % 3 = 0 THEN 'new'
    WHEN n % 3 = 1 THEN 'contacted'
    ELSE 'qualified'
  END
)
JOIN LATERAL (
  SELECT s.id, a.branch_id
  FROM staff_users s
  JOIN staff_assignments a ON a.staff_id = s.id AND a.is_primary
  JOIN roles r ON r.id = a.role_id
  WHERE r.code = CASE WHEN n <= 500 THEN 'case_officer' ELSE 'sales_manager' END
  ORDER BY s.email
  OFFSET (CASE WHEN n <= 500 THEN (n - 1) % 24 ELSE (n - 501) % 6 END)
  LIMIT 1
) officer ON TRUE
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
JOIN leads l ON l.lead_no = 'LD-2026-' || lpad(n::text, 5, '0')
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
FROM leads WHERE assigned_to IS NOT NULL;
INSERT INTO lead_assignments (lead_id, to_staff_id, reason, assigned_by, assigned_at)
SELECT id, assigned_to, 'Initial assignment', assigned_to, created_at
FROM leads WHERE assigned_to IS NOT NULL
"#;

const REGISTRATIONS: &str = r#"
INSERT INTO lead_event_registrations (lead_id, event_id, registered_at, attended)
SELECT l.id, e.id, e.starts_at - INTERVAL '14 days',
       (substring(l.lead_no FROM '([0-9]+)$'))::int % 2 = 0
FROM leads l
JOIN events e ON e.branch_id = l.branch_id
WHERE (substring(l.lead_no FROM '([0-9]+)$'))::int % 3 = 0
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
  WHERE status <> 'converted' AND assigned_to IS NOT NULL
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

const PROPOSAL_VERSIONS: &str = r#"
INSERT INTO proposal_versions (
  proposal_id, version_no, content, subtotal_minor, discount_minor, tax_minor,
  total_minor, currency, is_locked, created_by
)
SELECT id, 1, '{"title":"Accepted pathway"}'::jsonb,
       5000000, 0, 0, 5000000, 'PHP', TRUE, owner_id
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
JOIN packages p ON p.code = 'student_pathway';
INSERT INTO proposal_items (
  version_id, kind, service_id, description, quantity, unit_price_minor, discount_minor, sort_order
)
SELECT v.id, 'service', s.id, s.name, 1, 500000, 0, 1
FROM proposal_versions v
JOIN services s ON s.code = 'initial_consultation';
INSERT INTO proposal_payment_milestones (version_id, label, amount_minor, due_on, sort_order)
SELECT id, 'Deposit', 2000000, DATE '2026-02-01', 0 FROM proposal_versions
UNION ALL
SELECT id, 'Balance', 3000000, DATE '2026-06-01', 1 FROM proposal_versions
"#;

const PROPOSAL_ACTIVITY: &str = r#"
INSERT INTO proposal_approvals (
  proposal_id, version_id, level_no, approver_id, status, comment, decided_at
)
SELECT id, current_version_id, 1, owner_id, 'approved', 'Approved for sending', accepted_at
FROM proposals WHERE current_version_id IS NOT NULL;
INSERT INTO proposal_events (proposal_id, version_id, event_type, actor_type, actor_id, occurred_at)
SELECT id, current_version_id, 'sent', 'staff', owner_id, sent_at FROM proposals
UNION ALL
SELECT p.id, p.current_version_id, 'accepted', 'portal', pu.id, p.accepted_at
FROM proposals p JOIN portal_users pu ON pu.client_id = p.client_id;
INSERT INTO proposal_comments (proposal_id, version_id, author_type, author_id, body)
SELECT id, current_version_id, 'staff', owner_id, 'Sent the accepted pathway proposal.' FROM proposals
UNION ALL
SELECT p.id, p.current_version_id, 'portal', pu.id, 'Please proceed with the pathway.'
FROM proposals p
JOIN portal_users pu ON pu.client_id = p.client_id
WHERE (substring(p.proposal_no FROM '([0-9]+)$'))::int <= 50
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
JOIN proposals p ON p.client_id = c.id;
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

const FINANCE: &str = r#"
WITH bounds AS (
  SELECT
    make_date(2026, $1, 1) AS month_start,
    CASE
      WHEN $1 = 12 THEN 14
      ELSE EXTRACT(DAY FROM (make_date(2026, $1, 1) + INTERVAL '1 month' - INTERVAL '1 day'))::int
    END AS max_day
),
roster AS (
  SELECT
    c.id AS client_id,
    c.case_officer_id,
    p.id AS proposal_id,
    k.id AS contract_id,
    row_number() OVER (ORDER BY c.client_no) AS client_n
  FROM clients c
  JOIN proposals p ON p.client_id = c.id
  JOIN contracts k ON k.client_id = c.id
),
counts AS (
  SELECT
    r.*,
    b.month_start,
    b.max_day,
    10 + (
      (
        get_byte(decode(md5(r.client_id::text || '|' || $1::text), 'hex'), 0)::int * 256
        + get_byte(decode(md5(r.client_id::text || '|' || $1::text), 'hex'), 1)::int
      ) % 291
    ) AS n_pay
  FROM roster r
  CROSS JOIN bounds b
),
expanded AS (
  SELECT
    c.*,
    gs.g,
    500000 + (
      SELECT (
        get_byte(decoded.b, 0)::bigint * 16777216
        + get_byte(decoded.b, 1)::bigint * 65536
        + get_byte(decoded.b, 2)::bigint * 256
        + get_byte(decoded.b, 3)::bigint
      ) % 7500001
      FROM (
        SELECT decode(md5(c.client_id::text || '|' || $1::text || '|' || gs.g::text), 'hex') AS b
      ) decoded
    ) AS amount_minor
  FROM counts c
  CROSS JOIN LATERAL generate_series(1, c.n_pay) AS gs(g)
),
new_invoices AS (
  INSERT INTO invoices (
    invoice_no, client_id, proposal_id, contract_id, status, currency,
    total_minor, issued_on, due_on, created_by, created_at, updated_at
  )
  SELECT
    'INV-' || to_char(e.month_start, 'YYYYMM') || '-' || lpad(e.client_n::text, 4, '0') || '-' || lpad(e.g::text, 3, '0'),
    e.client_id,
    e.proposal_id,
    e.contract_id,
    CASE WHEN e.g % 100 IN (0, 1) THEN 'issued' ELSE 'paid' END,
    'PHP',
    e.amount_minor,
    (e.month_start + ((e.g % e.max_day) * INTERVAL '1 day'))::date,
    (e.month_start + ((e.g % e.max_day) * INTERVAL '1 day') + INTERVAL '14 days')::date,
    e.case_officer_id,
    (
      (e.month_start::timestamp + ((e.g % e.max_day) * INTERVAL '1 day') + ((e.g % 10) * INTERVAL '1 hour'))
      AT TIME ZONE 'Asia/Manila'
    ),
    (
      (e.month_start::timestamp + ((e.g % e.max_day) * INTERVAL '1 day') + ((e.g % 10) * INTERVAL '1 hour'))
      AT TIME ZONE 'Asia/Manila'
    )
  FROM expanded e
  RETURNING id, invoice_no, client_id, proposal_id, total_minor, created_at, created_by
),
new_items AS (
  INSERT INTO invoice_items (invoice_id, description, quantity, unit_price_minor, sort_order)
  SELECT id, 'Professional service fee', 1, total_minor, 0 FROM new_invoices
  RETURNING invoice_id
)
INSERT INTO payments (
  payment_no, client_id, invoice_id, proposal_id, method, status, currency,
  amount_minor, stripe_payment_intent_id, reference_no, received_at, recorded_by,
  created_at, updated_at
)
SELECT
  'PAY-' || substr(i.invoice_no, 5),
  i.client_id,
  i.id,
  i.proposal_id,
  methods.method,
  CASE
    WHEN g.n % 100 = 0 THEN 'pending'
    WHEN g.n % 100 = 1 THEN 'failed'
    WHEN g.n % 200 = 2 THEN 'partially_refunded'
    WHEN g.n % 200 = 3 THEN 'refunded'
    ELSE 'succeeded'
  END,
  'PHP',
  i.total_minor,
  CASE WHEN methods.method = 'stripe' THEN 'pi_' || i.invoice_no ELSE NULL END,
  CASE WHEN methods.method = 'bank_transfer' THEN 'REF-' || i.invoice_no ELSE NULL END,
  CASE WHEN g.n % 100 IN (0, 1) THEN NULL ELSE i.created_at END,
  i.created_by,
  i.created_at,
  i.created_at
FROM new_invoices i
JOIN new_items ni ON ni.invoice_id = i.id
CROSS JOIN LATERAL (SELECT split_part(i.invoice_no, '-', 4)::int AS n) g
CROSS JOIN LATERAL (
  SELECT (ARRAY['stripe','bank_transfer','cash','e_wallet','other'])[1 + (g.n % 5)] AS method
) methods
"#;

const REFUNDS: &str = r#"
INSERT INTO refunds (payment_id, amount_minor, reason, status, stripe_refund_id, created_by, created_at)
SELECT
  p.id,
  CASE WHEN p.status = 'refunded' THEN p.amount_minor ELSE p.amount_minor / 2 END,
  CASE WHEN p.status = 'refunded' THEN 'Full refund' ELSE 'Partial refund of service fee' END,
  CASE
    WHEN seq.n % 40 = 0 THEN 'pending'
    WHEN seq.n % 40 = 1 THEN 'failed'
    ELSE 'succeeded'
  END,
  CASE WHEN p.method = 'stripe' THEN 're_' || p.payment_no ELSE NULL END,
  p.recorded_by,
  p.created_at
FROM (
  SELECT payments.*, row_number() OVER (ORDER BY payment_no) AS n
  FROM payments
  WHERE status IN ('refunded', 'partially_refunded')
) p
CROSS JOIN LATERAL (SELECT p.n) seq
"#;

const STRIPE: &str = r#"
INSERT INTO stripe_webhook_events (id, event_type, payload, received_at, processed_at)
SELECT
  'evt_' || payment_no,
  'payment_intent.succeeded',
  jsonb_build_object('payment_no', payment_no, 'amount_minor', amount_minor),
  COALESCE(received_at, created_at),
  COALESCE(received_at, created_at)
FROM payments
WHERE method = 'stripe' AND status = 'succeeded'
ORDER BY payment_no
LIMIT 100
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
  SELECT email FROM staff_users ORDER BY email OFFSET ((n - 1) % 53) LIMIT 1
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
WITH grouped AS MATERIALIZED (
  SELECT count(*) AS cnt
  FROM payments
  GROUP BY client_id, date_trunc('month', created_at AT TIME ZONE 'Asia/Manila')
)
SELECT
  (SELECT count(*) FROM staff_users WHERE email IN (
    'admin_1@wizeworkspace.local',
    'admin_2@wizeworkspace.local',
    'admin_3@wizeworkspace.local'
  )) AS admins,
  (SELECT count(*) FROM staff_users) AS staff,
  (SELECT count(*) FROM clients) AS clients,
  (SELECT count(*) FROM portal_users) AS portals,
  (SELECT count(*) FROM payments) AS payments,
  (SELECT count(*) FROM grouped) AS groups,
  (SELECT COALESCE(min(cnt), 0) FROM grouped) AS min_per_month,
  (SELECT COALESCE(max(cnt), 0) FROM grouped) AS max_per_month
"#;

const VERIFY: &str = r#"
DO $$
DECLARE
  n bigint;
  tbl text;
BEGIN
  IF (SELECT min(created_at AT TIME ZONE 'Asia/Manila') FROM payments) < timestamp '2026-01-01'
     OR (SELECT max(created_at AT TIME ZONE 'Asia/Manila') FROM payments) >= timestamp '2026-12-15' THEN
    RAISE EXCEPTION 'payment dates fall outside Jan 2026 through 14 Dec 2026';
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
