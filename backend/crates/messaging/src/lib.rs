//! Messaging bounded context: conversations and messages between clients and staff.
//!
//! Owns channel_consents, conversations, messages and message_templates.
//! Layers follow `docs/architecture/ddd.md`: `domain`, `application`, `infrastructure`.
//! `lib.rs` is the public facade the `api` crate calls.

pub mod application;
pub mod domain;
pub mod infrastructure;

use redis::aio::ConnectionManager;
use sqlx::PgPool;

use application::messaging as use_cases;
pub use application::messaging::{
    ConversationList, MessagingCaller, MessagingFailure, PortalCaller, StaffMessage, StaffThread,
    UnreadCount,
};
use infrastructure::messaging_store::PgMessagingStore;

/// GET /api/messages/conversations
pub async fn conversations(
    db: PgPool,
    caller: Option<MessagingCaller>,
) -> Result<ConversationList, MessagingFailure> {
    use_cases::list_conversations(&PgMessagingStore::new(db), caller).await
}

/// GET /api/messages/conversations/{id}
pub async fn thread(
    db: PgPool,
    redis: &ConnectionManager,
    caller: Option<MessagingCaller>,
    conversation_id: &str,
) -> Result<StaffThread, MessagingFailure> {
    let store = PgMessagingStore::new(db);
    let (thread, _became_read) = use_cases::open_thread(&store, caller, conversation_id).await?;
    // Opening a thread does not announce a chat change. The staff page reloads
    // the open thread on every chat event, so a read announcement made that
    // reload open the thread again, which announced again, in a loop that
    // flooded both the staff chat and the portal messages. New messages and
    // replies are announced by their own send paths.
    let _ = redis;
    Ok(thread)
}

/// POST /api/messages/conversations/{id}/messages
pub async fn reply(
    db: PgPool,
    redis: &ConnectionManager,
    caller: Option<MessagingCaller>,
    conversation_id: &str,
    body: &str,
) -> Result<StaffMessage, MessagingFailure> {
    let store = PgMessagingStore::new(db);
    let (message, conversation, created) = use_cases::reply(&store, caller, conversation_id, body).await?;
    // A repeated send of the same reply returns the stored row and is not announced again.
    if created {
        // The client gets a portal notification, pushed live over portal SSE.
        crate::infrastructure::live_events::announce_staff_reply(redis, &store, &conversation).await;
    }
    Ok(message)
}

/// POST /api/messages/conversations/{id}/read
pub async fn mark_read(
    db: PgPool,
    redis: &ConnectionManager,
    caller: Option<MessagingCaller>,
    conversation_id: &str,
) -> Result<UnreadCount, MessagingFailure> {
    let store = PgMessagingStore::new(db);
    let (count, conversation) = use_cases::mark_read(&store, caller, conversation_id).await?;
    let _ = redis;
    let _ = conversation;
    Ok(count)
}

/// GET /api/messages/unread
pub async fn unread(
    db: PgPool,
    caller: Option<MessagingCaller>,
) -> Result<UnreadCount, MessagingFailure> {
    use_cases::unread_count(&PgMessagingStore::new(db), caller).await
}

/// Called after a client sends a portal message, so staff see it live.
pub async fn announce_portal_message(db: PgPool, redis: &ConnectionManager, client_id: &str) {
    let store = PgMessagingStore::new(db);
    match store.portal_conversation_of_client(client_id).await {
        Ok(Some(conversation)) => {
            // Staff who can see the conversation get a bell notification (WebSocket).
            crate::infrastructure::live_events::announce_client_message(
                redis,
                &store,
                &conversation.conversation_id,
            )
            .await;
        }
        Ok(None) => {}
        Err(error) => tracing::error!(%error, "portal message announcement lookup failed"),
    }
}

/// GET /api/portal/events: live chat events for one signed-in portal client.
pub async fn portal_events(
    live: &::infrastructure::sse::LiveHub,
    redis: &ConnectionManager,
    db: &PgPool,
    caller: PortalCaller,
) -> axum::response::Response {
    infrastructure::live_events::portal_events(live, redis, db, &caller.client_id).await
}

/// Adds each client's online flag (an open portal event stream) to the list.
pub async fn with_client_presence(
    redis: &ConnectionManager,
    mut list: ConversationList,
) -> ConversationList {
    use ::infrastructure::sse::presence::{is_online, Party};
    for item in list.items.iter_mut() {
        item.client_online = is_online(redis, Party::Client, &item.client_id).await;
    }
    list
}

/// Adds the client's online flag to an opened thread.
pub async fn thread_with_client_presence(
    redis: &ConnectionManager,
    mut thread: StaffThread,
) -> StaffThread {
    thread.client_online =
        ::infrastructure::sse::presence::is_online(redis, ::infrastructure::sse::presence::Party::Client, &thread.client_id)
            .await;
    thread
}
