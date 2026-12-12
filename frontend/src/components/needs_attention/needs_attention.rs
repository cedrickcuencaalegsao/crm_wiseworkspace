use dioxus::prelude::*;

use crate::components::avatar::Avatar;
use crate::components::scroll_area::{ScrollArea, ScrollAxis};

/// Urgency of an application that needs staff action.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AttentionPriority {
    Overdue,
    DueSoon,
    Waiting,
}

impl AttentionPriority {
    fn label(self) -> &'static str {
        match self {
            AttentionPriority::Overdue => "Overdue",
            AttentionPriority::DueSoon => "Due soon",
            AttentionPriority::Waiting => "Waiting",
        }
    }

    fn class(self) -> &'static str {
        match self {
            AttentionPriority::Overdue => "badge badge-danger",
            AttentionPriority::DueSoon => "badge badge-warning",
            AttentionPriority::Waiting => "badge badge-info",
        }
    }

    fn sort_key(self) -> u8 {
        match self {
            AttentionPriority::Overdue => 0,
            AttentionPriority::DueSoon => 1,
            AttentionPriority::Waiting => 2,
        }
    }
}

/// One row in the Needs Attention table.
#[derive(Clone, PartialEq, Debug)]
pub struct AttentionItem {
    pub client: String,
    /// e.g. "Student Visa", "Work Permit".
    pub visa_type: String,
    /// Pipeline stage, e.g. "Additional Info Requested".
    pub stage: String,
    pub days_in_stage: u32,
    /// ISO date, "YYYY-MM-DD".
    pub due: String,
    pub priority: AttentionPriority,
}

/// "2026-12-10" -> "Dec 10, 2026". Anything unexpected is shown as it came.
fn format_date(iso: &str) -> String {
    const SHORT_MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let parts: Vec<&str> = iso.split('-').collect();
    if parts.len() == 3 {
        let month: Option<usize> = parts[1].parse::<usize>().ok();
        let day: Option<u32> = parts[2].parse::<u32>().ok();
        if let (Some(month), Some(day)) = (month, day) {
            if (1..=12).contains(&month) {
                return format!("{} {}, {}", SHORT_MONTHS[month - 1], day, parts[0]);
            }
        }
    }
    iso.to_string()
}

/// A card with applications that need staff action, sorted by urgency then days
/// in stage. Columns: client, visa type, stage, days in stage, due date, priority.
///
/// Styles are in design.css (.card, .data-table, .avatar, .badge).
#[component]
pub fn NeedsAttention(
    items: Vec<AttentionItem>,
    title: String,
    #[props(default)] description: String,
    /// Small dashed tag at the top right of the card, e.g. "Sample data".
    #[props(default)]
    tag: Option<String>,
    /// Called when "View all" is clicked (e.g. to go to the applications page).
    #[props(default)]
    on_view_all: Option<EventHandler<()>>,
) -> Element {
    let mut ranked: Vec<AttentionItem> = items;
    ranked.sort_by(
        |a: &AttentionItem, b: &AttentionItem| -> std::cmp::Ordering {
            a.priority
                .sort_key()
                .cmp(&b.priority.sort_key())
                .then(b.days_in_stage.cmp(&a.days_in_stage))
        },
    );

    rsx! {
        section { class: "card", "aria-labelledby": "needs-attention-title",
            header { class: "card-head",
                div { class: "card-head-text",
                    h3 { class: "card-title", id: "needs-attention-title", "{title}" }
                    if !description.is_empty() {
                        p { class: "card-desc", "{description}" }
                    }
                }
                div { class: "card-head-actions",
                    if let Some(text) = tag {
                        span { class: "card-tag", "{text}" }
                    }
                    button {
                        class: "card-link",
                        r#type: "button",
                        onclick: move |_: MouseEvent| {
                            if let Some(handler) = &on_view_all {
                                handler.call(());
                            }
                        },
                        "View all"
                    }
                }
            }

            ScrollArea {
                axis: ScrollAxis::Horizontal,
                class: "data-table-wrap",
                role: "region",
                label: "Applications that need attention, scrolls sideways on small screens",
                focusable: true,
                table { class: "data-table",
                    caption { class: "visually-hidden", "Applications needing staff action" }
                    thead {
                        tr {
                            th { scope: "col", "Client" }
                            th { scope: "col", "Visa type" }
                            th { scope: "col", "Stage" }
                            th { scope: "col", class: "data-table-num", "Days in stage" }
                            th { scope: "col", "Due" }
                            th { scope: "col", "Priority" }
                        }
                    }
                    tbody {
                        for (index, item) in ranked.iter().enumerate() {
                            tr { key: "{index}-{item.client}-{item.due}",
                                th { scope: "row",
                                    span { class: "data-table-person",
                                        Avatar { name: item.client.clone(), index }
                                        span { class: "data-table-name", "{item.client}" }
                                    }
                                }
                                td { "{item.visa_type}" }
                                td { "{item.stage}" }
                                td { class: "data-table-num", "{item.days_in_stage}" }
                                td { class: "text-nowrap",
                                    time { datetime: "{item.due}", "{format_date(&item.due)}" }
                                }
                                td {
                                    span { class: item.priority.class(), "{item.priority.label()}" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
