#![allow(dead_code)]
use dioxus::html::input_data::MouseButton;
use dioxus::prelude::*;

use crate::state::{group_items, live_stat, series_points, use_dashboard, LiveStat};

use crate::components::area_chart::AreaChart;
use crate::components::bar_chart::BarChart;
use crate::components::icons;
use crate::components::line_chart::{format_compact_number, ChartSeries, LineChart};
use crate::components::radial_chart::{RadialChart, RadialSegment};
use crate::components::retry_hotspots::{RetryHotspot, RetryHotspots};
use crate::components::stat_card::{is_deck_layout, StatAccent, StatCard, DECK_VISIBLE};
use crate::components::system_logs::{LogLevel, SystemLog, SystemLogs};

/// localStorage key holding the card order as ids joined by commas.
const ORDER_KEY: &str = "wise.system.statOrder";
/// localStorage key holding the id of the active card.
const ACTIVE_KEY: &str = "wise.system.activeStat";

/// One dashboard stat card. `id` is stable and is what gets saved in localStorage.
#[derive(Clone, Copy, PartialEq, Debug)]
struct StatDef {
    id: &'static str,
    title: &'static str,
    value: &'static str,
    change: &'static str,
    icon: &'static str,
    accent: StatAccent,
    data: &'static [f64],
}

const UPTIME_ID: &str = "uptime";
const LATENCY_ID: &str = "api-latency";
const ERRORS_ID: &str = "errors";
const RETRIES_ID: &str = "retries";

// PLACEHOLDER DATA: system-only KPIs. December values match the Overview
// System Performance panel so the two pages do not disagree.
// Uptime: December 99.8%, November 99.5% (+0.3 points).
// API latency: December 142 ms, November 158 ms (formats as -10.1%).
// Errors: December 28, November 31 (formats as -9.7%).
// Retries: December 45, November 48 (down by 3).
const STATS: &[StatDef] = &[
    StatDef {
        id: UPTIME_ID,
        title: "Uptime",
        value: "99.8%",
        change: "+0.3% from last month",
        icon: icons::GAUGE,
        accent: StatAccent::Teal,
        data: &UPTIME_MONTHLY,
    },
    StatDef {
        id: LATENCY_ID,
        title: "API Latency",
        value: "142 ms",
        change: "-10.1% from last month",
        icon: icons::TIMER,
        accent: StatAccent::Blue,
        data: &LATENCY_MONTHLY,
    },
    StatDef {
        id: ERRORS_ID,
        title: "Errors",
        value: "28",
        change: "-9.7% from last month",
        icon: icons::CIRCLE_ALERT,
        accent: StatAccent::Orange,
        data: &ERRORS_MONTHLY,
    },
    StatDef {
        id: RETRIES_ID,
        title: "Retries",
        value: "45",
        change: "-3 from last month",
        icon: icons::REFRESH_CW,
        accent: StatAccent::Purple,
        data: &RETRIES_MONTHLY,
    },
];

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const MONTHS_FULL: [&str; 12] = [
    "January 2026",
    "February 2026",
    "March 2026",
    "April 2026",
    "May 2026",
    "June 2026",
    "July 2026",
    "August 2026",
    "September 2026",
    "October 2026",
    "November 2026",
    "December 2026",
];

/// Monthly uptime, January–December 2026. December is 99.8%. November is 99.5%.
const UPTIME_MONTHLY: [f64; 12] = [
    98.1, 98.4, 98.6, 98.9, 99.0, 99.1, 99.2, 99.3, 99.4, 99.4, 99.5, 99.8,
];

/// Monthly API p95 latency in milliseconds. December is 142. November is 158.
const LATENCY_MONTHLY: [f64; 12] = [
    210.0, 198.0, 190.0, 184.0, 176.0, 172.0, 168.0, 165.0, 162.0, 160.0, 158.0, 142.0,
];

/// Monthly error counts. Same series as the Overview Error log line.
/// December is 28. November is 31.
const ERRORS_MONTHLY: [f64; 12] = [
    42.0, 38.0, 45.0, 51.0, 47.0, 40.0, 36.0, 44.0, 39.0, 33.0, 31.0, 28.0,
];

/// Monthly retry attempts. Same series as the Overview retries bars.
/// December is 45. November is 48.
const RETRIES_MONTHLY: [f64; 12] = [
    64.0, 58.0, 72.0, 80.0, 70.0, 62.0, 55.0, 68.0, 60.0, 52.0, 48.0, 45.0,
];

/// Monthly errors fixed. Same series as the Overview "Errors Fixed" bars.
/// December is 40.
const ERRORS_FIXED_MONTHLY: [f64; 12] = [
    28.0, 31.0, 27.0, 35.0, 33.0, 30.0, 29.0, 36.0, 32.0, 34.0, 37.0, 40.0,
];

/// One segment of the Live Health Snapshot. Values sum to the Uptime card (99.8).
struct HealthSegment {
    name: &'static str,
    value: f64,
    color: &'static str,
}

