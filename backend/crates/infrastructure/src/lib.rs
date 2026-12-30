//! Infrastructure workers: background and live-delivery code shared by the
//! api and worker binaries.
//!
//! Each child folder of `backend/crates/infrastructure` is one worker area:
//! - `exports/`: exports and reports workers (CSV, Excel, PDF files)
//! - `email/`: email services worker (queued mail) and staff SMTP mail
//! - `database/`: database workers (migration logging and confirmations)
//! - `storage/`: storage worker for uploaded files and images
//! - `telemetry/`: telemetry worker (tracing setup)
//! - `backup/`: automatic database backup every 1 hour of uptime
//! - `sse/`: SSE live refresh streams and the Redis live hub
//! - `websocket/`: WebSocket staff notification pushes

#[path = "../exports/mod.rs"]
pub mod exports;

#[path = "../email/mod.rs"]
pub mod email;

#[path = "../database/mod.rs"]
pub mod database;

#[path = "../storage/mod.rs"]
pub mod storage;

#[path = "../telemetry/mod.rs"]
pub mod telemetry;

#[path = "../backup/mod.rs"]
pub mod backup;

#[path = "../sse/mod.rs"]
pub mod sse;

#[path = "../websocket/mod.rs"]
pub mod websocket;
