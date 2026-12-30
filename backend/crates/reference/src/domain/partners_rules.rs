//! Business rules and types that do not touch the database or HTTP.

use serde::Deserialize;

#[derive(Deserialize)]
pub struct PartnerQuery {
    #[serde(default)]
    pub(crate) kind: String,
    #[serde(default)]
    pub(crate) q: String,
}
