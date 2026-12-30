//! Dropdown choices loaded from the database (GET /api/lookups).
//!
//! Components call use_lookups and read the list they need. Until the
//! response arrives the lists are empty, so a dropdown never shows options
//! that are not in the database.

use std::collections::HashMap;

use dioxus::prelude::*;
use serde::Deserialize;

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct LookupItem {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub code: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub iso2: String,
    #[serde(default)]
    pub dial_code: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Lookups {
    #[serde(default)]
    pub roles: Vec<LookupItem>,
    #[serde(default)]
    pub departments: Vec<LookupItem>,
    #[serde(default)]
    pub branches: Vec<LookupItem>,
    #[serde(default)]
    pub countries: Vec<LookupItem>,
    #[serde(default)]
    pub lead_sources: Vec<LookupItem>,
    #[serde(default)]
    pub lead_stages: Vec<LookupItem>,
    #[serde(default)]
    pub client_stages: Vec<LookupItem>,
    #[serde(default)]
    pub proposal_templates: Vec<LookupItem>,
    #[serde(default)]
    pub services: Vec<LookupItem>,
    #[serde(default)]
    pub document_types: Vec<LookupItem>,
    #[serde(default)]
    pub options: HashMap<String, Vec<LookupItem>>,
}

impl Lookups {
    /// Choice list stored in lookup_options for one dropdown.
    pub fn choices(&self, kind: &str) -> Vec<(String, String)> {
        self.options
            .get(kind)
            .map(|items| {
                items
                    .iter()
                    .map(|item| (item.code.clone(), item.name.clone()))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn lead_source_names(&self) -> Vec<String> {
        self.lead_sources.iter().map(|s| s.name.clone()).collect()
    }

    pub fn lead_source_options(&self) -> Vec<(String, String)> {
        self.lead_sources
            .iter()
            .map(|s| (s.name.clone(), s.name.clone()))
            .collect()
    }

    pub fn lead_stage_names(&self) -> Vec<String> {
        self.lead_stages.iter().map(|s| s.name.clone()).collect()
    }

    pub fn client_stage_names(&self) -> Vec<String> {
        self.client_stages.iter().map(|s| s.name.clone()).collect()
    }

    pub fn proposal_template_names(&self) -> Vec<String> {
        self.proposal_templates
            .iter()
            .map(|s| s.name.clone())
            .collect()
    }
}

async fn fetch_lookups(token: &str) -> Result<Lookups, String> {
    let response = reqwest::Client::new()
        .get(crate::api_url("/api/lookups"))
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !response.status().is_success() {
        return Err(format!("lookups failed: {}", response.status()));
    }
    response.json::<Lookups>().await.map_err(|e| e.to_string())
}

/// Loads the dropdown choices once for this component, using the staff session
/// or, when there is none, the client portal session.
pub fn use_lookups() -> Signal<Lookups> {
    let auth = crate::hooks::use_auth::use_auth();
    let mut data = use_signal(Lookups::default);
    use_effect(move || {
        let token = auth
            .session()
            .map(|session| session.access_token)
            .or_else(|| auth.client().map(|session| session.access_token));
        let Some(token) = token else {
            return;
        };
        spawn(async move {
            if let Ok(lookups) = fetch_lookups(&token).await {
                data.set(lookups);
            }
        });
    });
    data
}
