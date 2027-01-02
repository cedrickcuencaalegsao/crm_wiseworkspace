//! Redis publishing for live refresh hints and staff notifications.

use redis::aio::ConnectionManager;
use serde::Serialize;

use std::time::Duration;

use futures_util::StreamExt;
use tokio::sync::broadcast;

/// One portal chat change, already parsed from Redis.
#[derive(Clone, Debug)]
pub struct ChatEvent {
    pub conversation_id: String,
    pub client_id: String,
    pub staff_ids: Vec<String>,
    /// What changed: "client_message", "staff_reply", or "read".
    pub source: String,
    /// Id of the portal notification created for a staff reply, if any.
    pub notice_id: String,
    /// True for a presence change (someone went online or offline).
    pub presence: bool,
    /// For presence changes: "staff" or "client".
    pub who: String,
    /// For presence changes: whether the person is now online.
    pub online: bool,
}

/// In-process copies of the Redis live channels.
#[derive(Clone)]
pub struct LiveHub {
    pub refresh: broadcast::Sender<String>,
    pub notify: broadcast::Sender<NotifyMessage>,
    /// Portal chat events (ids only), delivered to staff over the
    /// notification WebSocket and to portal clients over SSE.
    pub chat: broadcast::Sender<ChatEvent>,
}

/// One notification already serialized for the websocket.
#[derive(Clone, Debug)]
pub struct NotifyMessage {
    pub staff_id: String,
    pub body: String,
}

