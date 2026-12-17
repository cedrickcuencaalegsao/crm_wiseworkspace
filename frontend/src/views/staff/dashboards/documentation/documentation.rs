#![allow(dead_code)]
use dioxus::html::input_data::MouseButton;
use dioxus::prelude::*;

use crate::routes::Route;
use crate::state::{
    group_items, live_stat, restore_active, restore_order, use_dashboard, LiveStat,
};
use crate::views::staff::dashboards::portal::{DepartmentPortal, DepartmentWork};

use crate::components::area_chart::AreaChart;
use crate::components::bar_chart::BarChart;
use crate::components::caseload::{Caseload, OfficerCaseload};
use crate::components::funnel_chart::{FunnelChart, FunnelStage};
use crate::components::icons;
use crate::components::lead_conversions::{AgentConversions, LeadConversions};
use crate::components::line_chart::{format_compact_number, ChartSeries, LineChart};
use crate::components::needs_attention::{AttentionItem, AttentionPriority, NeedsAttention};
use crate::components::radial_chart::{RadialChart, RadialSegment};
use crate::components::recent_approvals::{Approval, RecentApprovals};
use crate::components::stat_card::{is_deck_layout, StatAccent, StatCard, DECK_VISIBLE};

/// localStorage key holding the card order as ids joined by commas.
const ORDER_KEY: &str = "wise.documentation.statOrder";
/// localStorage key holding the id of the active card.
const ACTIVE_KEY: &str = "wise.documentation.activeStat";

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

// PLACEHOLDER DATA: documentation-only KPIs — files collected, not Sales or Marketing.
// December documents received is 186. November is 186 / 1.124 so the month-over-month
// change formats as +12.4%.
const STATS: &[StatDef] = &[
    StatDef {
        id: "documents-received",
        title: "Documents Received",
        value: "186",
        change: "+12.4% from last month",
        icon: icons::FILE_TEXT,
        accent: StatAccent::Blue,
        data: &[
            108.0,
            116.0,
            122.0,
            128.0,
            135.0,
            141.0,
            147.0,
            154.0,
            159.0,
            165.0,
            165.48042704626332,
            186.0,
        ],
    },
    StatDef {
        id: "file-completion",
        title: "File Completion",
        value: "72.4%",
        change: "+3.8% from last month",
        icon: icons::BADGE_CHECK,
        accent: StatAccent::Teal,
        data: &[
            58.2, 59.4, 60.1, 61.0, 62.4, 63.2, 64.0, 65.1, 66.4, 67.2, 68.6, 72.4,
        ],
    },
    StatDef {
        id: "pending-review",
        title: "Pending Review",
        value: "47",
        change: "-8.1% from last month",
        icon: icons::FOLDER,
        accent: StatAccent::Orange,
        data: &[
            62.0,
            60.0,
            58.0,
            57.0,
            56.0,
            55.0,
            54.0,
            53.0,
            52.0,
            52.0,
            51.142546245919476,
            47.0,
        ],
    },
    StatDef {
        id: "avg-collection-time",
        title: "Avg Collection Time",
        value: "6.4 days",
        change: "-0.8 days from last month",
        icon: icons::CALENDAR,
        accent: StatAccent::Purple,
        data: &[9.4, 9.1, 8.8, 8.6, 8.3, 8.1, 7.9, 7.6, 7.5, 7.4, 7.2, 6.4],
    },
];

const DOCUMENTS_RECEIVED_ID: &str = "documents-received";
const FILE_COMPLETION_ID: &str = "pending-uploads";
const PENDING_REVIEW_ID: &str = "expiring-documents";
const AVG_COLLECTION_TIME_ID: &str = "failed-uploads";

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

/// Document types collected for a visa file.
struct DocType {
    name: &'static str,
    color: &'static str,
    /// Documents received per month, January–December 2026.
    /// December sums to 186. November sums to 186 / 1.124.
    monthly: [f64; 12],
}

