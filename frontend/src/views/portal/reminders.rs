use dioxus::prelude::*;

use crate::components::icons::{self, Icon};

use crate::hooks::use_auth::use_auth;
use crate::portal_api::{fetch_reminders, PortalApiError, PortalReminders};
use crate::routes::Route;

use super::locale::{format_portal_money, format_status_label, use_portal_locale};
use super::placeholders::{PortalEmptyState, PortalSkeleton, SkeletonKind};

/// C.2 — Upcoming appointments, payment deadlines, and expiring documents.
#[component]
pub fn ClientReminders() -> Element {
    let locale = use_portal_locale();
    let text = locale.text();
    let auth = use_auth();
    let nav = navigator();

    let mut data = use_signal(|| None::<PortalReminders>);
    let mut loading = use_signal(|| true);
    let mut error = use_signal(|| None::<String>);
    let mut reload = use_signal(|| 0u32);

    use_effect(move || {
        let _tick = reload();
        let Some(session) = auth.client() else {
            return;
        };
        loading.set(true);
        error.set(None);
        spawn(async move {
            match fetch_reminders(&session.access_token).await {
                Ok(r) => {
                    data.set(Some(r));
                    loading.set(false);
                }
                Err(PortalApiError::Unauthorized) => {
                    auth.sign_out();
                    nav.replace(Route::ClientAuth {});
                }
                Err(PortalApiError::Message(msg)) => {
                    error.set(Some(msg));
                    loading.set(false);
                }
            }
        });
    });

    rsx! {
        section { class: "portal-stack",
            header { class: "page-header",
                h1 { class: "page-title", "{text.reminders}" }
                p { class: "page-sub", "{text.reminders_sub}" }
            }

            if loading() && data().is_none() {
                PortalSkeleton { kind: SkeletonKind::Reminders, label: text.loading }
            } else if let Some(msg) = error() {
                div { class: "card",
                    p { class: "page-sub", "{msg}" }
                    button {
                        class: "portal-profile-retry",
                        r#type: "button",
                        onclick: move |_| reload += 1,
                        "{text.retry}"
                    }
                }
            } else if let Some(rem) = data() {
                div { class: "card",
                    h2 { class: "card-title", "{text.appointments}" }
                    if rem.appointments.is_empty() {
                        PortalEmptyState {
                            icon: icons::CALENDAR,
                            title: "No Upcoming Appointments",
                            text: "No upcoming appointments scheduled. Consultations and meetings booked with your consultant will appear here.",
                            compact: true,
                            Link { class: "portal-btn portal-btn-secondary", to: Route::ClientHome {},
                                Icon { svg: icons::LAYOUT_DASHBOARD, size: 16 }
                                span { "Go to Journey" }
                            }
                        }
                    } else {
                        ul { class: "portal-profile-list",
                            for appt in rem.appointments.iter() {
                                li { key: "{appt.id}", class: "portal-profile-list-item",
                                    div { class: "portal-profile-head",
                                        strong { "{appt.title}" }
                                        span { class: "portal-profile-badge is-folio", "{format_status_label(&appt.kind)}" }
                                    }
                                    p { class: "portal-profile-meta",
                                        "{locale.fmt_date(&appt.starts_at)}"
                                        if let Some(end) = appt.ends_at.as_deref() {
                                            " — {locale.fmt_date(end)}"
                                        }
                                        " · {appt.officer_name}"
                                    }
                                }
                            }
                        }
                    }
                }

                div { class: "card",
                    h2 { class: "card-title", "Payment Deadlines" }
                    if rem.payment_deadlines.is_empty() {
                        PortalEmptyState {
                            icon: icons::CLOCK,
                            title: "No Payment Deadlines",
                            text: "No upcoming invoice deadlines. Due dates for open invoices will appear here so you never miss a payment.",
                            compact: true,
                            Link { class: "portal-btn portal-btn-secondary", to: Route::ClientPayments {},
                                Icon { svg: icons::CREDIT_CARD, size: 16 }
                                span { "{text.payments}" }
                            }
                        }
                    } else {
                        ul { class: "portal-profile-list",
                            for inv in rem.payment_deadlines.iter() {
                                li { key: "{inv.id}", class: "portal-profile-list-item",
                                    div { class: "portal-profile-head",
                                        strong { "{inv.invoice_no} · {format_portal_money(inv.balance_minor, &inv.currency)}" }
                                        span { class: "portal-profile-meta", "Due {locale.fmt_date(&inv.due_on)}" }
                                    }
                                    Link { class: "portal-inline-link", to: Route::ClientPayments {}, "Open payments" }
                                }
                            }
                        }
                    }
                }

                div { class: "card",
                    h2 { class: "card-title", "Document Expiry Dates" }
                    if rem.expiring_documents.is_empty() {
                        PortalEmptyState {
                            icon: icons::FILE_TEXT,
                            title: "No Document Expiry Dates",
                            text: "No documents with expiry dates on file. Passport, visa, and other expiring documents will be listed here.",
                            compact: true,
                            Link { class: "portal-btn portal-btn-secondary", to: Route::ClientDocuments {},
                                Icon { svg: icons::FILE_UP, size: 16 }
                                span { "{text.documents}" }
                            }
                        }
                    } else {
                        ul { class: "portal-profile-list",
                            for doc in rem.expiring_documents.iter() {
                                li { key: "{doc.id}", class: "portal-profile-list-item",
                                    div { class: "portal-profile-head",
                                        strong { "{doc.document_type} ({doc.file_name})" }
                                        span { class: "portal-profile-meta", "Expires {locale.fmt_date(&doc.expires_on)}" }
                                    }
                                    span { class: "portal-profile-badge", "{format_status_label(&doc.review_status)}" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
