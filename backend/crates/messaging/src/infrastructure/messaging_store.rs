//! PostgreSQL adapter for staff messaging with portal clients.

use sqlx::{PgPool, Row};

use crate::application::messaging::{
    ConversationAudience, ConversationRow, MessagingStore, StaffMessage, ThreadHead,
};
use crate::domain::messaging_rules::{Visibility, THREAD_LIMIT};

#[derive(Clone)]
pub struct PgMessagingStore {
    db: PgPool,
}

/// Visibility predicate shared by list, unread and thread lookups.
/// $1 is the staff id. Administrators see all branches, managers see the
/// branches of their assignments, and other staff see clients assigned to them
/// (case officer, conversation assignee, or an active client assignment).
const VISIBLE: &str = r#"
    cv.channel = 'portal'
    AND cv.subject_type = 'client'
    AND (
        $2 = 'all'
        OR ($2 = 'branch' AND cv.branch_id IN (
            SELECT a.branch_id FROM staff_assignments a WHERE a.staff_id = $1::uuid
        ))
        OR cv.assigned_to = $1::uuid
        OR c.case_officer_id = $1::uuid
        OR EXISTS (
            SELECT 1 FROM client_assignments ca
            WHERE ca.client_id = c.id
              AND ca.staff_id = $1::uuid
              AND ca.unassigned_at IS NULL
        )
    )
"#;

const UNREAD: &str = r#"
    (SELECT COUNT(*) FROM messages m
      WHERE m.conversation_id = cv.id
        AND m.direction = 'inbound'
        AND m.created_at > COALESCE(cv.staff_read_at, '-infinity'::timestamptz))
"#;

fn scope_name(visibility: Visibility) -> &'static str {
    match visibility {
        Visibility::AllBranches => "all",
        Visibility::Branch => "branch",
        Visibility::Assigned => "assigned",
    }
}

fn failed(context: &str, error: sqlx::Error) -> () {
    tracing::error!(%error, "messaging store: {context}");
}

impl PgMessagingStore {
    pub fn new(db: PgPool) -> Self {
        Self { db }
    }

    pub fn pool(&self) -> &PgPool {
        &self.db
    }

    /// The portal conversation of one client, with the staff who may see it.
    pub async fn portal_conversation_of_client(
        &self,
        client_id: &str,
    ) -> Result<Option<ConversationAudience>, sqlx::Error> {
        let row = sqlx::query(
            r#"
            SELECT cv.id::text AS id, cv.subject_id::text AS client_id
            FROM conversations cv
            WHERE cv.channel = 'portal'
              AND cv.subject_type = 'client'
              AND cv.subject_id = $1::uuid
            ORDER BY cv.created_at ASC
            LIMIT 1
            "#,
        )
        .bind(client_id)
        .fetch_optional(&self.db)
        .await?;
        let Some(row) = row else {
            return Ok(None);
        };
        let conversation_id: String = row.try_get("id")?;
        let client_id: String = row.try_get("client_id")?;
        let staff_ids = self.audience_staff(&conversation_id).await?;
        Ok(Some(ConversationAudience {
            conversation_id,
            client_id,
            staff_ids,
        }))
    }

    pub async fn audience_of_conversation(
        &self,
        conversation_id: &str,
    ) -> Result<Option<ConversationAudience>, sqlx::Error> {
        let client_id: Option<String> = sqlx::query_scalar(
            r#"
            SELECT subject_id::text FROM conversations
            WHERE id = $1::uuid AND channel = 'portal' AND subject_type = 'client'
            "#,
        )
        .bind(conversation_id)
        .fetch_optional(&self.db)
        .await?;
        let Some(client_id) = client_id else {
            return Ok(None);
        };
        let staff_ids = self.audience_staff(conversation_id).await?;
        Ok(Some(ConversationAudience {
            conversation_id: conversation_id.to_owned(),
            client_id,
            staff_ids,
        }))
    }

    /// Active staff allowed to see this conversation, mirroring VISIBLE.
    async fn audience_staff(&self, conversation_id: &str) -> Result<Vec<String>, sqlx::Error> {
        sqlx::query_scalar::<_, String>(
            r#"
            SELECT DISTINCT su.id::text
            FROM conversations cv
            JOIN clients c ON c.id = cv.subject_id
            JOIN staff_users su ON su.status::text = 'active'
            WHERE cv.id = $1::uuid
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
                        WHERE a.staff_id = su.id AND a.branch_id = cv.branch_id
                    )
                )
                OR cv.assigned_to = su.id
                OR c.case_officer_id = su.id
                OR EXISTS (
                    SELECT 1 FROM client_assignments ca
                    WHERE ca.client_id = c.id
                      AND ca.staff_id = su.id
                      AND ca.unassigned_at IS NULL
                )
              )
            "#,
        )
        .bind(conversation_id)
        .fetch_all(&self.db)
        .await
    }
}

