#[path = "config.rs"]
mod config;

use sqlx::{
    postgres::{PgConnectOptions, PgPoolOptions},
    PgPool,
};

#[tokio::main]
async fn main() {
    let cfg = config::Config::load().unwrap_or_else(|e| {
        eprintln!("failed to load config: {e}");
        std::process::exit(1);
    });

    let db = connect(&cfg.database).await.unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1);
    });

    println!("applying migrations from backend/database/migrations");
    sqlx::migrate!("./database/migrations")
        .run(&db)
        .await
        .unwrap_or_else(|e| {
            eprintln!("database migrations failed: {e}");
            std::process::exit(1);
        });
    println!("migrations applied");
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
