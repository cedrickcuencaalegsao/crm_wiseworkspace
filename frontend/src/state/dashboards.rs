//! Dashboard payloads from `POST /api/graphql`, shown from IndexedDB first.

use dioxus::prelude::*;
use gloo_timers::future::TimeoutFuture;
use serde::{Deserialize, Serialize};

use crate::components::stat_card::StatAccent;
use crate::hooks::use_auth::use_auth;

use super::idb;

/// One staff dashboard, matching the GraphQL `Dashboard` object.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Dashboard {
    #[serde(default)]
    pub cards: Vec<DashCard>,
    #[serde(default)]
    pub series: Vec<DashSeries>,
    #[serde(default)]
    pub groups: Vec<DashGroup>,
    #[serde(default)]
    pub leads: Vec<DashLead>,
    #[serde(default)]
    pub people: Vec<DashPerson>,
    #[serde(default)]
    pub activity: Vec<DashActivity>,
    #[serde(default)]
    pub logs: Vec<DashLog>,
    #[serde(default)]
    pub ranks: Vec<DashRank>,
    #[serde(default)]
    pub links: Vec<DashLink>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DashCard {
    pub id: String,
    pub title: String,
    pub value: String,
    pub change: String,
    #[serde(default)]
    pub points: Vec<f64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DashSeries {
    pub name: String,
    #[serde(default)]
    pub points: Vec<f64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DashGroup {
    pub name: String,
    #[serde(default)]
    pub items: Vec<DashItem>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DashItem {
    pub name: String,
    #[serde(default)]
    pub value: f64,
    #[serde(default)]
    pub points: Vec<f64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DashLead {
    pub name: String,
    pub interest: String,
    pub source: String,
    pub owner: String,
    pub received: String,
    pub status: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DashPerson {
    pub role: String,
    pub name: String,
    pub label: String,
    #[serde(default)]
    pub amount: f64,
    #[serde(default)]
    pub count: i32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DashActivity {
    pub client: String,
    pub service: String,
    pub method: String,
    pub owner: String,
    #[serde(default)]
    pub amount: f64,
    pub date: String,
    pub status: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DashLog {
    pub time: String,
    pub level: String,
    pub service: String,
    pub message: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DashRank {
    pub label: String,
    pub value: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DashLink {
    pub label: String,
    #[serde(default)]
    pub count: i32,
    pub detail: String,
}

/// Stat card built from a dashboard payload. `id` stays static so drag order can store it.
#[derive(Clone, PartialEq, Debug)]
pub struct LiveStat {
    pub id: &'static str,
    pub title: String,
    pub value: String,
    pub change: String,
    pub icon: &'static str,
    pub accent: StatAccent,
    pub data: Vec<f64>,
}

const FIELDS: &str = "cards { id title value change points } series { name points } groups { name items { name value points } } leads { name interest source owner received status } people { role name label amount count } activity { client service method owner amount date status } logs { time level service message } ranks { label value } links { label count detail }";

/// How often the open dashboard asks GraphQL for a new payload.
const REFRESH_MS: u32 = 5_000;

/// Reads IndexedDB, then refreshes from GraphQL every 5 seconds while the page is mounted.
pub fn use_dashboard(id: &'static str) -> Signal<Dashboard> {
    let mut data = use_signal(Dashboard::default);
    let auth = use_auth();
    let mut generation = use_signal(|| 0u64);
    use_effect(move || {
        let mine = {
            let next = generation.peek().saturating_add(1);
            generation.set(next);
            next
        };
        // Subscribes this effect to the session so a new access token replaces the poller.
        if auth.session().is_none() {
            return;
        }
        spawn(async move {
            if !poll_is_current(&generation, mine) {
                return;
            }
            if let Some(raw) = idb::get(id).await {
                if !poll_is_current(&generation, mine) {
                    return;
                }
                if let Ok(cached) = serde_json::from_str::<Dashboard>(&raw) {
                    data.set(cached);
                }
            }
            loop {
                if !poll_is_current(&generation, mine) {
                    return;
                }
                let Some(token) = auth
                    .session()
                    .map(|session| session.access_token)
                else {
                    return;
                };
                if let Some(fresh) = fetch_dashboard(id, &token).await {
                    if !poll_is_current(&generation, mine) {
                        return;
                    }
                    if !same_dashboard(&data.peek(), &fresh) {
                        if let Ok(raw) = serde_json::to_string(&fresh) {
                            let _ = idb::put(id, &raw).await;
                        }
                        if !poll_is_current(&generation, mine) {
                            return;
                        }
                        data.set(fresh);
                    }
                }
                TimeoutFuture::new(REFRESH_MS).await;
            }
        });
    });
    data
}

fn poll_is_current(generation: &Signal<u64>, mine: u64) -> bool {
    *generation.peek() == mine
}

fn same_dashboard(current: &Dashboard, fresh: &Dashboard) -> bool {
    current == fresh
}

pub fn live_stat(
    dash: &Dashboard,
    id: &'static str,
    title: &str,
    icon: &'static str,
    accent: StatAccent,
) -> LiveStat {
    let card = dash.cards.iter().find(|card| card.id == id);
    LiveStat {
        id,
        title: card
            .map(|card| card.title.clone())
            .unwrap_or_else(|| title.to_string()),
        value: card
            .map(|card| card.value.clone())
            .unwrap_or_else(|| "0".to_string()),
        change: card
            .map(|card| card.change.clone())
            .unwrap_or_else(|| "0% from last month".to_string()),
        icon,
        accent,
        data: card
            .map(|card| card.points.clone())
            .filter(|points| !points.is_empty())
            .unwrap_or_else(|| vec![0.0; 12]),
    }
}

pub fn restore_order(saved: Option<&str>, ids: &[&'static str]) -> Vec<&'static str> {
    let mut order = Vec::new();
    if let Some(text) = saved {
        for raw in text.split(',') {
            let id = raw.trim();
            if let Some(known) = ids.iter().copied().find(|known| *known == id) {
                if !order.contains(&known) {
                    order.push(known);
                }
            }
        }
    }
    for id in ids {
        if !order.contains(id) {
            order.push(*id);
        }
    }
    order
}

pub fn restore_active(saved: Option<String>, ids: &[&'static str], fallback: &'static str) -> &'static str {
    saved
        .as_deref()
        .and_then(|id| ids.iter().copied().find(|known| *known == id.trim()))
        .unwrap_or(fallback)
}

pub fn series_points(dash: &Dashboard, name: &str) -> Vec<f64> {
    dash.series
        .iter()
        .find(|series| series.name == name)
        .map(|series| series.points.clone())
        .filter(|points| !points.is_empty())
        .unwrap_or_else(|| vec![0.0; 12])
}

pub fn group_items<'a>(dash: &'a Dashboard, name: &str) -> &'a [DashItem] {
    dash.groups
        .iter()
        .find(|group| group.name == name)
        .map(|group| group.items.as_slice())
        .unwrap_or(&[])
}

async fn fetch_dashboard(id: &str, token: &str) -> Option<Dashboard> {
    let query = format!("query {{ {id} {{ {FIELDS} }} }}");
    let response = reqwest::Client::new()
        .post(crate::api_url("/api/graphql"))
        .bearer_auth(token)
        .json(&serde_json::json!({ "query": query }))
        .send()
        .await
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    let body: serde_json::Value = response.json().await.ok()?;
    let payload = body.get("data")?.get(id)?.clone();
    serde_json::from_value(payload).ok()
}
