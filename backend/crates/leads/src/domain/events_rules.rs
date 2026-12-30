//! Business rules and types that do not touch the database or HTTP.

use platform::Failure;
use serde::Deserialize;
use crate::application::leads::ErrorBody;

#[derive(Deserialize)]
pub struct NewEvent {
    #[serde(default)]
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) date: String,
    #[serde(default)]
    pub(crate) place: String,
}

#[derive(Deserialize)]
pub struct RegisterPerson {
    #[serde(default)]
    pub(crate) first_name: String,
    #[serde(default)]
    pub(crate) last_name: String,
    #[serde(default)]
    pub(crate) email: String,
    #[serde(default)]
    pub(crate) phone: String,
    #[serde(default)]
    pub(crate) interest: String,
    #[serde(default)]
    pub(crate) confirm_duplicate: bool,
    #[serde(default)]
    pub(crate) partner_institution_id: String,
}

pub fn missing_event() -> Failure {
    Failure::new(
        404,
        ErrorBody {
            error: "not_found".into(),
            message: "Event not found.".into(),
        },
    )
}
