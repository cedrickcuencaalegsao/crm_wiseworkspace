#![allow(dead_code)]
use dioxus::html::input_data::MouseButton;
use dioxus::prelude::*;

use crate::access::use_access;
use crate::hooks::use_auth::use_auth;
use crate::routes::Route;
use crate::state::{group_items, live_stat, series_points, use_dashboard, LiveStat};
use crate::views::staff::dashboards::portal::{DepartmentPortal, DepartmentWork};

use crate::components::area_chart::AreaChart;
use crate::components::bar_chart::BarChart;
use crate::components::funnel_chart::{FunnelChart, FunnelStage};
use crate::components::icons;
use crate::components::lead_conversions::{AgentConversions, LeadConversions};
use crate::components::line_chart::{
    format_compact_currency, format_compact_number, format_currency, ChartSeries, LineChart,
};
use crate::components::radial_chart::{RadialChart, RadialSegment};
use crate::components::recent_leads::{Lead, LeadStatus, RecentLeads};
use crate::components::recent_transactions::{RecentTransactions, Transaction, TxStatus};
use crate::components::stat_card::{is_deck_layout, StatAccent, StatCard, DECK_VISIBLE};
use crate::components::top_agents::{AgentRevenue, TopAgents};

/// localStorage key holding the card order as ids joined by commas.
const ORDER_KEY: &str = "wise.sales.statOrder";
/// localStorage key holding the id of the active card.
const ACTIVE_KEY: &str = "wise.sales.activeStat";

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

// PLACEHOLDER DATA: sales-only KPIs — distinct from the Overview dashboard.
const STATS: &[StatDef] = &[
    StatDef {
        id: "closed-revenue",
        title: "Closed Revenue",
        value: "$9,840",
        change: "+14.2% from last month",
        icon: icons::CHART_COLUMN,
        accent: StatAccent::Blue,
        data: &[5.2, 5.8, 6.1, 6.4, 6.9, 7.4, 7.8, 8.1, 8.4, 8.6, 8.6, 9.8],
    },
    StatDef {
        id: "win-rate",
        title: "Win Rate",
        value: "31.4%",
        change: "+2.6% from last month",
        icon: icons::BADGE_CHECK,
        accent: StatAccent::Teal,
        data: &[
            26.0, 27.2, 26.8, 28.1, 28.9, 29.0, 29.6, 30.1, 30.4, 30.8, 28.8, 31.4,
        ],
    },
    StatDef {
        id: "open-pipeline",
        title: "Open Pipeline",
        value: "$62,450",
        change: "+11.3% from last month",
        icon: icons::BRIEFCASE,
        accent: StatAccent::Orange,
        data: &[
            42.0, 44.5, 46.0, 47.2, 49.0, 51.5, 53.0, 55.0, 56.8, 58.2, 56.1, 62.5,
        ],
    },
    StatDef {
        id: "avg-deal-size",
        title: "Avg Deal Size",
        value: "$2,460",
        change: "+6.1% from last month",
        icon: icons::TRENDING_UP,
        accent: StatAccent::Purple,
        data: &[
            1.9, 2.0, 2.05, 2.1, 2.15, 2.2, 2.25, 2.3, 2.32, 2.35, 2.32, 2.46,
        ],
    },
];

const CLOSED_REVENUE_ID: &str = "closed-revenue";
const WIN_RATE_ID: &str = "win-rate";
const OPEN_PIPELINE_ID: &str = "open-pipeline";
const AVG_DEAL_SIZE_ID: &str = "avg-deal-size";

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

/// Product lines sold by the sales team (not company departments).
struct ProductLine {
    name: &'static str,
    color: &'static str,
    monthly: [f64; 12],
}

const PRODUCT_LINES: [ProductLine; 4] = [
    ProductLine {
        name: "Work Permits",
        color: "var(--chart-blue)",
        monthly: [
            1800.0, 1950.0, 2100.0, 2200.0, 2350.0, 2500.0, 2650.0, 2800.0, 2900.0, 3000.0, 3050.0,
            3420.0,
        ],
    },
    ProductLine {
        name: "Student Packages",
        color: "var(--chart-purple)",
        monthly: [
            1400.0, 1500.0, 1600.0, 1700.0, 1850.0, 2000.0, 2150.0, 2200.0, 2300.0, 2400.0, 2350.0,
            2680.0,
        ],
    },
    ProductLine {
        name: "Family Visas",
        color: "var(--chart-orange)",
        monthly: [
            1100.0, 1200.0, 1250.0, 1300.0, 1400.0, 1500.0, 1550.0, 1600.0, 1700.0, 1750.0, 1800.0,
            2140.0,
        ],
    },
    ProductLine {
        name: "Corporate Retainers",
        color: "var(--chart-teal)",
        monthly: [
            900.0, 950.0, 1000.0, 1100.0, 1200.0, 1300.0, 1400.0, 1450.0, 1500.0, 1550.0, 1420.0,
            1600.0,
        ],
    },
];

