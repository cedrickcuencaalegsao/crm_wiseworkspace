use dioxus::prelude::*;

use crate::components::avatar::Avatar;
use crate::components::line_chart::format_currency;
use crate::components::scroll_area::{ScrollArea, ScrollAxis};

/// Payment state shown as a badge.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TxStatus {
    Paid,
    Pending,
    Refunded,
}

impl TxStatus {
    /// Text inside the badge.
    fn label(self) -> &'static str {
        match self {
            TxStatus::Paid => "Paid",
            TxStatus::Pending => "Pending",
            TxStatus::Refunded => "Refunded",
        }
    }

    /// Badge classes (see `.badge` in design.css).
    fn class(self) -> &'static str {
        match self {
            TxStatus::Paid => "badge badge-success",
            TxStatus::Pending => "badge badge-warning",
            TxStatus::Refunded => "badge badge-neutral",
        }
    }
}

/// One row of the table.
#[derive(Clone, PartialEq, Debug)]
pub struct Transaction {
    pub client: String,
    /// e.g. "Tourist Visa", "Student Visa", "Work Permit", "Travel Package".
    pub service: String,
    pub department: String,
    /// Any CSS color, e.g. "var(--chart-blue)" (same colors as the revenue chart).
    pub department_color: String,
    pub amount: f64,
    /// ISO date, "YYYY-MM-DD".
    pub date: String,
    pub status: TxStatus,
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

/// A card with a table of the latest payments: client, service, department,
/// amount, date and a status badge. The table scrolls sideways inside the card
/// on narrow screens.
///
/// Styles are in design.css (.card, .data-table, .avatar, .badge).
#[component]
pub fn RecentTransactions(
    transactions: Vec<Transaction>,
    title: String,
    #[props(default)] description: String,
    /// Small dashed tag at the top right of the card, e.g. "Placeholder data".
    #[props(default)]
    tag: Option<String>,
    /// Called when "View all" is clicked (e.g. to go to the transactions page).
    #[props(default)]
    on_view_all: Option<EventHandler<()>>,
) -> Element {
    rsx! {
        section { class: "card", "aria-labelledby": "recent-transactions-title",
            header { class: "card-head",
                div { class: "card-head-text",
                    h3 { class: "card-title", id: "recent-transactions-title", "{title}" }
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
                label: "Recent transactions table, scrolls sideways on small screens",
                focusable: true,
                table { class: "data-table",
                    caption { class: "visually-hidden", "Most recent client payments" }
                    thead {
                        tr {
                            th { scope: "col", "Client" }
                            th { scope: "col", "Service" }
                            th { scope: "col", "Department" }
                            th { scope: "col", class: "data-table-num", "Amount" }
                            th { scope: "col", "Date" }
                            th { scope: "col", "Status" }
                        }
                    }
                    tbody {
                        for (index, tx) in transactions.iter().enumerate() {
                            tr { key: "{index}-{tx.client}-{tx.date}",
                                th { scope: "row",
                                    span { class: "data-table-person",
                                        Avatar { name: tx.client.clone(), index }
                                        span { class: "data-table-name", "{tx.client}" }
                                    }
                                }
                                td { "{tx.service}" }
                                td {
                                    span { class: "data-table-dept",
                                        span {
                                            class: "dot",
                                            "aria-hidden": "true",
                                            style: "--series-color: {tx.department_color}",
                                        }
                                        "{tx.department}"
                                    }
                                }
                                td { class: "data-table-num", "{format_currency(tx.amount)}" }
                                td { class: "text-nowrap",
                                    time { datetime: "{tx.date}", "{format_date(&tx.date)}" }
                                }
                                td { span { class: tx.status.class(), "{tx.status.label()}" } }
                            }
                        }
                    }
                }
            }
        }
    }
}
