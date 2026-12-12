use dioxus::prelude::*;

use crate::components::avatar::Avatar;

/// One officer in the approvals ranking.
#[derive(Clone, PartialEq, Debug)]
pub struct OfficerApprovals {
    pub name: String,
    pub department: String,
    /// Any CSS color, e.g. "var(--chart-blue)" (same colors as the charts).
    pub department_color: String,
    /// Visas this officer got approved in the period.
    pub approved_count: u32,
}

/// A card with officers ranked by approved visa count. Each row has the rank,
/// an initials avatar, the name and department, the count and a thin bar relative
/// to the top officer. The list is sorted here, so the order passed in does not
/// matter.
///
/// Styles are in design.css (.card, .rank-list, .avatar, .progress).
#[component]
pub fn ApprovalsByOfficer(
    officers: Vec<OfficerApprovals>,
    title: String,
    #[props(default)] description: String,
    /// Small dashed tag at the top right of the card, e.g. "Sample data".
    #[props(default)]
    tag: Option<String>,
) -> Element {
    let mut ranked: Vec<OfficerApprovals> = officers;
    ranked.sort_by(
        |a: &OfficerApprovals, b: &OfficerApprovals| -> std::cmp::Ordering {
            b.approved_count.cmp(&a.approved_count)
        },
    );
    let top: u32 = ranked
        .first()
        .map(|o: &OfficerApprovals| -> u32 { o.approved_count })
        .unwrap_or(0);

    rsx! {
        section { class: "card", "aria-labelledby": "approvals-by-officer-title",
            header { class: "card-head",
                div { class: "card-head-text",
                    h3 { class: "card-title", id: "approvals-by-officer-title", "{title}" }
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
                for (index, officer) in ranked.iter().enumerate() {
                    li { key: "{index}-{officer.name}", class: "rank-item",
                        span { class: "rank-num", "{index + 1}" }
                        Avatar { name: officer.name.clone(), index, large: true }
                        span { class: "rank-text",
                            span { class: "rank-name", "{officer.name}" }
                            span { class: "rank-meta",
                                span {
                                    class: "dot",
                                    "aria-hidden": "true",
                                    style: "--series-color: {officer.department_color}",
                                }
                                "{officer.department}"
                            }
                        }
                        span { class: "rank-value", "{officer.approved_count}" }
                        span { class: "progress rank-bar", "aria-hidden": "true",
                            span {
                                class: "progress-bar",
                                style: "width: {share_percent(officer.approved_count, top):.1}%",
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Width of the bar as a percent of the top officer (0 to 100).
fn share_percent(value: u32, top: u32) -> f64 {
    if top == 0 {
        return 0.0;
    }
    (value as f64 / top as f64 * 100.0).clamp(0.0, 100.0)
}
