//! Mail worker: sends queued emails from the `jobs` table through Mailtrap.
//!
//! The API only inserts rows (queue = 'mail', kind = 'send_email'); this process
//! claims them with FOR UPDATE SKIP LOCKED, sends them, and retries failures
//! with exponential backoff until max_attempts, then marks them dead.

#[path = "config.rs"]
mod config;
#[path = "mail.rs"]
mod mail;

use std::{env, time::Duration};

use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::PgPool;
use tracing::{error, info, warn};
use tracing_subscriber::{fmt, prelude::*, EnvFilter};

use mail::{
    build_lead_converted_email, build_proposal_approved_email, build_proposal_sent_email,
    MailtrapClient, OutgoingEmail, ProposalRef,
};

const QUEUE: &str = "mail";
const POLL_INTERVAL: Duration = Duration::from_secs(3);
const STUCK_AFTER_MINUTES: i32 = 10;
/// First retry waits this long; each later retry doubles it, capped below.
const BACKOFF_BASE_SECS: i64 = 30;
const BACKOFF_MAX_SECS: i64 = 3600;
const LAST_ERROR_MAX_CHARS: usize = 500;

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let registry = tracing_subscriber::registry().with(filter);
    if env::var("LOG_FORMAT").as_deref() == Ok("json") {
        registry.with(fmt::layer().json()).init();
    } else {
        registry.with(fmt::layer()).init();
    }
}

#[derive(sqlx::FromRow)]
struct Job {
    id: String,
    kind: String,
    payload: String,
    attempts: i32,
    max_attempts: i32,
}

/// Fresh proposal + client data loaded at send time.
#[derive(sqlx::FromRow)]
struct ProposalMail {
    proposal_no: String,
    status: String,
    client_email: String,
    client_first_name: String,
    client_full_name: String,
    client_id: String,
    proposal_title: String,
}

/// Fresh client data loaded at send time.
#[derive(sqlx::FromRow)]
struct ClientMail {
    client_no: String,
    client_email: String,
    client_first_name: String,
    client_full_name: String,
}

/// Outcome of handling one job.
enum Outcome {
    Sent,
    /// Retrying cannot help; mark dead right away.
    Permanent(String),
    /// Temporary failure; retry later with backoff.
    Retry(String),
}

#[tokio::main]
async fn main() {
    init_tracing();

    let cfg = config::Config::load().unwrap_or_else(|e| {
        error!(error = %e, "failed to load config");
        std::process::exit(1);
    });
    let mail_cfg = cfg.require_mail().unwrap_or_else(|e| {
        error!(error = %e, "mail worker cannot start");
        std::process::exit(1);
    });
    let client = MailtrapClient::new(mail_cfg).unwrap_or_else(|e| {
        error!(error = %e, "mail worker cannot start");
        std::process::exit(1);
    });
    let public_base_url = cfg.app.public_base_url.clone();

    let db = PgPoolOptions::new()
        .max_connections(4)
        .connect_with(
            PgConnectOptions::new()
                .host(&cfg.database.host)
                .port(cfg.database.port)
                .username(&cfg.database.user)
                .password(&cfg.database.password)
                .database(&cfg.database.name),
        )
        .await
        .unwrap_or_else(|e| {
            error!(error = %e, "cannot connect to PostgreSQL");
            std::process::exit(1);
        });

    let worker_name = format!(
        "{}-{}",
        env::var("INSTANCE_NAME").unwrap_or_else(|_| "worker".into()),
        std::process::id()
    );
    info!(
        worker = %worker_name,
        smtp_host = %mail_cfg.smtp_host,
        smtp_port = mail_cfg.smtp_port,
        sandbox = mail_cfg.is_sandbox_host(),
        "mail worker started"
    );

    let shutdown = shutdown_signal();
    tokio::pin!(shutdown);

    loop {
        if let Err(e) = recover_stuck(&db).await {
            error!(error = %e, "stuck job recovery failed");
        }

        // Drain every ready job before sleeping.
        loop {
            match claim_next(&db, &worker_name).await {
                Ok(Some(job)) => {
                    let outcome = handle_job(&db, &client, &public_base_url, &job).await;
                    if let Err(e) = finish_job(&db, &job, outcome).await {
                        error!(job_id = %job.id, error = %e, "cannot update job status");
                    }
                }
                Ok(None) => break,
                Err(e) => {
                    error!(error = %e, "cannot claim mail job");
                    break;
                }
            }
            // Stop between jobs on shutdown, never in the middle of a send.
            if shutdown_requested(&mut shutdown) {
                info!("mail worker stopped");
                return;
            }
        }

        tokio::select! {
            _ = &mut shutdown => {
                info!("mail worker stopped");
                return;
            }
            _ = tokio::time::sleep(POLL_INTERVAL) => {}
        }
    }
}

