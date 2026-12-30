//! Finance bounded context: invoices, payments, and refunds.
//!
//! Layers follow `crates/auth`: `domain`, `application`, `infrastructure`.

pub mod application;
pub mod domain;
pub mod infrastructure;
