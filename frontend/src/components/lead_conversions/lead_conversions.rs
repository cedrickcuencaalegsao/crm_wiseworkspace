use dioxus::prelude::*;

use crate::components::avatar::Avatar;

/// One agent in the lead conversion ranking.
#[derive(Clone, PartialEq, Debug)]
pub struct AgentConversions {
    pub name: String,
    pub department: String,
    /// Any CSS color, e.g. "var(--chart-blue)" (same colors as the charts).
    pub department_color: String,
    /// Leads this agent turned into clients in the period.
    pub converted_count: u32,
}

/// A card with agents ranked by converted lead count. Each row has the rank,
/// an initials avatar, the name and department, the count and a thin bar relative
/// to the top agent. The list is sorted here, so the order passed in does not
/// matter.
///
/// Styles are in design.css (.card, .rank-list, .avatar, .progress).
#[component]
pub fn LeadConversions(
    agents: Vec<AgentConversions>,
    title: String,
    #[props(default)] description: String,
    /// Small dashed tag at the top right of the card, e.g. "Sample data".
    #[props(default)]
    tag: Option<String>,
) -> Element {
    let mut ranked: Vec<AgentConversions> = agents;
    ranked.sort_by(
        |a: &AgentConversions, b: &AgentConversions| -> std::cmp::Ordering {
            b.converted_count.cmp(&a.converted_count)
        },
    );
    let top: u32 = ranked
        .first()
        .map(|a: &AgentConversions| -> u32 { a.converted_count })
        .unwrap_or(0);

    rsx! {
        section { class: "card", "aria-labelledby": "lead-conversions-title",
            header { class: "card-head",
                div { class: "card-head-text",
                    h3 { class: "card-title", id: "lead-conversions-title", "{title}" }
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
                        span { class: "rank-value", "{agent.converted_count}" }
                        span { class: "progress rank-bar", "aria-hidden": "true",
                            span {
                                class: "progress-bar",
                                style: "width: {share_percent(agent.converted_count, top):.1}%",
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Width of the bar as a percent of the top agent (0 to 100).
fn share_percent(value: u32, top: u32) -> f64 {
    if top == 0 {
        return 0.0;
    }
    (value as f64 / top as f64 * 100.0).clamp(0.0, 100.0)
}
