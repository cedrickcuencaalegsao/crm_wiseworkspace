//! Shared loading-skeleton and empty-state placeholders for the client portal.
//! Keeps every portal page on the same visual language as Journey and Profile.

use dioxus::prelude::*;

use crate::components::icons::Icon;

/// Shape of the loading skeleton shown while a portal page fetches its data.
#[derive(Clone, Copy, PartialEq)]
pub enum SkeletonKind {
    /// Icon circle + title + snippet + timestamp rows (updates, documents, proposals, contracts).
    List,
    /// Upload form card (fields + drop zone) followed by document rows.
    Upload,
    /// Tracker cards with title, status pill, stage stepper, and metadata rows.
    Tracker,
    /// Detail header card + line items / terms card + activity or signature card.
    Detail,
    /// Summary tiles + invoices list + payment history list.
    Payments,
    /// Conversation bubbles + composer bar.
    Chat,
    /// Stacked reminder cards (appointments, payment deadlines, document expiry).
    Reminders,
}

/// Accessible loading placeholder. `label` is announced to screen readers.
#[component]
pub fn PortalSkeleton(kind: SkeletonKind, label: &'static str) -> Element {
    rsx! {
        div { class: "portal-stack portal-loading", "aria-busy": "true", "aria-live": "polite",
            span { class: "portal-sr-only", "{label}" }
            match kind {
                SkeletonKind::List => rsx! {
                    SkeletonListCard { rows: 4 }
                },
                SkeletonKind::Upload => rsx! {
                    div { class: "card portal-skeleton-card",
                        div { class: "portal-skeleton portal-skeleton-line is-medium" }
                        div { class: "portal-skeleton-fields",
                            div { class: "portal-skeleton portal-skeleton-field" }
                            div { class: "portal-skeleton portal-skeleton-field" }
                        }
                        div { class: "portal-skeleton portal-skeleton-drop" }
                    }
                    SkeletonListCard { rows: 3 }
                },
                SkeletonKind::Tracker => rsx! {
                    for i in 0..2 {
                        div { key: "{i}", class: "card portal-skeleton-card",
                            div { class: "portal-skeleton-head",
                                div { class: "portal-skeleton-copy",
                                    div { class: "portal-skeleton portal-skeleton-line is-short" }
                                    div { class: "portal-skeleton portal-skeleton-line is-title" }
                                    div { class: "portal-skeleton portal-skeleton-line is-medium" }
                                }
                                div { class: "portal-skeleton portal-skeleton-pill" }
                            }
                            div { class: "portal-skeleton portal-skeleton-line is-stepper" }
                            div { class: "portal-skeleton portal-skeleton-line is-medium" }
                            div { class: "portal-skeleton portal-skeleton-line is-short" }
                        }
                    }
                },
                SkeletonKind::Detail => rsx! {
                    div { class: "card portal-skeleton-card",
                        div { class: "portal-skeleton-head",
                            div { class: "portal-skeleton-copy",
                                div { class: "portal-skeleton portal-skeleton-line is-short" }
                                div { class: "portal-skeleton portal-skeleton-line is-title" }
                                div { class: "portal-skeleton portal-skeleton-line is-medium" }
                            }
                            div { class: "portal-skeleton portal-skeleton-pill" }
                        }
                        div { class: "portal-skeleton portal-skeleton-line" }
                        div { class: "portal-skeleton portal-skeleton-line is-medium" }
                    }
                    div { class: "card portal-skeleton-card",
                        div { class: "portal-skeleton portal-skeleton-line is-short" }
                        for i in 0..3 {
                            div { key: "{i}", class: "portal-skeleton-head",
                                div { class: "portal-skeleton portal-skeleton-line is-medium" }
                                div { class: "portal-skeleton portal-skeleton-line is-short portal-skeleton-end" }
                            }
                        }
                    }
                    div { class: "card portal-skeleton-card",
                        div { class: "portal-skeleton portal-skeleton-line is-short" }
                        for i in 0..2 {
                            div { key: "{i}", class: "portal-skeleton-row",
                                div { class: "portal-skeleton portal-skeleton-circle is-small" }
                                div { class: "portal-skeleton-copy",
                                    div { class: "portal-skeleton portal-skeleton-line is-medium" }
                                    div { class: "portal-skeleton portal-skeleton-line is-short" }
                                }
                            }
                        }
                        div { class: "portal-skeleton portal-skeleton-input" }
                    }
                },
                SkeletonKind::Payments => rsx! {
                    div { class: "portal-kpi-grid portal-skeleton-tiles",
                        for i in 0..3 {
                            div { key: "{i}", class: "portal-kpi portal-skeleton-card",
                                div { class: "portal-skeleton portal-skeleton-line is-medium" }
                                div { class: "portal-skeleton portal-skeleton-line is-title" }
                            }
                        }
                    }
                    SkeletonListCard { rows: 2 }
                    SkeletonListCard { rows: 3 }
                },
                SkeletonKind::Chat => rsx! {
                    div { class: "card portal-chat-card",
                        div { class: "portal-skeleton-head",
                            div { class: "portal-skeleton-copy",
                                div { class: "portal-skeleton portal-skeleton-line is-medium" }
                                div { class: "portal-skeleton portal-skeleton-line is-short" }
                            }
                            div { class: "portal-skeleton portal-skeleton-pill" }
                        }
                        div { class: "portal-skeleton-chat",
                            div { class: "portal-skeleton portal-skeleton-bubble is-theirs" }
                            div { class: "portal-skeleton portal-skeleton-bubble is-mine" }
                            div { class: "portal-skeleton portal-skeleton-bubble is-theirs is-short" }
                            div { class: "portal-skeleton portal-skeleton-bubble is-mine" }
                        }
                        div { class: "portal-skeleton-composer",
                            div { class: "portal-skeleton portal-skeleton-input" }
                            div { class: "portal-skeleton portal-skeleton-button" }
                        }
                    }
                },
                SkeletonKind::Reminders => rsx! {
                    for i in 0..3 {
                        SkeletonListCard { key: "{i}", rows: 2 }
                    }
                },
            }
        }
    }
}

/// Card with a heading line and `rows` list rows (icon circle, two text lines, trailing pill).
#[component]
fn SkeletonListCard(rows: usize) -> Element {
    rsx! {
        div { class: "card portal-skeleton-card",
            div { class: "portal-skeleton portal-skeleton-line is-medium" }
            for i in 0..rows {
                div { key: "{i}", class: "portal-skeleton-row",
                    div { class: "portal-skeleton portal-skeleton-circle" }
                    div { class: "portal-skeleton-copy",
                        div { class: "portal-skeleton portal-skeleton-line is-medium" }
                        div { class: "portal-skeleton portal-skeleton-line is-short" }
                    }
                    div { class: "portal-skeleton portal-skeleton-pill" }
                }
            }
        }
    }
}

/// Apple HIG empty-state placeholder: icon badge, Title Case heading, short
/// explanation, and optional next-step actions (pass buttons or links as children).
#[component]
pub fn PortalEmptyState(
    icon: &'static str,
    title: &'static str,
    text: &'static str,
    #[props(default)] compact: bool,
    children: Element,
) -> Element {
    rsx! {
        div { class: if compact { "portal-empty is-compact" } else { "portal-empty" },
            span { class: "portal-empty-icon",
                Icon { svg: icon, size: if compact { 20 } else { 22 } }
            }
            p { class: "portal-empty-title", "{title}" }
            p { class: "portal-empty-text", "{text}" }
            div { class: "portal-empty-actions", {children} }
        }
    }
}