const DOC_TYPES: [DocType; 4] = [
    DocType {
        name: "Passport",
        color: "var(--chart-blue)",
        monthly: [
            38.0, 40.0, 42.0, 44.0, 46.0, 48.0, 50.0, 52.0, 54.0, 56.0, 55.0, 62.0,
        ],
    },
    DocType {
        name: "Financials",
        color: "var(--chart-purple)",
        monthly: [
            28.0, 30.0, 32.0, 33.0, 35.0, 36.0, 38.0, 40.0, 41.0, 42.0, 44.0, 48.0,
        ],
    },
    DocType {
        name: "Employment",
        color: "var(--chart-orange)",
        monthly: [
            24.0, 26.0, 27.0, 29.0, 30.0, 32.0, 33.0, 35.0, 36.0, 38.0, 39.0, 44.0,
        ],
    },
    DocType {
        name: "Education",
        color: "var(--chart-teal)",
        monthly: [
            18.0,
            20.0,
            21.0,
            22.0,
            24.0,
            25.0,
            26.0,
            27.0,
            28.0,
            29.0,
            27.480427046263316,
            32.0,
        ],
    },
];

/// Share of files with every required document, January–December 2026.
/// December is 72.4%. November is 68.6%, up 3.8 points.
const COMPLETION_RATE_MONTHLY: [f64; 12] = [
    58.2, 59.4, 60.1, 61.0, 62.4, 63.2, 64.0, 65.1, 66.4, 67.2, 68.6, 72.4,
];

/// Documents waiting on a reviewer, January–December 2026.
/// December is 47. November is 47 / 0.919 so the drop formats as 8.1%.
const PENDING_MONTHLY: [f64; 12] = [
    62.0,
    60.0,
    58.0,
    57.0,
    56.0,
    55.0,
    54.0,
    53.0,
    52.0,
    52.0,
    51.142546245919476,
    47.0,
];

/// December review queue by document type. Sums to PENDING_MONTHLY[11] (47).
const PENDING_BY_TYPE: [f64; 4] = [16.0, 14.0, 10.0, 7.0];

/// Average days from request to receipt, January–December 2026.
/// December is 6.4. November is 7.2, down 0.8 days.
const COLLECTION_DAYS_MONTHLY: [f64; 12] =
    [9.4, 9.1, 8.8, 8.6, 8.3, 8.1, 7.9, 7.6, 7.5, 7.4, 7.2, 6.4];

/// December average days by document type.
/// Weighted by December documents received, the average is 6.4 days.
const DAYS_BY_TYPE: [f64; 4] = [8.2, 5.4, 6.1, 4.8];

struct FunnelStep {
    name: &'static str,
    step: &'static str,
    count: f64,
    color: &'static str,
}

/// December file funnel. Complete is 181, which is 72.4% of 250 requested.
const FUNNEL_STEPS: [FunnelStep; 4] = [
    FunnelStep {
        name: "Requested",
        step: "",
        count: 250.0,
        color: "var(--chart-navy)",
    },
    FunnelStep {
        name: "Uploaded",
        step: "uploaded",
        count: 220.0,
        color: "var(--chart-blue)",
    },
    FunnelStep {
        name: "Verified",
        step: "verified",
        count: 198.0,
        color: "var(--chart-purple)",
    },
    FunnelStep {
        name: "Complete",
        step: "completed",
        count: 181.0,
        color: "var(--chart-teal)",
    },
];

struct Officer {
    name: &'static str,
    doc_type: usize,
    /// Documents this officer logged in December. Sums to 186.
    received: u32,
    /// Files this officer marked complete in December. Sums to 181.
    completed: u32,
    /// Files still in this officer's review queue. Sums to 47.
    pending: u32,
}

const OFFICERS: [Officer; 5] = [
    Officer {
        name: "Maya Chen",
        doc_type: 0,
        received: 52,
        completed: 48,
        pending: 14,
    },
    Officer {
        name: "Luis Ortega",
        doc_type: 1,
        received: 44,
        completed: 41,
        pending: 12,
    },
    Officer {
        name: "Priya Shah",
        doc_type: 2,
        received: 38,
        completed: 36,
        pending: 11,
    },
    Officer {
        name: "Jonah Adler",
        doc_type: 3,
        received: 30,
        completed: 32,
        pending: 6,
    },
    Officer {
        name: "Helen Park",
        doc_type: 0,
        received: 22,
        completed: 24,
        pending: 4,
    },
];

struct SampleFile {
    client: &'static str,
    visa: &'static str,
    destination: &'static str,
    destination_color: &'static str,
    officer: usize,
    days: u32,
    date: &'static str,
}

