use dioxus::prelude::*;

use crate::components::icons::Icon;

/// One ring of a `RadialChart`. `value` is a raw count; the component turns it
/// into a percent of the total of all segments.
#[derive(Clone, PartialEq, Debug)]
pub struct RadialSegment {
    pub name: String,
    /// Raw count (e.g. applications in this stage).
    pub value: f64,
    /// Any CSS color, e.g. "var(--chart-blue)".
    pub color: String,
}

impl RadialSegment {
    pub fn new(name: &str, value: f64, color: &str) -> Self {
        RadialSegment {
            name: name.to_string(),
            value,
            color: color.to_string(),
        }
    }
}

/// Geometry for one concentric ring (track + filled value arc).
struct RingGeom {
    name: String,
    color: String,
    /// Inline CSS variables: the ring color and its entrance delay (outer ring first).
    style: String,
    value: f64,
    percent: f64,
    track_d: String,
    value_d: String,
}

/// SVG viewBox size. Circles stay round via `preserveAspectRatio="xMidYMid meet"`.
const BOX: f64 = 240.0;
const CX: f64 = BOX / 2.0;
const CY: f64 = BOX / 2.0;
/// Full track sweeps this many degrees (rust-ui / ApexCharts radialBar default).
const SWEEP_DEG: f64 = 270.0;
/// Start at 12 o'clock; sweep clockwise.
const START_DEG: f64 = -90.0;

/// Point on a circle. `deg` is standard math degrees (0 = east, CCW).
fn polar(r: f64, deg: f64) -> (f64, f64) {
    let rad: f64 = deg.to_radians();
    (CX + r * rad.cos(), CY + r * rad.sin())
}

/// SVG arc path from `start_deg` clockwise by `sweep_deg` (both math degrees).
/// Clockwise in SVG uses sweep-flag = 1. Math angles decrease when going clockwise
/// from the usual CCW convention, so the end angle is `start_deg + sweep_deg`
/// when we defined START as -90 and increase for clockwise-from-top
/// (because -90 → 0 is east, which is clockwise from north).
fn arc_path(r: f64, start_deg: f64, sweep_deg: f64) -> String {
    if r <= 0.0 || sweep_deg <= 0.0 {
        return String::new();
    }
    let sweep: f64 = sweep_deg.clamp(0.0, 359.999);
    let end_deg: f64 = start_deg + sweep;
    let (x1, y1) = polar(r, start_deg);
    let (x2, y2) = polar(r, end_deg);
    let large: u8 = if sweep > 180.0 { 1 } else { 0 };
    // sweep-flag 1 = clockwise in SVG
    format!("M {x1:.3} {y1:.3} A {r:.3} {r:.3} 0 {large} 1 {x2:.3} {y2:.3}")
}

fn format_percent(p: f64) -> String {
    if (p - p.round()).abs() < 0.05 {
        format!("{:.0}%", p.round())
    } else {
        format!("{p:.1}%")
    }
}

fn format_count(v: f64) -> String {
    if v.fract() == 0.0 {
        format!("{:.0}", v)
    } else {
        format!("{v:.1}")
    }
}

