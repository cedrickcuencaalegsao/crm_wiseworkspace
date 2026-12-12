use dioxus::prelude::*;

use crate::components::avatar::Avatar;
use crate::components::scroll_area::{ScrollArea, ScrollAxis};

/// Where a lead is in the sales pipeline.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LeadStatus {
    New,
    Contacted,
    Qualified,
    Lost,
}

impl LeadStatus {
    fn label(self) -> &'static str {
        match self {
            LeadStatus::New => "New",
            LeadStatus::Contacted => "Contacted",
            LeadStatus::Qualified => "Qualified",
            LeadStatus::Lost => "Lost",
        }
    }

    fn class(self) -> &'static str {
        match self {
            LeadStatus::New => "badge badge-info",
            LeadStatus::Contacted => "badge badge-warning",
            LeadStatus::Qualified => "badge badge-success",
            LeadStatus::Lost => "badge badge-danger",
        }
    }
}

/// One row of the table: a person who enquired.
#[derive(Clone, PartialEq, Debug)]
pub struct Lead {
    pub name: String,
    /// Service the lead asked about, e.g. "Student Visa".
    pub interest: String,
    /// Where the lead came from, e.g. "Facebook".
    pub source: String,
    /// Any CSS color, e.g. "var(--chart-blue)" (same colors as the sources chart).
    pub source_color: String,
    /// Agent the lead is assigned to.
    pub assigned_to: String,
    /// ISO date the enquiry came in, "YYYY-MM-DD".
    pub received: String,
    pub status: LeadStatus,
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

/// A card with a table of the latest leads: name, service they asked about,
/// source, assigned agent, date received and status. Rows are sorted newest
/// first here, so the order passed in does not matter. The table scrolls
/// sideways inside the card on narrow screens.
///
/// Styles are in design.css (.card, .data-table, .avatar, .badge, .dot).
#[component]
pub fn RecentLeads(
    leads: Vec<Lead>,
    title: String,
    #[props(default)] description: String,
    /// Small dashed tag at the top right of the card, e.g. "Sample data".
    #[props(default)]
    tag: Option<String>,
    /// Called when "View all" is clicked (e.g. to go to the leads page).
    #[props(default)]
    on_view_all: Option<EventHandler<()>>,
) -> Element {
    // ISO dates sort correctly as plain text. The sort is stable, so rows with
    // the same date keep the order they were passed in.
    let mut sorted: Vec<Lead> = leads;
    sorted.sort_by(|a: &Lead, b: &Lead| -> std::cmp::Ordering { b.received.cmp(&a.received) });

    rsx! {
        section { class: "card", "aria-labelledby": "recent-leads-title",
            header { class: "card-head",
                div { class: "card-head-text",
                    h3 { class: "card-title", id: "recent-leads-title", "{title}" }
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
                label: "Recent leads table, scrolls sideways on small screens",
                focusable: true,
                table { class: "data-table",
                    caption { class: "visually-hidden", "Most recent leads" }
                    thead {
                        tr {
                            th { scope: "col", "Lead" }
                            th { scope: "col", "Interested in" }
                            th { scope: "col", "Source" }
                            th { scope: "col", "Assigned to" }
                            th { scope: "col", "Received" }
                            th { scope: "col", "Status" }
                        }
                    }
                    tbody {
                        for (index, lead) in sorted.iter().enumerate() {
                            tr { key: "{index}-{lead.name}-{lead.received}",
                                th { scope: "row",
                                    span { class: "data-table-person",
                                        Avatar { name: lead.name.clone(), index }
                                        span { class: "data-table-name", "{lead.name}" }
                                    }
                                }
                                td { "{lead.interest}" }
                                td {
                                    span { class: "data-table-dept",
                                        span {
                                            class: "dot",
                                            "aria-hidden": "true",
                                            style: "--series-color: {lead.source_color}",
                                        }
                                        "{lead.source}"
                                    }
                                }
                                td { class: "text-nowrap", "{lead.assigned_to}" }
                                td { class: "text-nowrap",
                                    time {
                                        datetime: "{lead.received}",
                                        "{format_date(&lead.received)}"
                                    }
                                }
                                td {
                                    span { class: lead.status.class(), "{lead.status.label()}" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
