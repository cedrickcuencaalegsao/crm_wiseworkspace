mod config;

use axum::{
    body::Body,
    extract::State,
    http::{Request, StatusCode},
    routing::get,
    Router,
};
use redis::aio::ConnectionManager;
use sqlx::{
    postgres::{PgConnectOptions, PgPoolOptions},
    PgPool,
};
use std::{env, sync::Arc};
use tower_http::{
    request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer},
    trace::{DefaultOnResponse, TraceLayer},
};
use tracing::{error, info, info_span, Level};
use tracing_subscriber::{fmt, prelude::*, EnvFilter};

// Everything here is either a connection or read-only config.
// No per-instance data, so any instance can be stopped or restarted at any time.
struct AppState {
    app_name: String,
    instance: String,
    db: PgPool,
    redis: ConnectionManager,
}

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
    let redis = ConnectionManager::new(redis_client)
        .await
        .expect("cannot connect to Redis");

    let state = Arc::new(AppState {
        app_name: cfg.app.name.clone(),
        instance: env::var("INSTANCE_NAME").unwrap_or_else(|_| "local".into()),
        db,
        redis,
    });

    let app = Router::new()
        .route("/api/hello", get(hello))
        .route("/api/health", get(health))
        .with_state(state)
        .layer(PropagateRequestIdLayer::x_request_id())
        .layer(
            TraceLayer::new_for_http()
                .make_span_with(|req: &Request<Body>| {
                    let request_id = req
                        .headers()
                        .get("x-request-id")
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or("-");
                    info_span!(
                        "http_request",
                        method = %req.method(),
                        path = %req.uri().path(),
                        request_id = %request_id,
                    )
                })
                .on_response(DefaultOnResponse::new().level(Level::INFO)),
        )
        .layer(SetRequestIdLayer::x_request_id(MakeRequestUuid));

    let addr = format!("{}:{}", cfg.server.host, cfg.server.port);
    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
    info!(%addr, "API listening");
    axum::serve(listener, app).await.unwrap();
}

/// The counter lives in Redis, so api1 and api2 share it.
async fn hello(State(s): State<Arc<AppState>>) -> Result<String, StatusCode> {
    let mut redis = s.redis.clone();
    let hits: i64 = redis::cmd("INCR")
        .arg("hello:hits")
        .query_async(&mut redis)
        .await
        .map_err(|e| {
            error!(error = %e, "redis INCR failed");
            StatusCode::SERVICE_UNAVAILABLE
        })?;

    info!(instance = %s.instance, hits, "handling hello");
    Ok(format!(
        "Hello World from {} (served by {}, total hits across all instances: {})",
        s.app_name, s.instance, hits
    ))
}

/// Healthy only if both databases answer.
async fn health(State(s): State<Arc<AppState>>) -> Result<&'static str, StatusCode> {
    sqlx::query("SELECT 1").execute(&s.db).await.map_err(|e| {
        error!(error = %e, "postgres health check failed");
        StatusCode::SERVICE_UNAVAILABLE
    })?;

    let mut redis = s.redis.clone();
    let _: String = redis::cmd("PING")
        .query_async(&mut redis)
        .await
        .map_err(|e| {
            error!(error = %e, "redis health check failed");
            StatusCode::SERVICE_UNAVAILABLE
        })?;

    Ok("ok")
}
