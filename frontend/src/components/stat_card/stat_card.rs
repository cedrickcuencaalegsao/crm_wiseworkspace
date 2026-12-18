use dioxus::prelude::*;

use crate::components::icons::{self, Icon};

/// Accent color of a `StatCard`: the icon tile and the area sparkline.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum StatAccent {
    #[default]
    Blue,
    Purple,
    Orange,
    Teal,
}

impl StatAccent {
    fn class(self) -> &'static str {
        match self {
            StatAccent::Blue => "stat-accent-blue",
            StatAccent::Purple => "stat-accent-purple",
            StatAccent::Orange => "stat-accent-orange",
            StatAccent::Teal => "stat-accent-teal",
        }
    }
}

/// Widest window (in CSS pixels) that shows the stat cards as a swipe deck.
/// Keep in sync with the 640px breakpoint in design.css.
const DECK_MAX_WIDTH: f64 = 640.0;
/// How many cards of the deck can be seen: the front card and the ones peeking below it.
pub const DECK_VISIBLE: usize = 3;

/// True when the window is narrow enough for the swipe deck (phones).
/// False when the width cannot be read.
pub fn is_deck_layout() -> bool {
    web_sys::window()
        .and_then(|window: web_sys::Window| -> Option<f64> { window.inner_width().ok()?.as_f64() })
        .map(|width: f64| -> bool { width <= DECK_MAX_WIDTH })
        .unwrap_or(false)
}

// Sparkline coordinate space (~110x50 on screen).
const CHART_W: f64 = 110.0;
const CHART_H: f64 = 50.0;
/// Room around the edges so the stroke is not cut off at peaks and ends.
const PAD_X: f64 = 2.0;
const PAD_Y: f64 = 5.0;

/// One plotted point of the sparkline.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Point {
    x: f64,
    y: f64,
}

/// Formats a coordinate with at most two decimals.
fn fmt(n: f64) -> String {
    let rounded: f64 = (n * 100.0).round() / 100.0;
    format!("{rounded}")
}

/// Formats a data value for the accessible summary (drops a trailing ".0").
fn fmt_value(v: f64) -> String {
    if v.fract() == 0.0 {
        format!("{v:.0}")
    } else {
        format!("{v:.2}")
    }
}

/// Turns a title into a safe id fragment, e.g. "Total Revenue" -> "total-revenue".
fn slugify(text: &str) -> String {
    let mut slug: String = String::new();
    for c in text.chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c.to_ascii_lowercase());
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug: String = slug.trim_end_matches('-').to_string();
    if slug.is_empty() {
        "card".to_string()
    } else {
        slug
    }
}

/// Splits "+20.1% from last month" into ("+20.1%", "from last month").
fn split_change(change: &str) -> (String, String) {
    let trimmed: &str = change.trim();
    match trimmed.split_once(char::is_whitespace) {
        Some((percent, rest)) => (percent.to_string(), rest.trim().to_string()),
        None => (trimmed.to_string(), String::new()),
    }
}

/// Maps the data to points spread evenly across the sparkline width.
/// The lowest value sits near the bottom and the highest near the top.
fn spark_points(data: &[f64]) -> Vec<Point> {
    let n: usize = data.len();
    if n == 0 {
        return Vec::new();
    }
    let min: f64 = data.iter().copied().fold(f64::INFINITY, f64::min);
    let max: f64 = data.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let range: f64 = max - min;
    let usable_w: f64 = CHART_W - 2.0 * PAD_X;
    let usable_h: f64 = CHART_H - 2.0 * PAD_Y;

    data.iter()
        .enumerate()
        .map(|(i, v): (usize, &f64)| -> Point {
            let x: f64 = if n == 1 {
                CHART_W / 2.0
            } else {
                PAD_X + usable_w * (i as f64) / ((n - 1) as f64)
            };
            let t: f64 = if range > 0.0 { (v - min) / range } else { 0.5 };
            let y: f64 = PAD_Y + usable_h * (1.0 - t);
            Point { x, y }
        })
        .collect()
}

/// Smooth curve through the points (Catmull-Rom converted to cubic Bezier segments).
fn smooth_path(points: &[Point]) -> String {
    let n: usize = points.len();
    if n == 0 {
        return String::new();
    }
    let mut d: String = format!("M{},{}", fmt(points[0].x), fmt(points[0].y));
    if n == 1 {
        return d;
    }
    for i in 0..n - 1 {
        let p0: Point = points[i.saturating_sub(1)];
        let p1: Point = points[i];
        let p2: Point = points[i + 1];
        let p3: Point = points[(i + 2).min(n - 1)];
        let c1: Point = Point {
            x: p1.x + (p2.x - p0.x) / 6.0,
            y: (p1.y + (p2.y - p0.y) / 6.0).clamp(0.0, CHART_H),
        };
        let c2: Point = Point {
            x: p2.x - (p3.x - p1.x) / 6.0,
            y: (p2.y - (p3.y - p1.y) / 6.0).clamp(0.0, CHART_H),
        };
        d.push_str(&format!(
            " C{},{} {},{} {},{}",
            fmt(c1.x),
            fmt(c1.y),
            fmt(c2.x),
            fmt(c2.y),
            fmt(p2.x),
            fmt(p2.y)
        ));
    }
    d
}

