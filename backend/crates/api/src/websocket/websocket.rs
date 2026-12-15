//! Push notifications for the signed-in staff member.

use std::sync::Arc;

use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Path, Query, State,
    },
    http::{HeaderMap, StatusCode},
    response::Response,
    routing::{get, post},
    Router,
};
use serde::Deserialize;
use serde::Serialize;

use crate::sse::{self, NotifyMessage};
use crate::ApiState;

pub fn routes() -> Router<Arc<ApiState>> {
    Router::new()
        .route("/notifications/ws", get(connect))
        .route("/notifications/{id}/read", post(mark_read))
}

#[derive(Deserialize)]
struct TokenQuery {
    access_token: String,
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
struct NoteBody {
    id: String,
    kind: String,
    title: String,
    body: String,
    link: String,
    #[serde(rename = "createdAt")]
    created_at: String,
}

#[derive(Serialize)]
struct Snapshot {
    #[serde(rename = "type")]
    message_type: &'static str,
    items: Vec<NoteBody>,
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

async fn connect(
    State(state): State<Arc<ApiState>>,
    Query(query): Query<TokenQuery>,
    upgrade: WebSocketUpgrade,
) -> Result<Response, StatusCode> {
    let identity = state
        .login
        .verify_access(query.access_token.trim())
        .map_err(|_| StatusCode::UNAUTHORIZED)?;
    let staff_id = identity.staff_id.to_string();
    Ok(upgrade.on_upgrade(move |socket| drive(socket, state, staff_id)))
}

async fn drive(mut socket: WebSocket, state: Arc<ApiState>, staff_id: String) {
    let mut incoming = state.live.notify.subscribe();
    let unread = unread_notes(&state, &staff_id).await;
    let snapshot = Snapshot {
        message_type: "snapshot",
        items: unread,
    };
    let Ok(payload) = serde_json::to_string(&snapshot) else {
        return;
    };
    if socket.send(Message::Text(payload.into())).await.is_err() {
        return;
    }
    loop {
        tokio::select! {
            frame = socket.recv() => {
                match frame {
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Err(_)) => break,
                    _ => {}
                }
            }
            pushed = incoming.recv() => {
                match pushed {
                    Ok(message) if message.staff_id == staff_id => {
                        if forward(&mut socket, message).await.is_err() {
                            break;
                        }
                    }
                    Ok(_) => {}
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
        }
    }
}

async fn forward(socket: &mut WebSocket, message: NotifyMessage) -> Result<(), axum::Error> {
    socket.send(Message::Text(message.body.into())).await
}

async fn unread_notes(state: &ApiState, staff_id: &str) -> Vec<NoteBody> {
    let rows = sqlx::query_as::<_, NoteRow>(
        r#"
        SELECT id::text AS id,
               kind,
               title,
               COALESCE(body, '') AS body,
               COALESCE(link, '') AS link,
               to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS created_at
        FROM notifications
        WHERE recipient_type = 'staff'
          AND recipient_id = $1::uuid
          AND read_at IS NULL
        ORDER BY created_at DESC, id DESC
        LIMIT 50
        "#,
    )
    .bind(staff_id)
    .fetch_all(&state.db)
    .await
    .unwrap_or_else(|error| {
        tracing::error!(%error, "unread notifications failed");
        Vec::new()
    });
    rows.into_iter().map(NoteRow::into_body).collect()
}

async fn mark_read(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> StatusCode {
    let Some(token) = sse::bearer(&headers) else {
        return StatusCode::UNAUTHORIZED;
    };
    let Ok(identity) = state.login.verify_access(&token) else {
        return StatusCode::UNAUTHORIZED;
    };
    let result = sqlx::query(
        r#"
        UPDATE notifications
        SET read_at = now()
        WHERE id = $1::uuid
          AND recipient_type = 'staff'
          AND recipient_id = $2::uuid
        "#,
    )
    .bind(&id)
    .bind(identity.staff_id.to_string())
    .execute(&state.db)
    .await;
    match result {
        Ok(done) if done.rows_affected() > 0 => StatusCode::NO_CONTENT,
        Ok(_) => StatusCode::NOT_FOUND,
        Err(error) => {
            tracing::error!(%error, "mark notification read failed");
            StatusCode::INTERNAL_SERVER_ERROR
        }
    }
}

/// Writes one staff notification and pushes it on the websocket channel.
pub async fn notify_staff(
    state: &ApiState,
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
    .fetch_one(&state.db)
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
    sse::publish_notification(&state.redis, recipient_id, &payload).await;
}

impl NoteRow {
    fn into_body(self) -> NoteBody {
        NoteBody {
            id: self.id,
            kind: self.kind,
            title: self.title,
            body: self.body,
            link: self.link,
            created_at: self.created_at,
        }
    }
}
