mod config;
#[path = "db_events.rs"]
mod db_events;

use redis::aio::ConnectionManager;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use std::{env, net::SocketAddr, sync::Arc};
use tracing::{error, info};
use tracing_subscriber::{fmt, prelude::*, EnvFilter};

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let registry = tracing_subscriber::registry().with(filter);
    if env::var("LOG_FORMAT").as_deref() == Ok("json") {
        registry.with(fmt::layer().json()).init();
    } else {
        registry.with(fmt::layer()).init();
    }
}

#[tokio::main]
async fn main() {
    init_tracing();

    let cfg = config::Config::load().unwrap_or_else(|e| {
        error!(error = %e, "failed to load config");
        std::process::exit(1);
    });

    // PostgreSQL
    let db = PgPoolOptions::new()
        .max_connections(10)
        .after_connect(
            |conn: &mut sqlx::PgConnection, _meta: sqlx::pool::PoolConnectionMetadata| {
                Box::pin(async move {
                    sqlx::query("SET jit = off").execute(&mut *conn).await?;
                    Ok::<(), sqlx::Error>(())
                })
            },
        )
        .connect_with(
            PgConnectOptions::new()
                .host(&cfg.database.host)
                .port(cfg.database.port)
                .username(&cfg.database.user)
                .password(&cfg.database.password)
                .database(&cfg.database.name),
        )
        .await
        .expect("cannot connect to PostgreSQL");

    // Applies pending migrations from backend/database/migrations at startup.
    // sqlx takes a database lock, so api1 and api2 starting together is safe.
    run_startup_migrations(&db, &db_events::target(&cfg.database)).await;

    // Redis
    let redis_url = format!(
        "redis://:{}@{}:{}",
        cfg.redis.password, cfg.redis.host, cfg.redis.port
    );
    let redis_client = redis::Client::open(redis_url).expect("invalid redis settings");
    let redis = ConnectionManager::new(redis_client.clone())
        .await
        .expect("cannot connect to Redis");
    let live = api::sse::LiveHub::start(redis_client);

    let login = auth::StaffLogin::new(db.clone(), cfg.auth.jwt_secret.clone(), redis.clone());
    let portal = auth::PortalAuth::new(db.clone(), cfg.auth.jwt_secret.clone());

    let stripe = cfg
        .stripe
        .as_ref()
        .map(|s| api::StripeSettings {
            secret_key: s.secret_key.clone(),
            publishable_key: s.publishable_key.clone(),
            webhook_secret: s.webhook_secret.clone(),
            success_url: s.success_url.clone(),
            cancel_url: s.cancel_url.clone(),
        })
        .unwrap_or_default();

    // SMTP sender for staff password-reset codes, from the same [mail] settings the worker uses.
    let staff_mail = cfg.mail.as_ref().and_then(|mail| {
        let settings = api::staff_mail::StaffMailSettings {
            smtp_host: mail.smtp_host.clone(),
            smtp_port: mail.smtp_port,
            smtp_username: mail.smtp_username.clone(),
            smtp_password: mail.smtp_password.clone(),
            from_email: mail.from_email.clone(),
            from_name: mail.from_name.clone(),
        };
        match api::staff_mail::StaffMailer::new(&settings) {
            Ok(mailer) => Some(mailer),
            Err(e) => {
                error!(error = %e, "staff password reset email is disabled");
                None
            }
        }
    });
    if staff_mail.is_none() {
        tracing::warn!("no SMTP mail settings loaded; staff password reset codes cannot be emailed");
    }

    let state = Arc::new(api::ApiState {
        app_name: cfg.app.name.clone(),
        instance: env::var("INSTANCE_NAME").unwrap_or_else(|_| "local".into()),
        public_base_url: cfg.app.public_base_url.clone(),
        upload_dir: cfg.upload_dir(),
        stripe,
        db,
        redis,
        live,
        login,
        portal,
        staff_mail,
    });

    let app = api::middleware::guard(api::rest::router().layer(
        axum::middleware::from_fn_with_state(state.clone(), api::rest::maintenance_gate),
    ))
    .with_state(state);

    let addr = format!("{}:{}", cfg.server.host, cfg.server.port);
    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
    info!(%addr, "API listening");
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
    .unwrap();
}

async fn run_startup_migrations(db: &sqlx::PgPool, target: &str) {
    use std::time::Instant;

    let migrator = sqlx::migrate!("./database/migrations");
    let embedded = migrator
        .iter()
        .filter(|migration: &&sqlx::migrate::Migration| migration.migration_type.is_up_migration())
        .count();
    db_events::log("api startup: checking database migrations");
    let before = db_events::applied_migrations(db).await.unwrap_or_else(|e| {
        db_events::log(&format!("cannot read _sqlx_migrations: {e}"));
        std::process::exit(1);
    });
    let pending = db_events::pending_migrations(&migrator, &before);
    db_events::log_migration_plan(target, embedded, &before, &pending);
    for migration in &pending {
        for statement in &migration.critical {
            db_events::log(&format!(
                "WARNING: destructive statement in pending migration {:04}: {statement}",
                migration.version
            ));
        }
    }

    let started = Instant::now();
    migrator.run(db).await.unwrap_or_else(|e| {
        db_events::log(&format!("database migrations failed: {e}"));
        std::process::exit(1);
    });
    if !pending.is_empty() {
        let after = db_events::applied_migrations(db).await.unwrap_or_default();
        db_events::log_migration_result(&before, &after, &migrator, started.elapsed());
    }
}
