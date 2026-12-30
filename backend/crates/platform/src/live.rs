//! Redis publishing for live refresh hints and staff notifications.

use redis::aio::ConnectionManager;
use serde::Serialize;

use std::time::Duration;

use futures_util::StreamExt;
use tokio::sync::broadcast;

/// In-process copies of the Redis live channels.
#[derive(Clone)]
pub struct LiveHub {
    pub refresh: broadcast::Sender<String>,
    pub notify: broadcast::Sender<NotifyMessage>,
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
        let refresh_tx = refresh.clone();
        let notify_tx = notify.clone();
        tokio::spawn(async move {
            loop {
                if let Err(error) = listen(&client, &refresh_tx, &notify_tx).await {
                    tracing::error!(%error, "live redis listener stopped");
                }
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
        });
        Self { refresh, notify }
    }
}

async fn listen(
    client: &redis::Client,
    refresh: &broadcast::Sender<String>,
    notify: &broadcast::Sender<NotifyMessage>,
) -> redis::RedisResult<()> {
    let mut pubsub = client.get_async_pubsub().await?;
    pubsub.subscribe(REFRESH_CHANNEL).await?;
    pubsub.psubscribe(format!("{NOTIFY_PREFIX}*")).await?;
    let mut messages = pubsub.on_message();
    while let Some(message) = messages.next().await {
        let channel = message.get_channel_name();
        let Ok(payload) = message.get_payload::<String>() else {
            continue;
        };
        if channel == REFRESH_CHANNEL {
            let _ = refresh.send(payload);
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
