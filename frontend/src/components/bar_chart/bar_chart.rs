use std::rc::Rc;

use dioxus::prelude::*;

use crate::components::icons::Icon;
use crate::components::line_chart::{format_compact_number, ChartSeries};

// ---------------------------------------------------------------------
// Coordinate space
// ---------------------------------------------------------------------
// The SVG uses a square 0..1000 viewBox stretched over the plot area
// (preserveAspectRatio="none"). Axis labels, guide and tooltip stay as
// plain HTML positioned with percentages.
const BOX: f64 = 1000.0;
/// Fraction of each month band used by the bar group (rest is padding).
const GROUP_FRACTION: f64 = 0.72;
/// Gap between bars inside a group, as a fraction of one bar's width.
const BAR_GAP_FRACTION: f64 = 0.18;

/// The y-axis range and the distance between ticks.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Scale {
    lo: f64,
    hi: f64,
    step: f64,
}

impl Scale {
    /// How far down (0.0 = top, 1.0 = bottom) a value sits.
    fn y_fraction(&self, v: f64) -> f64 {
        let span: f64 = self.hi - self.lo;
        if span <= 0.0 {
            return 0.5;
        }
        ((self.hi - v) / span).clamp(0.0, 1.0)
    }

    /// The tick values from the bottom of the axis to the top.
    fn ticks(&self) -> Vec<f64> {
        let count: usize = (((self.hi - self.lo) / self.step).round() as usize).max(1);
        (0..=count)
            .map(|i: usize| -> f64 { self.lo + self.step * i as f64 })
            .collect()
    }
}

/// Rounds a raw step up to 1, 2, 2.5, 5 or 10 times a power of ten.
fn nice_step(raw: f64) -> f64 {
    if !raw.is_finite() || raw <= 0.0 {
        return 1.0;
    }
    let base: f64 = 10f64.powf(raw.log10().floor());
    let f: f64 = raw / base;
    let nice: f64 = if f <= 1.0 {
        1.0
    } else if f <= 2.0 {
        2.0
    } else if f <= 2.5 {
        2.5
    } else if f <= 5.0 {
        5.0
    } else {
        10.0
    };
    nice * base
}

/// Axis range with about four intervals (5 ticks), always including zero.
fn nice_scale(min: f64, max: f64) -> Scale {
    let low: f64 = min.min(0.0);
    let high: f64 = max.max(0.0);
    let span: f64 = if high - low > 0.0 { high - low } else { 1.0 };
    let step: f64 = nice_step(span / 4.0);
    let lo: f64 = (low / step).floor() * step;
    let mut hi: f64 = (high / step).ceil() * step;
    if hi <= lo {
        hi = lo + step;
    }
    Scale { lo, hi, step }
}

/// Horizontal center (0..1) of month band `i` of `n`.
fn band_center(i: usize, n: usize) -> f64 {
    if n == 0 {
        0.5
    } else {
        (i as f64 + 0.5) / n as f64
    }
}

/// Which month band (0..n-1) a pointer x position (in pixels) falls in.
fn index_at(x: f64, width: f64, n: usize) -> usize {
    if n == 0 || width <= 0.0 {
        return 0;
    }
    let band: f64 = (x / width * n as f64).floor();
    let max: f64 = (n - 1) as f64;
    band.clamp(0.0, max) as usize
}

/// One bar rectangle in viewBox space.
#[derive(Clone, PartialEq, Debug)]
struct BarGeom {
    key: String,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    style: String,
}

/// Builds grouped bar geometry for every series × month.
fn bar_geoms(series: &[ChartSeries], n: usize, scale: Scale) -> Vec<BarGeom> {
    let series_count: usize = series.len().max(1);
    let band_w: f64 = if n == 0 { BOX } else { BOX / n as f64 };
    let group_w: f64 = band_w * GROUP_FRACTION;
    let gap: f64 = if series_count <= 1 {
        0.0
    } else {
        group_w / series_count as f64 * BAR_GAP_FRACTION
    };
    let bar_w: f64 = if series_count == 0 {
        group_w
    } else {
        (group_w - gap * (series_count.saturating_sub(1) as f64)) / series_count as f64
    }
    .max(1.0);
    let baseline: f64 = scale.y_fraction(0.0) * BOX;

    let mut out: Vec<BarGeom> = Vec::new();
    for (si, s) in series.iter().enumerate() {
        let style: String = format!(
            "--series-color: {}; --bar-delay: {:.2}s",
            s.color,
            0.12 + 0.08 * si as f64
        );
        for (i, v) in s.data.iter().take(n).enumerate() {
            let band_left: f64 = i as f64 * band_w;
            let group_left: f64 = band_left + (band_w - group_w) / 2.0;
            let x: f64 = group_left + si as f64 * (bar_w + gap);
            let top: f64 = scale.y_fraction(*v) * BOX;
            let (y, h): (f64, f64) = if *v >= 0.0 {
                (top, (baseline - top).max(0.0))
            } else {
                (baseline, (top - baseline).max(0.0))
            };
            out.push(BarGeom {
                key: format!("{si}-{i}"),
                x,
                y,
                w: bar_w,
                h,
                style: style.clone(),
            });
        }
    }
    out
}

