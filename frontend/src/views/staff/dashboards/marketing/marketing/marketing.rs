use dioxus::html::input_data::MouseButton;
use dioxus::prelude::*;

use crate::state::use_workspace;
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
use crate::components::stat_card::{is_deck_layout, StatAccent, StatCard, DECK_VISIBLE};
use crate::components::top_agents::{AgentRevenue, TopAgents};

/// localStorage key holding the card order as ids joined by commas.
const ORDER_KEY: &str = "wise.marketing.statOrder";
/// localStorage key holding the id of the active card.
const ACTIVE_KEY: &str = "wise.marketing.activeStat";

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

// PLACEHOLDER DATA: marketing-only KPIs — acquisition, not Sales revenue or Overview leads.
const STATS: &[StatDef] = &[
    StatDef {
        id: "leads-generated",
        title: "Leads Generated",
        value: "248",
        change: "+21.6% from last month",
        icon: icons::USERS,
        accent: StatAccent::Purple,
        data: &[
            134.0, 141.0, 150.0, 157.0, 167.0, 174.0, 184.0, 191.0, 202.0, 214.0, 204.0, 248.0,
        ],
    },
    StatDef {
        id: "cost-per-lead",
        title: "Cost per Lead",
        value: "$42",
        change: "-6.9% from last month",
        icon: icons::CHART_COLUMN,
        accent: StatAccent::Orange,
        data: &[
            41.79, 41.84, 42.0, 42.68, 42.51, 43.10, 43.48, 43.98, 44.06, 43.46, 45.10, 42.0,
        ],
    },
    StatDef {
        id: "qualified-rate",
        title: "Qualified Rate",
        value: "36.7%",
        change: "+3.1% from last month",
        icon: icons::BADGE_CHECK,
        accent: StatAccent::Teal,
        data: &[
            28.4, 29.0, 29.8, 30.4, 31.2, 31.6, 32.4, 33.0, 33.6, 34.4, 33.6, 36.7,
        ],
    },
    StatDef {
        id: "campaign-spend",
        title: "Campaign Spend",
        value: "$10,416",
        change: "+13.2% from last month",
        icon: icons::MEGAPHONE,
        accent: StatAccent::Blue,
        data: &[
            5.6, 5.9, 6.3, 6.7, 7.1, 7.5, 8.0, 8.4, 8.9, 9.3, 9.2, 10.416,
        ],
    },
];

const LEADS_GENERATED_ID: &str = "leads-generated";
const COST_PER_LEAD_ID: &str = "cost-per-lead";
const QUALIFIED_RATE_ID: &str = "qualified-rate";
const CAMPAIGN_SPEND_ID: &str = "campaign-spend";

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

/// Where marketing leads come from (not sales product lines).
struct Channel {
    name: &'static str,
    color: &'static str,
    /// Inbound leads per month, January–December 2026.
    leads: [f64; 12],
}

const CHANNELS: [Channel; 4] = [
    Channel {
        name: "Organic Search",
        color: "var(--chart-blue)",
        leads: [
            48.0, 51.0, 54.0, 56.0, 60.0, 62.0, 66.0, 68.0, 72.0, 76.0, 72.0, 86.0,
        ],
    },
    Channel {
        name: "Paid Search",
        color: "var(--chart-purple)",
        leads: [
            40.0, 42.0, 45.0, 47.0, 50.0, 52.0, 55.0, 57.0, 60.0, 64.0, 62.0, 74.0,
        ],
    },
    Channel {
        name: "Social",
        color: "var(--chart-orange)",
        leads: [
            28.0, 29.0, 31.0, 33.0, 35.0, 37.0, 39.0, 41.0, 43.0, 45.0, 44.0, 52.0,
        ],
    },
    Channel {
        name: "Referral",
        color: "var(--chart-teal)",
        leads: [
            18.0, 19.0, 20.0, 21.0, 22.0, 23.0, 24.0, 25.0, 27.0, 29.0, 26.0, 36.0,
        ],
    },
];

