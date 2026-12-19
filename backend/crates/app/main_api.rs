mod config;

// <<<<<<< Updated upstream
use std::{env, net::SocketAddr, sync::Arc};
// =======
// use axum::{
//     body::Body,
//     extract::State,
//     http::{Request, StatusCode},
//     routing::get,
//     Router,
// };
// use redis::aio::ConnectionManager;
// use sqlx::{
//     postgres::{PgConnectOptions, PgPoolOptions},
//     PgPool,
// };
// use std::{env, sync::Arc};
// use tower_http::{
//     request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer},
//     trace::{DefaultOnResponse, TraceLayer},
// };
// use tracing::{error, info, info_span, Level};
// use tracing_subscriber::{fmt, prelude::*, EnvFilter};
// >>>>>>> Stashed changes

use redis::aio::ConnectionManager;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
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
    sqlx::migrate!("./database/migrations")
        .run(&db)
        .await
        .expect("database migrations failed");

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

    let state = Arc::new(api::ApiState {
        app_name: cfg.app.name.clone(),
        instance: env::var("INSTANCE_NAME").unwrap_or_else(|_| "local".into()),
        db,
        redis,
        live,
        login,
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
