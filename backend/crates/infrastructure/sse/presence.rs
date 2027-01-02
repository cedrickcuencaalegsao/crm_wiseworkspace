//! Presence worker: who is online in messaging.
//!
//! A person is online while at least one of their live connections is open:
//! staff on the notification WebSocket (`/api/notifications/ws`), portal
//! clients on the portal SSE stream (`/api/portal/events`).
//!
//! Connections are kept in Redis so both API instances see the same state.
//! Each connection is one member of a sorted set, scored by the time its
//! heartbeat runs out. A connection that disappears without closing (crash,
//! lost network) stops refreshing and drops out after `TTL_SECS`.
//!
//! When a person goes from offline to online, or back, a presence event is
//! published on the chat channel (`crm:chat`) so the other side updates live.

use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::task::{Context, Poll};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use futures_util::Stream;
use redis::aio::ConnectionManager;

/// Seconds before a connection that stopped refreshing counts as gone.
const TTL_SECS: u64 = 45;
/// How often an open connection refreshes its entry.
const HEARTBEAT_SECS: u64 = 15;

static NEXT_CONN: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Party {
    Staff,
    Client,
}

impl Party {
    fn key(self, id: &str) -> String {
        match self {
            Party::Staff => format!("crm:presence:staff:{id}"),
            Party::Client => format!("crm:presence:client:{id}"),
        }
    }
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn conn_id() -> String {
    let n = NEXT_CONN.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{nanos}-{n}")
}

async fn count_live(redis: &ConnectionManager, key: &str) -> i64 {
    let mut conn = redis.clone();
    let now = now_secs();
    let _: Result<i64, _> = redis::cmd("ZREMRANGEBYSCORE")
        .arg(key)
        .arg("-inf")
        .arg(now)
        .query_async(&mut conn)
        .await;
    redis::cmd("ZCARD")
        .arg(key)
        .query_async::<i64>(&mut conn)
        .await
        .unwrap_or(0)
}

/// True when this person has at least one live connection.
pub async fn is_online(redis: &ConnectionManager, party: Party, id: &str) -> bool {
    if id.is_empty() {
        return false;
    }
    count_live(redis, &party.key(id)).await > 0
}

/// Online flags for several people of the same kind, in the same order.
pub async fn online_flags(redis: &ConnectionManager, party: Party, ids: &[String]) -> Vec<bool> {
    let mut out = Vec::with_capacity(ids.len());
    for id in ids {
        out.push(is_online(redis, party, id).await);
    }
    out
}

/// Registers one open live connection. Drop the returned guard when the
/// connection closes; dropping removes it and announces offline when it was
/// the person's last connection.
pub async fn connect(
    redis: &ConnectionManager,
    db: &sqlx::PgPool,
    party: Party,
    id: &str,
) -> PresenceGuard {
    let key = party.key(id);
    let conn_id = conn_id();
    let before = count_live(redis, &key).await;
    let mut conn = redis.clone();
    let added: Result<i64, _> = redis::cmd("ZADD")
        .arg(&key)
        .arg(now_secs() + TTL_SECS)
        .arg(&conn_id)
        .query_async(&mut conn)
        .await;
    if let Err(error) = added {
        tracing::error!(%error, "presence register failed");
    }
    // Keep the key from lingering forever if a process dies.
    let _: Result<i64, _> = redis::cmd("EXPIRE")
        .arg(&key)
        .arg(TTL_SECS * 4)
        .query_async(&mut conn)
        .await;
    if before == 0 {
        announce(redis, db, party, id, true).await;
    }

    let beat_redis = redis.clone();
    let beat_key = key.clone();
    let beat_member = conn_id.clone();
    let heartbeat = tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(HEARTBEAT_SECS)).await;
            let mut conn = beat_redis.clone();
            // XX: never re-add a connection that was already removed.
            let refreshed: Result<i64, _> = redis::cmd("ZADD")
                .arg(&beat_key)
                .arg("XX")
                .arg(now_secs() + TTL_SECS)
                .arg(&beat_member)
                .query_async(&mut conn)
                .await;
            if refreshed.is_ok() {
                let _: Result<i64, _> = redis::cmd("EXPIRE")
                    .arg(&beat_key)
                    .arg(TTL_SECS * 4)
                    .query_async(&mut conn)
                    .await;
            }
        }
    });

    PresenceGuard {
        redis: redis.clone(),
        db: db.clone(),
        party,
        id: id.to_owned(),
        key,
        conn_id,
        heartbeat,
    }
}

pub struct PresenceGuard {
    redis: ConnectionManager,
    db: sqlx::PgPool,
    party: Party,
    id: String,
    key: String,
    conn_id: String,
    heartbeat: tokio::task::JoinHandle<()>,
}

impl Drop for PresenceGuard {
    fn drop(&mut self) {
        self.heartbeat.abort();
        let redis = self.redis.clone();
        let db = self.db.clone();
        let party = self.party;
        let id = self.id.clone();
        let key = self.key.clone();
        let conn_id = self.conn_id.clone();
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return;
        };
        runtime.spawn(async move {
            let mut conn = redis.clone();
            let _: Result<i64, _> = redis::cmd("ZREM")
                .arg(&key)
                .arg(&conn_id)
                .query_async(&mut conn)
                .await;
            if count_live(&redis, &key).await == 0 {
                announce(&redis, &db, party, &id, false).await;
            }
        });
    }
}