// PLACEHOLDER DATA: same uptime shares as the Overview health chart.
const HEALTH_SEGMENTS: [HealthSegment; 4] = [
    HealthSegment {
        name: "API",
        value: 34.0,
        color: "var(--chart-blue)",
    },
    HealthSegment {
        name: "Postgres",
        value: 28.0,
        color: "var(--chart-teal)",
    },
    HealthSegment {
        name: "Redis",
        value: 22.0,
        color: "var(--chart-purple)",
    },
    HealthSegment {
        name: "Workers",
        value: 15.8,
        color: "var(--chart-orange)",
    },
];

/// Monthly log volume by level. Error row is `ERRORS_MONTHLY`.
struct LogVolumeSeries {
    name: &'static str,
    color: &'static str,
    monthly: [f64; 12],
}

// PLACEHOLDER DATA: same monthly log counts as the Overview area chart.
const LOG_VOLUMES: [LogVolumeSeries; 3] = [
    LogVolumeSeries {
        name: "Error",
        color: "#ef4444",
        monthly: ERRORS_MONTHLY,
    },
    LogVolumeSeries {
        name: "Warn",
        color: "#ea7a12",
        monthly: [
            96.0, 102.0, 110.0, 118.0, 108.0, 98.0, 92.0, 105.0, 99.0, 90.0, 86.0, 82.0,
        ],
    },
    LogVolumeSeries {
        name: "Info",
        color: "#264dcd",
        monthly: [
            820.0, 845.0, 860.0, 890.0, 910.0, 880.0, 870.0, 900.0, 920.0, 940.0, 955.0, 980.0,
        ],
    },
];

/// December errors by service. Counts sum to `ERRORS_MONTHLY[11]` (28).
struct ServiceErrors {
    name: &'static str,
    count: f64,
}

const DECEMBER_ERRORS: [ServiceErrors; 5] = [
    ServiceErrors {
        name: "visa-sync",
        count: 9.0,
    },
    ServiceErrors {
        name: "payment-webhook",
        count: 7.0,
    },
    ServiceErrors {
        name: "document-ocr",
        count: 6.0,
    },
    ServiceErrors {
        name: "email-worker",
        count: 4.0,
    },
    ServiceErrors {
        name: "api",
        count: 2.0,
    },
];

/// December p95 latency by service, in milliseconds.
/// API is the card value (142). The others are context and do not sum to 142.
struct ServiceLatency {
    name: &'static str,
    ms: f64,
}

const LATENCY_BY_SERVICE: [ServiceLatency; 4] = [
    ServiceLatency {
        name: "API",
        ms: 142.0,
    },
    ServiceLatency {
        name: "Postgres",
        ms: 38.0,
    },
    ServiceLatency {
        name: "Redis",
        ms: 12.0,
    },
    ServiceLatency {
        name: "Workers",
        ms: 210.0,
    },
];

/// Two-hour buckets for the last 24 hours on the Server Resources chart.
const RESOURCE_HOURS: [&str; 12] = [
    "00", "02", "04", "06", "08", "10", "12", "14", "16", "18", "20", "22",
];
const RESOURCE_HOURS_FULL: [&str; 12] = [
    "00:00", "02:00", "04:00", "06:00", "08:00", "10:00", "12:00", "14:00", "16:00", "18:00",
    "20:00", "22:00",
];

struct ServerResource {
    name: &'static str,
    color: &'static str,
    hourly: [f64; 12],
}

// PLACEHOLDER DATA: same CPU / memory / disk buckets as the Overview resources chart.
const SERVER_RESOURCES: [ServerResource; 3] = [
    ServerResource {
        name: "CPU",
        color: "#264dcd",
        hourly: [
            22.0, 18.0, 15.0, 28.0, 42.0, 55.0, 61.0, 78.0, 64.0, 48.0, 36.0, 29.0,
        ],
    },
    ServerResource {
        name: "Memory",
        color: "#7c3aed",
        hourly: [
            48.0, 47.0, 46.0, 49.0, 52.0, 58.0, 62.0, 68.0, 65.0, 60.0, 55.0, 51.0,
        ],
    },
    ServerResource {
        name: "Disk",
        color: "#0d9488",
        hourly: [
            61.0, 61.0, 62.0, 62.0, 63.0, 63.0, 64.0, 64.0, 65.0, 65.0, 66.0, 66.0,
        ],
    },
];

struct SampleSystemLog {
    time: &'static str,
    level: LogLevel,
    service: &'static str,
    message: &'static str,
    retries: u32,
}

