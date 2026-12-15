use redis::aio::ConnectionManager;
use serde::{Deserialize, Serialize};
use shared_kernel::{StaffId, Uuid};

use crate::domain::{ActiveSession, REFRESH_TOKEN_TTL};

/// Shared refresh-token index. Every API replica reads the same keys.
///
/// `session:staff:refresh:{hash}` holds the staff id and department.
/// `session:staff:devices:{staff_id}` is the set of hashes for that person.
#[derive(Clone)]
pub struct RedisSessionIndex {
    conn: ConnectionManager,
}

impl RedisSessionIndex {
    pub fn new(conn: ConnectionManager) -> Self {
        Self { conn }
    }

    async fn write(&self, hash: &str, session: &ActiveSession) -> bool {
        let mut conn = self.conn.clone();
        let Ok(body) = serde_json::to_string(&RefreshRecord::from(session)) else {
            tracing::error!("staff session index value could not be encoded");
            return false;
        };
        let ttl = REFRESH_TOKEN_TTL.whole_seconds();
        if let Err(error) = redis::cmd("SET")
            .arg(refresh_key(hash))
            .arg(body)
            .arg("EX")
            .arg(ttl)
            .query_async::<String>(&mut conn)
            .await
        {
            tracing::error!(%error, "redis session index write failed");
            return false;
        }

        let devices = devices_key(session.staff_id);
        if let Err(error) = redis::cmd("SADD")
            .arg(&devices)
            .arg(hash)
            .query_async::<i64>(&mut conn)
            .await
        {
            tracing::error!(%error, "redis session set update failed");
            return false;
        }
        if let Err(error) = redis::cmd("EXPIRE")
            .arg(&devices)
            .arg(ttl)
            .query_async::<i64>(&mut conn)
            .await
        {
            tracing::error!(%error, "redis session set expiry failed");
        }
        true
    }
}

impl crate::application::ports::SessionIndex for RedisSessionIndex {
    async fn get(&self, hash: &str) -> Option<ActiveSession> {
        let mut conn = self.conn.clone();
        let raw = match redis::cmd("GET")
            .arg(refresh_key(hash))
            .query_async::<Option<String>>(&mut conn)
            .await
        {
            Ok(raw) => raw,
            Err(error) => {
                tracing::error!(%error, "redis session index read failed");
                return None;
            }
        };
        let Some(raw) = raw else {
            return None;
        };
        match serde_json::from_str::<RefreshRecord>(&raw) {
            Ok(record) => Some(record.into_session()),
            Err(error) => {
                tracing::error!(%error, "redis session index value is not valid");
                None
            }
        }
    }

    async fn put(&self, hash: &str, session: &ActiveSession) {
        let _ = self.write(hash, session).await;
    }

    async fn replace(&self, old_hash: &str, new_hash: &str, session: &ActiveSession) {
        if !self.write(new_hash, session).await {
            return;
        }
        let mut conn = self.conn.clone();
        let devices = devices_key(session.staff_id);
        if let Err(error) = redis::cmd("SREM")
            .arg(&devices)
            .arg(old_hash)
            .query_async::<i64>(&mut conn)
            .await
        {
            tracing::error!(%error, "redis session set removal failed");
        }
        if let Err(error) = redis::cmd("DEL")
            .arg(refresh_key(old_hash))
            .query_async::<i64>(&mut conn)
            .await
        {
            tracing::error!(%error, "redis session index delete failed");
        }
    }

    async fn forget(&self, hash: &str, staff_id: Option<StaffId>) {
        let mut conn = self.conn.clone();
        if let Err(error) = redis::cmd("DEL")
            .arg(refresh_key(hash))
            .query_async::<i64>(&mut conn)
            .await
        {
            tracing::error!(%error, "redis session index delete failed");
        }
        let Some(staff_id) = staff_id else {
            return;
        };
        if let Err(error) = redis::cmd("SREM")
            .arg(devices_key(staff_id))
            .arg(hash)
            .query_async::<i64>(&mut conn)
            .await
        {
            tracing::error!(%error, "redis session set removal failed");
        }
    }
}

#[derive(Serialize, Deserialize)]
struct RefreshRecord {
    staff_id: Uuid,
    active_department_id: Option<Uuid>,
}

impl From<&ActiveSession> for RefreshRecord {
    fn from(session: &ActiveSession) -> Self {
        Self {
            staff_id: session.staff_id.as_uuid(),
            active_department_id: session.active_department_id,
        }
    }
}

impl RefreshRecord {
    fn into_session(self) -> ActiveSession {
        ActiveSession {
            staff_id: StaffId::new(self.staff_id),
            active_department_id: self.active_department_id,
        }
    }
}

fn refresh_key(hash: &str) -> String {
    format!("session:staff:refresh:{hash}")
}

fn devices_key(staff_id: StaffId) -> String {
    format!("session:staff:devices:{staff_id}")
}