// ---------------------------------------------------------------------
// Component
// ---------------------------------------------------------------------

/// A card with a multi-series grouped bar chart, in the style of the shadcn / rust-ui
/// "Bar Chart": title and description, dashed horizontal grid, muted axis labels,
/// side-by-side bars per category, a legend (when there is more than one series),
/// a hover tooltip, and an optional footer. Pure SVG + CSS, no extra crates.
///
/// Styles are in design.css (`.bar-chart` / shared `.line-chart-*` chrome).
#[component]
pub fn BarChart(
    title: String,
    #[props(default)] description: String,
    /// Small pill next to the title, e.g. "Placeholder data".
    #[props(default)]
    tag: Option<String>,
    /// X-axis labels, one per category (e.g. "Jan" ... "Dec").
    labels: Vec<String>,
    /// Longer names for the tooltip and the accessible table (e.g. "January 2026").
    #[props(default)]
    full_labels: Vec<String>,
    series: Vec<ChartSeries>,
    /// Formats y-axis values (default: compact number such as "12.4k").
    #[props(default)]
    format_value: Option<Callback<f64, String>>,
    /// Formats tooltip and table values (default: same as `format_value`).
    #[props(default)]
    format_tooltip: Option<Callback<f64, String>>,
    /// Bold footer line, e.g. "Trending up by 5.2% this month".
    #[props(default)]
    footer: Option<String>,
    /// Muted second footer line.
    #[props(default)]
    footer_note: Option<String>,
    /// Icon shown before the footer line (e.g. `icons::TRENDING_UP`).
    #[props(default)]
    footer_icon: Option<&'static str>,
) -> Element {
    let mut hover: Signal<Option<usize>> = use_signal(|| -> Option<usize> { None });
    let mut plot_width: Signal<f64> = use_signal(|| -> f64 { 0.0 });
    let mut plot_node: Signal<Option<Rc<MountedData>>> =
        use_signal(|| -> Option<Rc<MountedData>> { None });

    let n: usize = labels.len();

    let axis_text = |v: f64| -> String {
        match format_value {
            Some(cb) => cb.call(v),
            None => format_compact_number(v),
        }
    };
    let tip_text = |v: f64| -> String {
        match format_tooltip.or(format_value) {
            Some(cb) => cb.call(v),
            None => format_compact_number(v),
        }
    };
    let long_label = |i: usize| -> String {
        match full_labels.get(i) {
            Some(text) if !text.is_empty() => text.clone(),
            _ => labels.get(i).cloned().unwrap_or_default(),
        }
    };

    let all_values = series
        .iter()
        .flat_map(|s: &ChartSeries| -> std::slice::Iter<'_, f64> { s.data.iter() })
        .copied()
        .filter(|v: &f64| -> bool { v.is_finite() });
    let (min, max): (f64, f64) = all_values.fold(
        (f64::INFINITY, f64::NEG_INFINITY),
        |(lo, hi): (f64, f64), v: f64| -> (f64, f64) { (lo.min(v), hi.max(v)) },
    );
    let scale: Scale = if min.is_finite() && max.is_finite() {
        nice_scale(min, max)
    } else {
        nice_scale(0.0, 1.0)
    };

    let y_ticks: Vec<(String, f64)> = scale
        .ticks()
        .into_iter()
        .map(|t: f64| -> (String, f64) { (axis_text(t), scale.y_fraction(t) * 100.0) })
        .collect();

    let x_labels: Vec<(String, f64)> = labels
        .iter()
        .enumerate()
        .map(|(i, text): (usize, &String)| -> (String, f64) {
            (text.clone(), band_center(i, n) * 100.0)
        })
        .collect();

    let bars: Vec<BarGeom> = bar_geoms(&series, n, scale);

    let first_label: String = labels.first().cloned().unwrap_or_default();
    let last_label: String = labels.last().cloned().unwrap_or_default();
    let mut aria_label: String = format!("{title}. Bar chart from {first_label} to {last_label}.");
    for s in &series {
        if let (Some(first), Some(last)) = (s.data.first(), s.data.last()) {
            let high: f64 = s.data.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            aria_label.push_str(&format!(
                " {}: from {} to {}, highest {}.",
                s.name,
                tip_text(*first),
                tip_text(*last),
                tip_text(high)
            ));
        }
    }

    let hover_index: Option<usize> = hover().filter(|i: &usize| -> bool { *i < n });
    let hover_view: Option<(f64, String, Vec<(String, String, String)>, bool)> =
        hover_index.map(|i: usize| {
            let left: f64 = band_center(i, n) * 100.0;
            let rows: Vec<(String, String, String)> = series
                .iter()
                .filter_map(|s: &ChartSeries| -> Option<(String, String, String)> {
                    s.data.get(i).map(|v: &f64| -> (String, String, String) {
                        (
                            s.name.clone(),
                            format!("--series-color: {}", s.color),
                            tip_text(*v),
                        )
                    })
                })
                .collect();
            (left, long_label(i), rows, left > 55.0)
        });

    let show_legend: bool = series.len() > 1;

    let measure = move || {
        if let Some(node) = plot_node.peek().clone() {
            spawn(async move {
                if let Ok(rect) = node.get_client_rect().await {
                    plot_width.set(rect.size.width);
                }
            });
        }
    };

    let table_head: Vec<String> = series
        .iter()
        .map(|s: &ChartSeries| -> String { s.name.clone() })
        .collect();
    let table_rows: Vec<(String, Vec<String>)> = (0..n)
        .map(|i: usize| -> (String, Vec<String>) {
            let cells: Vec<String> = series
                .iter()
                .map(|s: &ChartSeries| -> String {
                    s.data
                        .get(i)
                        .map(|v: &f64| -> String { tip_text(*v) })
                        .unwrap_or_default()
                })
                .collect();
            (long_label(i), cells)
        })
        .collect();

    rsx! {
        figure { class: "line-chart bar-chart",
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

            div { class: "line-chart-body",
                div { class: "line-chart-yaxis", "aria-hidden": "true",
                    for (text , top) in y_ticks.iter() {
                        span {
                            key: "{text}-{top}",
                            class: "line-chart-ylabel",
                            style: "top: {top}%",
                            "{text}"
                        }
                    }
                }

                div {
                    class: "line-chart-plot",
                    role: "img",
                    "aria-label": "{aria_label}",
                    onmounted: move |evt: MountedEvent| {
                        plot_node.set(Some(evt.data()));
                        measure();
                    },

                    div { class: "line-chart-grid", "aria-hidden": "true",
                        for (index , (text , top)) in y_ticks.iter().enumerate() {
                            div {
                                key: "{text}-{top}",
                                class: if index == 0 { "line-chart-gridline is-axis" } else { "line-chart-gridline" },
                                style: "top: {top}%",
                            }
                        }
                    }

                    svg {
                        class: "line-chart-svg",
                        view_box: "0 0 {BOX} {BOX}",
                        preserve_aspect_ratio: "none",
                        "aria-hidden": "true",
                        for bar in bars.iter() {
                            rect {
                                key: "{bar.key}",
                                class: "bar-chart-bar",
                                x: "{bar.x}",
                                y: "{bar.y}",
                                width: "{bar.w}",
                                height: "{bar.h}",
                                rx: "8",
                                ry: "8",
                                style: "{bar.style}",
                            }
                        }
                    }

                    if let Some((left, label, rows, flip)) = hover_view {
                        div {
                            class: "line-chart-guide",
                            "aria-hidden": "true",
                            style: "left: {left}%",
                        }
                        div {
                            class: if flip { "line-chart-tooltip is-flip" } else { "line-chart-tooltip" },
                            "aria-hidden": "true",
                            style: "left: {left}%",
                            p { class: "line-chart-tooltip-title", "{label}" }
                            for (index , (name , style , value)) in rows.iter().enumerate() {
                                div {
                                    key: "{index}",
                                    class: "line-chart-tooltip-row",
                                    style: "{style}",
                                    span { class: "line-chart-swatch" }
                                    span { class: "line-chart-tooltip-name", "{name}" }
                                    span { class: "line-chart-tooltip-value", "{value}" }
                                }
                            }
                        }
                    }

                    div {
                        class: "line-chart-overlay",
                        onpointerenter: move |_: PointerEvent| {
                            measure();
                        },
                        onpointermove: move |evt: PointerEvent| {
                            let width: f64 = *plot_width.peek();
                            if width <= 0.0 || n == 0 {
                                measure();
                                return;
                            }
                            let index: usize = index_at(evt.element_coordinates().x, width, n);
                            if *hover.peek() != Some(index) {
                                hover.set(Some(index));
                            }
                        },
                        onpointerleave: move |_: PointerEvent| {
                            hover.set(None);
                        },
                        onpointercancel: move |_: PointerEvent| {
                            hover.set(None);
                        },
                    }
                }

                div { class: "line-chart-xaxis", "aria-hidden": "true",
                    for (index , (text , left)) in x_labels.iter().enumerate() {
                        span {
                            key: "{index}",
                            class: "line-chart-xlabel",
                            style: "left: {left}%",
                            "{text}"
                        }
                    }
                }
            }

            if show_legend {
                ul { class: "line-chart-legend",
                    for (index , s) in series.iter().enumerate() {
                        li {
                            key: "{index}",
                            class: "line-chart-legend-item",
                            style: "--series-color: {s.color}",
                            span {
                                class: "line-chart-swatch",
                                "aria-hidden": "true",
                            }
                            "{s.name}"
                        }
                    }
                }
            }

            table { class: "line-chart-sr",
                caption { "{title}" }
                thead {
                    tr {
                        th { scope: "col", "Month" }
                        for (index , name) in table_head.iter().enumerate() {
                            th { key: "{index}", scope: "col", "{name}" }
                        }
                    }
                }
                tbody {
                    for (index , (label , cells)) in table_rows.iter().enumerate() {
                        tr { key: "{index}",
                            th { scope: "row", "{label}" }
                            for (ci , cell) in cells.iter().enumerate() {
                                td { key: "{ci}", "{cell}" }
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