struct SampleDeal {
    client: &'static str,
    service: &'static str,
    product: usize,
    amount: f64,
    date: &'static str,
    status: TxStatus,
}

const SAMPLE_DEALS: [SampleDeal; 10] = [
    SampleDeal {
        client: "Helena Vargas",
        service: "Skilled Worker Permit",
        product: 0,
        amount: 3180.0,
        date: "2026-12-11",
        status: TxStatus::Paid,
    },
    SampleDeal {
        client: "Omar Haddad",
        service: "University Pathway",
        product: 1,
        amount: 2740.0,
        date: "2026-12-10",
        status: TxStatus::Paid,
    },
    SampleDeal {
        client: "Nina Petrov",
        service: "Spouse Visa Bundle",
        product: 2,
        amount: 2210.0,
        date: "2026-12-10",
        status: TxStatus::Pending,
    },
    SampleDeal {
        client: "TechNova Inc.",
        service: "Quarterly Retainer",
        product: 3,
        amount: 4500.0,
        date: "2026-12-09",
        status: TxStatus::Paid,
    },
    SampleDeal {
        client: "Ravi Kapoor",
        service: "ICT Transfer",
        product: 0,
        amount: 2890.0,
        date: "2026-12-08",
        status: TxStatus::Paid,
    },
    SampleDeal {
        client: "Sophie Dubois",
        service: "Masters Package",
        product: 1,
        amount: 2560.0,
        date: "2026-12-07",
        status: TxStatus::Pending,
    },
    SampleDeal {
        client: "Luis Fernandez",
        service: "Parent Visa",
        product: 2,
        amount: 1980.0,
        date: "2026-12-06",
        status: TxStatus::Paid,
    },
    SampleDeal {
        client: "BrightPath Ltd.",
        service: "Annual Retainer",
        product: 3,
        amount: 5200.0,
        date: "2026-12-05",
        status: TxStatus::Paid,
    },
    SampleDeal {
        client: "Yuki Sato",
        service: "Graduate Stream",
        product: 1,
        amount: 2410.0,
        date: "2026-12-04",
        status: TxStatus::Refunded,
    },
    SampleDeal {
        client: "Amira El-Sayed",
        service: "Work Permit Extension",
        product: 0,
        amount: 1650.0,
        date: "2026-12-03",
        status: TxStatus::Paid,
    },
];

struct SampleCloser {
    name: &'static str,
    product: usize,
    revenue: f64,
}

const SAMPLE_CLOSERS: [SampleCloser; 10] = [
    SampleCloser {
        name: "Trisha Ong",
        product: 0,
        revenue: 5120.0,
    },
    SampleCloser {
        name: "Derek Salazar",
        product: 3,
        revenue: 4680.0,
    },
    SampleCloser {
        name: "Mei Lin",
        product: 1,
        revenue: 3920.0,
    },
    SampleCloser {
        name: "Jonas Berg",
        product: 2,
        revenue: 3410.0,
    },
    SampleCloser {
        name: "Camille Ortega",
        product: 0,
        revenue: 2980.0,
    },
    SampleCloser {
        name: "Farid Hassan",
        product: 1,
        revenue: 2640.0,
    },
    SampleCloser {
        name: "Elena Rossi",
        product: 2,
        revenue: 2310.0,
    },
    SampleCloser {
        name: "Quinn Parker",
        product: 3,
        revenue: 2050.0,
    },
    SampleCloser {
        name: "Sana Iqbal",
        product: 0,
        revenue: 1890.0,
    },
    SampleCloser {
        name: "Theo Nguyen",
        product: 1,
        revenue: 1560.0,
    },
];

struct WinStage {
    name: &'static str,
    step: &'static str,
    count: f64,
    color: &'static str,
}

/// Opportunity stage drop-off for December (sales funnel — not Overview lead funnel).
const WIN_STAGES: [WinStage; 5] = [
    WinStage {
        name: "Opportunities",
        step: "",
        count: 128.0,
        color: "#0d9488",
    },
    WinStage {
        name: "Discovery",
        step: "qualified",
        count: 97.0,
        color: "#14a89a",
    },
    WinStage {
        name: "Proposal",
        step: "proposed",
        count: 71.0,
        color: "#2bb6a7",
    },
    WinStage {
        name: "Negotiation",
        step: "negotiating",
        count: 52.0,
        color: "#48c4b4",
    },
    WinStage {
        name: "Won",
        step: "won",
        count: 40.0,
        color: "#5fd0c0",
    },
];

