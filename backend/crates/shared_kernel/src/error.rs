use thiserror::Error;

/// Shared failure for a value that cannot be constructed.
#[derive(Debug, Error)]
pub enum Error {
    #[error("{0}")]
    Invalid(&'static str),
}