/// The smooth curve closed down to the bottom edge, for the gradient fill.
fn area_path(points: &[Point], line: &str) -> String {
    match (points.first(), points.last()) {
        (Some(first), Some(last)) if points.len() > 1 => format!(
            "{line} L{},{} L{},{} Z",
            fmt(last.x),
            fmt(CHART_H),
            fmt(first.x),
            fmt(CHART_H)
        ),
        _ => String::new(),
    }
}

/// A compact dashboard stat card: icon tile, options button, title, value,
/// trend line and a small smooth area sparkline on the right.
///
/// The card can be clicked (or focused and activated with Enter/Space) to make it
/// the active card, and dragged to reorder it. The parent (the dashboard) owns
/// the active card and the order; this component only reports what the user did.
///
/// On phones the cards are shown as a deck (see `is_deck_layout`): `deck_pos` and
/// `deck_last` say where this card sits in the pile, and drag to reorder is off.
/// Styles are in design.css (.stat-card and friends).
#[component]
pub fn StatCard(
    /// Stable id of this card (used for keys, saving the order and drag and drop).
    id: &'static str,
    title: String,
    value: String,
    #[props(default)] change: String,
    icon: &'static str,
    #[props(default)] accent: StatAccent,
    /// Dark navy card with white text: the card the user is currently looking at.
    #[props(default)]
    active: bool,
    /// True while this card is being dragged.
    #[props(default)]
    dragging: bool,
    /// True while another card is being dragged over this one.
    #[props(default)]
    drop_target: bool,
    /// Place in the phone deck: 0 is the front card, 1 is the card right behind it, and so on.
    #[props(default)]
    deck_pos: usize,
    /// True for the card just before the front one. In the phone deck it waits
    /// off screen on the left, ready to slide back in on a swipe to the right.
    #[props(default)]
    deck_last: bool,
    #[props(default)] data: Vec<f64>,
    /// True while the value is still loading: a placeholder bar replaces the number.
    #[props(default)]
    loading: bool,
    /// Called with the card id when the user clicks it or presses Enter/Space on it.
    #[props(default)]
    on_activate: Option<EventHandler<&'static str>>,
    /// Called with the card id when a drag of this card starts.
    #[props(default)]
    on_drag_start: Option<EventHandler<&'static str>>,
    /// Called with the card id when a dragged card moves over this one.
    #[props(default)]
    on_drag_over: Option<EventHandler<&'static str>>,
    /// Called with the card id when a dragged card is dropped on this one.
    #[props(default)]
    on_drop: Option<EventHandler<&'static str>>,
    /// Called when a drag ends (dropped or cancelled).
    #[props(default)]
    on_drag_end: Option<EventHandler<()>>,
    /// Called with (card id, -1 or +1) when the user presses Alt+ArrowLeft/Right to move it.
    #[props(default)]
    on_move: Option<EventHandler<(&'static str, i32)>>,
) -> Element {
    // A change that starts with "-" is treated as a drop and shown in red.
    let is_down: bool = change.trim_start().starts_with('-');
    let trend_class: &str = if is_down {
        "stat-trend is-down"
    } else {
        "stat-trend is-up"
    };
    let trend_icon: &'static str = if is_down {
        icons::TRENDING_DOWN
    } else {
        icons::TRENDING_UP
    };
    let (percent, period): (String, String) = split_change(&change);
    let show_trend: bool = !change.trim().is_empty();
    let show_chart: bool = !data.is_empty();
    let interactive: bool = on_activate.is_some();
    let can_drag: bool = on_drag_start.is_some();

    let mut card_class: String = format!("stat-card {}", accent.class());
    if active {
        card_class.push_str(" is-active");
    }
    if dragging {
        card_class.push_str(" is-dragging");
    }
    if drop_target {
        card_class.push_str(" is-drop-target");
    }
    // Deck classes: only the phone rules in design.css use them.
    if deck_pos == 0 {
        card_class.push_str(" is-deck-front");
    }
    if deck_pos >= DECK_VISIBLE {
        card_class.push_str(" is-deck-hidden");
    }
    if deck_last {
        card_class.push_str(" is-deck-last");
    }
    if !can_drag {
        card_class.push_str(" is-static");
    }

    let gradient_id: String = format!("stat-area-{}", slugify(&title));

    let values: Vec<String> = data
        .iter()
        .map(|v: &f64| -> String { fmt_value(*v) })
        .collect();
    let aria_label: String = format!(
        "{title}: trend of {} values: {}",
        data.len(),
        values.join(", ")
    );
    let card_label: String = if loading {
        format!("{title}: loading")
    } else if interactive {
        format!(
            "{title}. Press Enter or Space to select. Hold Alt and press the arrow keys to move."
        )
    } else {
        format!("{title}: {value}")
    };

    let points: Vec<Point> = spark_points(&data);
    let line: String = smooth_path(&points);
    let area: String = area_path(&points, &line);

    // True once this card has been dragged, so the click that some browsers fire
    // right after a drag does not activate the card.
    let mut dragged: Signal<bool> = use_signal(|| -> bool { false });

    rsx! {
        article {
            class: "{card_class}",
            style: "--deck-pos: {deck_pos}",
            tabindex: if interactive { "0" } else { "-1" },
            draggable: if can_drag { "true" } else { "false" },
            "aria-current": if interactive && active { "true" } else { "false" },
            "aria-label": "{card_label}",
            "aria-busy": if loading { "true" } else { "false" },

            onpointerdown: move |_: PointerEvent| {
                // A new press always starts fresh.
                dragged.set(false);
            },
            onclick: move |_: MouseEvent| {
                if *dragged.peek() {
                    dragged.set(false);
                    return;
                }
                if let Some(handler) = on_activate {
                    handler.call(id);
                }
            },
            onkeydown: move |evt: KeyboardEvent| {
                if !interactive {
                    return;
                }
                let key: Key = evt.key();
                if evt.modifiers().alt() {
                    let step: i32 = match key {
                        Key::ArrowLeft => -1,
                        Key::ArrowRight => 1,
                        _ => 0,
                    };
                    if step != 0 {
                        evt.prevent_default();
                        if let Some(handler) = on_move {
                            handler.call((id, step));
                        }
                    }
                    return;
                }
                let is_space: bool = matches!(&key, Key::Character(c) if c == " ");
                if key == Key::Enter || is_space {
                    // Space would scroll the page otherwise.
                    evt.prevent_default();
                    if let Some(handler) = on_activate {
                        handler.call(id);
                    }
                }
            },

            ondragstart: move |evt: DragEvent| {
                let Some(handler) = on_drag_start else {
                    evt.prevent_default();
                    return;
                };
                if is_deck_layout() {
                    // Phone deck: a sideways move is a swipe, so the browser drag must not start.
                    evt.prevent_default();
                    return;
                }
                dragged.set(true);
                // Firefox only starts a drag once something is written to the data transfer.
                let transfer: dioxus::html::DataTransfer = evt.data_transfer();
                let _ = transfer.set_data("text/plain", id);
                transfer.set_effect_allowed("move");
                handler.call(id);
            },
            ondragover: move |evt: DragEvent| {
                let Some(handler) = on_drag_over else {
                    return;
                };
                // Required so the browser allows dropping here.
                evt.prevent_default();
                evt.data_transfer().set_drop_effect("move");
                handler.call(id);
            },
            ondrop: move |evt: DragEvent| {
                let Some(handler) = on_drop else {
                    return;
                };
                evt.prevent_default();
                handler.call(id);
            },
            ondragend: move |_: DragEvent| {
                if let Some(handler) = on_drag_end {
                    handler.call(());
                }
            },

            div { class: "stat-head",
                span { class: "stat-icon",
                    Icon { svg: icon, size: 18 }
                }
                if interactive {
                    button {
                        r#type: "button",
                        class: "stat-menu",
                        "aria-label": "More options for {title}",
                        draggable: "false",
                        // The options button must not select the card.
                        onclick: move |evt: MouseEvent| {
                            evt.stop_propagation();
                        },
                        onkeydown: move |evt: KeyboardEvent| {
                            evt.stop_propagation();
                        },
                        Icon { svg: icons::ELLIPSIS_VERTICAL, size: 16 }
                    }
                }
            }

            div { class: "stat-body",
                div { class: "stat-info",
                    h3 { class: "stat-title", "{title}" }
                    if loading {
                        span {
                            class: "kanban-skeleton stat-skeleton-value",
                            "aria-hidden": "true",
                        }
                    } else {
                        p { class: "stat-value", "{value}" }
                    }
                    if show_trend {
                        p { class: "{trend_class}",
                            Icon { svg: trend_icon, size: 14 }
                            span { class: "stat-trend-value", "{percent}" }
                            if !period.is_empty() {
                                span { class: "stat-trend-period", "{period}" }
                            }
                        }
                    }
                }

                if show_chart {
                    div { class: "stat-chart",
                        svg {
                            class: "stat-chart-svg",
                            view_box: "0 0 {CHART_W} {CHART_H}",
                            preserve_aspect_ratio: "none",
                            role: "img",
                            "aria-label": "{aria_label}",
                            defs {
                                linearGradient {
                                    id: "{gradient_id}",
                                    x1: "0",
                                    y1: "0",
                                    x2: "0",
                                    y2: "1",
                                    stop {
                                        offset: "0%",
                                        class: "stat-area-stop-top",
                                    }
                                    stop {
                                        offset: "100%",
                                        class: "stat-area-stop-bottom",
                                    }
                                }
                            }
                            path {
                                class: "stat-area",
                                d: "{area}",
                                fill: "url(#{gradient_id})",
                            }
                            path {
                                class: "stat-spark",
                                d: "{line}",
                                path_length: "1",
                            }
                        }
                    }
                }
            }
        }
    }
}