const WIN_RATE_MONTHLY: [f64; 12] = [
    26.0, 27.2, 26.8, 28.1, 28.9, 29.0, 29.6, 30.1, 30.4, 30.8, 28.8, 31.4,
];

struct SampleOpportunity {
    name: &'static str,
    interest: &'static str,
    product: usize,
    owner: &'static str,
    received: &'static str,
    status: LeadStatus,
}

const SAMPLE_OPPORTUNITIES: [SampleOpportunity; 10] = [
    SampleOpportunity {
        name: "Horizon Logistics",
        interest: "10x Work Permits",
        product: 0,
        owner: "Trisha Ong",
        received: "2026-12-11",
        status: LeadStatus::Qualified,
    },
    SampleOpportunity {
        name: "Claire Moreau",
        interest: "MBA Pathway",
        product: 1,
        owner: "Mei Lin",
        received: "2026-12-11",
        status: LeadStatus::Contacted,
    },
    SampleOpportunity {
        name: "Pietro Bianchi",
        interest: "Family Reunification",
        product: 2,
        owner: "Jonas Berg",
        received: "2026-12-10",
        status: LeadStatus::New,
    },
    SampleOpportunity {
        name: "Northwind Foods",
        interest: "Corporate Retainer",
        product: 3,
        owner: "Derek Salazar",
        received: "2026-12-10",
        status: LeadStatus::Qualified,
    },
    SampleOpportunity {
        name: "Aisha Rahman",
        interest: "Graduate Visa",
        product: 1,
        owner: "Farid Hassan",
        received: "2026-12-09",
        status: LeadStatus::Contacted,
    },
    SampleOpportunity {
        name: "Viktor Holm",
        interest: "ICT Transfer",
        product: 0,
        owner: "Camille Ortega",
        received: "2026-12-09",
        status: LeadStatus::Qualified,
    },
    SampleOpportunity {
        name: "Leila Mansour",
        interest: "Parent Visa",
        product: 2,
        owner: "Elena Rossi",
        received: "2026-12-08",
        status: LeadStatus::Lost,
    },
    SampleOpportunity {
        name: "Atlas Remit Co.",
        interest: "Annual Retainer",
        product: 3,
        owner: "Quinn Parker",
        received: "2026-12-07",
        status: LeadStatus::New,
    },
    SampleOpportunity {
        name: "Hana Kim",
        interest: "Student Package",
        product: 1,
        owner: "Theo Nguyen",
        received: "2026-12-06",
        status: LeadStatus::Contacted,
    },
    SampleOpportunity {
        name: "Mateo Alvarez",
        interest: "Work Permit Extension",
        product: 0,
        owner: "Sana Iqbal",
        received: "2026-12-05",
        status: LeadStatus::New,
    },
];

struct SampleWins {
    name: &'static str,
    product: usize,
    converted_count: u32,
}

const SAMPLE_WINS: [SampleWins; 10] = [
    SampleWins {
        name: "Trisha Ong",
        product: 0,
        converted_count: 7,
    },
    SampleWins {
        name: "Derek Salazar",
        product: 3,
        converted_count: 6,
    },
    SampleWins {
        name: "Mei Lin",
        product: 1,
        converted_count: 5,
    },
    SampleWins {
        name: "Jonas Berg",
        product: 2,
        converted_count: 5,
    },
    SampleWins {
        name: "Camille Ortega",
        product: 0,
        converted_count: 4,
    },
    SampleWins {
        name: "Farid Hassan",
        product: 1,
        converted_count: 4,
    },
    SampleWins {
        name: "Elena Rossi",
        product: 2,
        converted_count: 3,
    },
    SampleWins {
        name: "Quinn Parker",
        product: 3,
        converted_count: 3,
    },
    SampleWins {
        name: "Sana Iqbal",
        product: 0,
        converted_count: 2,
    },
    SampleWins {
        name: "Theo Nguyen",
        product: 1,
        converted_count: 1,
    },
];

struct PipelineStage {
    name: &'static str,
    value: f64,
    color: &'static str,
}

const PIPELINE_STAGES: [PipelineStage; 4] = [
    PipelineStage {
        name: "Discovery",
        value: 21400.0,
        color: "var(--chart-blue)",
    },
    PipelineStage {
        name: "Proposal",
        value: 18650.0,
        color: "var(--chart-purple)",
    },
    PipelineStage {
        name: "Negotiation",
        value: 13800.0,
        color: "var(--chart-orange)",
    },
    PipelineStage {
        name: "Verbal Commit",
        value: 8600.0,
        color: "var(--chart-teal)",
    },
];

