//! Leads bounded context: leads, lead comments, assignments, schedules,
//! engagements, conversion, and marketing events.
//!
//! Layers follow `crates/auth`: `domain`, `application`, `infrastructure`.

pub mod application;
pub mod domain;
pub mod infrastructure;