/// Packs filed in December 2026.
const FILED_FILES: [SampleFile; 6] = [
    SampleFile {
        client: "Amira Hassan",
        visa: "Student Visa",
        destination: "Canada",
        destination_color: "var(--chart-blue)",
        officer: 0,
        days: 4,
        date: "2026-12-11",
    },
    SampleFile {
        client: "Noah Berg",
        visa: "Work Permit",
        destination: "Australia",
        destination_color: "var(--chart-orange)",
        officer: 1,
        days: 6,
        date: "2026-12-10",
    },
    SampleFile {
        client: "Sofia Alvarez",
        visa: "Tourist Visa",
        destination: "United Kingdom",
        destination_color: "var(--chart-purple)",
        officer: 2,
        days: 3,
        date: "2026-12-09",
    },
    SampleFile {
        client: "Kenji Sato",
        visa: "Student Visa",
        destination: "Canada",
        destination_color: "var(--chart-blue)",
        officer: 3,
        days: 8,
        date: "2026-12-08",
    },
    SampleFile {
        client: "Elena Rossi",
        visa: "Work Permit",
        destination: "Germany",
        destination_color: "var(--chart-teal)",
        officer: 4,
        days: 5,
        date: "2026-12-06",
    },
    SampleFile {
        client: "David Okonkwo",
        visa: "Permanent Residence",
        destination: "Canada",
        destination_color: "var(--chart-blue)",
        officer: 0,
        days: 11,
        date: "2026-12-04",
    },
];

/// Files marked complete in December 2026.
const COMPLETED_FILES: [SampleFile; 6] = [
    SampleFile {
        client: "Lina Petrov",
        visa: "Student Visa",
        destination: "Canada",
        destination_color: "var(--chart-blue)",
        officer: 0,
        days: 9,
        date: "2026-12-12",
    },
    SampleFile {
        client: "Omar Farouk",
        visa: "Work Permit",
        destination: "Australia",
        destination_color: "var(--chart-orange)",
        officer: 1,
        days: 14,
        date: "2026-12-11",
    },
    SampleFile {
        client: "Chloe Martin",
        visa: "Tourist Visa",
        destination: "France",
        destination_color: "var(--chart-purple)",
        officer: 2,
        days: 6,
        date: "2026-12-10",
    },
    SampleFile {
        client: "Hiro Tanaka",
        visa: "Student Visa",
        destination: "United Kingdom",
        destination_color: "var(--chart-purple)",
        officer: 3,
        days: 12,
        date: "2026-12-08",
    },
    SampleFile {
        client: "Aisha Rahman",
        visa: "Work Permit",
        destination: "Germany",
        destination_color: "var(--chart-teal)",
        officer: 4,
        days: 7,
        date: "2026-12-07",
    },
    SampleFile {
        client: "Mateo Silva",
        visa: "Permanent Residence",
        destination: "Canada",
        destination_color: "var(--chart-blue)",
        officer: 1,
        days: 18,
        date: "2026-12-03",
    },
];

struct SampleQueue {
    client: &'static str,
    visa: &'static str,
    stage: &'static str,
    days: u32,
    due: &'static str,
    priority: AttentionPriority,
}

/// Files still missing a document or waiting on review, December 2026.
const REVIEW_QUEUE: [SampleQueue; 6] = [
    SampleQueue {
        client: "Amira Hassan",
        visa: "Student Visa",
        stage: "Passport scan",
        days: 9,
        due: "2026-12-08",
        priority: AttentionPriority::Overdue,
    },
    SampleQueue {
        client: "Kenji Sato",
        visa: "Student Visa",
        stage: "Transcripts",
        days: 12,
        due: "2026-12-05",
        priority: AttentionPriority::Overdue,
    },
    SampleQueue {
        client: "Noah Berg",
        visa: "Work Permit",
        stage: "Bank statements",
        days: 4,
        due: "2026-12-14",
        priority: AttentionPriority::DueSoon,
    },
    SampleQueue {
        client: "Elena Rossi",
        visa: "Work Permit",
        stage: "Tax return",
        days: 3,
        due: "2026-12-13",
        priority: AttentionPriority::DueSoon,
    },
    SampleQueue {
        client: "Sofia Alvarez",
        visa: "Tourist Visa",
        stage: "Employment letter",
        days: 2,
        due: "2026-12-18",
        priority: AttentionPriority::Waiting,
    },
    SampleQueue {
        client: "David Okonkwo",
        visa: "Permanent Residence",
        stage: "Police certificate",
        days: 1,
        due: "2026-12-20",
        priority: AttentionPriority::Waiting,
    },
];