impl MessagingStore for PgMessagingStore {
    async fn active_roles(&self, staff_id: &str) -> Result<Vec<String>, ()> {
        sqlx::query_scalar::<_, String>(
            r#"
            SELECT r.code::text
            FROM staff_assignments a
            JOIN roles r ON r.id = a.role_id
            JOIN staff_users u ON u.id = a.staff_id
            WHERE a.staff_id = $1::uuid
              AND u.status::text = 'active'
            "#,
        )
        .bind(staff_id)
        .fetch_all(&self.db)
        .await
        .map_err(|error| failed("role lookup", error))
    }

    async fn conversations(
        &self,
        staff_id: &str,
        visibility: Visibility,
        limit: i64,
    ) -> Result<Vec<ConversationRow>, ()> {
        let sql = format!(
            r#"
            SELECT cv.id::text AS id,
                   c.id::text AS client_id,
                   COALESCE(NULLIF(TRIM(CONCAT_WS(' ', c.first_name, c.last_name)), ''), 'Client') AS client_name,
                   COALESCE(b.name, '') AS branch,
                   COALESCE(NULLIF(TRIM(CONCAT_WS(' ', su.first_name, su.last_name)), ''), '') AS consultant_name,
                   COALESCE((SELECT m.body FROM messages m WHERE m.conversation_id = cv.id
                             ORDER BY m.created_at DESC, m.id DESC LIMIT 1), '') AS last_message,
                   COALESCE((SELECT m.direction FROM messages m WHERE m.conversation_id = cv.id
                             ORDER BY m.created_at DESC, m.id DESC LIMIT 1), '') AS last_direction,
                   COALESCE(to_char(cv.last_message_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI'), '') AS last_message_at,
                   {UNREAD} AS unread_count,
                   cv.status
            FROM conversations cv
            JOIN clients c ON c.id = cv.subject_id
            LEFT JOIN branches b ON b.id = cv.branch_id
            LEFT JOIN staff_users su ON su.id = COALESCE(cv.assigned_to, c.case_officer_id)
            WHERE {VISIBLE}
            ORDER BY cv.last_message_at DESC NULLS LAST, cv.id DESC
            LIMIT $3
            "#
        );
        let rows = sqlx::query(sqlx::AssertSqlSafe(sql.clone()))
            .bind(staff_id)
            .bind(scope_name(visibility))
            .bind(limit)
            .fetch_all(&self.db)
            .await
            .map_err(|error| failed("conversation list", error))?;
        rows.into_iter()
            .map(|row| {
                Ok(ConversationRow {
                    id: row.try_get("id").map_err(|_| ())?,
                    client_id: row.try_get("client_id").map_err(|_| ())?,
                    client_name: row.try_get("client_name").map_err(|_| ())?,
                    branch: row.try_get("branch").map_err(|_| ())?,
                    consultant_name: row.try_get("consultant_name").map_err(|_| ())?,
                    last_message: row.try_get("last_message").map_err(|_| ())?,
                    last_direction: row.try_get("last_direction").map_err(|_| ())?,
                    last_message_at: row.try_get("last_message_at").map_err(|_| ())?,
                    unread_count: row.try_get("unread_count").map_err(|_| ())?,
                    status: row.try_get("status").map_err(|_| ())?,
                })
            })
            .collect()
    }

    async fn unread_total(&self, staff_id: &str, visibility: Visibility) -> Result<i64, ()> {
        let sql = format!(
            r#"
            SELECT COALESCE(SUM({UNREAD}), 0)::bigint
            FROM conversations cv
            JOIN clients c ON c.id = cv.subject_id
            WHERE {VISIBLE}
            "#
        );
        sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(sql.clone()))
            .bind(staff_id)
            .bind(scope_name(visibility))
            .fetch_one(&self.db)
            .await
            .map_err(|error| failed("unread count", error))
    }

    async fn visible_thread(
        &self,
        staff_id: &str,
        visibility: Visibility,
        conversation_id: &str,
    ) -> Result<Option<ThreadHead>, ()> {
        let sql = format!(
            r#"
            SELECT cv.id::text AS id,
                   c.id::text AS client_id,
                   COALESCE(NULLIF(TRIM(CONCAT_WS(' ', c.first_name, c.last_name)), ''), 'Client') AS client_name,
                   COALESCE(NULLIF(TRIM(CONCAT_WS(' ', su.first_name, su.last_name)), ''), '') AS consultant_name,
                   cv.status
            FROM conversations cv
            JOIN clients c ON c.id = cv.subject_id
            LEFT JOIN staff_users su ON su.id = COALESCE(cv.assigned_to, c.case_officer_id)
            WHERE cv.id = $3::uuid AND {VISIBLE}
            "#
        );
        let row = sqlx::query(sqlx::AssertSqlSafe(sql.clone()))
            .bind(staff_id)
            .bind(scope_name(visibility))
            .bind(conversation_id)
            .fetch_optional(&self.db)
            .await
            .map_err(|error| failed("thread lookup", error))?;
        row.map(|row| {
            Ok(ThreadHead {
                id: row.try_get("id").map_err(|_| ())?,
                client_id: row.try_get("client_id").map_err(|_| ())?,
                client_name: row.try_get("client_name").map_err(|_| ())?,
                consultant_name: row.try_get("consultant_name").map_err(|_| ())?,
                status: row.try_get("status").map_err(|_| ())?,
            })
        })
        .transpose()
    }

    async fn thread_messages(&self, conversation_id: &str) -> Result<Vec<StaffMessage>, ()> {
        sqlx::query_as::<_, StaffMessage>(
            r#"
            SELECT id, direction, sender_name, body, status, created_at FROM (
                SELECT m.id::text AS id,
                       m.direction,
                       CASE m.direction
                           WHEN 'outbound' THEN COALESCE(
                               NULLIF(TRIM(CONCAT_WS(' ', su.first_name, su.last_name)), ''),
                               'Staff'
                           )
                           ELSE COALESCE(NULLIF(TRIM(CONCAT_WS(' ', c.first_name, c.last_name)), ''), 'Client')
                       END AS sender_name,
                       COALESCE(m.body, '') AS body,
                       m.status,
                       to_char(m.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS created_at,
                       m.created_at AS sort_at
                FROM messages m
                JOIN conversations cv ON cv.id = m.conversation_id
                LEFT JOIN clients c ON c.id = cv.subject_id
                LEFT JOIN staff_users su ON su.id = m.sent_by
                WHERE m.conversation_id = $1::uuid
                ORDER BY m.created_at DESC, m.id DESC
                LIMIT $2
            ) recent
            ORDER BY sort_at ASC, id ASC
            "#,
        )
        .bind(conversation_id)
        .bind(THREAD_LIMIT)
        .fetch_all(&self.db)
        .await
        .map_err(|error| failed("thread messages", error))
    }

    async fn mark_staff_read(&self, conversation_id: &str) -> Result<bool, ()> {
        let had_unread: bool = sqlx::query_scalar(
            r#"
            SELECT EXISTS (
                SELECT 1
                FROM messages m
                JOIN conversations cv ON cv.id = m.conversation_id
                WHERE cv.id = $1::uuid
                  AND m.direction = 'inbound'
                  AND m.created_at > COALESCE(cv.staff_read_at, '-infinity'::timestamptz)
            )
            "#,
        )
        .bind(conversation_id)
        .fetch_one(&self.db)
        .await
        .map_err(|error| failed("unread lookup", error))?;
        sqlx::query("UPDATE conversations SET staff_read_at = now() WHERE id = $1::uuid")
            .bind(conversation_id)
            .execute(&self.db)
            .await
            .map_err(|error| failed("mark read", error))?;
        Ok(had_unread)
    }

    async fn insert_reply(
        &self,
        conversation_id: &str,
        staff_id: &str,
        body: &str,
    ) -> Result<(StaffMessage, bool), ()> {
        let mut tx = self
            .db
            .begin()
            .await
            .map_err(|error| failed("reply transaction", error))?;
        sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1::text))")
            .bind(conversation_id)
            .execute(&mut *tx)
            .await
            .map_err(|error| failed("reply lock", error))?;
        let existing = sqlx::query_as::<_, StaffMessage>(
            r#"
            SELECT m.id::text AS id,
                   m.direction,
                   COALESCE(NULLIF(TRIM(CONCAT_WS(' ', su.first_name, su.last_name)), ''), 'Staff') AS sender_name,
                   COALESCE(m.body, '') AS body,
                   m.status,
                   to_char(m.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS created_at
            FROM messages m
            LEFT JOIN staff_users su ON su.id = m.sent_by
            WHERE m.conversation_id = $1::uuid
              AND m.direction = 'outbound'
              AND m.sent_by = $3::uuid
              AND COALESCE(m.body, '') = $2
              AND m.created_at > now() - interval '2 seconds'
            ORDER BY m.created_at DESC, m.id DESC
            LIMIT 1
            "#,
        )
        .bind(conversation_id)
        .bind(body)
        .bind(staff_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|error| failed("reply duplicate lookup", error))?;
        if let Some(message) = existing {
            tx.commit()
                .await
                .map_err(|error| failed("reply commit", error))?;
            return Ok((message, false));
        }
        let message = sqlx::query_as::<_, StaffMessage>(
            r#"
            WITH inserted AS (
                INSERT INTO messages (conversation_id, direction, body, status, sent_by)
                VALUES ($1::uuid, 'outbound', $2, 'sent', $3::uuid)
                RETURNING id, conversation_id, direction, body, status, sent_by, created_at
            )
            SELECT i.id::text AS id,
                   i.direction,
                   COALESCE(NULLIF(TRIM(CONCAT_WS(' ', su.first_name, su.last_name)), ''), 'Staff') AS sender_name,
                   COALESCE(i.body, '') AS body,
                   i.status,
                   to_char(i.created_at AT TIME ZONE 'Asia/Manila', 'YYYY-MM-DD HH24:MI') AS created_at
            FROM inserted i
            LEFT JOIN staff_users su ON su.id = i.sent_by
            "#,
        )
        .bind(conversation_id)
        .bind(body)
        .bind(staff_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|error| failed("reply insert", error))?;
        sqlx::query(
            "UPDATE conversations SET last_message_at = now(), status = 'open', staff_read_at = now() WHERE id = $1::uuid",
        )
        .bind(conversation_id)
        .execute(&mut *tx)
        .await
        .map_err(|error| failed("conversation touch", error))?;
        tx.commit()
            .await
            .map_err(|error| failed("reply commit", error))?;
        Ok((message, true))
    }

    async fn opted_out(&self, _client_id: &str) -> Result<bool, ()> {
        // The portal channel has no consent records (channel_consents covers
        // provider channels only), so portal replies are never blocked here.
        Ok(false)
    }
}

impl PgMessagingStore {
    /// Client name and the staff who may see the client's portal conversation.
    pub async fn conversation_notice_target(
        &self,
        conversation_id: &str,
    ) -> Result<Option<(String, Vec<String>)>, sqlx::Error> {
        let name: Option<String> = sqlx::query_scalar(
            r#"
            SELECT COALESCE(NULLIF(TRIM(CONCAT_WS(' ', c.first_name, c.last_name)), ''), 'A client')
            FROM conversations cv
            JOIN clients c ON c.id = cv.subject_id
            WHERE cv.id = $1::uuid AND cv.channel = 'portal' AND cv.subject_type = 'client'
            "#,
        )
        .bind(conversation_id)
        .fetch_optional(&self.db)
        .await?;
        let Some(name) = name else {
            return Ok(None);
        };
        let staff = self.audience_staff(conversation_id).await?;
        Ok(Some((name, staff)))
    }

    /// Portal accounts of the client in this conversation.
    pub async fn portal_users_of_conversation(
        &self,
        conversation_id: &str,
    ) -> Result<Vec<String>, sqlx::Error> {
        sqlx::query_scalar::<_, String>(
            r#"
            SELECT pu.id::text
            FROM conversations cv
            JOIN portal_users pu ON pu.client_id = cv.subject_id
            WHERE cv.id = $1::uuid AND cv.channel = 'portal' AND cv.subject_type = 'client'
            "#,
        )
        .bind(conversation_id)
        .fetch_all(&self.db)
        .await
    }

    /// Stores one portal notification and returns its id.
    pub async fn insert_portal_notification(
        &self,
        portal_user_id: &str,
        title: &str,
        body: &str,
        link: &str,
    ) -> Result<String, sqlx::Error> {
        sqlx::query_scalar::<_, String>(
            r#"
            INSERT INTO notifications (recipient_type, recipient_id, kind, title, body, link)
            VALUES ('portal', $1::uuid, 'message', $2, $3, $4)
            RETURNING id::text
            "#,
        )
        .bind(portal_user_id)
        .bind(title)
        .bind(body)
        .bind(link)
        .fetch_one(&self.db)
        .await
    }
}
