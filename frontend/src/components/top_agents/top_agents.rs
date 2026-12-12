use dioxus::prelude::*;

use crate::components::avatar::Avatar;
use crate::components::line_chart::format_currency;

/// One agent in the ranking.
#[derive(Clone, PartialEq, Debug)]
pub struct AgentRevenue {
    pub name: String,
    pub department: String,
    /// Any CSS color, e.g. "var(--chart-blue)" (same colors as the revenue chart).
    pub department_color: String,
    /// Revenue this month, in dollars.
    pub revenue: f64,
}

/// A card with a ranked list of agents by revenue. Each row has the rank, an
/// initials avatar, the name and department, the amount and a thin bar that is
/// relative to the top agent. The list is sorted here, so the order passed in
/// does not matter.
///
/// Styles are in design.css (.card, .rank-list, .avatar, .progress).
#[component]
pub fn TopAgents(
    agents: Vec<AgentRevenue>,
    title: String,
    #[props(default)] description: String,
    /// Small dashed tag at the top right of the card, e.g. "Placeholder data".
    #[props(default)]
    tag: Option<String>,
) -> Element {
    let mut ranked: Vec<AgentRevenue> = agents;
    ranked.sort_by(|a: &AgentRevenue, b: &AgentRevenue| -> std::cmp::Ordering {
        b.revenue
            .partial_cmp(&a.revenue)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let top: f64 = ranked
        .first()
        .map(|a: &AgentRevenue| -> f64 { a.revenue })
        .unwrap_or(0.0);

    rsx! {
        section { class: "card", "aria-labelledby": "top-agents-title",
            header { class: "card-head",
                div { class: "card-head-text",
                    h3 { class: "card-title", id: "top-agents-title", "{title}" }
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
                for (index, agent) in ranked.iter().enumerate() {
                    li { key: "{index}-{agent.name}", class: "rank-item",
                        span { class: "rank-num", "{index + 1}" }
                        Avatar { name: agent.name.clone(), index, large: true }
                        span { class: "rank-text",
                            span { class: "rank-name", "{agent.name}" }
                            span { class: "rank-meta",
                                span {
                                    class: "dot",
                                    "aria-hidden": "true",
                                    style: "--series-color: {agent.department_color}",
                                }
                                "{agent.department}"
                            }
                        }
                        span { class: "rank-value", "{format_currency(agent.revenue)}" }
                        span { class: "progress rank-bar", "aria-hidden": "true",
                            span {
                                class: "progress-bar",
                                style: "width: {share_percent(agent.revenue, top):.1}%",
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Width of the bar as a percent of the top agent (0 to 100).
fn share_percent(value: f64, top: f64) -> f64 {
    if top <= 0.0 {
        return 0.0;
    }
    (value / top * 100.0).clamp(0.0, 100.0)
}