/// True when the shutdown future is already complete (non-blocking check).
fn shutdown_requested<F: std::future::Future<Output = ()>>(
    shutdown: &mut std::pin::Pin<&mut F>,
) -> bool {
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    shutdown.as_mut().poll(&mut cx).is_ready()
}

async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(e) = tokio::signal::ctrl_c().await {
            error!(error = %e, "cannot listen for Ctrl-C");
            std::future::pending::<()>().await;
        }
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(e) => {
                error!(error = %e, "cannot listen for SIGTERM");
                std::future::pending::<()>().await;
            }
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {}
        _ = terminate => {}
    }
    info!("shutdown signal received, finishing current job");
}

/// Jobs left 'running' by a crashed worker go back to 'queued' (or 'dead' if out of attempts).
async fn recover_stuck(db: &PgPool) -> Result<(), sqlx::Error> {
    let recovered = sqlx::query(
        r#"
        UPDATE jobs
        SET status = CASE WHEN attempts >= max_attempts THEN 'dead' ELSE 'queued' END,
            run_at = now(),
            locked_at = NULL,
            locked_by = NULL,
            last_error = COALESCE(last_error, 'worker stopped while the job was running')
        WHERE queue = $1
          AND status = 'running'
          AND locked_at < now() - make_interval(mins => $2)
        "#,
    )
    .bind(QUEUE)
    .bind(STUCK_AFTER_MINUTES)
    .execute(db)
    .await?
    .rows_affected();
    if recovered > 0 {
        warn!(count = recovered, "recovered stuck mail jobs");
    }
    Ok(())
}

/// Claims the oldest ready mail job and marks it running.
async fn claim_next(db: &PgPool, worker_name: &str) -> Result<Option<Job>, sqlx::Error> {
    sqlx::query_as::<_, Job>(
        r#"
        UPDATE jobs
        SET status = 'running',
            locked_at = now(),
            locked_by = $2,
            attempts = attempts + 1
        WHERE id = (
            SELECT id FROM jobs
            WHERE queue = $1 AND status = 'queued' AND run_at <= now()
            ORDER BY run_at, created_at
            FOR UPDATE SKIP LOCKED
            LIMIT 1
        )
        RETURNING id::text AS id, kind, payload::text AS payload, attempts, max_attempts
        "#,
    )
    .bind(QUEUE)
    .bind(worker_name)
    .fetch_optional(db)
    .await
}

async fn handle_job(
    db: &PgPool,
    client: &MailtrapClient,
    public_base_url: &str,
    job: &Job,
) -> Outcome {
    if job.kind != "send_email" {
        return Outcome::Permanent(format!("unsupported job kind '{}'", job.kind));
    }
    let payload: serde_json::Value = match serde_json::from_str(&job.payload) {
        Ok(value) => value,
        Err(_) => return Outcome::Permanent("job payload is not valid JSON".to_owned()),
    };
    let event = payload.get("event").and_then(|v| v.as_str()).unwrap_or("");
    match event {
        "proposal_approved" => {
            let Some(proposal_id) = payload.get("proposal_id").and_then(|v| v.as_str()) else {
                return Outcome::Permanent("job payload has no proposal_id".to_owned());
            };
            send_proposal_email(db, client, public_base_url, proposal_id, false).await
        }
        "proposal_sent" => {
            let Some(proposal_id) = payload.get("proposal_id").and_then(|v| v.as_str()) else {
                return Outcome::Permanent("job payload has no proposal_id".to_owned());
            };
            send_proposal_email(db, client, public_base_url, proposal_id, true).await
        }
        "lead_converted" => {
            let Some(client_id) = payload.get("client_id").and_then(|v| v.as_str()) else {
                return Outcome::Permanent("job payload has no client_id".to_owned());
            };
            send_lead_converted(db, client, public_base_url, client_id).await
        }
        other => Outcome::Permanent(format!("unsupported mail event '{other}'")),
    }
}

