//! Push notifications for the signed-in staff member.

use axum::{
    extract::ws::{Message, WebSocket},
    http::StatusCode,
};
use serde::Serialize;

use crate::sse::{LiveHub, NotifyMessage};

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

/// Drives one staff notification socket: sends the unread snapshot, then forwards pushes.
pub async fn drive(mut socket: WebSocket, db: sqlx::PgPool, live: LiveHub, staff_id: String) {
    let mut incoming = live.notify.subscribe();
    let unread = unread_notes(&db, &staff_id).await;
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

async fn unread_notes(db: &sqlx::PgPool, staff_id: &str) -> Vec<NoteBody> {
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
    .fetch_all(db)
    .await
    .unwrap_or_else(|error| {
        tracing::error!(%error, "unread notifications failed");
        Vec::new()
    });
    rows.into_iter().map(NoteRow::into_body).collect()
}

/// Marks one of the staff member's notifications as read.
pub async fn mark_read(db: &sqlx::PgPool, id: &str, staff_id: String) -> StatusCode {
    let result = sqlx::query(
        r#"
        UPDATE notifications
        SET read_at = now()
        WHERE id = $1::uuid
          AND recipient_type = 'staff'
          AND recipient_id = $2::uuid
        "#,
    )
    .bind(id)
    .bind(staff_id)
    .execute(db)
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
