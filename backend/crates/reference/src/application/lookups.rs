pub use crate::domain::lookups_rules::*;
use http::HeaderMap;
use platform::Failure;
use runtime::ApiState;

// Dropdown choices from the database.
//
// `GET /api/lookups` returns the reference lists that dropdowns show: roles,
// departments, branches, countries, lead sources, stages, proposal templates,
// services, document types, and the `lookup_options` choice lists. A signed-in
// staff member or portal client can read it.

use serde_json::{json, Value};

pub async fn lookups(state: &ApiState, headers: HeaderMap) -> Result<Value, LookupError> {
    let Some(token) = bearer(&headers) else {
        return Err(unauthorized());
    };
    let signed_in =
        state.login.verify_access(&token).is_ok() || state.portal.verify_access(&token).is_ok();
    if !signed_in {
        return Err(unauthorized());
    }

    let text: String = crate::infrastructure::lookups_queries::lookups_1(&state.db).await
    .map_err(|error| {
        tracing::error!(%error, "lookup query failed");
        Failure::new(500, json!({ "error": "internal", "message": "Could not load dropdown choices." }))
    })?;
    let value: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    Ok(value)
}
