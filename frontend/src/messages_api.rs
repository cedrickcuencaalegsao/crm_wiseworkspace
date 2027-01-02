//! Staff messaging API: portal conversations with clients.

use serde::Deserialize;

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct ConversationItem {
    pub id: String,
    pub client_id: String,
    pub client_name: String,
    #[serde(default)]
    pub branch: String,
    #[serde(default)]
    pub consultant_name: String,
    #[serde(default)]
    pub last_message: String,
    #[serde(default)]
    pub last_direction: String,
    #[serde(default)]
    pub last_message_at: String,
    #[serde(default)]
    pub unread_count: i64,
    /// True while the client has the portal open with its live stream.
    #[serde(default)]
    pub client_online: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct ConversationList {
    pub items: Vec<ConversationItem>,
    #[serde(default)]
    pub unread_count: i64,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct StaffMessage {
    pub id: String,
    pub direction: String,
    pub sender_name: String,
    pub body: String,
    pub created_at: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct StaffThread {
    pub id: String,
    pub client_name: String,
    #[serde(default)]
    pub consultant_name: String,
    pub messages: Vec<StaffMessage>,
    #[serde(default)]
    pub unread_count: i64,
    #[serde(default)]
    pub client_online: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct UnreadCount {
    #[serde(default)]
    pub unread_count: i64,
}

async fn failure(response: reqwest::Response) -> String {
    if response.status().as_u16() == 401 {
        return "Your session expired. Sign in again.".to_owned();
    }
    let value = response.json::<serde_json::Value>().await.ok();
    value
        .and_then(|value| {
            value
                .get("message")
                .and_then(|item| item.as_str())
                .map(str::to_owned)
        })
        .unwrap_or_else(|| "Could not load messages.".to_owned())
}

async fn get<T: for<'de> Deserialize<'de>>(path: &str, token: &str) -> Result<T, String> {
    let response = reqwest::Client::new()
        .get(crate::api_url(path))
        .bearer_auth(token)
        .send()
        .await
        .map_err(|_| "Can't reach the server. Please try again.".to_owned())?;
    if !response.status().is_success() {
        return Err(failure(response).await);
    }
    response
        .json::<T>()
        .await
        .map_err(|_| "Could not read the messages response.".to_owned())
}

async fn post<T: for<'de> Deserialize<'de>>(
    path: &str,
    token: &str,
    body: serde_json::Value,
) -> Result<T, String> {
    let response = reqwest::Client::new()
        .post(crate::api_url(path))
        .bearer_auth(token)
        .json(&body)
        .send()
        .await
        .map_err(|_| "Can't reach the server. Please try again.".to_owned())?;
    if !response.status().is_success() {
        return Err(failure(response).await);
    }
    response
        .json::<T>()
        .await
        .map_err(|_| "Could not read the messages response.".to_owned())
}

pub async fn fetch_conversations(token: &str) -> Result<ConversationList, String> {
    get("/api/messages/conversations", token).await
}

/// Opens a thread. The server marks the client's messages in it as read.
pub async fn open_thread(token: &str, id: &str) -> Result<StaffThread, String> {
    get(&format!("/api/messages/conversations/{id}"), token).await
}

pub async fn reply(token: &str, id: &str, body: &str) -> Result<StaffMessage, String> {
    post(
        &format!("/api/messages/conversations/{id}/messages"),
        token,
        serde_json::json!({ "body": body }),
    )
    .await
}

pub async fn fetch_unread(token: &str) -> Result<i64, String> {
    get::<UnreadCount>("/api/messages/unread", token)
        .await
        .map(|count| count.unread_count)
}