// SAMPLE DATA: same rows as the Overview realtime log feed, newest first.
const SAMPLE_SYSTEM_LOGS: [SampleSystemLog; 12] = [
    SampleSystemLog {
        time: "2026-12-11T16:42:18",
        level: LogLevel::Info,
        service: "api",
        message: "Health check ok (postgres + redis)",
        retries: 0,
    },
    SampleSystemLog {
        time: "2026-12-11T16:38:02",
        level: LogLevel::Warn,
        service: "email-worker",
        message: "SMTP timeout; scheduling retry",
        retries: 2,
    },
    SampleSystemLog {
        time: "2026-12-11T16:31:44",
        level: LogLevel::Error,
        service: "payment-webhook",
        message: "Signature verification failed for event evt_9f2a",
        retries: 1,
    },
    SampleSystemLog {
        time: "2026-12-11T16:22:11",
        level: LogLevel::Info,
        service: "api",
        message: "Deployed revision dashboard-2026.12.11",
        retries: 0,
    },
    SampleSystemLog {
        time: "2026-12-11T16:15:57",
        level: LogLevel::Warn,
        service: "redis",
        message: "Slow command detected: KEYS scan took 180ms",
        retries: 0,
    },
    SampleSystemLog {
        time: "2026-12-11T16:08:33",
        level: LogLevel::Error,
        service: "visa-sync",
        message: "Upstream status API returned 503",
        retries: 3,
    },
    SampleSystemLog {
        time: "2026-12-11T15:54:09",
        level: LogLevel::Info,
        service: "postgres",
        message: "Vacuum completed on applications (2.1s)",
        retries: 0,
    },
    SampleSystemLog {
        time: "2026-12-11T15:41:26",
        level: LogLevel::Warn,
        service: "api",
        message: "Rate limit approaching for /api/leads (82%)",
        retries: 0,
    },
    SampleSystemLog {
        time: "2026-12-11T15:28:50",
        level: LogLevel::Error,
        service: "document-ocr",
        message: "Failed to parse PDF page 3; job requeued",
        retries: 2,
    },
    SampleSystemLog {
        time: "2026-12-11T15:12:04",
        level: LogLevel::Info,
        service: "workers",
        message: "Queue depth back under threshold (14 jobs)",
        retries: 0,
    },
    SampleSystemLog {
        time: "2026-12-11T14:58:41",
        level: LogLevel::Warn,
        service: "email-worker",
        message: "Bounce received for client notification #4412",
        retries: 1,
    },
    SampleSystemLog {
        time: "2026-12-11T14:45:19",
        level: LogLevel::Info,
        service: "api",
        message: "Session cleanup removed 128 expired tokens",
        retries: 0,
    },
];

struct SampleRetryHotspot {
    service: &'static str,
    category: &'static str,
    color: &'static str,
    retry_count: u32,
    last_failure: &'static str,
}

// SAMPLE DATA: same services as the Overview retry ranking.
const SAMPLE_RETRY_HOTSPOTS: [SampleRetryHotspot; 8] = [
    SampleRetryHotspot {
        service: "visa-sync",
        category: "Background job",
        color: "var(--chart-orange)",
        retry_count: 18,
        last_failure: "12m ago",
    },
    SampleRetryHotspot {
        service: "email-worker",
        category: "Background job",
        color: "var(--chart-orange)",
        retry_count: 14,
        last_failure: "4m ago",
    },
    SampleRetryHotspot {
        service: "payment-webhook",
        category: "API",
        color: "var(--chart-blue)",
        retry_count: 11,
        last_failure: "22m ago",
    },
    SampleRetryHotspot {
        service: "document-ocr",
        category: "Queue",
        color: "var(--chart-purple)",
        retry_count: 9,
        last_failure: "35m ago",
    },
    SampleRetryHotspot {
        service: "status-poller",
        category: "Background job",
        color: "var(--chart-orange)",
        retry_count: 7,
        last_failure: "1h ago",
    },
    SampleRetryHotspot {
        service: "sms-gateway",
        category: "API",
        color: "var(--chart-blue)",
        retry_count: 5,
        last_failure: "2h ago",
    },
    SampleRetryHotspot {
        service: "file-upload",
        category: "API",
        color: "var(--chart-blue)",
        retry_count: 3,
        last_failure: "3h ago",
    },
    SampleRetryHotspot {
        service: "cache-warmer",
        category: "Queue",
        color: "var(--chart-purple)",
        retry_count: 2,
        last_failure: "5h ago",
    },
];

fn system_logs() -> Vec<SystemLog> {
    SAMPLE_SYSTEM_LOGS
        .iter()
        .map(|row: &SampleSystemLog| -> SystemLog {
            SystemLog {
                time: row.time.to_string(),
                level: row.level,
                service: row.service.to_string(),
                message: row.message.to_string(),
                retries: row.retries,
            }
        })
        .collect()
}

fn retry_hotspots() -> Vec<RetryHotspot> {
    SAMPLE_RETRY_HOTSPOTS
        .iter()
        .map(|row: &SampleRetryHotspot| -> RetryHotspot {
            RetryHotspot {
                service: row.service.to_string(),
                category: row.category.to_string(),
                category_color: row.color.to_string(),
                retry_count: row.retry_count,
                last_failure: row.last_failure.to_string(),
            }
        })
        .collect()
}

