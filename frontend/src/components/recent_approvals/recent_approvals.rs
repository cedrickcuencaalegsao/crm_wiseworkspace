use dioxus::prelude::*;

use crate::components::avatar::Avatar;
use crate::components::scroll_area::{ScrollArea, ScrollAxis};

/// One row of the table: a visa that was approved.
#[derive(Clone, PartialEq, Debug)]
pub struct Approval {
    pub client: String,
    /// e.g. "Tourist Visa", "Student Visa", "Work Permit".
    pub visa_type: String,
    /// Destination country, e.g. "Canada".
    pub destination: String,
    /// Any CSS color, e.g. "#264dcd" (same colors as the approvals chart).
    pub destination_color: String,
    /// Officer who handled the application.
    pub officer: String,
    /// Days from filing to approval.
    pub processing_days: u32,
    /// ISO date of the approval, "YYYY-MM-DD".
    pub approved: String,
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

/// "1 day", "34 days".
fn format_days(days: u32) -> String {
    if days == 1 {
        "1 day".to_string()
    } else {
        format!("{days} days")
    }
}

/// A card with a table of the latest approved visas: client, visa type,
/// destination, officer, processing time and approval date. Rows are sorted
/// newest first here, so the order passed in does not matter. The table scrolls
/// sideways inside the card on narrow screens.
///
/// Styles are in design.css (.card, .data-table, .avatar, .dot).
#[component]
pub fn RecentApprovals(
    approvals: Vec<Approval>,
    title: String,
    #[props(default)] description: String,
    /// Small dashed tag at the top right of the card, e.g. "Sample data".
    #[props(default)]
    tag: Option<String>,
    /// Called when "View all" is clicked (e.g. to go to the approvals page).
    #[props(default)]
    on_view_all: Option<EventHandler<()>>,
) -> Element {
    // ISO dates sort correctly as plain text. The sort is stable, so rows with
    // the same date keep the order they were passed in.
    let mut sorted: Vec<Approval> = approvals;
    sorted.sort_by(|a: &Approval, b: &Approval| -> std::cmp::Ordering {
        b.approved.cmp(&a.approved)
    });

    rsx! {
        section { class: "card", "aria-labelledby": "recent-approvals-title",
            header { class: "card-head",
                div { class: "card-head-text",
                    h3 { class: "card-title", id: "recent-approvals-title", "{title}" }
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
                label: "Recent approvals table, scrolls sideways on small screens",
                focusable: true,
                table { class: "data-table",
                    caption { class: "visually-hidden", "Most recently approved visas" }
                    thead {
                        tr {
                            th { scope: "col", "Client" }
                            th { scope: "col", "Visa type" }
                            th { scope: "col", "Destination" }
                            th { scope: "col", "Officer" }
                            th { scope: "col", class: "data-table-num", "Processing time" }
                            th { scope: "col", "Approved" }
                        }
                    }
                    tbody {
                        for (index, approval) in sorted.iter().enumerate() {
                            tr { key: "{index}-{approval.client}-{approval.approved}",
                                th { scope: "row",
                                    span { class: "data-table-person",
                                        Avatar { name: approval.client.clone(), index }
                                        span { class: "data-table-name", "{approval.client}" }
                                    }
                                }
                                td { "{approval.visa_type}" }
                                td {
                                    span { class: "data-table-dept",
                                        span {
                                            class: "dot",
                                            "aria-hidden": "true",
                                            style: "--series-color: {approval.destination_color}",
                                        }
                                        "{approval.destination}"
                                    }
                                }
                                td { class: "text-nowrap", "{approval.officer}" }
                                td { class: "data-table-num", "{format_days(approval.processing_days)}" }
                                td { class: "text-nowrap",
                                    time {
                                        datetime: "{approval.approved}",
                                        "{format_date(&approval.approved)}"
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
