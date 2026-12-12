use dioxus::prelude::*;

use crate::components::scroll_area::{ScrollArea, ScrollAxis};

/// Severity of a system log line.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LogLevel {
    Error,
    Warn,
    Info,
}

impl LogLevel {
    fn label(self) -> &'static str {
        match self {
            LogLevel::Error => "Error",
            LogLevel::Warn => "Warn",
            LogLevel::Info => "Info",
        }
    }

    fn class(self) -> &'static str {
        match self {
            LogLevel::Error => "badge badge-danger",
            LogLevel::Warn => "badge badge-warning",
            LogLevel::Info => "badge badge-info",
        }
    }
}

/// One row in the realtime system logs feed.
#[derive(Clone, PartialEq, Debug)]
pub struct SystemLog {
    /// ISO datetime or clock time, e.g. "2026-12-11T14:32:08" or "14:32:08".
    pub time: String,
    pub level: LogLevel,
    /// Service or worker name, e.g. "api", "email-worker".
    pub service: String,
    pub message: String,
    /// Retry attempts for this event; `0` means none.
    pub retries: u32,
}

/// Filter chip shown in the card header.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum LogFilter {
    All,
    Error,
    Warn,
    Info,
}

impl LogFilter {
    fn label(self) -> &'static str {
        match self {
            LogFilter::All => "All",
            LogFilter::Error => "Error",
            LogFilter::Warn => "Warn",
            LogFilter::Info => "Info",
        }
    }

    fn matches(self, level: LogLevel) -> bool {
        match self {
            LogFilter::All => true,
            LogFilter::Error => level == LogLevel::Error,
            LogFilter::Warn => level == LogLevel::Warn,
            LogFilter::Info => level == LogLevel::Info,
        }
    }
}

const FILTERS: [LogFilter; 4] = [
    LogFilter::All,
    LogFilter::Error,
    LogFilter::Warn,
    LogFilter::Info,
];

/// Formats a time string for display. Keeps clock times as-is; shortens ISO
/// datetimes to "HH:MM:SS" when possible.
fn format_time(raw: &str) -> String {
    if let Some(t) = raw.split('T').nth(1) {
        let clock: &str = t.split('.').next().unwrap_or(t);
        if clock.len() >= 8 {
            return clock[..8].to_string();
        }
        return clock.to_string();
    }
    raw.to_string()
}

/// A card with a newest-first system log feed. Level filter chips narrow the
/// table; each row shows time, level badge, service, message and retries.
///
/// Styles are in design.css (.card, .data-table, .badge, .log-filter).
#[component]
pub fn SystemLogs(
    logs: Vec<SystemLog>,
    title: String,
    #[props(default)] description: String,
    /// Small dashed tag at the top right of the card, e.g. "Sample data".
    #[props(default)]
    tag: Option<String>,
    /// Called when "View all" is clicked.
    #[props(default)]
    on_view_all: Option<EventHandler<()>>,
) -> Element {
    let mut filter: Signal<LogFilter> = use_signal(|| LogFilter::All);
    let active: LogFilter = filter();
    let visible: Vec<&SystemLog> = logs
        .iter()
        .filter(|log: &&SystemLog| -> bool { active.matches(log.level) })
        .collect();

    rsx! {
        section { class: "card", "aria-labelledby": "system-logs-title",
            header { class: "card-head",
                div { class: "card-head-text",
                    h3 { class: "card-title", id: "system-logs-title", "{title}" }
                    if !description.is_empty() {
                        p { class: "card-desc", "{description}" }
                    }
                }
                div { class: "card-head-actions",
                    if let Some(text) = tag {
                        span { class: "card-tag", "{text}" }
                    }
                    div {
                        class: "log-filters",
                        role: "group",
                        "aria-label": "Filter by log level",
                        for chip in FILTERS {
                            button {
                                key: "{chip.label()}",
                                r#type: "button",
                                class: if filter() == chip {
                                    "log-filter is-active"
                                } else {
                                    "log-filter"
                                },
                                "aria-pressed": if filter() == chip { "true" } else { "false" },
                                onclick: move |_: MouseEvent| {
                                    filter.set(chip);
                                },
                                "{chip.label()}"
                            }
                        }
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
                label: "System logs, scrolls sideways on small screens",
                focusable: true,
                table { class: "data-table",
                    caption { class: "visually-hidden", "Realtime system logs" }
                    thead {
                        tr {
                            th { scope: "col", "Time" }
                            th { scope: "col", "Level" }
                            th { scope: "col", "Service" }
                            th { scope: "col", "Message" }
                            th { scope: "col", class: "data-table-num", "Retries" }
                        }
                    }
                    tbody {
                        if visible.is_empty() {
                            tr {
                                td {
                                    colspan: "5",
                                    class: "data-table-empty",
                                    "No logs for this filter"
                                }
                            }
                        }
                        for (index, log) in visible.iter().enumerate() {
                            tr { key: "{index}-{log.time}-{log.service}",
                                td { class: "text-nowrap",
                                    time { datetime: "{log.time}", "{format_time(&log.time)}" }
                                }
                                td {
                                    span { class: log.level.class(), "{log.level.label()}" }
                                }
                                td { class: "text-nowrap", "{log.service}" }
                                td { "{log.message}" }
                                td { class: "data-table-num",
                                    if log.retries > 0 {
                                        "{log.retries}"
                                    } else {
                                        "—"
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