fn local_storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

fn read_stored(key: &str) -> Option<String> {
    local_storage()?.get_item(key).ok()?
}

fn write_stored(key: &str, value: &str) {
    if let Some(storage) = local_storage() {
        let _ = storage.set_item(key, value);
    }
}

fn stat_by_id(id: &str) -> Option<&'static StatDef> {
    STATS
        .iter()
        .find(|stat: &&StatDef| -> bool { stat.id == id })
}

fn normalize_order(saved: Option<&str>) -> Vec<&'static str> {
    let mut order: Vec<&'static str> = Vec::new();
    if let Some(text) = saved {
        for raw in text.split(',') {
            let id: &str = raw.trim();
            if let Some(stat) = stat_by_id(id) {
                if !order.contains(&stat.id) {
                    order.push(stat.id);
                }
            }
        }
    }
    for stat in STATS {
        if !order.contains(&stat.id) {
            order.push(stat.id);
        }
    }
    order
}

/// Prefer API Latency on first visit so this page does not open on the same
/// 99.8% uptime headline as the Overview System Performance card.
fn initial_active() -> &'static str {
    read_stored(ACTIVE_KEY)
        .and_then(|id: String| -> Option<&'static StatDef> { stat_by_id(id.trim()) })
        .map(|stat: &StatDef| -> &'static str { stat.id })
        .unwrap_or(LATENCY_ID)
}

fn move_card(order: &mut Vec<&'static str>, from: &str, to: &str) {
    let from_index: Option<usize> = order.iter().position(|id: &&str| -> bool { *id == from });
    let to_index: Option<usize> = order.iter().position(|id: &&str| -> bool { *id == to });
    if let (Some(from_index), Some(to_index)) = (from_index, to_index) {
        if from_index != to_index {
            let moved: &'static str = order.remove(from_index);
            order.insert(to_index, moved);
        }
    }
}

fn shift_card(order: &mut Vec<&'static str>, id: &str, step: i32) {
    if let Some(index) = order
        .iter()
        .position(|current: &&str| -> bool { *current == id })
    {
        let target: i64 = index as i64 + step as i64;
        if target >= 0 && (target as usize) < order.len() {
            order.swap(index, target as usize);
        }
    }
}

fn save_order(order: &[&'static str]) {
    write_stored(ORDER_KEY, &order.join(","));
}

const SWIPE_THRESHOLD: f64 = 56.0;
const SWIPE_TILT_STEP: f64 = 20.0;
const SWIPE_MAX_TILT: f64 = 6.0;
const SWIPE_CLICK_GUARD_MS: f64 = 400.0;

fn deck_position(index: usize, active_index: usize, count: usize) -> usize {
    (index + count - active_index) % count
}

fn neighbour_card(order: &[&'static str], id: &str, step: i64) -> Option<&'static str> {
    let count: i64 = order.len() as i64;
    let index: i64 = order
        .iter()
        .position(|current: &&str| -> bool { *current == id })? as i64;
    order
        .get((index + step).rem_euclid(count) as usize)
        .copied()
}

fn reset_swipe(mut start_x: Signal<Option<f64>>, mut dx: Signal<f64>) {
    let swiping: bool = start_x.peek().is_some();
    if swiping {
        start_x.set(None);
    }
    let moved: bool = *dx.peek() != 0.0;
    if moved {
        dx.set(0.0);
    }
}

fn trend_footer(change_pct: f64) -> (String, &'static str) {
    if change_pct >= 0.0 {
        (
            format!("Trending up by {change_pct:.1}% this month"),
            icons::TRENDING_UP,
        )
    } else {
        (
            format!("Trending down by {:.1}% this month", -change_pct),
            icons::TRENDING_DOWN,
        )
    }
}

fn points_footer(delta: f64, unit: &str) -> (String, &'static str) {
    if delta >= 0.0 {
        (
            format!("Up by {delta:.1} {unit} vs November"),
            icons::TRENDING_UP,
        )
    } else {
        (
            format!("Down by {:.1} {unit} vs November", -delta),
            icons::TRENDING_DOWN,
        )
    }
}

/// System performance dashboard: uptime, API latency, errors, and retries.
#[component]
pub fn SystemDashboard() -> Element {
    let mut order: Signal<Vec<&'static str>> =
        use_signal(|| -> Vec<&'static str> { normalize_order(read_stored(ORDER_KEY).as_deref()) });
    let mut active_id: Signal<&'static str> = use_signal(initial_active);
    let mut dragging_id: Signal<Option<&'static str>> =
        use_signal(|| -> Option<&'static str> { None });
    let mut drop_target_id: Signal<Option<&'static str>> =
        use_signal(|| -> Option<&'static str> { None });
    let mut swipe_start_x: Signal<Option<f64>> = use_signal(|| -> Option<f64> { None });
    let mut swipe_dx: Signal<f64> = use_signal(|| -> f64 { 0.0 });
    let mut swipe_ended_at: Signal<f64> = use_signal(|| -> f64 { 0.0 });

    let activate: Callback<&'static str> = use_callback(move |id: &'static str| {
        active_id.set(id);
        write_stored(ACTIVE_KEY, id);
    });

    let dash = use_dashboard("system");
    let model = dash.read();
    let stats = [
        live_stat(&model, UPTIME_ID, "Uptime", icons::GAUGE, StatAccent::Teal),
        live_stat(
            &model,
            LATENCY_ID,
            "Queue Depth",
            icons::TIMER,
            StatAccent::Blue,
        ),
        live_stat(
            &model,
            ERRORS_ID,
            "Errors",
            icons::ACTIVITY,
            StatAccent::Orange,
        ),
        live_stat(
            &model,
            RETRIES_ID,
            "Request Rate",
            icons::REFRESH_CW,
            StatAccent::Purple,
        ),
    ];
    let cards: Vec<LiveStat> = order
        .read()
        .iter()
        .filter_map(|id| stats.iter().find(|stat| stat.id == *id).cloned())
        .collect();

    let count: usize = cards.len();
    let active_index: usize = cards
        .iter()
        .position(|stat| stat.id == active_id())
        .unwrap_or(0);
    let deck: Vec<(LiveStat, usize, bool)> = cards
        .iter()
        .enumerate()
        .map(|(index, stat)| {
            let pos = deck_position(index, active_index, count);
            (stat.clone(), pos, count > DECK_VISIBLE && pos == count - 1)
        })
        .collect();

    let drag: f64 = swipe_dx();
    let grid_class: &'static str = if drag < 0.0 {
        "stat-grid is-swiping is-swiping-left"
    } else if drag > 0.0 {
        "stat-grid is-swiping is-swiping-right"
    } else {
        "stat-grid"
    };
    let tilt: f64 = (drag / SWIPE_TILT_STEP).clamp(-SWIPE_MAX_TILT, 0.0);
    let grid_style: String = format!("--deck-drag: {drag}px; --deck-tilt: {tilt:.2}deg");

    let show_uptime: bool = active_id() == UPTIME_ID;
    let show_latency: bool = active_id() == LATENCY_ID;
    let show_errors: bool = active_id() == ERRORS_ID;
    let show_retries: bool = active_id() == RETRIES_ID;

    let labels: Vec<String> = MONTHS.iter().map(|month| month.to_string()).collect();
    let full_labels: Vec<String> = MONTHS_FULL.iter().map(|month| month.to_string()).collect();
    let pct_axis: Callback<f64, String> = Callback::new(|value| format!("{value:.0}%"));
    let pct_tip: Callback<f64, String> = Callback::new(|value| format!("{value:.1}%"));
    let count_axis: Callback<f64, String> = Callback::new(|value| format_compact_number(value));
    let count_tip: Callback<f64, String> = Callback::new(|value| format!("{value:.0}"));
    let ms_axis: Callback<f64, String> = Callback::new(|value| format!("{value:.0}"));
    let ms_tip: Callback<f64, String> = Callback::new(|value| format!("{value:.1}"));
    let uptime_points = series_points(&model, "uptime");
    let uptime_series = vec![ChartSeries::new(
        "Uptime",
        "var(--chart-teal)",
        uptime_points.clone(),
    )];
    let uptime_delta = uptime_points.last().copied().unwrap_or(0.0)
        - if uptime_points.len() >= 2 {
            uptime_points[uptime_points.len() - 2]
        } else {
            0.0
        };
    let uptime_footer = if uptime_delta >= 0.0 {
        format!("Up by {uptime_delta:.1} points vs last month")
    } else {
        format!("Down by {:.1} points vs last month", -uptime_delta)
    };
    let uptime_footer_icon: &'static str = if uptime_delta >= 0.0 {
        icons::TRENDING_UP
    } else {
        icons::TRENDING_DOWN
    };
    let health = group_items(&model, "health");
    let colors = [
        "var(--chart-teal)",
        "var(--chart-orange)",
        "var(--chart-blue)",
        "var(--chart-purple)",
    ];
    let health_segments: Vec<RadialSegment> = health
        .iter()
        .enumerate()
        .map(|(index, item)| {
            RadialSegment::new(&item.name, item.value, colors[index % colors.len()])
        })
        .collect();
    let health_total: f64 = health.iter().map(|item| item.value).sum();
    let top_health = health.iter().max_by(|left, right| {
        left.value
            .partial_cmp(&right.value)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let health_footer = match top_health {
        Some(item) if health_total > 0.0 => format!(
            "{} is {:.0}% of the snapshot",
            item.name,
            item.value / health_total * 100.0
        ),
        _ => String::new(),
    };
    let health_footer_note = format!("Segments sum to {health_total:.1}");
    let queue_points = series_points(&model, "queue");
    let latency_series = vec![ChartSeries::new(
        "Queue depth",
        "var(--chart-blue)",
        queue_points.clone(),
    )];
    let latency_prev = if queue_points.len() >= 2 {
        queue_points[queue_points.len() - 2]
    } else {
        0.0
    };
    let latency_last = queue_points.last().copied().unwrap_or(0.0);
    let latency_change_pct = if latency_prev > 0.0 {
        (latency_last / latency_prev - 1.0) * 100.0
    } else {
        0.0
    };
    let latency_footer = if latency_change_pct <= 0.0 {
        format!("Queue down by {:.1}% this month", -latency_change_pct)
    } else {
        format!("Queue up by {latency_change_pct:.1}% this month")
    };
    let latency_footer_icon: &'static str = if latency_change_pct <= 0.0 {
        icons::TRENDING_DOWN
    } else {
        icons::TRENDING_UP
    };
    let hotspots = group_items(&model, "hotspots");
    let latency_labels: Vec<String> = hotspots.iter().map(|item| item.name.clone()).collect();
    let latency_by_service = vec![ChartSeries::new(
        "Errors",
        "var(--chart-orange)",
        hotspots.iter().map(|item| item.value).collect(),
    )];
    let latency_mix_footer = hotspots
        .first()
        .map(|item| format!("{} has the most errors", item.name))
        .unwrap_or_default();
    let resource_labels = labels.clone();
    let resource_full_labels = full_labels.clone();
    let resource_series = vec![
        ChartSeries::new(
            "Requests / sec",
            "var(--chart-blue)",
            series_points(&model, "requests"),
        ),
        ChartSeries::new("Queued", "var(--chart-orange)", queue_points.clone()),
        ChartSeries::new(
            "Pending",
            "var(--chart-purple)",
            series_points(&model, "pending"),
        ),
    ];
    let request_points = series_points(&model, "requests");
    let (peak, peak_idx) = request_points.iter().enumerate().fold(
        (0.0_f64, 0_usize),
        |(best, best_i), (index, value)| {
            if *value > best {
                (*value, index)
            } else {
                (best, best_i)
            }
        },
    );
    let resource_footer = format!(
        "Peak request rate {:.1} in {}",
        peak,
        labels.get(peak_idx).cloned().unwrap_or_default()
    );
    let error_points = series_points(&model, "errors");
    let warn_points = series_points(&model, "warnings");
    let log_series = vec![
        ChartSeries::new("Errors", "var(--chart-orange)", error_points.clone()),
        ChartSeries::new("Warnings", "var(--chart-purple)", warn_points.clone()),
    ];
    let errors_prev = if error_points.len() >= 2 {
        error_points[error_points.len() - 2]
    } else {
        0.0
    };
    let errors_last = error_points.last().copied().unwrap_or(0.0);
    let errors_change_pct = if errors_prev > 0.0 {
        (errors_last / errors_prev - 1.0) * 100.0
    } else {
        0.0
    };
    let log_footer = if errors_change_pct <= 0.0 {
        format!("Errors down by {:.1}% this month", -errors_change_pct)
    } else {
        format!("Errors up by {errors_change_pct:.1}% this month")
    };
    let log_footer_icon: &'static str = if errors_change_pct <= 0.0 {
        icons::TRENDING_DOWN
    } else {
        icons::TRENDING_UP
    };
    let log_footer_note = format!(
        "{} errors and {} warnings this month",
        format_compact_number(errors_last),
        format_compact_number(warn_points.last().copied().unwrap_or(0.0))
    );
    let error_labels = hotspots
        .iter()
        .map(|item| item.name.clone())
        .collect::<Vec<_>>();
    let error_series = vec![ChartSeries::new(
        "Errors",
        "var(--chart-orange)",
        hotspots.iter().map(|item| item.value).collect(),
    )];
    let error_total: f64 = hotspots.iter().map(|item| item.value).sum();
    let top_error = hotspots.iter().max_by(|left, right| {
        left.value
            .partial_cmp(&right.value)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let error_service_footer = match top_error {
        Some(item) if error_total > 0.0 => format!(
            "{} holds {:.0}% of errors",
            item.name,
            item.value / error_total * 100.0
        ),
        _ => String::new(),
    };
    let error_service_note = format!("Sums to {:.0} errors", error_total);
    let fix_retry_series = vec![
        ChartSeries::new("Errors", "#0d9488", error_points.clone()),
        ChartSeries::new("Requests", "#ea7a12", request_points.clone()),
    ];
    let retry_delta = request_points.last().copied().unwrap_or(0.0)
        - if request_points.len() >= 2 {
            request_points[request_points.len() - 2]
        } else {
            0.0
        };
    let retry_footer = if retry_delta >= 0.0 {
        format!("Request rate up by {retry_delta:.1}")
    } else {
        format!("Request rate down by {:.1}", -retry_delta)
    };
    let retry_footer_icon: &'static str = if retry_delta >= 0.0 {
        icons::TRENDING_UP
    } else {
        icons::TRENDING_DOWN
    };
    let retry_footer_note = format!(
        "{} errors against the request-rate series",
        format_compact_number(errors_last)
    );
    let logs: Vec<SystemLog> = model
        .logs
        .iter()
        .map(|log| SystemLog {
            time: log.time.clone(),
            level: match log.level.as_str() {
                "warn" => LogLevel::Warn,
                "info" => LogLevel::Info,
                _ => LogLevel::Error,
            },
            service: log.service.clone(),
            message: log.message.clone(),
            retries: 0,
        })
        .collect();
    let hotspots: Vec<RetryHotspot> = hotspots
        .iter()
        .enumerate()
        .map(|(index, item)| RetryHotspot {
            service: item.name.clone(),
            category: "API".into(),
            category_color: colors[index % colors.len()].into(),
            retry_count: item.value.max(0.0) as u32,
            last_failure: "latest".into(),
        })
        .collect();

    rsx! {
        section { class: "page page--system admin-page",
            div { class: "page-header",
                h1 { class: "page-title", "System performance" }
                p { class: "page-sub", "Uptime, API latency, errors, and retries." }
            }

            div {
                class: "{grid_class}",
                style: "{grid_style}",

                onpointerdown: move |evt: PointerEvent| {
                    if !evt.is_primary() {
                        return;
                    }
                    reset_swipe(swipe_start_x, swipe_dx);
                    if evt.trigger_button() != Some(MouseButton::Primary) || !is_deck_layout() {
                        return;
                    }
                    swipe_start_x.set(Some(evt.client_coordinates().x));
                },
                onpointermove: move |evt: PointerEvent| {
                    let start_x: Option<f64> = *swipe_start_x.peek();
                    let Some(start_x) = start_x else {
                        return;
                    };
                    if !evt.is_primary() {
                        return;
                    }
                    if evt.held_buttons().is_empty() {
                        reset_swipe(swipe_start_x, swipe_dx);
                        return;
                    }
                    let dx: f64 = (evt.client_coordinates().x - start_x).round();
                    let changed: bool = *swipe_dx.peek() != dx;
                    if changed {
                        swipe_dx.set(dx);
                    }
                },
                onpointerup: move |evt: PointerEvent| {
                    let start_x: Option<f64> = *swipe_start_x.peek();
                    let Some(start_x) = start_x else {
                        return;
                    };
                    if !evt.is_primary() {
                        return;
                    }
                    let dx: f64 = evt.client_coordinates().x - start_x;
                    reset_swipe(swipe_start_x, swipe_dx);
                    if dx.abs() < SWIPE_THRESHOLD {
                        return;
                    }
                    let step: i64 = if dx < 0.0 { 1 } else { -1 };
                    let current: &'static str = *active_id.peek();
                    let target: Option<&'static str> = neighbour_card(&order.peek(), current, step);
                    if let Some(id) = target {
                        swipe_ended_at.set(js_sys::Date::now());
                        activate.call(id);
                    }
                },
                onpointercancel: move |_: PointerEvent| {
                    reset_swipe(swipe_start_x, swipe_dx);
                },
                onpointerleave: move |_: PointerEvent| {
                    reset_swipe(swipe_start_x, swipe_dx);
                },

                for (stat , deck_pos , deck_last) in deck {
                    StatCard {
                        key: "{stat.id}",
                        id: stat.id,
                        title: stat.title.to_string(),
                        value: stat.value.to_string(),
                        change: stat.change.to_string(),
                        icon: stat.icon,
                        accent: stat.accent,
                        active: active_id() == stat.id,
                        dragging: dragging_id() == Some(stat.id),
                        drop_target: drop_target_id() == Some(stat.id)
                                                                            && dragging_id().is_some()
                            && dragging_id() != Some(stat.id),
                        deck_pos,
                        deck_last,
                        data: stat.data.to_vec(),

                        on_activate: move |id: &'static str| {
                            let since_swipe: f64 = js_sys::Date::now() - *swipe_ended_at.peek();
                            if since_swipe < SWIPE_CLICK_GUARD_MS {
                                return;
                            }
                            activate.call(id);
                        },
                        on_drag_start: move |id: &'static str| {
                            dragging_id.set(Some(id));
                            drop_target_id.set(None);
                        },
                        on_drag_over: move |id: &'static str| {
                            if dragging_id.peek().is_some() && *drop_target_id.peek() != Some(id) {
                                drop_target_id.set(Some(id));
                            }
                        },
                        on_drop: move |id: &'static str| {
                            if let Some(from) = *dragging_id.peek() {
                                move_card(&mut order.write(), from, id);
                                save_order(&order.read());
                            }
                            dragging_id.set(None);
                            drop_target_id.set(None);
                        },
                        on_drag_end: move |_: ()| {
                            dragging_id.set(None);
                            drop_target_id.set(None);
                        },
                        on_move: move |(id, step): (&'static str, i32)| {
                            shift_card(&mut order.write(), id, step);
                            save_order(&order.read());
                        },
                    }
                }
            }

            div {
                class: "stat-deck-dots",
                role: "group",
                "aria-label": "System stat cards",
                for stat in cards {
                    button {
                        key: "{stat.id}",
                        r#type: "button",
                        class: if active_id() == stat.id { "stat-deck-dot is-active" } else { "stat-deck-dot" },
                        "aria-label": "Show {stat.title}",
                        "aria-current": if active_id() == stat.id { "true" } else { "false" },
                        onclick: move |_: MouseEvent| {
                            activate.call(stat.id);
                        },
                    }
                }
            }

            if show_uptime {
                div { class: "chart-grid",
                    AreaChart {
                        title: "Uptime Trend",
                        description: "Monthly uptime, January - December 2026",
                        tag: "Placeholder data",
                        labels: labels.clone(),
                        full_labels: full_labels.clone(),
                        series: uptime_series,
                        format_value: pct_axis,
                        format_tooltip: pct_tip,
                        footer: uptime_footer,
                        footer_note: "December uptime matches the Uptime card",
                        footer_icon: uptime_footer_icon,
                    }
                    RadialChart {
                        title: "Live Health Snapshot",
                        description: "Uptime share by subsystem right now",
                        tag: "Placeholder data",
                        segments: health_segments,
                        center_label: "Uptime",
                        footer: health_footer,
                        footer_note: health_footer_note,
                        footer_icon: icons::BADGE_CHECK,
                    }
                }
            }

            if show_latency {
                div { class: "chart-grid",
                    LineChart {
                        title: "API Latency Trend",
                        description: "Monthly API p95, January - December 2026",
                        tag: "Placeholder data",
                        labels: labels.clone(),
                        full_labels: full_labels.clone(),
                        series: latency_series,
                        format_value: ms_axis,
                        format_tooltip: ms_tip,
                        footer: latency_footer,
                        footer_note: "p95 response time for the API",
                        footer_icon: latency_footer_icon,
                    }
                    BarChart {
                        title: "Latency by Service",
                        description: "December 2026 p95 by service",
                        tag: "Placeholder data",
                        labels: latency_labels.clone(),
                        full_labels: latency_labels,
                        series: latency_by_service,
                        format_value: ms_axis,
                        format_tooltip: ms_tip,
                        footer: latency_mix_footer,
                        footer_note: "Postgres, Redis, and Workers are context",
                        footer_icon: icons::TIMER,
                    }
                }
                div { class: "chart-grid",
                    LineChart {
                        title: "Server Resources",
                        description: "CPU, memory and disk utilization over the last 24 hours",
                        tag: "Placeholder data",
                        labels: resource_labels,
                        full_labels: resource_full_labels,
                        series: resource_series,
                        format_value: pct_axis,
                        format_tooltip: pct_tip,
                        footer: resource_footer,
                        footer_note: "Two-hour buckets, percent used",
                        footer_icon: icons::ACTIVITY,
                    }
                }
            }

            if show_errors {
                div { class: "chart-grid",
                    AreaChart {
                        title: "Error vs Info Logs",
                        description: "Monthly log volume by level, January - December 2026",
                        tag: "Placeholder data",
                        labels: labels.clone(),
                        full_labels: full_labels.clone(),
                        series: log_series,
                        format_value: count_axis,
                        format_tooltip: count_tip,
                        footer: log_footer,
                        footer_note: log_footer_note,
                        footer_icon: log_footer_icon,
                    }
                    BarChart {
                        title: "Errors by Service",
                        description: "December 2026 errors by service",
                        tag: "Placeholder data",
                        labels: error_labels.clone(),
                        full_labels: error_labels,
                        series: error_series,
                        format_value: count_axis,
                        format_tooltip: count_tip,
                        footer: error_service_footer,
                        footer_note: error_service_note,
                        footer_icon: icons::CIRCLE_ALERT,
                    }
                }
                div { class: "chart-grid",
                    SystemLogs {
                        title: "Realtime System Logs",
                        description: "Latest events across API, workers and data stores",
                        tag: "Sample data",
                        logs,
                        // TODO: go to the system logs page once that route exists.
                        on_view_all: move |_: ()| {},
                    }
                }
            }

            if show_retries {
                div { class: "chart-grid",
                    BarChart {
                        title: "Errors Fixed vs Retries",
                        description: "Monthly errors fixed and retry attempts, January - December 2026",
                        tag: "Placeholder data",
                        labels: labels.clone(),
                        full_labels,
                        series: fix_retry_series,
                        format_value: count_axis,
                        format_tooltip: count_tip,
                        footer: retry_footer,
                        footer_note: retry_footer_note,
                        footer_icon: retry_footer_icon,
                    }
                }
                div { class: "chart-grid",
                    RetryHotspots {
                        title: "Retry Hotspots",
                        description: "Services with the most retries today",
                        tag: "Sample data",
                        hotspots,
                    }
                }
            }
        }
    }
}