fn monthly_received() -> Vec<f64> {
    (0..12)
        .map(|month: usize| -> f64 {
            DOC_TYPES
                .iter()
                .map(|doc: &DocType| -> f64 { doc.monthly[month] })
                .sum()
        })
        .collect()
}

fn files_from(rows: &[SampleFile]) -> Vec<Approval> {
    rows.iter()
        .map(|row: &SampleFile| -> Approval {
            let officer: &Officer = &OFFICERS[row.officer];
            Approval {
                client: row.client.to_string(),
                visa_type: row.visa.to_string(),
                destination: row.destination.to_string(),
                destination_color: row.destination_color.to_string(),
                officer: officer.name.to_string(),
                processing_days: row.days,
                approved: row.date.to_string(),
            }
        })
        .collect()
}

fn officers_by(count: impl Fn(&Officer) -> u32) -> Vec<OfficerCaseload> {
    OFFICERS
        .iter()
        .map(|officer: &Officer| -> OfficerCaseload {
            let doc: &DocType = &DOC_TYPES[officer.doc_type];
            OfficerCaseload {
                name: officer.name.to_string(),
                department: doc.name.to_string(),
                department_color: doc.color.to_string(),
                open_count: count(officer),
            }
        })
        .collect()
}

fn completions_by_officer() -> Vec<AgentConversions> {
    OFFICERS
        .iter()
        .map(|officer: &Officer| -> AgentConversions {
            let doc: &DocType = &DOC_TYPES[officer.doc_type];
            AgentConversions {
                name: officer.name.to_string(),
                department: doc.name.to_string(),
                department_color: doc.color.to_string(),
                converted_count: officer.completed,
            }
        })
        .collect()
}

