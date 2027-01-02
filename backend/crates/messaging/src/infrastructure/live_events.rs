//! Live chat events.
//!
//! Every change to a portal conversation is published once on the existing
//! live hub (Redis `crm:chat`). The hub fans it out twice:
//! - staff receive it on the notification WebSocket (`/api/notifications/ws`),
//!   only when they are allowed to see the conversation;
//! - the client receives it on the portal SSE stream (`/api/portal/events`).
//!
//! Events carry ids only, never message bodies.

use std::convert::Infallible;

use axum::{
    http::{header, HeaderName},
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Response,
    },
};
use futures_util::{StreamExt, TryStreamExt};
use redis::aio::ConnectionManager;
use tokio_stream::wrappers::BroadcastStream;

use super::messaging_store::PgMessagingStore;
use crate::application::messaging::ConversationAudience;

pub async fn announce(redis: &ConnectionManager, store: &PgMessagingStore, conversation_id: &str) {
    match store.audience_of_conversation(conversation_id).await {
        Ok(Some(audience)) => publish(redis, &audience, "read", "").await,
        Ok(None) => {}
        Err(error) => tracing::error!(%error, "chat event audience lookup failed"),
    }
}

async fn publish(
    redis: &ConnectionManager,
    audience: &ConversationAudience,
    source: &str,
    notice_id: &str,
) {
    let payload = serde_json::json!({
        "type": "chat",
        "conversation_id": audience.conversation_id,
        "client_id": audience.client_id,
        "staff_ids": audience.staff_ids,
        "source": source,
        "notice_id": notice_id,
    });
    ::infrastructure::sse::publish_chat(redis, &payload.to_string()).await;
}

/// A client wrote in the portal: notify every staff member who may see the
/// conversation (bell notification, pushed on the staff WebSocket), then
/// publish the chat change.
pub async fn announce_client_message(
    redis: &ConnectionManager,
    store: &PgMessagingStore,
    conversation_id: &str,
) {
    match store.conversation_notice_target(conversation_id).await {
        Ok(Some((client_name, staff_ids))) => {
            let title = format!("New message from {client_name}");
            let link = format!("/chats?conversation={conversation_id}");
            for staff_id in staff_ids {
                ::infrastructure::sse::notify_staff(
                    store.pool(),
                    redis,
                    &staff_id,
                    "message",
                    &title,
                    "A client sent you a message in the portal.",
                    &link,
                )
                .await;
            }
        }
        Ok(None) => {}
        Err(error) => tracing::error!(%error, "message notification target lookup failed"),
    }
    announce(redis, store, conversation_id).await;
}

/// Staff replied: store a portal notification for the client's portal
/// accounts, then publish the chat change so the portal SSE stream delivers
/// both the chat update and the notification.
pub async fn announce_staff_reply(
    redis: &ConnectionManager,
    store: &PgMessagingStore,
    conversation_id: &str,
) {
    let mut notice_id = String::new();
    match store.portal_users_of_conversation(conversation_id).await {
        Ok(users) => {
            for user in users {
                match store
                    .insert_portal_notification(
                        &user,
                        "New reply from your consultant",
                        "Your consultant replied to your message. Open Messages to read it.",
                        "/portal/messages",
                    )
                    .await
                {
                    Ok(id) => {
                        if notice_id.is_empty() {
                            notice_id = id;
                        }
                    }
                    Err(error) => tracing::error!(%error, "portal message notification insert failed"),
                }
            }
        }
        Err(error) => tracing::error!(%error, "portal account lookup failed"),
    }
    match store.audience_of_conversation(conversation_id).await {
        Ok(Some(audience)) => publish(redis, &audience, "staff_reply", &notice_id).await,
        Ok(None) => {}
        Err(error) => tracing::error!(%error, "chat event audience lookup failed"),
    }
}

/// Server-sent events for one portal client.
pub async fn portal_events(
    live: &::infrastructure::sse::LiveHub,
    redis: &ConnectionManager,
    db: &sqlx::PgPool,
    client_id: &str,
) -> Response {
    // An open portal event stream means this client is online.
    let guard = ::infrastructure::sse::presence::connect(
        redis,
        db,
        ::infrastructure::sse::presence::Party::Client,
        client_id,
    )
    .await;
    let client_id = client_id.to_owned();
    let stream = BroadcastStream::new(live.chat.subscribe()).filter_map(move |item| {
        let client_id = client_id.clone();
        async move {
            let Ok(event) = item else {
                // Some events were dropped for this stream. Ask the portal to
                // reload its messages instead of losing them.
                let data = serde_json::json!({
                    "type": "chat",
                    "conversation_id": "",
                    "source": "resync",
                })
                .to_string();
                return Some(Ok::<_, Infallible>(vec![
                    Event::default().event("chat").data(data),
                ]));
            };
            if event.client_id != client_id {
                return None;
            }
            if event.presence {
                // Only the consultant's status matters to the client.
                if event.who != "staff" {
                    return None;
                }
                let data = serde_json::json!({
                    "type": "presence",
                    "who": "staff",
                    "online": event.online,
                })
                .to_string();
                return Some(Ok::<_, Infallible>(vec![
                    Event::default().event("presence").data(data),
                ]));
            }
            let data = serde_json::json!({
                "type": "chat",
                "conversation_id": event.conversation_id,
                "source": event.source,
            })
            .to_string();
            let chat = Event::default().event("chat").data(data);
            if event.source == "portal_notification" {
                let notice = serde_json::json!({
                    "type": "notification",
                    "id": event.notice_id,
                })
                .to_string();
                return Some(Ok::<_, Infallible>(vec![
                    Event::default().event("notification").data(notice),
                ]));
            }
            if event.source == "staff_reply" {
                let notice = serde_json::json!({
                    "type": "notification",
                    "id": event.notice_id,
                    "conversation_id": event.conversation_id,
                })
                .to_string();
                return Some(Ok::<_, Infallible>(vec![
                    chat,
                    Event::default().event("notification").data(notice),
                ]));
            }
            Some(Ok::<_, Infallible>(vec![chat]))
        }
    })
        .map_ok(|events| futures_util::stream::iter(events.into_iter().map(Ok::<_, Infallible>)))
        .try_flatten();
    let hello = futures_util::stream::once(async {
        Ok::<_, Infallible>(Event::default().event("ready").data(r#"{"type":"ready"}"#))
    });
    let guarded = ::infrastructure::sse::presence::GuardedStream::new(Box::pin(hello.chain(stream)), guard);
    let body = Sse::new(guarded).keep_alive(KeepAlive::new());
    (
        [
            (header::CACHE_CONTROL, "no-cache"),
            (HeaderName::from_static("x-accel-buffering"), "no"),
        ],
        body,
    )
        .into_response()
}