/// Sends the 'proposal_approved' (`sent == false`) or 'proposal_sent' email.
/// When the client's portal account is still 'invited', a fresh 7-day setup
/// token is minted so the email's main button sets the password and then opens
/// the proposal; otherwise the button links straight to the proposal.
async fn send_proposal_email(
    db: &PgPool,
    client: &MailtrapClient,
    public_base_url: &str,
    proposal_id: &str,
    sent: bool,
) -> Outcome {
    let row: Result<Option<ProposalMail>, sqlx::Error> = sqlx::query_as(
        r#"
        SELECT p.proposal_no,
               p.status,
               COALESCE(trim(c.email::text), '') AS client_email,
               COALESCE(trim(c.first_name), '') AS client_first_name,
               COALESCE(trim(c.first_name || ' ' || c.last_name), '') AS client_full_name,
               COALESCE(p.client_id::text, '') AS client_id,
               COALESCE(NULLIF(trim(v.content->>'title'), ''), '') AS proposal_title
        FROM proposals p
        LEFT JOIN clients c ON c.id = p.client_id
        LEFT JOIN proposal_versions v ON v.id = p.current_version_id
        WHERE p.id::text = $1
        "#,
    )
    .bind(proposal_id)
    .fetch_optional(db)
    .await;

    let row = match row {
        Ok(Some(row)) => row,
        Ok(None) => return Outcome::Permanent("proposal no longer exists".to_owned()),
        Err(e) => return Outcome::Retry(format!("cannot load proposal: {e}")),
    };
    if row.client_id.is_empty() || row.client_email.is_empty() {
        return Outcome::Permanent("proposal has no client email address".to_owned());
    }
    let allowed: &[&str] = if sent {
        &["sent", "viewed", "negotiation", "accepted"]
    } else {
        &["approved", "sent", "viewed", "negotiation", "accepted"]
    };
    if !allowed.contains(&row.status.as_str()) {
        return Outcome::Permanent(format!(
            "proposal is '{}' and is not ready for the client; email not sent",
            row.status
        ));
    }

    let setup_token = match invited_setup_token(db, &row.client_id).await {
        Ok(token) => token,
        Err(e) => return Outcome::Retry(e),
    };

    let build = if sent {
        build_proposal_sent_email
    } else {
        build_proposal_approved_email
    };
    let email: OutgoingEmail = build(
        public_base_url,
        &row.client_first_name,
        &row.client_full_name,
        &row.client_email,
        &row.proposal_no,
        &row.proposal_title,
        proposal_id,
        setup_token.as_deref(),
    );
    match client.send(&email).await {
        Ok(()) => Outcome::Sent,
        Err(e) if e.permanent => Outcome::Permanent(e.message),
        Err(e) => Outcome::Retry(e.message),
    }
}

/// If the client has an 'invited' portal account (no password yet), mint a
/// single-use 7-day setup token (only its SHA-256 hash is persisted).
async fn invited_setup_token(db: &PgPool, client_id: &str) -> Result<Option<String>, String> {
    let portal_row: Option<(String, String)> =
        sqlx::query_as("SELECT id::text, status FROM portal_users WHERE client_id::text = $1")
            .bind(client_id)
            .fetch_optional(db)
            .await
            .map_err(|e| format!("cannot load portal user: {e}"))?;
    match portal_row {
        Some((portal_user_id, status)) if status == "invited" => {
            auth::portal::issue_invite_token(db, &portal_user_id)
                .await
                .map(Some)
                .map_err(|e| format!("cannot issue portal invite: {e}"))
        }
        _ => Ok(None),
    }
}