/// Ad and content spend per month, dollars. December is $10,416.
const SPEND_MONTHLY: [f64; 12] = [
    5600.0, 5900.0, 6300.0, 6700.0, 7100.0, 7500.0, 8000.0, 8400.0, 8900.0, 9300.0, 9200.0, 10416.0,
];

/// December spend by channel. Sums to SPEND_MONTHLY[11].
const SPEND_BY_CHANNEL: [f64; 4] = [1548.0, 5768.0, 2392.0, 708.0];

/// Share of leads handed to sales, January–December 2026.
const QUALIFIED_RATE_MONTHLY: [f64; 12] = [
    28.4, 29.0, 29.8, 30.4, 31.2, 31.6, 32.4, 33.0, 33.6, 34.4, 33.6, 36.7,
];

struct FunnelStep {
    name: &'static str,
    step: &'static str,
    count: f64,
    color: &'static str,
}

/// December acquisition funnel. Leads match the Leads Generated total (248).
/// Handed to sales is 91, which is the 36.7% qualified rate.
const FUNNEL_STEPS: [FunnelStep; 4] = [
    FunnelStep {
        name: "Visits",
        step: "",
        count: 1860.0,
        color: "#4338ca",
    },
    FunnelStep {
        name: "Leads",
        step: "enquired",
        count: 248.0,
        color: "#4f46e5",
    },
    FunnelStep {
        name: "Qualified",
        step: "qualified",
        count: 128.0,
        color: "#6366f1",
    },
    FunnelStep {
        name: "Handed to Sales",
        step: "handed off",
        count: 91.0,
        color: "#818cf8",
    },
];

struct SampleLead {
    name: &'static str,
    interest: &'static str,
    channel: usize,
    owner: &'static str,
    received: &'static str,
    status: LeadStatus,
}

const INBOUND_LEADS: [SampleLead; 10] = [
    SampleLead {
        name: "Lina Costa",
        interest: "Student Package",
        channel: 0,
        owner: "Amira Shah",
        received: "2026-12-11",
        status: LeadStatus::New,
    },
    SampleLead {
        name: "Omar Haddad",
        interest: "Work Permit",
        channel: 1,
        owner: "Leo Park",
        received: "2026-12-11",
        status: LeadStatus::Contacted,
    },
    SampleLead {
        name: "Nina Petrov",
        interest: "Family Visa",
        channel: 2,
        owner: "Nora Blake",
        received: "2026-12-10",
        status: LeadStatus::Qualified,
    },
    SampleLead {
        name: "BrightPath Ltd.",
        interest: "Corporate Retainer",
        channel: 3,
        owner: "Hugo Martins",
        received: "2026-12-10",
        status: LeadStatus::Qualified,
    },
    SampleLead {
        name: "Yuki Sato",
        interest: "Graduate Stream",
        channel: 0,
        owner: "Priya Nair",
        received: "2026-12-09",
        status: LeadStatus::New,
    },
    SampleLead {
        name: "Sophie Dubois",
        interest: "Masters Package",
        channel: 1,
        owner: "Sam Okonkwo",
        received: "2026-12-09",
        status: LeadStatus::Contacted,
    },
    SampleLead {
        name: "Luis Fernandez",
        interest: "Parent Visa",
        channel: 2,
        owner: "Elise Moreau",
        received: "2026-12-08",
        status: LeadStatus::Lost,
    },
    SampleLead {
        name: "TechNova Inc.",
        interest: "Annual Retainer",
        channel: 3,
        owner: "Kenji Sato",
        received: "2026-12-07",
        status: LeadStatus::Qualified,
    },
    SampleLead {
        name: "Helena Vargas",
        interest: "Skilled Worker Permit",
        channel: 1,
        owner: "Chris Adel",
        received: "2026-12-06",
        status: LeadStatus::Contacted,
    },
    SampleLead {
        name: "Ravi Kapoor",
        interest: "ICT Transfer",
        channel: 0,
        owner: "Dana Vogel",
        received: "2026-12-05",
        status: LeadStatus::New,
    },
];

