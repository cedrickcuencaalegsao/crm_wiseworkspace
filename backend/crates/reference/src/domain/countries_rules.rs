//! Business rules and types that do not touch the database or HTTP.

use serde::Deserialize;

#[derive(Deserialize)]
pub struct CountryQuery {
    /// `student` keeps only destination countries that have an active school.
    #[serde(default)]
    pub(crate) inquiry: String,
}
