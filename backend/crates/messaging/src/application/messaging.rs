//! Staff messaging use cases: list portal conversations, open and read a
//! thread, reply, and count unread client messages.
//!
//! Authorization (role and branch) is decided here from the staff member's
//! active roles, and every store call is scoped by the resulting visibility.

use serde::Serialize;

use crate::domain::messaging_rules::{
    clean_body, is_uuid, visibility, BodyError, Visibility, LIST_LIMIT,
};

/// The signed-in staff member, taken from a verified access token.
#[derive(Clone, Debug)]
pub struct MessagingCaller {
    pub staff_id: String,
    pub audience: String,
    pub role: String,
}

/// The signed-in portal client.
#[derive(Clone, Debug)]
pub struct PortalCaller {
    pub client_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MessagingFailure {
    Unauthorized,
    Forbidden,
    Invalid(String),
    NotFound,
    Unexpected,
}

#[derive(Clone, Debug)]
pub struct ConversationRow {
    pub id: String,
    pub client_id: String,
    pub client_name: String,
    pub branch: String,
    pub consultant_name: String,
    pub last_message: String,
    pub last_direction: String,
    pub last_message_at: String,
    pub unread_count: i64,
    pub status: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct ConversationItem {
    pub id: String,
    pub client_id: String,
    pub client_name: String,
    pub branch: String,
    pub consultant_name: String,
    pub channel: &'static str,
    pub last_message: String,
    pub last_direction: String,
    pub last_message_at: String,
    pub unread_count: i64,
    pub status: String,
    /// True while the client has the portal live stream open.
    pub client_online: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct ConversationList {
    pub items: Vec<ConversationItem>,
    pub unread_count: i64,
}

#[derive(Clone, Debug, Serialize, sqlx::FromRow)]
pub struct StaffMessage {
    pub id: String,
    /// "inbound" from the client, "outbound" from staff.
    pub direction: String,
    pub sender_name: String,
    pub body: String,
    pub status: String,
    pub created_at: String,
}

#[derive(Clone, Debug)]
pub struct ThreadHead {
    pub id: String,
    pub client_id: String,
    pub client_name: String,
    pub consultant_name: String,
    pub status: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct StaffThread {
    pub id: String,
    pub client_id: String,
    pub client_name: String,
    pub consultant_name: String,
    pub channel: &'static str,
    pub status: String,
    pub messages: Vec<StaffMessage>,
    pub unread_count: i64,
    /// True while the client has the portal live stream open.
    pub client_online: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct UnreadCount {
    pub unread_count: i64,
}

/// A portal conversation and who should hear about changes to it.
#[derive(Clone, Debug)]
pub struct ConversationAudience {
    pub conversation_id: String,
    pub client_id: String,
    pub staff_ids: Vec<String>,
}

/// Storage port for messaging. Implemented with PostgreSQL in infrastructure.
pub trait MessagingStore: Sync {
    fn active_roles(
        &self,
        staff_id: &str,
    ) -> impl std::future::Future<Output = Result<Vec<String>, ()>> + Send;
    fn conversations(
        &self,
        staff_id: &str,
        visibility: Visibility,
        limit: i64,
    ) -> impl std::future::Future<Output = Result<Vec<ConversationRow>, ()>> + Send;
    fn unread_total(
        &self,
        staff_id: &str,
        visibility: Visibility,
    ) -> impl std::future::Future<Output = Result<i64, ()>> + Send;
    fn visible_thread(
        &self,
        staff_id: &str,
        visibility: Visibility,
        conversation_id: &str,
    ) -> impl std::future::Future<Output = Result<Option<ThreadHead>, ()>> + Send;
    fn thread_messages(
        &self,
        conversation_id: &str,
    ) -> impl std::future::Future<Output = Result<Vec<StaffMessage>, ()>> + Send;
    fn mark_staff_read(
        &self,
        conversation_id: &str,
    ) -> impl std::future::Future<Output = Result<bool, ()>> + Send;
    fn insert_reply(
        &self,
        conversation_id: &str,
        staff_id: &str,
        body: &str,
    ) -> impl std::future::Future<Output = Result<(StaffMessage, bool), ()>> + Send;
    fn opted_out(
        &self,
        client_id: &str,
    ) -> impl std::future::Future<Output = Result<bool, ()>> + Send;
}

async fn scope<S: MessagingStore>(
    store: &S,
    caller: Option<MessagingCaller>,
) -> Result<(MessagingCaller, Visibility), MessagingFailure> {
    let caller = caller.ok_or(MessagingFailure::Unauthorized)?;
    let roles = store
        .active_roles(&caller.staff_id)
        .await
        .map_err(|_| MessagingFailure::Unexpected)?;
    let visibility = visibility(&caller.audience, &caller.role, &roles);
    Ok((caller, visibility))
}

async fn visible<S: MessagingStore>(
    store: &S,
    caller: &MessagingCaller,
    visibility: Visibility,
    conversation_id: &str,
) -> Result<ThreadHead, MessagingFailure> {
    if !is_uuid(conversation_id) {
        return Err(MessagingFailure::NotFound);
    }
    store
        .visible_thread(&caller.staff_id, visibility, conversation_id)
        .await
        .map_err(|_| MessagingFailure::Unexpected)?
        .ok_or(MessagingFailure::NotFound)
}

pub async fn list_conversations<S: MessagingStore>(
    store: &S,
    caller: Option<MessagingCaller>,
) -> Result<ConversationList, MessagingFailure> {
    let (caller, visibility) = scope(store, caller).await?;
    let rows = store
        .conversations(&caller.staff_id, visibility, LIST_LIMIT)
        .await
        .map_err(|_| MessagingFailure::Unexpected)?;
    let unread_count = store
        .unread_total(&caller.staff_id, visibility)
        .await
        .map_err(|_| MessagingFailure::Unexpected)?;
    Ok(ConversationList {
        items: rows
            .into_iter()
            .map(|row| ConversationItem {
                id: row.id,
                client_id: row.client_id,
                client_name: row.client_name,
                branch: row.branch,
                consultant_name: row.consultant_name,
                channel: "portal",
                last_message: row.last_message,
                last_direction: row.last_direction,
                last_message_at: row.last_message_at,
                unread_count: row.unread_count,
                status: row.status,
                client_online: false,
            })
            .collect(),
        unread_count,
    })
}

/// Opens a thread and marks the client's messages in it as read by staff.
pub async fn open_thread<S: MessagingStore>(
    store: &S,
    caller: Option<MessagingCaller>,
    conversation_id: &str,
) -> Result<(StaffThread, bool), MessagingFailure> {
    let (caller, visibility) = scope(store, caller).await?;
    let head = visible(store, &caller, visibility, conversation_id).await?;
    let became_read = store
        .mark_staff_read(&head.id)
        .await
        .map_err(|_| MessagingFailure::Unexpected)?;
    let messages = store
        .thread_messages(&head.id)
        .await
        .map_err(|_| MessagingFailure::Unexpected)?;
    let unread_count = store
        .unread_total(&caller.staff_id, visibility)
        .await
        .map_err(|_| MessagingFailure::Unexpected)?;
    Ok((StaffThread {
        id: head.id,
        client_id: head.client_id,
        client_name: head.client_name,
        consultant_name: head.consultant_name,
        channel: "portal",
        status: head.status,
        messages,
        unread_count,
        client_online: false,
    }, became_read))
}

pub async fn reply<S: MessagingStore>(
    store: &S,
    caller: Option<MessagingCaller>,
    conversation_id: &str,
    body: &str,
) -> Result<(StaffMessage, String, bool), MessagingFailure> {
    let (caller, visibility) = scope(store, caller).await?;
    let body = clean_body(body).map_err(|error| match error {
        BodyError::Empty => MessagingFailure::Invalid("Please type a message.".into()),
        BodyError::TooLong => {
            MessagingFailure::Invalid("Message is too long (max 4000 characters).".into())
        }
    })?;
    let head = visible(store, &caller, visibility, conversation_id).await?;
    if store
        .opted_out(&head.client_id)
        .await
        .map_err(|_| MessagingFailure::Unexpected)?
    {
        return Err(MessagingFailure::Forbidden);
    }
    let (message, created) = store
        .insert_reply(&head.id, &caller.staff_id, &body)
        .await
        .map_err(|_| MessagingFailure::Unexpected)?;
    Ok((message, head.id, created))
}

pub async fn mark_read<S: MessagingStore>(
    store: &S,
    caller: Option<MessagingCaller>,
    conversation_id: &str,
) -> Result<(UnreadCount, String), MessagingFailure> {
    let (caller, visibility) = scope(store, caller).await?;
    let head = visible(store, &caller, visibility, conversation_id).await?;
    store
        .mark_staff_read(&head.id)
        .await
        .map_err(|_| MessagingFailure::Unexpected)?;
    let unread_count = store
        .unread_total(&caller.staff_id, visibility)
        .await
        .map_err(|_| MessagingFailure::Unexpected)?;
    Ok((UnreadCount { unread_count }, head.id))
}

pub async fn unread_count<S: MessagingStore>(
    store: &S,
    caller: Option<MessagingCaller>,
) -> Result<UnreadCount, MessagingFailure> {
    let (caller, visibility) = scope(store, caller).await?;
    let unread_count = store
        .unread_total(&caller.staff_id, visibility)
        .await
        .map_err(|_| MessagingFailure::Unexpected)?;
    Ok(UnreadCount { unread_count })
}