const QUALIFIED_LEADS: [SampleLead; 10] = [
    SampleLead {
        name: "Aisha Rahman",
        interest: "Graduate Visa",
        channel: 0,
        owner: "Amira Shah",
        received: "2026-12-11",
        status: LeadStatus::Qualified,
    },
    SampleLead {
        name: "Horizon Logistics",
        interest: "Work Permits",
        channel: 1,
        owner: "Leo Park",
        received: "2026-12-11",
        status: LeadStatus::Qualified,
    },
    SampleLead {
        name: "Hana Kim",
        interest: "Student Package",
        channel: 2,
        owner: "Nora Blake",
        received: "2026-12-10",
        status: LeadStatus::Qualified,
    },
    SampleLead {
        name: "Northwind Foods",
        interest: "Corporate Retainer",
        channel: 3,
        owner: "Hugo Martins",
        received: "2026-12-10",
        status: LeadStatus::Qualified,
    },
    SampleLead {
        name: "Claire Moreau",
        interest: "MBA Pathway",
        channel: 0,
        owner: "Priya Nair",
        received: "2026-12-09",
        status: LeadStatus::Qualified,
    },
    SampleLead {
        name: "Mateo Alvarez",
        interest: "Work Permit Extension",
        channel: 1,
        owner: "Sam Okonkwo",
        received: "2026-12-09",
        status: LeadStatus::Qualified,
    },
    SampleLead {
        name: "Pietro Bianchi",
        interest: "Family Reunification",
        channel: 2,
        owner: "Elise Moreau",
        received: "2026-12-08",
        status: LeadStatus::Qualified,
    },
    SampleLead {
        name: "Atlas Remit Co.",
        interest: "Annual Retainer",
        channel: 3,
        owner: "Kenji Sato",
        received: "2026-12-07",
        status: LeadStatus::Qualified,
    },
    SampleLead {
        name: "Viktor Holm",
        interest: "ICT Transfer",
        channel: 1,
        owner: "Chris Adel",
        received: "2026-12-06",
        status: LeadStatus::Qualified,
    },
    SampleLead {
        name: "Leila Mansour",
        interest: "Parent Visa",
        channel: 0,
        owner: "Dana Vogel",
        received: "2026-12-05",
        status: LeadStatus::Qualified,
    },
];

struct SampleMarketer {
    name: &'static str,
    channel: usize,
    leads: u32,
    qualified: u32,
}

/// December lead and handoff counts. `leads` sums to 248, `qualified` to 91.
const MARKETERS: [SampleMarketer; 10] = [
    SampleMarketer {
        name: "Amira Shah",
        channel: 0,
        leads: 42,
        qualified: 16,
    },
    SampleMarketer {
        name: "Leo Park",
        channel: 1,
        leads: 40,
        qualified: 14,
    },
    SampleMarketer {
        name: "Nora Blake",
        channel: 2,
        leads: 32,
        qualified: 10,
    },
    SampleMarketer {
        name: "Hugo Martins",
        channel: 3,
        leads: 22,
        qualified: 9,
    },
    SampleMarketer {
        name: "Priya Nair",
        channel: 0,
        leads: 30,
        qualified: 11,
    },
    SampleMarketer {
        name: "Sam Okonkwo",
        channel: 1,
        leads: 26,
        qualified: 9,
    },
    SampleMarketer {
        name: "Elise Moreau",
        channel: 2,
        leads: 20,
        qualified: 7,
    },
    SampleMarketer {
        name: "Kenji Sato",
        channel: 3,
        leads: 14,
        qualified: 6,
    },
    SampleMarketer {
        name: "Dana Vogel",
        channel: 0,
        leads: 14,
        qualified: 5,
    },
    SampleMarketer {
        name: "Chris Adel",
        channel: 1,
        leads: 8,
        qualified: 4,
    },
];

struct SampleCampaign {
    name: &'static str,
    channel: usize,
    spend: f64,
}

