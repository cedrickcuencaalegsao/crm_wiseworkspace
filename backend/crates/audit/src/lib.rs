//! Audit bounded context: audit log reads and unauthorized-access alerts.
//!
//! Layers follow `crates/auth`: `domain`, `application`, `infrastructure`.

pub mod application;
pub mod domain;
pub mod infrastructure;