/// A card with concentric radial bars (rust-ui / ApexCharts radialBar look): each
/// segment is a ring filled to its share of the total, with a hollow center showing
/// the total count and a legend of `Name: XX%`. Pure SVG + CSS, no chart JS.
///
/// Styles are in design.css (`.radial-chart` and friends; header/footer share
/// `.line-chart-*` classes so the card chrome matches LineChart).
#[component]
pub fn RadialChart(
    title: String,
    #[props(default)] description: String,
    /// Small pill next to the title, e.g. "Placeholder data".
    #[props(default)]
    tag: Option<String>,
    segments: Vec<RadialSegment>,
    /// Muted label under the total in the hollow center, e.g. "Active".
    #[props(default = "Total".to_string())]
    center_label: String,
    /// Bold footer line, e.g. "Under Review holds 28% of active volume".
    #[props(default)]
    footer: Option<String>,
    /// Muted second footer line.
    #[props(default)]
    footer_note: Option<String>,
    /// Icon shown after the footer line (e.g. `icons::TRENDING_UP`).
    #[props(default)]
    footer_icon: Option<&'static str>,
) -> Element {
    let total: f64 = segments
        .iter()
        .map(|s: &RadialSegment| -> f64 { s.value })
        .filter(|v: &f64| -> bool { v.is_finite() && *v > 0.0 })
        .sum();

    let n: usize = segments.len().max(1);
    let outer_r: f64 = 104.0;
    let hollow_r: f64 = 36.0;
    let stroke: f64 = ((outer_r - hollow_r) / n as f64 * 0.72).clamp(6.0, 14.0);
    let step: f64 = (outer_r - hollow_r) / n as f64;

    let rings: Vec<RingGeom> = segments
        .iter()
        .enumerate()
        .map(|(i, s): (usize, &RadialSegment)| -> RingGeom {
            let percent: f64 = if total > 0.0 {
                (s.value / total * 100.0).clamp(0.0, 100.0)
            } else {
                0.0
            };
            let radius: f64 = outer_r - step * (i as f64 + 0.5);
            let value_sweep: f64 = SWEEP_DEG * (percent / 100.0);
            RingGeom {
                name: s.name.clone(),
                color: s.color.clone(),
                style: format!(
                    "--series-color: {}; --ring-delay: {:.2}s",
                    s.color,
                    0.15 + 0.10 * i as f64
                ),
                value: s.value,
                percent,
                track_d: arc_path(radius, START_DEG, SWEEP_DEG),
                value_d: arc_path(radius, START_DEG, value_sweep),
            }
        })
        .collect();

    let aria_label: String = format!(
        "{title}: {}",
        rings
            .iter()
            .map(|r: &RingGeom| -> String {
                format!("{} {}", r.name, format_percent(r.percent))
            })
            .collect::<Vec<String>>()
            .join(", ")
    );
    let total_text: String = format_count(total);
    let stroke_attr: String = format!("{stroke:.2}");

    rsx! {
        figure { class: "line-chart radial-chart",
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

            div { class: "radial-chart-body",
                div {
                    class: "radial-chart-plot",
                    role: "img",
                    "aria-label": "{aria_label}",
                    svg {
                        class: "radial-chart-svg",
                        view_box: "0 0 {BOX} {BOX}",
                        preserve_aspect_ratio: "xMidYMid meet",
                        "aria-hidden": "true",
                        for (index, ring) in rings.iter().enumerate() {
                            path {
                                key: "track-{index}",
                                class: "radial-chart-track",
                                d: "{ring.track_d}",
                                fill: "none",
                                stroke_width: "{stroke_attr}",
                                stroke_linecap: "round",
                            }
                            if !ring.value_d.is_empty() {
                                path {
                                    key: "value-{index}",
                                    class: "radial-chart-arc",
                                    d: "{ring.value_d}",
                                    fill: "none",
                                    stroke: "{ring.color}",
                                    stroke_width: "{stroke_attr}",
                                    stroke_linecap: "round",
                                    style: "{ring.style}",
                                    // Length 1 lets CSS draw the arc in with stroke-dashoffset.
                                    path_length: "1",
                                }
                            }
                        }
                    }
                    div { class: "radial-chart-center", "aria-hidden": "true",
                        span { class: "radial-chart-center-value", "{total_text}" }
                        span { class: "radial-chart-center-label", "{center_label}" }
                    }
                }

                ul { class: "radial-chart-legend",
                    for (index, ring) in rings.iter().enumerate() {
                        li {
                            key: "{index}",
                            class: "radial-chart-legend-item",
                            style: "{ring.style}",
                            span {
                                class: "line-chart-swatch",
                                "aria-hidden": "true",
                            }
                            span { class: "radial-chart-legend-name", "{ring.name}" }
                            span { class: "radial-chart-legend-value",
                                "{format_percent(ring.percent)}"
                            }
                        }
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
                        th { scope: "col", "Percent" }
                    }
                }
                tbody {
                    for (index, ring) in rings.iter().enumerate() {
                        tr { key: "{index}",
                            th { scope: "row", "{ring.name}" }
                            td { "{format_count(ring.value)}" }
                            td { "{format_percent(ring.percent)}" }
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