/// December campaigns. Spend sums to SPEND_MONTHLY[11] and to each channel total.
const CAMPAIGNS: [SampleCampaign; 8] = [
    SampleCampaign {
        name: "Study Abroad Search",
        channel: 1,
        spend: 2480.0,
    },
    SampleCampaign {
        name: "Work Permit Search",
        channel: 1,
        spend: 1890.0,
    },
    SampleCampaign {
        name: "Graduate Pathway Ads",
        channel: 1,
        spend: 1398.0,
    },
    SampleCampaign {
        name: "Family Visa Reels",
        channel: 2,
        spend: 1320.0,
    },
    SampleCampaign {
        name: "Student Stories",
        channel: 2,
        spend: 1072.0,
    },
    SampleCampaign {
        name: "Partner Referrals",
        channel: 3,
        spend: 708.0,
    },
    SampleCampaign {
        name: "SEO Study Guides",
        channel: 0,
        spend: 920.0,
    },
    SampleCampaign {
        name: "Visa Update Blog",
        channel: 0,
        spend: 628.0,
    },
];

fn monthly_lead_totals() -> Vec<f64> {
    (0..12)
        .map(|month: usize| -> f64 {
            CHANNELS
                .iter()
                .map(|channel: &Channel| -> f64 { channel.leads[month] })
                .sum()
        })
        .collect()
}

fn monthly_cost_per_lead(leads: &[f64]) -> Vec<f64> {
    leads
        .iter()
        .enumerate()
        .map(|(month, count): (usize, &f64)| -> f64 {
            if *count > 0.0 {
                SPEND_MONTHLY[month] / count
            } else {
                0.0
            }
        })
        .collect()
}

