//! Shared request state passed to every use case: database, Redis, login services,
//! mail, and live updates.

mod state;

pub use platform::{Failure, FileDownload};
pub use state::ApiState;