async fn send_lead_converted(
    db: &PgPool,
    client: &MailtrapClient,
    public_base_url: &str,
    client_id: &str,
) -> Outcome {
    let row: Result<Option<ClientMail>, sqlx::Error> = sqlx::query_as(
        r#"
        SELECT c.client_no,
               COALESCE(trim(c.email::text), '') AS client_email,
               COALESCE(trim(c.first_name), '') AS client_first_name,
               COALESCE(trim(c.first_name || ' ' || c.last_name), '') AS client_full_name
        FROM clients c
        WHERE c.id::text = $1
        "#,
    )
    .bind(client_id)
    .fetch_optional(db)
    .await;

    let row = match row {
        Ok(Some(row)) => row,
        Ok(None) => return Outcome::Permanent("client no longer exists".to_owned()),
        Err(e) => return Outcome::Retry(format!("cannot load client: {e}")),
    };
    if row.client_email.is_empty() {
        return Outcome::Permanent("client has no email address".to_owned());
    }

    // If this client has a newly provisioned 'invited' portal account, mint a single-use
    // 7-day setup token (only its SHA-256 hash is persisted) so the welcome email lets
    // them choose their own password without ever emailing a plaintext password.
    let setup_token = match invited_setup_token(db, client_id).await {
        Ok(token) => token,
        Err(e) => return Outcome::Retry(e),
    };

    // Latest proposal the client may see in the portal (never drafts or ones
    // still waiting for internal approval), e.g. a proposal approved on the lead.
    let proposal: Result<Option<(String, String, String)>, sqlx::Error> = sqlx::query_as(
        r#"
        SELECT p.id::text,
               p.proposal_no,
               COALESCE(NULLIF(trim(v.content->>'title'), ''), '')
        FROM proposals p
        LEFT JOIN proposal_versions v ON v.id = p.current_version_id
        WHERE p.client_id::text = $1
          AND p.status IN ('approved', 'sent', 'viewed', 'negotiation', 'accepted')
        ORDER BY COALESCE(p.sent_at, p.updated_at, p.created_at) DESC, p.created_at DESC
        LIMIT 1
        "#,
    )
    .bind(client_id)
    .fetch_optional(db)
    .await;
    let proposal = match proposal {
        Ok(row) => row,
        Err(e) => return Outcome::Retry(format!("cannot load client proposal: {e}")),
    };
    let proposal_ref = proposal.as_ref().map(|(id, proposal_no, title)| ProposalRef {
        id,
        proposal_no,
        title,
    });

    let email: OutgoingEmail = build_lead_converted_email(
        public_base_url,
        &row.client_first_name,
        &row.client_full_name,
        &row.client_email,
        &row.client_no,
        setup_token.as_deref(),
        proposal_ref.as_ref(),
    );
    match client.send(&email).await {
        Ok(()) => Outcome::Sent,
        Err(e) if e.permanent => Outcome::Permanent(e.message),
        Err(e) => Outcome::Retry(e.message),
    }
}

async fn finish_job(db: &PgPool, job: &Job, outcome: Outcome) -> Result<(), sqlx::Error> {
    match outcome {
        Outcome::Sent => {
            sqlx::query(
                "UPDATE jobs SET status = 'succeeded', locked_at = NULL, locked_by = NULL, last_error = NULL WHERE id = $1::uuid",
            )
            .bind(&job.id)
            .execute(db)
            .await?;
            info!(job_id = %job.id, attempts = job.attempts, "mail sent");
        }
        Outcome::Permanent(message) => {
            let message = redact(&message);
            sqlx::query(
                "UPDATE jobs SET status = 'dead', locked_at = NULL, locked_by = NULL, last_error = $2 WHERE id = $1::uuid",
            )
            .bind(&job.id)
            .bind(&message)
            .execute(db)
            .await?;
            warn!(job_id = %job.id, error = %message, "mail job failed permanently");
        }
        Outcome::Retry(message) => {
            let message = redact(&message);
            if job.attempts >= job.max_attempts {
                sqlx::query(
                    "UPDATE jobs SET status = 'dead', locked_at = NULL, locked_by = NULL, last_error = $2 WHERE id = $1::uuid",
                )
                .bind(&job.id)
                .bind(&message)
                .execute(db)
                .await?;
                warn!(job_id = %job.id, attempts = job.attempts, error = %message, "mail job gave up");
            } else {
                let delay = backoff_secs(job.attempts);
                sqlx::query(
                    r#"
                    UPDATE jobs
                    SET status = 'queued',
                        run_at = now() + make_interval(secs => $3),
                        locked_at = NULL,
                        locked_by = NULL,
                        last_error = $2
                    WHERE id = $1::uuid
                    "#,
                )
                .bind(&job.id)
                .bind(&message)
                .bind(delay as f64)
                .execute(db)
                .await?;
                warn!(job_id = %job.id, attempts = job.attempts, retry_in_secs = delay, error = %message, "mail send failed, will retry");
            }
        }
    }
    Ok(())
}

/// Exponential backoff: 30s, 60s, 120s, ... up to 1 hour.
fn backoff_secs(attempts: i32) -> i64 {
    let shift = attempts.clamp(1, 16) as u32 - 1;
    BACKOFF_BASE_SECS
        .saturating_mul(1_i64 << shift)
        .min(BACKOFF_MAX_SECS)
}

/// Keeps last_error short and free of anything that looks like a bearer token.
fn redact(message: &str) -> String {
    let mut cleaned = String::with_capacity(message.len());
    let mut skip_next = false;
    for word in message.split_whitespace() {
        if skip_next {
            skip_next = false;
            cleaned.push_str("[redacted] ");
            continue;
        }
        if word.eq_ignore_ascii_case("bearer") {
            cleaned.push_str("Bearer ");
            skip_next = true;
            continue;
        }
        cleaned.push_str(word);
        cleaned.push(' ');
    }
    cleaned.trim().chars().take(LAST_ERROR_MAX_CHARS).collect()
}
