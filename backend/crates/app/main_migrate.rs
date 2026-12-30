#[path = "config.rs"]
mod config;
use infrastructure::database::db_events;

use std::time::Instant;

use sqlx::{
    postgres::{PgConnectOptions, PgPoolOptions},
    PgPool,
};

#[tokio::main]
async fn main() {
    let started = Instant::now();
    db_events::log("migrate started");

    let cfg = config::Config::load().unwrap_or_else(|e| {
        db_events::log(&format!("failed to load config: {e}"));
        std::process::exit(1);
    });

    let db = connect(&cfg.database).await.unwrap_or_else(|e| {
        db_events::log(&e);
        std::process::exit(1);
    });

    if let Err(e) = run(&db, &db_events::target(&cfg.database.host, cfg.database.port, &cfg.database.name), &cfg.database.name).await {
        db_events::log(&format!("database migrations failed: {e}"));
        std::process::exit(1);
    }
    db_events::log(&format!(
        "migrate finished in {:.2}s",
        started.elapsed().as_secs_f64()
    ));
}

async fn run(db: &PgPool, target: &str, db_name: &str) -> Result<(), String> {
    let migrator = sqlx::migrate!("./database/migrations");
    let embedded = migrator
        .iter()
        .filter(|migration: &&sqlx::migrate::Migration| migration.migration_type.is_up_migration())
        .count();

    db_events::log("reading applied migrations from backend/database/migrations");
    let before = db_events::applied_migrations(db)
        .await
        .map_err(|e: sqlx::Error| format!("cannot read _sqlx_migrations: {e}"))?;
    let pending = db_events::pending_migrations(&migrator, &before);
    db_events::log_migration_plan(target, embedded, &before, &pending);
    if pending.is_empty() {
        return Ok(());
    }

    let critical: Vec<(i64, &String)> = pending
        .iter()
        .flat_map(|migration: &db_events::PendingMigration<'_>| {
            migration
                .critical
                .iter()
                .map(move |statement: &String| (migration.version, statement))
        })
        .collect();
    if !critical.is_empty() {
        db_events::log(&format!(
            "WARNING: {} destructive statement(s) in pending migrations on {target}:",
            critical.len()
        ));
        for (version, statement) in &critical {
            db_events::log(&format!("  {version:04} {statement}"));
        }
        db_events::confirm("apply these destructive migrations", db_name)?;
    }

    let apply_started = Instant::now();
    db_events::log(&format!("applying {} pending migration(s)", pending.len()));
    migrator
        .run(db)
        .await
        .map_err(|e: sqlx::migrate::MigrateError| e.to_string())?;

    let after = db_events::applied_migrations(db)
        .await
        .map_err(|e: sqlx::Error| format!("cannot read _sqlx_migrations: {e}"))?;
    db_events::log_migration_result(&before, &after, &migrator, apply_started.elapsed());
    Ok(())
}

async fn connect(db: &config::DatabaseConfig) -> Result<PgPool, String> {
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
        .map_err(|e| format!("cannot connect to PostgreSQL: {e}"))
}
