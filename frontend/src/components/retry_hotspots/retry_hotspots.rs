use dioxus::prelude::*;

use crate::components::avatar::Avatar;

/// One service or job in the retry hotspots ranking.
#[derive(Clone, PartialEq, Debug)]
pub struct RetryHotspot {
    pub service: String,
    /// e.g. "Background job", "API", "Queue".
    pub category: String,
    /// Any CSS color, e.g. "var(--chart-blue)".
    pub category_color: String,
    pub retry_count: u32,
    /// Relative age of the last failure, e.g. "12m ago".
    pub last_failure: String,
}

/// A card with services ranked by retry count. Each row has the rank, an
/// initials avatar, the service and category, the retry count and a thin bar
/// relative to the top service. The list is sorted here.
///
/// Styles are in design.css (.card, .rank-list, .avatar, .progress).
#[component]
pub fn RetryHotspots(
    hotspots: Vec<RetryHotspot>,
    title: String,
    #[props(default)] description: String,
    /// Small dashed tag at the top right of the card, e.g. "Sample data".
    #[props(default)]
    tag: Option<String>,
) -> Element {
    let mut ranked: Vec<RetryHotspot> = hotspots;
    ranked.sort_by(|a: &RetryHotspot, b: &RetryHotspot| -> std::cmp::Ordering {
        b.retry_count.cmp(&a.retry_count)
    });
    let top: u32 = ranked
        .first()
        .map(|h: &RetryHotspot| -> u32 { h.retry_count })
        .unwrap_or(0);

    rsx! {
        section { class: "card", "aria-labelledby": "retry-hotspots-title",
            header { class: "card-head",
                div { class: "card-head-text",
                    h3 { class: "card-title", id: "retry-hotspots-title", "{title}" }
                    if !description.is_empty() {
                        p { class: "card-desc", "{description}" }
                    }
                }
                div { class: "card-head-actions",
                    if let Some(text) = tag {
                        span { class: "card-tag", "{text}" }
                    }
                }
            }

            ol { class: "rank-list",
                for (index, spot) in ranked.iter().enumerate() {
                    li { key: "{index}-{spot.service}", class: "rank-item",
                        span { class: "rank-num", "{index + 1}" }
                        Avatar { name: spot.service.clone(), index, large: true }
                        span { class: "rank-text",
                            span { class: "rank-name", "{spot.service}" }
                            span { class: "rank-meta",
                                span {
                                    class: "dot",
                                    "aria-hidden": "true",
                                    style: "--series-color: {spot.category_color}",
                                }
                                "{spot.category} · {spot.last_failure}"
                            }
                        }
                        span { class: "rank-value", "{spot.retry_count}" }
                        span { class: "progress rank-bar", "aria-hidden": "true",
                            span {
                                class: "progress-bar",
                                style: "width: {share_percent(spot.retry_count, top):.1}%",
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Width of the bar as a percent of the top hotspot (0 to 100).
fn share_percent(value: u32, top: u32) -> f64 {
    if top == 0 {
        return 0.0;
    }
    (value as f64 / top as f64 * 100.0).clamp(0.0, 100.0)
}