const PIPELINE_MONTHLY: [f64; 12] = [
    42100.0, 44500.0, 46000.0, 47200.0, 49000.0, 51500.0, 53000.0, 55000.0, 56800.0, 58200.0,
    56100.0, 62450.0,
];
const CLOSED_MONTHLY: [f64; 12] = [
    5200.0, 5600.0, 5950.0, 6300.0, 6800.0, 7300.0, 7750.0, 8050.0, 8400.0, 8700.0, 8620.0, 9840.0,
];
/// Open pipeline dollars by product line (December). Sums to PIPELINE_MONTHLY[11].
const PIPELINE_BY_PRODUCT: [f64; 4] = [22100.0, 16800.0, 14250.0, 9300.0];

/// Average deal size by product (December), dollars.
const AVG_DEAL_BY_PRODUCT: [f64; 4] = [2680.0, 2410.0, 2095.0, 4850.0];
const AVG_DEAL_MONTHLY: [f64; 12] = [
    1920.0, 1980.0, 2040.0, 2090.0, 2140.0, 2190.0, 2240.0, 2290.0, 2320.0, 2350.0, 2320.0, 2460.0,
];

fn monthly_closed_totals() -> Vec<f64> {
    (0..12)
        .map(|month: usize| -> f64 {
            PRODUCT_LINES
                .iter()
                .map(|p: &ProductLine| -> f64 { p.monthly[month] })
                .sum()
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

const CARD_IDS: [&str; 4] = [
    CLOSED_REVENUE_ID,
    WIN_RATE_ID,
    OPEN_PIPELINE_ID,
    AVG_DEAL_SIZE_ID,
];

fn known_id(id: &str) -> Option<&'static str> {
    CARD_IDS.into_iter().find(|known| *known == id)
}

fn normalize_order(saved: Option<&str>) -> Vec<&'static str> {
    let mut order: Vec<&'static str> = Vec::new();
    if let Some(text) = saved {
        for raw in text.split(',') {
            if let Some(id) = known_id(raw.trim()) {
                if !order.contains(&id) {
                    order.push(id);
                }
            }
        }
    }
    for id in CARD_IDS {
        if !order.contains(&id) {
            order.push(id);
        }
    }
    order
}

/// Prefer Open Pipeline on first visit so Sales does not open on a revenue twin of Overview.
fn initial_active() -> &'static str {
    read_stored(ACTIVE_KEY)
        .and_then(|id: String| known_id(id.trim()))
        .unwrap_or(OPEN_PIPELINE_ID)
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

/// Sales department dashboard: closed revenue, win rate, pipeline, and deal size.
#[component]
pub fn SalesDashboard() -> Element {
    let auth = use_auth();
    let is_case_officer = auth.session().is_some_and(|session| {
        session
            .staff
            .assignments
            .iter()
            .any(|assignment| assignment.role == "case_officer")
    });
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

    // Sales managers get the manager layout with every case officer's
    // schedules. Admin keeps the sales dashboard. Case officers keep their own.
    let access = use_access();
    if access.sales_manager && !access.admin {
        return rsx! {
            crate::views::staff::dashboards::sales::manager_dashboard::ManagerDashboard {}
        };
    }

    let dash = use_dashboard("sales");
    let model = dash.read();
    let stats = [
        live_stat(
            &model,
            CLOSED_REVENUE_ID,
            "Closed Revenue",
            icons::CHART_COLUMN,
            StatAccent::Blue,
        ),
        live_stat(
            &model,
            WIN_RATE_ID,
            "Win Rate",
            icons::BADGE_CHECK,
            StatAccent::Teal,
        ),
        live_stat(
            &model,
            OPEN_PIPELINE_ID,
            "Open Pipeline",
            icons::BRIEFCASE,
            StatAccent::Orange,
        ),
        live_stat(
            &model,
            AVG_DEAL_SIZE_ID,
            "Avg Deal Size",
            icons::TRENDING_UP,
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

    let show_closed: bool = active_id() == CLOSED_REVENUE_ID;
    let show_win_rate: bool = active_id() == WIN_RATE_ID;
    let show_pipeline: bool = active_id() == OPEN_PIPELINE_ID;
    let show_avg_deal: bool = active_id() == AVG_DEAL_SIZE_ID;

    let labels: Vec<String> = MONTHS.iter().map(|month| month.to_string()).collect();
    let full_labels: Vec<String> = MONTHS_FULL.iter().map(|month| month.to_string()).collect();
    let colors = [
        "var(--chart-blue)",
        "var(--chart-purple)",
        "var(--chart-orange)",
        "var(--chart-teal)",
        "var(--chart-navy)",
    ];
    let products = group_items(&model, "products");
    let product_series: Vec<ChartSeries> = products
        .iter()
        .enumerate()
        .map(|(index, item)| {
            ChartSeries::new(
                &item.name,
                colors[index % colors.len()],
                if item.points.is_empty() {
                    vec![0.0; 12]
                } else {
                    item.points.clone()
                },
            )
        })
        .collect();
    let totals = series_points(&model, "closed");
    let closed_trend: Vec<ChartSeries> = vec![ChartSeries::new(
        "Closed Revenue",
        "var(--chart-navy)",
        totals.clone(),
    )];
    let money_axis: Callback<f64, String> = Callback::new(|value| format_compact_currency(value));
    let money_tip: Callback<f64, String> = Callback::new(|value| format_currency(value));
    let last_total = totals.last().copied().unwrap_or(0.0);
    let prev_total = if totals.len() >= 2 {
        totals[totals.len() - 2]
    } else {
        0.0
    };
    let closed_change_pct = if prev_total > 0.0 {
        (last_total / prev_total - 1.0) * 100.0
    } else {
        0.0
    };
    let closed_footer = if closed_change_pct >= 0.0 {
        format!("Trending up by {closed_change_pct:.1}% this month")
    } else {
        format!("Trending down by {:.1}% this month", -closed_change_pct)
    };
    let closed_footer_icon: &'static str = if closed_change_pct >= 0.0 {
        icons::TRENDING_UP
    } else {
        icons::TRENDING_DOWN
    };
    let top_product = products.iter().max_by(|left, right| {
        let left_last = left.points.last().copied().unwrap_or(left.value);
        let right_last = right.points.last().copied().unwrap_or(right.value);
        left_last
            .partial_cmp(&right_last)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let product_footer = match top_product {
        Some(item) if last_total > 0.0 => {
            let share = item.points.last().copied().unwrap_or(item.value);
            format!(
                "{} leads with {:.0}% of this month's closed revenue",
                item.name,
                share / last_total * 100.0
            )
        }
        _ => String::new(),
    };
    let deals: Vec<Transaction> = model
        .activity
        .iter()
        .map(|row| Transaction {
            client: row.client.clone(),
            service: row.service.clone(),
            department: row.method.clone(),
            department_color: "var(--chart-blue)".into(),
            amount: row.amount,
            date: row.date.clone(),
            status: match row.status.as_str() {
                "refunded" => TxStatus::Refunded,
                "pending" => TxStatus::Pending,
                _ => TxStatus::Paid,
            },
        })
        .collect();
    let closers: Vec<AgentRevenue> = model
        .people
        .iter()
        .filter(|person| person.role == "closer")
        .map(|person| AgentRevenue {
            name: person.name.clone(),
            department: person.label.clone(),
            department_color: "var(--chart-blue)".into(),
            revenue: person.amount,
        })
        .collect();
    let win_points = series_points(&model, "win-rate");
    let win_series: Vec<ChartSeries> = vec![ChartSeries::new(
        "Win Rate",
        "var(--chart-teal)",
        win_points.clone(),
    )];
    let pct_axis: Callback<f64, String> = Callback::new(|value| format!("{value:.0}%"));
    let pct_tip: Callback<f64, String> = Callback::new(|value| format!("{value:.1}%"));
    let win_dec = win_points.last().copied().unwrap_or(0.0);
    let win_nov = if win_points.len() >= 2 {
        win_points[win_points.len() - 2]
    } else {
        0.0
    };
    let win_delta = win_dec - win_nov;
    let win_footer = if win_delta >= 0.0 {
        format!("Up by {win_delta:.1} points vs last month")
    } else {
        format!("Down by {:.1} points vs last month", -win_delta)
    };
    let win_footer_icon: &'static str = if win_delta >= 0.0 {
        icons::TRENDING_UP
    } else {
        icons::TRENDING_DOWN
    };
    let funnel_order = ["new", "contacted", "qualified", "converted", "lost"];
    let funnel_colors = [
        "var(--chart-purple)",
        "var(--chart-blue)",
        "var(--chart-orange)",
        "var(--chart-teal)",
        "var(--chart-navy)",
    ];
    let funnel_rows = group_items(&model, "funnel");
    let funnel_stages: Vec<FunnelStage> = funnel_order
        .iter()
        .enumerate()
        .map(|(index, status)| {
            let value = funnel_rows
                .iter()
                .find(|item| item.name == *status)
                .map(|item| item.value)
                .unwrap_or(0.0);
            FunnelStage::new(status, status, value, funnel_colors[index])
        })
        .collect();
    let funnel_new = funnel_stages
        .first()
        .map(|stage| stage.value)
        .unwrap_or(0.0);
    let funnel_won = funnel_stages
        .iter()
        .rev()
        .find(|stage| stage.name == "converted")
        .map(|stage| stage.value)
        .unwrap_or(0.0);
    let funnel_footer = if funnel_new > 0.0 {
        format!(
            "{:.0}% of opportunities closed won",
            funnel_won / funnel_new * 100.0
        )
    } else {
        String::new()
    };
    let funnel_footer_note = format!(
        "Percents of {} opportunities",
        format_compact_number(funnel_new)
    );
    let opportunities: Vec<Lead> = model
        .leads
        .iter()
        .map(|lead| Lead {
            name: lead.name.clone(),
            interest: lead.interest.clone(),
            source: lead.source.clone(),
            source_color: "var(--chart-blue)".into(),
            assigned_to: lead.owner.clone(),
            received: lead.received.clone(),
            status: match lead.status.as_str() {
                "contacted" => LeadStatus::Contacted,
                "qualified" | "converted" => LeadStatus::Qualified,
                "lost" => LeadStatus::Lost,
                _ => LeadStatus::New,
            },
        })
        .collect();
    let wins_by_agent: Vec<AgentConversions> = model
        .people
        .iter()
        .filter(|person| person.role == "converter")
        .map(|person| AgentConversions {
            name: person.name.clone(),
            department: person.label.clone(),
            department_color: "var(--chart-teal)".into(),
            converted_count: person.count.max(0) as u32,
        })
        .collect();
    let pipeline_rows = group_items(&model, "pipeline-stages");
    let pipeline_total: f64 = pipeline_rows.iter().map(|item| item.value).sum();
    let pipeline_segments: Vec<RadialSegment> = pipeline_rows
        .iter()
        .enumerate()
        .map(|(index, item)| {
            RadialSegment::new(&item.name, item.value, colors[index % colors.len()])
        })
        .collect();
    let top_pipeline = pipeline_rows.iter().max_by(|left, right| {
        left.value
            .partial_cmp(&right.value)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let pipeline_radial_footer = match top_pipeline {
        Some(item) if pipeline_total > 0.0 => format!(
            "{} holds {:.0}% of open pipeline",
            item.name,
            item.value / pipeline_total * 100.0
        ),
        _ => String::new(),
    };
    let pipeline_radial_note = format!("Percents of {}", format_compact_currency(pipeline_total));
    let pipeline_points = series_points(&model, "pipeline");
    let pipeline_trend: Vec<ChartSeries> = vec![ChartSeries::new(
        "Open Pipeline",
        "var(--chart-orange)",
        pipeline_points.clone(),
    )];
    let pipeline_vs_closed: Vec<ChartSeries> = vec![
        ChartSeries::new("Pipeline", "var(--chart-orange)", pipeline_points.clone()),
        ChartSeries::new("Closed", "var(--chart-blue)", totals.clone()),
    ];
    let pipe_dec = pipeline_points.last().copied().unwrap_or(0.0);
    let pipe_nov = if pipeline_points.len() >= 2 {
        pipeline_points[pipeline_points.len() - 2]
    } else {
        0.0
    };
    let pipe_change_pct = if pipe_nov > 0.0 {
        (pipe_dec / pipe_nov - 1.0) * 100.0
    } else {
        0.0
    };
    let pipeline_trend_footer = if pipe_change_pct >= 0.0 {
        format!("Trending up by {pipe_change_pct:.1}% this month")
    } else {
        format!("Trending down by {:.1}% this month", -pipe_change_pct)
    };
    let pipeline_trend_icon: &'static str = if pipe_change_pct >= 0.0 {
        icons::TRENDING_UP
    } else {
        icons::TRENDING_DOWN
    };
    let closed_dec = totals.last().copied().unwrap_or(0.0);
    let pipeline_bar_footer = format!(
        "{} open vs {} closed this month",
        format_compact_currency(pipe_dec),
        format_compact_currency(closed_dec)
    );
    let pipe_products = group_items(&model, "pipeline-products");
    let product_labels: Vec<String> = if pipe_products.is_empty() {
        products.iter().map(|item| item.name.clone()).collect()
    } else {
        pipe_products.iter().map(|item| item.name.clone()).collect()
    };
    let pipeline_by_product: Vec<ChartSeries> = vec![ChartSeries::new(
        "Open Pipeline",
        "var(--chart-orange)",
        pipe_products.iter().map(|item| item.value).collect(),
    )];
    let pipeline_product_total: f64 = pipe_products.iter().map(|item| item.value).sum();
    let pipeline_product_footer = pipe_products
        .iter()
        .max_by(|left, right| {
            left.value
                .partial_cmp(&right.value)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|item| {
            if pipeline_product_total > 0.0 {
                format!(
                    "{} holds {:.0}% of open pipeline",
                    item.name,
                    item.value / pipeline_product_total * 100.0
                )
            } else {
                String::new()
            }
        })
        .unwrap_or_default();
    let avg_products = group_items(&model, "avg-products");
    let avg_labels: Vec<String> = avg_products.iter().map(|item| item.name.clone()).collect();
    let avg_by_product: Vec<ChartSeries> = vec![ChartSeries::new(
        "Avg Deal Size",
        "var(--chart-purple)",
        avg_products.iter().map(|item| item.value).collect(),
    )];
    let avg_points = series_points(&model, "avg-deal");
    let avg_trend: Vec<ChartSeries> = vec![ChartSeries::new(
        "Avg Deal Size",
        "var(--chart-purple)",
        avg_points.clone(),
    )];
    let avg_dec = avg_points.last().copied().unwrap_or(0.0);
    let avg_nov = if avg_points.len() >= 2 {
        avg_points[avg_points.len() - 2]
    } else {
        0.0
    };
    let avg_change_pct = if avg_nov > 0.0 {
        (avg_dec / avg_nov - 1.0) * 100.0
    } else {
        0.0
    };
    let avg_trend_footer = if avg_change_pct >= 0.0 {
        format!("Trending up by {avg_change_pct:.1}% this month")
    } else {
        format!("Trending down by {:.1}% this month", -avg_change_pct)
    };
    let avg_trend_icon: &'static str = if avg_change_pct >= 0.0 {
        icons::TRENDING_UP
    } else {
        icons::TRENDING_DOWN
    };
    let avg_product_footer = avg_products
        .iter()
        .max_by(|left, right| {
            left.value
                .partial_cmp(&right.value)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|item| {
            format!(
                "{} has the highest average at {}",
                item.name,
                format_currency(item.value)
            )
        })
        .unwrap_or_default();
    if avg_labels.len() > product_labels.len() {
        // Avg deal bars use their own labels when the product mix differs.
    }
    let product_labels = if avg_products.len() > pipe_products.len() && pipe_products.is_empty() {
        avg_labels.clone()
    } else if pipe_products.is_empty() {
        avg_labels
    } else {
        product_labels
    };
    let manager = use_access().sales_manager;
    let work = DepartmentWork::from_dashboard(
        "Team rankings",
        &model,
        &[
            ("Leads", Route::SalesLeads {}),
            ("Pipeline", Route::SalesPipeline {}),
            ("Clients", Route::SalesClients {}),
            ("Proposals", Route::SalesProposals {}),
            ("Appointments", Route::SalesAppointments {}),
            ("Follow-ups", Route::SalesFollowUps {}),
            ("Lookups", Route::SalesLookups {}),
            ("Approvals", Route::SalesApprovals {}),
            ("Rankings", Route::SalesRankings {}),
        ],
        &["Approvals", "Rankings"],
        manager,
    );

    rsx! {
        section { class: "page page--sales sales-page",
            div { class: "page-header",
                h1 { class: "page-title", "Sales" }
                p { class: "page-sub", "Closed revenue, win rate, and pipeline for the sales team." }
            }
            if is_case_officer {
                crate::views::staff::dashboards::sales::schedule_calendar::CaseOfficerScheduleCalendar {}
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
                "aria-label": "Sales stat cards",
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

            if show_closed {
                div { class: "chart-grid",
                    LineChart {
                        title: "Closed Revenue by Product",
                        description: "Monthly closed revenue per product line, January - December 2026",
                        tag: "Placeholder data",
                        labels: labels.clone(),
                        full_labels: full_labels.clone(),
                        series: product_series,
                        format_value: money_axis,
                        format_tooltip: money_tip,
                        footer: product_footer,
                        footer_note: "Sales closed deals only",
                        footer_icon: icons::TRENDING_UP,
                    }
                    LineChart {
                        title: "Closed Revenue Trend",
                        description: "Monthly closed revenue total, January - December 2026",
                        tag: "Placeholder data",
                        labels: labels.clone(),
                        full_labels: full_labels.clone(),
                        series: closed_trend,
                        format_value: money_axis,
                        format_tooltip: money_tip,
                        footer: closed_footer,
                        footer_note: "Sum of all product lines",
                        footer_icon: closed_footer_icon,
                    }
                }
                div { class: "detail-grid",
                    RecentTransactions {
                        title: "Recent Closed Deals",
                        description: "Latest won and pending sales deals, December 2026",
                        tag: "Sample data",
                        transactions: deals.clone(),
                        on_view_all: move |_: ()| {},
                    }
                    TopAgents {
                        title: "Top Closers",
                        description: "Closed revenue by sales agent, December 2026",
                        tag: "Sample data",
                        agents: closers.clone(),
                    }
                }
            }

            if show_win_rate {
                div { class: "chart-grid",
                    AreaChart {
                        title: "Win Rate Trend",
                        description: "Monthly opportunity win rate, January - December 2026",
                        tag: "Placeholder data",
                        labels: labels.clone(),
                        full_labels: full_labels.clone(),
                        series: win_series,
                        format_value: pct_axis,
                        format_tooltip: pct_tip,
                        footer: win_footer,
                        footer_note: "Won ÷ opportunities created",
                        footer_icon: win_footer_icon,
                    }
                    FunnelChart {
                        title: "Stage Drop-off",
                        description: "December 2026 opportunities by furthest stage reached",
                        tag: "Placeholder data",
                        stages: funnel_stages,
                        footer: funnel_footer,
                        footer_note: funnel_footer_note,
                        footer_icon: icons::BADGE_CHECK,
                    }
                }
                div { class: "detail-grid",
                    RecentLeads {
                        title: "Recent Opportunities",
                        description: "Latest sales opportunities, December 2026",
                        tag: "Sample data",
                        leads: opportunities.clone(),
                        on_view_all: move |_: ()| {},
                    }
                    LeadConversions {
                        title: "Wins by Agent",
                        description: "Opportunities won in December 2026",
                        tag: "Sample data",
                        agents: wins_by_agent,
                    }
                }
            }

            if show_pipeline {
                div { class: "chart-grid",
                    AreaChart {
                        title: "Open Pipeline Trend",
                        description: "Monthly open pipeline dollars, January - December 2026",
                        tag: "Placeholder data",
                        labels: labels.clone(),
                        full_labels: full_labels.clone(),
                        series: pipeline_trend,
                        format_value: money_axis,
                        format_tooltip: money_tip,
                        footer: pipeline_trend_footer,
                        footer_note: "Sum of open opportunities across stages",
                        footer_icon: pipeline_trend_icon,
                    }
                    BarChart {
                        title: "Pipeline vs Closed",
                        description: "Open pipeline against closed revenue, January - December 2026",
                        tag: "Placeholder data",
                        labels: labels.clone(),
                        full_labels: full_labels.clone(),
                        series: pipeline_vs_closed,
                        format_value: money_axis,
                        format_tooltip: money_tip,
                        footer: pipeline_bar_footer,
                        footer_note: "Closed matches Closed Revenue",
                        footer_icon: pipeline_trend_icon,
                    }
                }
                div { class: "chart-grid",
                    RadialChart {
                        title: "Pipeline by Stage",
                        description: "Open deal value by sales stage right now",
                        tag: "Placeholder data",
                        segments: pipeline_segments,
                        center_label: "Open",
                        footer: pipeline_radial_footer,
                        footer_note: pipeline_radial_note,
                        footer_icon: icons::BRIEFCASE,
                    }
                    BarChart {
                        title: "Open Pipeline by Product",
                        description: "Open deal value by product line right now",
                        tag: "Placeholder data",
                        labels: product_labels.clone(),
                        full_labels: product_labels.clone(),
                        series: pipeline_by_product,
                        format_value: money_axis,
                        format_tooltip: money_tip,
                        footer: pipeline_product_footer,
                        footer_note: "Sums to December open pipeline",
                        footer_icon: icons::BRIEFCASE,
                    }
                }
                div { class: "detail-grid",
                    RecentLeads {
                        title: "Open Opportunities",
                        description: "Active pipeline opportunities, December 2026",
                        tag: "Sample data",
                        leads: opportunities,
                        on_view_all: move |_: ()| {},
                    }
                    TopAgents {
                        title: "Pipeline Owners",
                        description: "Agents with the most closed revenue this month",
                        tag: "Sample data",
                        agents: closers.clone(),
                    }
                }
            }

            if show_avg_deal {
                div { class: "chart-grid",
                    BarChart {
                        title: "Avg Deal Size by Product",
                        description: "Average closed deal value per product line, December 2026",
                        tag: "Placeholder data",
                        labels: product_labels.clone(),
                        full_labels: product_labels,
                        series: avg_by_product,
                        format_value: money_axis,
                        format_tooltip: money_tip,
                        footer: avg_product_footer,
                        footer_note: "Based on December closed deals",
                        footer_icon: icons::TRENDING_UP,
                    }
                    AreaChart {
                        title: "Avg Deal Size Trend",
                        description: "Monthly average closed deal size, January - December 2026",
                        tag: "Placeholder data",
                        labels,
                        full_labels,
                        series: avg_trend,
                        format_value: money_axis,
                        format_tooltip: money_tip,
                        footer: avg_trend_footer,
                        footer_note: "Closed revenue ÷ deals won",
                        footer_icon: avg_trend_icon,
                    }
                }
                div { class: "detail-grid",
                    RecentTransactions {
                        title: "Recent Closed Deals",
                        description: "Deal sizes from the latest closes, December 2026",
                        tag: "Sample data",
                        transactions: deals,
                        on_view_all: move |_: ()| {},
                    }
                    TopAgents {
                        title: "Top Closers",
                        description: "Closed revenue by sales agent, December 2026",
                        tag: "Sample data",
                        agents: closers,
                    }
                }
            }
            DepartmentPortal { work }
        }
    }
}