fn leads_from(rows: &[SampleLead]) -> Vec<Lead> {
    rows.iter()
        .map(|row: &SampleLead| -> Lead {
            let channel: &Channel = &CHANNELS[row.channel];
            Lead {
                name: row.name.to_string(),
                interest: row.interest.to_string(),
                source: channel.name.to_string(),
                source_color: channel.color.to_string(),
                assigned_to: row.owner.to_string(),
                received: row.received.to_string(),
                status: row.status,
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

/// Prefer Qualified Rate on first visit so Marketing does not open on a lead-count twin of Overview.
fn initial_active() -> &'static str {
    read_stored(ACTIVE_KEY)
        .and_then(|id: String| -> Option<&'static StatDef> { stat_by_id(id.trim()) })
        .map(|stat: &StatDef| -> &'static str { stat.id })
        .unwrap_or(QUALIFIED_RATE_ID)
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

/// Marketing department dashboard: leads, cost per lead, qualification, and spend.
#[component]
pub fn MarketingDashboard() -> Element {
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

    let cards: Vec<&'static StatDef> = order
        .read()
        .iter()
        .filter_map(|id: &&'static str| -> Option<&'static StatDef> { stat_by_id(id) })
        .collect();

    let count: usize = cards.len();
    let active_index: usize = cards
        .iter()
        .position(|stat: &&'static StatDef| -> bool { stat.id == active_id() })
        .unwrap_or(0);
    let deck: Vec<(&'static StatDef, usize, bool)> = cards
        .iter()
        .enumerate()
        .map(
            |(index, stat): (usize, &&'static StatDef)| -> (&'static StatDef, usize, bool) {
                let pos: usize = deck_position(index, active_index, count);
                (*stat, pos, count > DECK_VISIBLE && pos == count - 1)
            },
        )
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

    let show_leads: bool = active_id() == LEADS_GENERATED_ID;
    let show_cpl: bool = active_id() == COST_PER_LEAD_ID;
    let show_qualified: bool = active_id() == QUALIFIED_RATE_ID;
    let show_spend: bool = active_id() == CAMPAIGN_SPEND_ID;

    let labels: Vec<String> = MONTHS
        .iter()
        .map(|month: &&str| -> String { month.to_string() })
        .collect();
    let full_labels: Vec<String> = MONTHS_FULL
        .iter()
        .map(|month: &&str| -> String { month.to_string() })
        .collect();
    let channel_labels: Vec<String> = CHANNELS
        .iter()
        .map(|channel: &Channel| -> String { channel.name.to_string() })
        .collect();
    let lead_totals: Vec<f64> = monthly_lead_totals();
    let channel_series: Vec<ChartSeries> = CHANNELS
        .iter()
        .map(|channel: &Channel| -> ChartSeries {
            ChartSeries::new(channel.name, channel.color, channel.leads.to_vec())
        })
        .collect();
    let lead_trend: Vec<ChartSeries> = vec![ChartSeries::new(
        "Leads Generated",
        "var(--chart-purple)",
        lead_totals.clone(),
    )];
    let count_axis: Callback<f64, String> =
        Callback::new(|value: f64| -> String { format_compact_number(value) });
    let count_tip: Callback<f64, String> =
        Callback::new(|value: f64| -> String { format!("{value:.0}") });
    let money_axis: Callback<f64, String> =
        Callback::new(|value: f64| -> String { format_compact_currency(value) });
    let money_tip: Callback<f64, String> =
        Callback::new(|value: f64| -> String { format_currency(value) });
    let pct_axis: Callback<f64, String> =
        Callback::new(|value: f64| -> String { format!("{value:.0}%") });
    let pct_tip: Callback<f64, String> =
        Callback::new(|value: f64| -> String { format!("{value:.1}%") });

    let last_leads: f64 = lead_totals.last().copied().unwrap_or(0.0);
    let prev_leads: f64 = if lead_totals.len() >= 2 {
        lead_totals[lead_totals.len() - 2]
    } else {
        0.0
    };
    let leads_change_pct: f64 = if prev_leads > 0.0 {
        (last_leads / prev_leads - 1.0) * 100.0
    } else {
        0.0
    };
    let (leads_footer, leads_footer_icon) = trend_footer(leads_change_pct);
    let top_channel: Option<&Channel> = CHANNELS.iter().max_by(|a: &&Channel, b: &&Channel| {
        a.leads[11]
            .partial_cmp(&b.leads[11])
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let channel_footer: String = match top_channel {
        Some(channel) if last_leads > 0.0 => format!(
            "{} leads with {:.0}% of December leads",
            channel.name,
            channel.leads[11] / last_leads * 100.0
        ),
        _ => String::new(),
    };

    let cpl_series_data: Vec<f64> = monthly_cost_per_lead(&lead_totals);
    let cpl_trend: Vec<ChartSeries> = vec![ChartSeries::new(
        "Cost per Lead",
        "var(--chart-orange)",
        cpl_series_data.clone(),
    )];
    let cpl_dec: f64 = cpl_series_data.last().copied().unwrap_or(0.0);
    let cpl_nov: f64 = if cpl_series_data.len() >= 2 {
        cpl_series_data[cpl_series_data.len() - 2]
    } else {
        0.0
    };
    let cpl_change_pct: f64 = if cpl_nov > 0.0 {
        (cpl_dec / cpl_nov - 1.0) * 100.0
    } else {
        0.0
    };
    let (cpl_footer, cpl_footer_icon) = trend_footer(cpl_change_pct);
    let cpl_by_channel: Vec<f64> = CHANNELS
        .iter()
        .enumerate()
        .map(|(index, channel): (usize, &Channel)| -> f64 {
            let leads: f64 = channel.leads[11];
            if leads > 0.0 {
                SPEND_BY_CHANNEL[index] / leads
            } else {
                0.0
            }
        })
        .collect();
    let cpl_channel_series: Vec<ChartSeries> = vec![ChartSeries::new(
        "Cost per Lead",
        "var(--chart-orange)",
        cpl_by_channel.clone(),
    )];
    let top_cpl_index: usize = cpl_by_channel
        .iter()
        .enumerate()
        .max_by(|(_, a): &(usize, &f64), (_, b): &(usize, &f64)| {
            a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|(index, _): (usize, &f64)| -> usize { index })
        .unwrap_or(0);
    let cpl_channel_footer: String = format!(
        "{} has the highest cost at {}",
        CHANNELS[top_cpl_index].name,
        format_currency(cpl_by_channel[top_cpl_index])
    );

    let qualified_series: Vec<ChartSeries> = vec![ChartSeries::new(
        "Qualified Rate",
        "var(--chart-teal)",
        QUALIFIED_RATE_MONTHLY.to_vec(),
    )];
    let qualified_dec: f64 = QUALIFIED_RATE_MONTHLY[11];
    let qualified_nov: f64 = QUALIFIED_RATE_MONTHLY[10];
    let qualified_delta: f64 = qualified_dec - qualified_nov;
    let qualified_footer: String = if qualified_delta >= 0.0 {
        format!("Up by {qualified_delta:.1} points vs November")
    } else {
        format!("Down by {:.1} points vs November", -qualified_delta)
    };
    let qualified_footer_icon: &'static str = if qualified_delta >= 0.0 {
        icons::TRENDING_UP
    } else {
        icons::TRENDING_DOWN
    };
    let funnel_stages: Vec<FunnelStage> = FUNNEL_STEPS
        .iter()
        .map(|step: &FunnelStep| -> FunnelStage {
            FunnelStage::new(step.name, step.step, step.count, step.color)
        })
        .collect();
    let funnel_visits: f64 = FUNNEL_STEPS
        .first()
        .map(|step: &FunnelStep| -> f64 { step.count })
        .unwrap_or(0.0);
    let funnel_leads: f64 = FUNNEL_STEPS
        .get(1)
        .map(|step: &FunnelStep| -> f64 { step.count })
        .unwrap_or(0.0);
    let funnel_handed: f64 = FUNNEL_STEPS
        .last()
        .map(|step: &FunnelStep| -> f64 { step.count })
        .unwrap_or(0.0);
    let funnel_footer: String = if funnel_leads > 0.0 {
        format!(
            "{:.1}% of leads handed to sales",
            funnel_handed / funnel_leads * 100.0
        )
    } else {
        String::new()
    };
    let funnel_footer_note: String = format!(
        "Percents of {} December visits",
        format_compact_number(funnel_visits)
    );

    let spend_trend: Vec<ChartSeries> = vec![ChartSeries::new(
        "Campaign Spend",
        "var(--chart-blue)",
        SPEND_MONTHLY.to_vec(),
    )];
    let spend_dec: f64 = SPEND_MONTHLY[11];
    let spend_nov: f64 = SPEND_MONTHLY[10];
    let spend_change_pct: f64 = if spend_nov > 0.0 {
        (spend_dec / spend_nov - 1.0) * 100.0
    } else {
        0.0
    };
    let (spend_footer, spend_footer_icon) = trend_footer(spend_change_pct);
    let spend_segments: Vec<RadialSegment> = CHANNELS
        .iter()
        .enumerate()
        .map(|(index, channel): (usize, &Channel)| -> RadialSegment {
            RadialSegment::new(channel.name, SPEND_BY_CHANNEL[index], channel.color)
        })
        .collect();
    let spend_total: f64 = SPEND_BY_CHANNEL.iter().sum();
    let top_spend_index: usize = SPEND_BY_CHANNEL
        .iter()
        .enumerate()
        .max_by(|(_, a): &(usize, &f64), (_, b): &(usize, &f64)| {
            a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|(index, _): (usize, &f64)| -> usize { index })
        .unwrap_or(0);
    let spend_mix_footer: String = if spend_total > 0.0 {
        format!(
            "{} holds {:.0}% of campaign spend",
            CHANNELS[top_spend_index].name,
            SPEND_BY_CHANNEL[top_spend_index] / spend_total * 100.0
        )
    } else {
        String::new()
    };
    let spend_mix_note: String = format!("Percents of {}", format_compact_currency(spend_total));
    let spend_by_channel: Vec<ChartSeries> = vec![ChartSeries::new(
        "Campaign Spend",
        "var(--chart-blue)",
        SPEND_BY_CHANNEL.to_vec(),
    )];

    let inbound: Vec<Lead> = leads_from(&INBOUND_LEADS);
    let qualified_rows: Vec<Lead> = leads_from(&QUALIFIED_LEADS);
    let leads_by_marketer: Vec<AgentConversions> = MARKETERS
        .iter()
        .map(|marketer: &SampleMarketer| -> AgentConversions {
            let channel: &Channel = &CHANNELS[marketer.channel];
            AgentConversions {
                name: marketer.name.to_string(),
                department: channel.name.to_string(),
                department_color: channel.color.to_string(),
                converted_count: marketer.leads,
            }
        })
        .collect();
    let qualified_by_marketer: Vec<AgentConversions> = MARKETERS
        .iter()
        .map(|marketer: &SampleMarketer| -> AgentConversions {
            let channel: &Channel = &CHANNELS[marketer.channel];
            AgentConversions {
                name: marketer.name.to_string(),
                department: channel.name.to_string(),
                department_color: channel.color.to_string(),
                converted_count: marketer.qualified,
            }
        })
        .collect();
    let campaigns: Vec<AgentRevenue> = CAMPAIGNS
        .iter()
        .map(|campaign: &SampleCampaign| -> AgentRevenue {
            let channel: &Channel = &CHANNELS[campaign.channel];
            AgentRevenue {
                name: campaign.name.to_string(),
                department: channel.name.to_string(),
                department_color: channel.color.to_string(),
                revenue: campaign.spend,
            }
        })
        .collect();

    let work = DepartmentWork::marketing(&use_workspace().snapshot());

    rsx! {
        section { class: "page page--marketing",
            div { class: "page-header",
                h1 { class: "page-title", "Marketing" }
                p { class: "page-sub", "Leads, cost per lead, and campaign spend for the marketing team." }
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

                for (stat, deck_pos, deck_last) in deck {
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
                "aria-label": "Marketing stat cards",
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

            if show_leads {
                div { class: "chart-grid",
                    LineChart {
                        title: "Leads by Channel",
                        description: "Monthly inbound leads per channel, January - December 2026",
                        tag: "Placeholder data",
                        labels: labels.clone(),
                        full_labels: full_labels.clone(),
                        series: channel_series,
                        format_value: count_axis,
                        format_tooltip: count_tip,
                        footer: channel_footer,
                        footer_note: "Marketing-attributed enquiries only",
                        footer_icon: icons::TRENDING_UP,
                    }
                    LineChart {
                        title: "Leads Generated Trend",
                        description: "Monthly inbound lead total, January - December 2026",
                        tag: "Placeholder data",
                        labels: labels.clone(),
                        full_labels: full_labels.clone(),
                        series: lead_trend,
                        format_value: count_axis,
                        format_tooltip: count_tip,
                        footer: leads_footer,
                        footer_note: "Sum of all channels",
                        footer_icon: leads_footer_icon,
                    }
                }
                div { class: "detail-grid",
                    RecentLeads {
                        title: "Recent Inbound Leads",
                        description: "Latest enquiries attributed to marketing, December 2026",
                        tag: "Sample data",
                        leads: inbound.clone(),
                        on_view_all: move |_: ()| {},
                    }
                    LeadConversions {
                        title: "Leads by Marketer",
                        description: "Inbound leads owned by each marketer, December 2026",
                        tag: "Sample data",
                        agents: leads_by_marketer,
                    }
                }
            }

            if show_cpl {
                div { class: "chart-grid",
                    AreaChart {
                        title: "Cost per Lead Trend",
                        description: "Monthly blended cost per lead, January - December 2026",
                        tag: "Placeholder data",
                        labels: labels.clone(),
                        full_labels: full_labels.clone(),
                        series: cpl_trend,
                        format_value: money_axis,
                        format_tooltip: money_tip,
                        footer: cpl_footer,
                        footer_note: "Campaign spend ÷ leads generated",
                        footer_icon: cpl_footer_icon,
                    }
                    BarChart {
                        title: "Cost per Lead by Channel",
                        description: "December 2026 spend divided by leads, per channel",
                        tag: "Placeholder data",
                        labels: channel_labels.clone(),
                        full_labels: channel_labels.clone(),
                        series: cpl_channel_series,
                        format_value: money_axis,
                        format_tooltip: money_tip,
                        footer: cpl_channel_footer,
                        footer_note: "Based on December spend and leads",
                        footer_icon: icons::CHART_COLUMN,
                    }
                }
                div { class: "detail-grid",
                    RecentLeads {
                        title: "Recent Inbound Leads",
                        description: "Leads behind this month's cost per lead, December 2026",
                        tag: "Sample data",
                        leads: inbound.clone(),
                        on_view_all: move |_: ()| {},
                    }
                    TopAgents {
                        title: "Campaigns by Spend",
                        description: "Ad and content spend by campaign, December 2026",
                        tag: "Sample data",
                        agents: campaigns.clone(),
                    }
                }
            }

            if show_qualified {
                div { class: "chart-grid",
                    AreaChart {
                        title: "Qualified Rate Trend",
                        description: "Monthly share of leads handed to sales, January - December 2026",
                        tag: "Placeholder data",
                        labels: labels.clone(),
                        full_labels: full_labels.clone(),
                        series: qualified_series,
                        format_value: pct_axis,
                        format_tooltip: pct_tip,
                        footer: qualified_footer,
                        footer_note: "Handed to sales ÷ leads generated",
                        footer_icon: qualified_footer_icon,
                    }
                    FunnelChart {
                        title: "Acquisition Funnel",
                        description: "December 2026 visits through handoff to sales",
                        tag: "Placeholder data",
                        stages: funnel_stages,
                        footer: funnel_footer,
                        footer_note: funnel_footer_note,
                        footer_icon: icons::BADGE_CHECK,
                    }
                }
                div { class: "detail-grid",
                    RecentLeads {
                        title: "Recently Qualified",
                        description: "Leads sales accepted, December 2026",
                        tag: "Sample data",
                        leads: qualified_rows,
                        on_view_all: move |_: ()| {},
                    }
                    LeadConversions {
                        title: "Qualified by Marketer",
                        description: "Leads handed to sales in December 2026",
                        tag: "Sample data",
                        agents: qualified_by_marketer,
                    }
                }
            }

            if show_spend {
                div { class: "chart-grid",
                    AreaChart {
                        title: "Campaign Spend Trend",
                        description: "Monthly ad and content spend, January - December 2026",
                        tag: "Placeholder data",
                        labels: labels.clone(),
                        full_labels: full_labels.clone(),
                        series: spend_trend,
                        format_value: money_axis,
                        format_tooltip: money_tip,
                        footer: spend_footer,
                        footer_note: "Sum of all channels",
                        footer_icon: spend_footer_icon,
                    }
                    RadialChart {
                        title: "Spend by Channel",
                        description: "Share of December 2026 spend by channel",
                        tag: "Placeholder data",
                        segments: spend_segments,
                        center_label: "Spend",
                        footer: spend_mix_footer.clone(),
                        footer_note: spend_mix_note,
                        footer_icon: icons::MEGAPHONE,
                    }
                }
                div { class: "chart-grid",
                    BarChart {
                        title: "Channel Spend",
                        description: "December 2026 ad and content spend per channel",
                        tag: "Placeholder data",
                        labels: channel_labels.clone(),
                        full_labels: channel_labels,
                        series: spend_by_channel,
                        format_value: money_axis,
                        format_tooltip: money_tip,
                        footer: spend_mix_footer,
                        footer_note: "Sums to December campaign spend",
                        footer_icon: icons::MEGAPHONE,
                    }
                }
                div { class: "detail-grid",
                    RecentLeads {
                        title: "Recent Inbound Leads",
                        description: "Latest enquiries attributed to marketing, December 2026",
                        tag: "Sample data",
                        leads: inbound,
                        on_view_all: move |_: ()| {},
                    }
                    TopAgents {
                        title: "Top Campaigns",
                        description: "Ad and content spend by campaign, December 2026",
                        tag: "Sample data",
                        agents: campaigns,
                    }
                }
            }
            DepartmentPortal { work }
        }
    }
}