impl LiveHub {
    /// Subscribes to Redis and fans messages out to the API process.
    pub fn start(client: redis::Client) -> Self {
        let (refresh, _) = broadcast::channel(64);
        let (notify, _) = broadcast::channel(64);
        let (chat, _) = broadcast::channel(64);
        let chat_tx = chat.clone();
        let refresh_tx = refresh.clone();
        let notify_tx = notify.clone();
        tokio::spawn(async move {
            loop {
                if let Err(error) = listen(&client, &refresh_tx, &notify_tx, &chat_tx).await {
                    tracing::error!(%error, "live redis listener stopped");
                }
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
        });
        Self { refresh, notify, chat }
    }
}

async fn listen(
    client: &redis::Client,
    refresh: &broadcast::Sender<String>,
    notify: &broadcast::Sender<NotifyMessage>,
    chat: &broadcast::Sender<ChatEvent>,
) -> redis::RedisResult<()> {
    let mut pubsub = client.get_async_pubsub().await?;
    pubsub.subscribe(REFRESH_CHANNEL).await?;
    pubsub.psubscribe(format!("{NOTIFY_PREFIX}*")).await?;
    pubsub.subscribe(CHAT_CHANNEL).await?;
    let mut messages = pubsub.on_message();
    while let Some(message) = messages.next().await {
        let channel = message.get_channel_name();
        let Ok(payload) = message.get_payload::<String>() else {
            continue;
        };
        if channel == REFRESH_CHANNEL {
            let _ = refresh.send(payload);
        } else if channel == CHAT_CHANNEL {
            if let Some(event) = parse_chat(&payload) {
                let _ = chat.send(event);
            }
        } else if let Some(staff_id) = channel.strip_prefix(NOTIFY_PREFIX) {
            let _ = notify.send(NotifyMessage {
                staff_id: staff_id.to_owned(),
                body: payload,
            });
        }
    }
    Ok(())
}

const REFRESH_CHANNEL: &str = "crm:refresh";
const NOTIFY_PREFIX: &str = "crm:notify:";
const CHAT_CHANNEL: &str = "crm:chat";

fn parse_chat(payload: &str) -> Option<ChatEvent> {
    let value: serde_json::Value = serde_json::from_str(payload).ok()?;
    let text = |key: &str| value.get(key).and_then(|item| item.as_str()).map(str::to_owned);
    Some(ChatEvent {
        conversation_id: text("conversation_id").unwrap_or_default(),
        client_id: text("client_id")?,
        staff_ids: value
            .get("staff_ids")
            .and_then(|item| item.as_array())
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default(),
        source: text("source").unwrap_or_default(),
        notice_id: text("notice_id").unwrap_or_default(),
        presence: text("type").as_deref() == Some("presence"),
        who: text("who").unwrap_or_default(),
        online: value.get("online").and_then(|item| item.as_bool()).unwrap_or(false),
    })
}

/// Publishes one portal chat change on `crm:chat`.
pub async fn publish_chat(redis: &ConnectionManager, payload: &str) {
    let mut conn = redis.clone();
    if let Err(error) = redis::cmd("PUBLISH")
        .arg(CHAT_CHANNEL)
        .arg(payload)
        .query_async::<i64>(&mut conn)
        .await
    {
        tracing::error!(%error, "chat event publish failed");
    }
}

/// Payload that tells browsers the server entered maintenance.
pub const DEPLOY_MAINTENANCE: &str = r#"{"resource":"deploy","state":"maintenance"}"#;
/// Payload that tells browsers the update or maintenance finished.
pub const DEPLOY_UPDATED: &str = r#"{"resource":"deploy","state":"updated"}"#;

/// Publishes a deploy/maintenance signal on `crm:refresh`.
/// Every API instance forwards it to its SSE clients.
pub async fn publish_deploy_state(redis: &ConnectionManager, maintenance: bool) {
    let payload = if maintenance {
        DEPLOY_MAINTENANCE
    } else {
        DEPLOY_UPDATED
    };
    let mut conn = redis.clone();
    if let Err(error) = redis::cmd("PUBLISH")
        .arg(REFRESH_CHANNEL)
        .arg(payload)
        .query_async::<i64>(&mut conn)
        .await
    {
        tracing::error!(%error, "deploy state publish failed");
    }
}

pub async fn publish_refresh(redis: &ConnectionManager) {
    let mut conn = redis.clone();
    if let Err(error) = redis::cmd("PUBLISH")
        .arg(REFRESH_CHANNEL)
        .arg(r#"{"resource":"leads"}"#)
        .query_async::<i64>(&mut conn)
        .await
    {
        tracing::error!(%error, "lead refresh publish failed");
    }
}

pub async fn publish_notification(redis: &ConnectionManager, staff_id: &str, body: &str) {
    let mut conn = redis.clone();
    let channel = format!("{NOTIFY_PREFIX}{staff_id}");
    if let Err(error) = redis::cmd("PUBLISH")
        .arg(channel)
        .arg(body)
        .query_async::<i64>(&mut conn)
        .await
    {
        tracing::error!(%error, "notification publish failed");
    }
}

#[derive(sqlx::FromRow)]
struct NoteRow {
    id: String,
    kind: String,
    title: String,
    body: String,
    link: String,
    created_at: String,
}

#[derive(Serialize)]
struct Push {
    #[serde(rename = "type")]
    message_type: &'static str,
    id: String,
    kind: String,
    title: String,
    body: String,
    link: String,
    #[serde(rename = "createdAt")]
    created_at: String,
}

/// Writes one staff notification and pushes it on the websocket channel.
pub async fn notify_staff(
    db: &sqlx::PgPool,
    redis: &ConnectionManager,
    recipient_id: &str,
    kind: &str,
    title: &str,
    body: &str,
    link: &str,
) {
    let inserted = sqlx::query_as::<_, NoteRow>(
        r#"
        INSERT INTO notifications (recipient_type, recipient_id, kind, title, body, link)
        VALUES ('staff', $1::uuid, $2, $3, $4, $5)
        RETURNING id::text AS id,
                  kind,
                  title,
                  COALESCE(body, '') AS body,
                  COALESCE(link, '') AS link,
                  to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS created_at
        "#,
    )
    .bind(recipient_id)
    .bind(kind)
    .bind(title)
    .bind(body)
    .bind(link)
    .fetch_one(db)
    .await;
    let row = match inserted {
        Ok(row) => row,
        Err(error) => {
            tracing::error!(%error, "notification insert failed");
            return;
        }
    };
    let push = Push {
        message_type: "notification",
        id: row.id,
        kind: row.kind,
        title: row.title,
        body: row.body,
        link: row.link,
        created_at: row.created_at,
    };
    let Ok(payload) = serde_json::to_string(&push) else {
        return;
    };
    publish_notification(redis, recipient_id, &payload).await;
}

/// A notification row that is already stored, ready to push live.
#[derive(sqlx::FromRow)]
struct StoredNote {
    id: String,
    recipient_type: String,
    recipient_id: String,
    kind: String,
    title: String,
    body: String,
    link: String,
    created_at: String,
    /// For portal rows: the client whose portal stream should receive it.
    client_id: Option<String>,
}

/// Pushes notifications that were stored by another context and committed.
///
/// Staff rows go to that staff member on the notification WebSocket channel.
/// Portal rows go on the chat channel as a portal notification, which the
/// portal SSE stream delivers to that client as a `notification` event.
/// Call this only after the insert has committed.
pub async fn publish_stored_notifications(
    db: &sqlx::PgPool,
    redis: &ConnectionManager,
    ids: &[String],
) {
    if ids.is_empty() {
        return;
    }
    let rows = sqlx::query_as::<_, StoredNote>(
        r#"
        SELECT n.id::text AS id,
               n.recipient_type,
               n.recipient_id::text AS recipient_id,
               n.kind,
               n.title,
               COALESCE(n.body, '') AS body,
               COALESCE(n.link, '') AS link,
               to_char(n.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS created_at,
               pu.client_id::text AS client_id
        FROM notifications n
        LEFT JOIN portal_users pu
               ON n.recipient_type = 'portal' AND pu.id = n.recipient_id
        WHERE n.id::text = ANY($1)
        "#,
    )
    .bind(ids)
    .fetch_all(db)
    .await;
    let rows = match rows {
        Ok(rows) => rows,
        Err(error) => {
            tracing::error!(%error, "stored notification lookup failed");
            return;
        }
    };
    for row in rows {
        if row.recipient_type == "staff" {
            let push = Push {
                message_type: "notification",
                id: row.id,
                kind: row.kind,
                title: row.title,
                body: row.body,
                link: row.link,
                created_at: row.created_at,
            };
            if let Ok(payload) = serde_json::to_string(&push) {
                publish_notification(redis, &row.recipient_id, &payload).await;
            }
        } else if row.recipient_type == "portal" {
            let Some(client_id) = row.client_id else {
                continue;
            };
            let payload = serde_json::json!({
                "type": "chat",
                "conversation_id": "",
                "client_id": client_id,
                "staff_ids": [],
                "source": "portal_notification",
                "notice_id": row.id,
            });
            publish_chat(redis, &payload.to_string()).await;
        }
    }
}
