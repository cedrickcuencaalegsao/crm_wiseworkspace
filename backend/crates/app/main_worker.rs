//! Worker binary: starts the background workers.
//!
//! The worker code lives in the `infrastructure` crate:
//! - `infrastructure::email`: mail worker that sends queued emails from the
//!   `jobs` table through Mailtrap.
//! - `infrastructure::backup`: automatic database backup every 1 hour of uptime.
//!
//! This file only loads the configuration, opens the database pool, and starts
//! those workers.

#[path = "config.rs"]
mod config;

use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use tracing::error;

#[tokio::main]
async fn main() {
    infrastructure::telemetry::init_tracing();

    let cfg = config::Config::load().unwrap_or_else(|e| {
        error!(error = %e, "failed to load config");
        std::process::exit(1);
    });
    let mail_cfg = cfg.require_mail().unwrap_or_else(|e| {
        error!(error = %e, "mail worker cannot start");
        std::process::exit(1);
    });
    let mail = infrastructure::email::MailSettings {
        smtp_host: mail_cfg.smtp_host.clone(),
        smtp_port: mail_cfg.smtp_port,
        smtp_username: mail_cfg.smtp_username.clone(),
        smtp_password: mail_cfg.smtp_password.clone(),
        from_email: mail_cfg.from_email.clone(),
        from_name: mail_cfg.from_name.clone(),
    };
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

    let backup = infrastructure::backup::BackupSettings {
        host: cfg.database.host.clone(),
        port: cfg.database.port,
        name: cfg.database.name.clone(),
        user: cfg.database.user.clone(),
        password: cfg.database.password.clone(),
    };
    tokio::spawn(infrastructure::backup::run(backup));

    infrastructure::email::run_mail_worker(db, &mail, public_base_url).await;
}