fn review_items() -> Vec<AttentionItem> {
    REVIEW_QUEUE
        .iter()
        .map(|row: &SampleQueue| -> AttentionItem {
            AttentionItem {
                client: row.client.to_string(),
                visa_type: row.visa.to_string(),
                stage: row.stage.to_string(),
                days_in_stage: row.days,
                due: row.due.to_string(),
                priority: row.priority,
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
    restore_order(
        saved,
        &[
            DOCUMENTS_RECEIVED_ID,
            FILE_COMPLETION_ID,
            PENDING_REVIEW_ID,
            AVG_COLLECTION_TIME_ID,
        ],
    )
}

/// Prefer File Completion on first visit so Documentation does not open on a count twin of Overview.
fn initial_active() -> &'static str {
    restore_active(
        read_stored(ACTIVE_KEY),
        &[
            DOCUMENTS_RECEIVED_ID,
            FILE_COMPLETION_ID,
            PENDING_REVIEW_ID,
            AVG_COLLECTION_TIME_ID,
        ],
        DOCUMENTS_RECEIVED_ID,
    )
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

/// Documentation dashboard: documents received, file completion, and the review queue.
#[component]
pub fn DocumentationDashboard() -> Element {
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

    let dash = use_dashboard("documentation");
    let model = dash.read();
    let stats = [
        live_stat(
            &model,
            DOCUMENTS_RECEIVED_ID,
            "Documents Received",
            icons::FILE_TEXT,
            StatAccent::Blue,
        ),
        live_stat(
            &model,
            FILE_COMPLETION_ID,
            "Pending Uploads",
            icons::FILE_TEXT,
            StatAccent::Orange,
        ),
        live_stat(
            &model,
            PENDING_REVIEW_ID,
            "Expiring",
            icons::CALENDAR,
            StatAccent::Teal,
        ),
        live_stat(
            &model,
            AVG_COLLECTION_TIME_ID,
            "Failed Uploads",
            icons::CIRCLE_ALERT,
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

    let show_received: bool = active_id() == DOCUMENTS_RECEIVED_ID;
    let show_completion: bool = active_id() == FILE_COMPLETION_ID;
    let show_pending: bool = active_id() == PENDING_REVIEW_ID;
    let show_days: bool = active_id() == AVG_COLLECTION_TIME_ID;

    let labels: Vec<String> = MONTHS.iter().map(|month| month.to_string()).collect();
    let full_labels: Vec<String> = MONTHS_FULL.iter().map(|month| month.to_string()).collect();
    let colors = [
        "var(--chart-blue)",
        "var(--chart-purple)",
        "var(--chart-orange)",
        "var(--chart-teal)",
        "var(--chart-navy)",
    ];
    let card_points = |id: &str| {
        model
            .cards
            .iter()
            .find(|card| card.id == id)
            .map(|card| card.points.clone())
            .filter(|points| !points.is_empty())
            .unwrap_or_else(|| vec![0.0; 12])
    };
    let types = group_items(&model, "doc-types");
    let type_labels: Vec<String> = types.iter().map(|item| item.name.clone()).collect();
    let type_series: Vec<ChartSeries> = types
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let mut points = vec![0.0; 12];
            if let Some(last) = points.last_mut() {
                *last = item.value;
            }
            ChartSeries::new(&item.name, colors[index % colors.len()], points)
        })
        .collect();
    let received_totals = card_points(DOCUMENTS_RECEIVED_ID);
    let received_trend = vec![ChartSeries::new(
        "Documents received",
        "var(--chart-blue)",
        received_totals.clone(),
    )];
    let count_axis: Callback<f64, String> = Callback::new(|value| format_compact_number(value));
    let count_tip: Callback<f64, String> = Callback::new(|value| format!("{value:.0}"));
    let pct_axis: Callback<f64, String> = Callback::new(|value| format!("{value:.0}%"));
    let pct_tip: Callback<f64, String> = Callback::new(|value| format!("{value:.1}%"));
    let days_axis: Callback<f64, String> = Callback::new(|value| format!("{value:.0}"));
    let days_tip: Callback<f64, String> = Callback::new(|value| format!("{value:.1}"));
    let last_received = received_totals.last().copied().unwrap_or(0.0);
    let prev_received = if received_totals.len() >= 2 {
        received_totals[received_totals.len() - 2]
    } else {
        0.0
    };
    let received_change_pct = if prev_received > 0.0 {
        (last_received / prev_received - 1.0) * 100.0
    } else {
        0.0
    };
    let received_footer = if received_change_pct >= 0.0 {
        format!("Trending up by {received_change_pct:.1}% this month")
    } else {
        format!("Trending down by {:.1}% this month", -received_change_pct)
    };
    let received_footer_icon: &'static str = if received_change_pct >= 0.0 {
        icons::TRENDING_UP
    } else {
        icons::TRENDING_DOWN
    };
    let top_type = types.iter().max_by(|left, right| {
        left.value
            .partial_cmp(&right.value)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let type_total: f64 = types.iter().map(|item| item.value).sum();
    let type_footer = match top_type {
        Some(item) if type_total > 0.0 => format!(
            "{} is {:.0}% of documents",
            item.name,
            item.value / type_total * 100.0
        ),
        _ => String::new(),
    };
    let statuses = group_items(&model, "doc-status");
    let stored = statuses
        .iter()
        .find(|item| item.name == "stored")
        .map(|item| item.value)
        .unwrap_or(0.0);
    let completion = if type_total > 0.0 {
        stored / type_total * 100.0
    } else {
        0.0
    };
    let completion_series = vec![ChartSeries::new(
        "Stored",
        "var(--chart-teal)",
        vec![completion; 12],
    )];
    let completion_footer = format!("{completion:.0}% of documents are stored");
    let completion_footer_icon: &'static str = icons::BADGE_CHECK;
    let funnel_stages: Vec<FunnelStage> = statuses
        .iter()
        .enumerate()
        .map(|(index, item)| {
            FunnelStage::new(&item.name, "in", item.value, colors[index % colors.len()])
        })
        .collect();
    let funnel_footer = String::new();
    let funnel_footer_note = format!("{} document statuses", statuses.len());
    let pending_points = card_points(FILE_COMPLETION_ID);
    let pending_series = vec![ChartSeries::new(
        "Pending uploads",
        "var(--chart-orange)",
        pending_points.clone(),
    )];
    let pending_total: f64 = pending_points.last().copied().unwrap_or(0.0);
    let pending_footer = format!("{pending_total:.0} uploads still in progress");
    let pending_prev = if pending_points.len() >= 2 {
        pending_points[pending_points.len() - 2]
    } else {
        0.0
    };
    let pending_change_pct = if pending_prev > 0.0 {
        (pending_total / pending_prev - 1.0) * 100.0
    } else {
        0.0
    };
    let pending_trend_footer = if pending_change_pct >= 0.0 {
        format!("Up by {pending_change_pct:.1}%")
    } else {
        format!("Down by {:.1}%", -pending_change_pct)
    };
    let pending_trend_icon: &'static str = if pending_change_pct >= 0.0 {
        icons::TRENDING_UP
    } else {
        icons::TRENDING_DOWN
    };
    let expiring_points = card_points(PENDING_REVIEW_ID);
    let days_series = vec![ChartSeries::new(
        "Expiring",
        "var(--chart-teal)",
        expiring_points.clone(),
    )];
    let days_delta = expiring_points.last().copied().unwrap_or(0.0)
        - if expiring_points.len() >= 2 {
            expiring_points[expiring_points.len() - 2]
        } else {
            0.0
        };
    let days_footer = if days_delta >= 0.0 {
        format!("Expiring documents up by {days_delta:.0}")
    } else {
        format!("Expiring documents down by {:.0}", -days_delta)
    };
    let days_footer_icon: &'static str = if days_delta <= 0.0 {
        icons::TRENDING_DOWN
    } else {
        icons::TRENDING_UP
    };
    let days_segments: Vec<RadialSegment> = types
        .iter()
        .enumerate()
        .map(|(index, item)| {
            RadialSegment::new(&item.name, item.value, colors[index % colors.len()])
        })
        .collect();
    let days_mix_footer = top_type
        .map(|item| format!("{} is the most common type", item.name))
        .unwrap_or_default();
    let days_mix_note = format!("{} documents on file", format_compact_number(type_total));
    let days_by_type = vec![ChartSeries::new(
        "Documents",
        "var(--chart-blue)",
        types.iter().map(|item| item.value).collect(),
    )];
    let days_type_footer = days_mix_footer.clone();
    let filed: Vec<Approval> = model
        .activity
        .iter()
        .map(|row| Approval {
            client: row.client.clone(),
            visa_type: row.service.clone(),
            destination: row.method.clone(),
            destination_color: "var(--chart-blue)".into(),
            officer: row.owner.clone(),
            processing_days: row.amount.max(0.0) as u32,
            approved: row.date.clone(),
        })
        .collect();
    let completed = filed.clone();
    let received_officers: Vec<OfficerCaseload> = model
        .people
        .iter()
        .map(|person| OfficerCaseload {
            name: person.name.clone(),
            department: person.label.clone(),
            department_color: "var(--chart-blue)".into(),
            open_count: person.count.max(0) as u32,
        })
        .collect();
    let review_officers = received_officers.clone();
    let completed_by_officer: Vec<AgentConversions> = model
        .people
        .iter()
        .map(|person| AgentConversions {
            name: person.name.clone(),
            department: person.label.clone(),
            department_color: "var(--chart-teal)".into(),
            converted_count: person.count.max(0) as u32,
        })
        .collect();
    let queue: Vec<AttentionItem> = model
        .activity
        .iter()
        .map(|row| AttentionItem {
            client: row.client.clone(),
            visa_type: row.service.clone(),
            stage: row.method.clone(),
            days_in_stage: row.amount.max(0.0) as u32,
            due: row.date.clone(),
            priority: match row.status.as_str() {
                "overdue" => AttentionPriority::Overdue,
                "due_soon" => AttentionPriority::DueSoon,
                _ => AttentionPriority::Waiting,
            },
        })
        .collect();
    let work = DepartmentWork::from_dashboard(
        "Documents by type",
        &model,
        &[
            ("Clients", Route::DocumentationClients {}),
            ("Documents", Route::DocumentationDocuments {}),
            ("Stages", Route::DocumentationStages {}),
            ("Reminders", Route::DocumentationReminders {}),
        ],
        &[],
        true,
    );

    rsx! {
        section { class: "page page--documentation",
            div { class: "page-header",
                h1 { class: "page-title", "Documentation" }
                p { class: "page-sub", "Documents received, file completion, and review queue." }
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
                "aria-label": "Documentation stat cards",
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

            if show_received {
                div { class: "chart-grid",
                    LineChart {
                        title: "Documents by Type",
                        description: "Monthly documents received per type, January - December 2026",
                        tag: "Placeholder data",
                        labels: labels.clone(),
                        full_labels: full_labels.clone(),
                        series: type_series,
                        format_value: count_axis,
                        format_tooltip: count_tip,
                        footer: type_footer,
                        footer_note: "Passport, financials, employment, and education",
                        footer_icon: icons::FILE_TEXT,
                    }
                    LineChart {
                        title: "Documents Received Trend",
                        description: "Monthly documents received, January - December 2026",
                        tag: "Placeholder data",
                        labels: labels.clone(),
                        full_labels: full_labels.clone(),
                        series: received_trend,
                        format_value: count_axis,
                        format_tooltip: count_tip,
                        footer: received_footer,
                        footer_note: "Sum of all document types",
                        footer_icon: received_footer_icon,
                    }
                }
                div { class: "detail-grid",
                    RecentApprovals {
                        title: "Recently Filed Packs",
                        description: "Latest document packs logged, December 2026",
                        tag: "Sample data",
                        approvals: filed,
                        on_view_all: move |_: ()| {},
                    }
                    Caseload {
                        title: "Received by Officer",
                        description: "Documents logged by each officer, December 2026",
                        tag: "Sample data",
                        officers: received_officers,
                    }
                }
            }

            if show_completion {
                div { class: "chart-grid",
                    AreaChart {
                        title: "File Completion Trend",
                        description: "Monthly share of files with every required document, January - December 2026",
                        tag: "Placeholder data",
                        labels: labels.clone(),
                        full_labels: full_labels.clone(),
                        series: completion_series,
                        format_value: pct_axis,
                        format_tooltip: pct_tip,
                        footer: completion_footer,
                        footer_note: "Complete files ÷ files requested",
                        footer_icon: completion_footer_icon,
                    }
                    FunnelChart {
                        title: "File Funnel",
                        description: "December 2026 requests through a complete file",
                        tag: "Placeholder data",
                        stages: funnel_stages,
                        footer: funnel_footer,
                        footer_note: funnel_footer_note,
                        footer_icon: icons::BADGE_CHECK,
                    }
                }
                div { class: "detail-grid",
                    RecentApprovals {
                        title: "Recently Completed Files",
                        description: "Files marked complete, December 2026",
                        tag: "Sample data",
                        approvals: completed,
                        on_view_all: move |_: ()| {},
                    }
                    LeadConversions {
                        title: "Completed by Officer",
                        description: "Files marked complete in December 2026",
                        tag: "Sample data",
                        agents: completed_by_officer,
                    }
                }
            }

            if show_pending {
                div { class: "chart-grid",
                    BarChart {
                        title: "Pending Review by Type",
                        description: "December 2026 documents waiting on a reviewer",
                        tag: "Placeholder data",
                        labels: type_labels.clone(),
                        full_labels: type_labels.clone(),
                        series: pending_series,
                        format_value: count_axis,
                        format_tooltip: count_tip,
                        footer: pending_footer,
                        footer_note: pending_trend_footer,
                        footer_icon: pending_trend_icon,
                    }
                }
                div { class: "detail-grid",
                    NeedsAttention {
                        title: "Review Queue",
                        description: "Files missing a document or waiting on review, December 2026",
                        tag: "Sample data",
                        items: queue,
                        on_view_all: move |_: ()| {},
                    }
                    Caseload {
                        title: "Queue by Officer",
                        description: "Open reviews assigned to each officer, December 2026",
                        tag: "Sample data",
                        officers: review_officers,
                    }
                }
            }

            if show_days {
                div { class: "chart-grid",
                    AreaChart {
                        title: "Collection Time Trend",
                        description: "Monthly average days from request to receipt, January - December 2026",
                        tag: "Placeholder data",
                        labels: labels.clone(),
                        full_labels,
                        series: days_series,
                        format_value: days_axis,
                        format_tooltip: days_tip,
                        footer: days_footer,
                        footer_note: "Request date to the day the document arrived",
                        footer_icon: days_footer_icon,
                    }
                    RadialChart {
                        title: "Collection Days by Type",
                        description: "Share of December 2026 collection days by document type",
                        tag: "Placeholder data",
                        segments: days_segments,
                        center_label: "Days",
                        footer: days_mix_footer,
                        footer_note: days_mix_note.clone(),
                        footer_icon: icons::CALENDAR,
                    }
                }
                div { class: "chart-grid",
                    BarChart {
                        title: "Average Days by Type",
                        description: "December 2026 average days from request to receipt",
                        tag: "Placeholder data",
                        labels: type_labels.clone(),
                        full_labels: type_labels,
                        series: days_by_type,
                        format_value: days_axis,
                        format_tooltip: days_tip,
                        footer: days_type_footer,
                        footer_note: days_mix_note,
                        footer_icon: icons::CALENDAR,
                    }
                }
            }
            DepartmentPortal { work }
        }
    }
}
