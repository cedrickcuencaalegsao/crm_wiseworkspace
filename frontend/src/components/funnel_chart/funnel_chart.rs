use dioxus::prelude::*;

use crate::components::icons::Icon;

/// One stage of a `FunnelChart`. Pass the stages in pipeline order, widest first.
/// `value` is a raw count; the component turns it into a percent of the first stage.
#[derive(Clone, PartialEq, Debug)]
pub struct FunnelStage {
    pub name: String,
    /// Word for the step into this stage, shown between the bars as "81% contacted".
    /// Leave empty to use the stage name in lower case.
    pub step: String,
    /// Raw count (e.g. leads that reached this stage).
    pub value: f64,
    /// Any CSS color, e.g. "var(--chart-purple)".
    pub color: String,
}

impl FunnelStage {
    pub fn new(name: &str, step: &str, value: f64, color: &str) -> Self {
        FunnelStage {
            name: name.to_string(),
            step: step.to_string(),
            value,
            color: color.to_string(),
        }
    }
}

/// Everything one row needs to draw itself.
struct StageRow {
    name: String,
    /// Inline CSS variables: the bar color and its entrance delay (top bar first).
    style: String,
    value: f64,
    /// Share of the first stage, 0 to 100.
    percent: f64,
    /// Width of the bar, as a percent of the track.
    width: f64,
    /// Share of the previous stage that reached this one, 0 to 100. None for the first stage.
    step_percent: Option<f64>,
    /// Text between this bar and the one above, e.g. "81% contacted".
    step_text: Option<String>,
}

/// A stage with a count above zero still gets a bar this wide, so it stays visible.
const MIN_BAR_PERCENT: f64 = 2.0;

fn format_percent(p: f64) -> String {
    format!("{:.0}%", p.round())
}

fn format_count(v: f64) -> String {
    if v.fract() == 0.0 {
        format!("{:.0}", v)
    } else {
        format!("{v:.1}")
    }
}

/// `part` as a percent of `whole` (0 to 100). Zero when `whole` is not a positive number.
fn share(part: f64, whole: f64) -> f64 {
    if whole.is_finite() && part.is_finite() && whole > 0.0 {
        (part / whole * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    }
}

/// A card with a conversion funnel: one centred bar per stage, each as wide as its
/// share of the first stage, with the count and percent beside it and the
/// stage-to-stage rate between the bars. Plain HTML + CSS, no chart JS.
///
/// Styles are in design.css (`.funnel-chart` and friends; header/footer share
/// `.line-chart-*` classes so the card chrome matches LineChart).
#[component]
pub fn FunnelChart(
    title: String,
    #[props(default)] description: String,
    /// Small pill next to the title, e.g. "Placeholder data".
    #[props(default)]
    tag: Option<String>,
    stages: Vec<FunnelStage>,
    /// Bold footer line, e.g. "22% of December leads became clients".
    #[props(default)]
    footer: Option<String>,
    /// Muted second footer line.
    #[props(default)]
    footer_note: Option<String>,
    /// Icon shown after the footer line (e.g. `icons::TRENDING_UP`).
    #[props(default)]
    footer_icon: Option<&'static str>,
) -> Element {
    let first_value: f64 = stages
        .first()
        .map(|s: &FunnelStage| -> f64 { s.value })
        .unwrap_or(0.0);

    let rows: Vec<StageRow> = stages
        .iter()
        .enumerate()
        .map(|(i, s): (usize, &FunnelStage)| -> StageRow {
            let percent: f64 = share(s.value, first_value);
            let width: f64 = if s.value > 0.0 {
                percent.max(MIN_BAR_PERCENT)
            } else {
                0.0
            };
            let step_percent: Option<f64> = if i == 0 {
                None
            } else {
                Some(share(s.value, stages[i - 1].value))
            };
            let step_word: String = if s.step.is_empty() {
                s.name.to_lowercase()
            } else {
                s.step.clone()
            };
            StageRow {
                name: s.name.clone(),
                style: format!(
                    "--series-color: {}; --bar-delay: {:.2}s",
                    s.color,
                    0.15 + 0.10 * i as f64
                ),
                value: s.value,
                percent,
                width,
                step_percent,
                step_text: step_percent
                    .map(|p: f64| -> String { format!("{} {step_word}", format_percent(p)) }),
            }
        })
        .collect();

    let aria_label: String = format!(
        "{title}: {}",
        rows.iter()
            .map(|r: &StageRow| -> String {
                format!(
                    "{} {} ({})",
                    r.name,
                    format_count(r.value),
                    format_percent(r.percent)
                )
            })
            .collect::<Vec<String>>()
            .join(", ")
    );

    rsx! {
        figure { class: "line-chart funnel-chart",
            figcaption { class: "line-chart-head",
                div { class: "line-chart-head-text",
                    h3 { class: "line-chart-title", "{title}" }
                    if !description.is_empty() {
                        p { class: "line-chart-desc", "{description}" }
                    }
                }
                if let Some(text) = tag {
                    span { class: "line-chart-tag", "{text}" }
                }
            }

            div {
                class: "funnel-chart-body",
                role: "img",
                "aria-label": "{aria_label}",
                for (index, row) in rows.iter().enumerate() {
                    div {
                        key: "{index}",
                        class: "funnel-chart-stage",
                        style: "{row.style}",
                        if let Some(text) = &row.step_text {
                            span { class: "funnel-chart-step", "{text}" }
                        }
                        span { class: "funnel-chart-name", "{row.name}" }
                        span { class: "funnel-chart-track",
                            span {
                                class: "funnel-chart-bar",
                                style: "width: {row.width:.1}%",
                            }
                        }
                        span { class: "funnel-chart-count", "{format_count(row.value)}" }
                        span { class: "funnel-chart-percent", "{format_percent(row.percent)}" }
                    }
                }
            }

            // Same numbers as the chart, for screen readers.
            table { class: "line-chart-sr",
                caption { "{title}" }
                thead {
                    tr {
                        th { scope: "col", "Stage" }
                        th { scope: "col", "Count" }
                        th { scope: "col", "Percent of first stage" }
                        th { scope: "col", "Percent of previous stage" }
                    }
                }
                tbody {
                    for (index, row) in rows.iter().enumerate() {
                        tr { key: "{index}",
                            th { scope: "row", "{row.name}" }
                            td { "{format_count(row.value)}" }
                            td { "{format_percent(row.percent)}" }
                            td {
                                if let Some(p) = row.step_percent {
                                    "{format_percent(p)}"
                                }
                            }
                        }
                    }
                }
            }

            if footer.is_some() || footer_note.is_some() {
                div { class: "line-chart-footer",
                    if let Some(text) = footer {
                        p { class: "line-chart-footer-main",
                            "{text}"
                            if let Some(svg) = footer_icon {
                                Icon { svg, size: 16 }
                            }
                        }
                    }
                    if let Some(note) = footer_note {
                        p { class: "line-chart-footer-note", "{note}" }
                    }
                }
            }
        }
    }
}
