//! Clients bounded context: the client portal journey, documents, billing, and profile.
//!
//! Layers follow `crates/auth`: `domain`, `application`, `infrastructure`.

pub mod application;
pub mod domain;
pub mod infrastructure;

/// Public entry points for Client management, wired to PostgreSQL.
pub mod client_management;