/// Publishes a presence change to the people who chat with this person.
async fn announce(redis: &ConnectionManager, db: &sqlx::PgPool, party: Party, id: &str, online: bool) {
    match party {
        Party::Client => {
            let staff_ids = staff_for_client(db, id).await;
            let payload = serde_json::json!({
                "type": "presence",
                "conversation_id": "",
                "client_id": id,
                "staff_ids": staff_ids,
                "source": "presence",
                "who": "client",
                "online": online,
            });
            crate::sse::publish_chat(redis, &payload.to_string()).await;
        }
        Party::Staff => {
            for client_id in clients_for_staff(db, id).await {
                let payload = serde_json::json!({
                    "type": "presence",
                    "conversation_id": "",
                    "client_id": client_id,
                    "staff_ids": [],
                    "source": "presence",
                    "who": "staff",
                    "staff_id": id,
                    "online": online,
                });
                crate::sse::publish_chat(redis, &payload.to_string()).await;
            }
        }
    }
}

/// Active staff who may see this client's portal conversation.
async fn staff_for_client(db: &sqlx::PgPool, client_id: &str) -> Vec<String> {
    sqlx::query_scalar::<_, String>(
        r#"
        SELECT DISTINCT su.id::text
        FROM clients c
        JOIN staff_users su ON su.status::text = 'active'
        WHERE c.id::text = $1
          AND (
            EXISTS (
                SELECT 1 FROM staff_assignments a
                JOIN roles r ON r.id = a.role_id
                WHERE a.staff_id = su.id AND r.code::text = 'admin'
            )
            OR (
                EXISTS (
                    SELECT 1 FROM staff_assignments a
                    JOIN roles r ON r.id = a.role_id
                    WHERE a.staff_id = su.id
                      AND (r.code::text = 'manager' OR r.code::text LIKE '%_manager')
                )
                AND EXISTS (
                    SELECT 1 FROM staff_assignments a
                    JOIN conversations cv ON cv.branch_id = a.branch_id
                    WHERE a.staff_id = su.id
                      AND cv.channel = 'portal' AND cv.subject_type = 'client'
                      AND cv.subject_id = c.id
                )
            )
            OR c.case_officer_id = su.id
            OR EXISTS (
                SELECT 1 FROM conversations cv
                WHERE cv.channel = 'portal' AND cv.subject_type = 'client'
                  AND cv.subject_id = c.id AND cv.assigned_to = su.id
            )
            OR EXISTS (
                SELECT 1 FROM client_assignments ca
                WHERE ca.client_id = c.id
                  AND ca.staff_id = su.id
                  AND ca.unassigned_at IS NULL
            )
          )
        "#,
    )
    .bind(client_id)
    .fetch_all(db)
    .await
    .unwrap_or_else(|error| {
        tracing::error!(%error, "presence staff lookup failed");
        Vec::new()
    })
}

/// Clients that see this staff member as their consultant: clients whose
/// case officer is this staff member, plus, for clients without a case
/// officer, clients assigned to this staff member.
async fn clients_for_staff(db: &sqlx::PgPool, staff_id: &str) -> Vec<String> {
    sqlx::query_scalar::<_, String>(
        r#"
        SELECT c.id::text
        FROM clients c
        WHERE c.case_officer_id::text = $1
        UNION
        SELECT c.id::text
        FROM clients c
        WHERE c.case_officer_id IS NULL
          AND (
            EXISTS (
                SELECT 1 FROM conversations cv
                WHERE cv.channel = 'portal' AND cv.subject_type = 'client'
                  AND cv.subject_id = c.id AND cv.assigned_to::text = $1
            )
            OR EXISTS (
                SELECT 1 FROM client_assignments ca
                WHERE ca.client_id = c.id
                  AND ca.staff_id::text = $1
                  AND ca.unassigned_at IS NULL
            )
          )
        "#,
    )
    .bind(staff_id)
    .fetch_all(db)
    .await
    .unwrap_or_else(|error| {
        tracing::error!(%error, "presence client lookup failed");
        Vec::new()
    })
}

/// Staff the portal shows as this client's consultant.
pub async fn consultants_of_client(db: &sqlx::PgPool, client_id: &str) -> Vec<String> {
    sqlx::query_scalar::<_, String>(
        r#"
        SELECT c.case_officer_id::text
        FROM clients c
        WHERE c.id::text = $1 AND c.case_officer_id IS NOT NULL
        UNION
        SELECT cv.assigned_to::text
        FROM conversations cv
        JOIN clients c ON c.id = cv.subject_id
        WHERE c.id::text = $1 AND c.case_officer_id IS NULL
          AND cv.channel = 'portal' AND cv.subject_type = 'client'
          AND cv.assigned_to IS NOT NULL
        UNION
        SELECT ca.staff_id::text
        FROM client_assignments ca
        JOIN clients c ON c.id = ca.client_id
        WHERE c.id::text = $1 AND c.case_officer_id IS NULL
          AND ca.unassigned_at IS NULL
        "#,
    )
    .bind(client_id)
    .fetch_all(db)
    .await
    .unwrap_or_else(|error| {
        tracing::error!(%error, "presence consultant lookup failed");
        Vec::new()
    })
}

/// True when the client's consultant (case officer, or an assigned staff
/// member when there is no case officer) has a live connection.
pub async fn consultant_online(redis: &ConnectionManager, db: &sqlx::PgPool, client_id: &str) -> bool {
    for staff_id in consultants_of_client(db, client_id).await {
        if is_online(redis, Party::Staff, &staff_id).await {
            return true;
        }
    }
    false
}

/// Wraps a response stream so the presence guard lives exactly as long as
/// the stream, and is dropped when the client disconnects.
pub struct GuardedStream<S> {
    inner: S,
    _guard: PresenceGuard,
}

impl<S> GuardedStream<S> {
    pub fn new(inner: S, guard: PresenceGuard) -> Self {
        Self { inner, _guard: guard }
    }
}

impl<S: Stream + Unpin> Stream for GuardedStream<S> {
    type Item = S::Item;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        Pin::new(&mut self.inner).poll_next(cx)
    }
}
