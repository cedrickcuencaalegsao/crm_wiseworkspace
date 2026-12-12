use dioxus::html::input_data::MouseButton;
use dioxus::prelude::*;

use crate::components::approvals_by_officer::{ApprovalsByOfficer, OfficerApprovals};
use crate::components::area_chart::AreaChart;
use crate::components::bar_chart::BarChart;
use crate::components::caseload::{Caseload, OfficerCaseload};
use crate::components::funnel_chart::{FunnelChart, FunnelStage};
use crate::components::icons;
use crate::components::lead_conversions::{AgentConversions, LeadConversions};
use crate::components::line_chart::{
    format_compact_currency, format_compact_number, format_currency, ChartSeries, LineChart,
};
use crate::components::needs_attention::{AttentionItem, AttentionPriority, NeedsAttention};
use crate::components::radial_chart::{RadialChart, RadialSegment};
use crate::components::recent_approvals::{Approval, RecentApprovals};
use crate::components::recent_leads::{Lead, LeadStatus, RecentLeads};
use crate::components::recent_transactions::{RecentTransactions, Transaction, TxStatus};
use crate::components::retry_hotspots::{RetryHotspot, RetryHotspots};
use crate::components::stat_card::{is_deck_layout, StatAccent, StatCard, DECK_VISIBLE};
use crate::components::system_logs::{LogLevel, SystemLog, SystemLogs};
use crate::components::top_agents::{AgentRevenue, TopAgents};

/// localStorage key holding the card order as ids joined by commas, e.g. "total-revenue,new-leads".
const ORDER_KEY: &str = "wise.dashboard.statOrder";
/// localStorage key holding the id of the active card.
const ACTIVE_KEY: &str = "wise.dashboard.activeStat";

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

// PLACEHOLDER DATA: example numbers only, until the dashboard API exists.
// The order here is the default order. The first card is active by default.
const STATS: &[StatDef] = &[
    StatDef {
        id: "total-revenue",
        title: "Total Revenue",
        value: "$15,231.89",
        change: "+20.1% from last month",
        icon: icons::CHART_COLUMN,
        accent: StatAccent::Blue,
        data: &[42.0, 58.0, 35.0, 64.0, 50.0, 72.0, 60.0, 85.0],
    },
    StatDef {
        id: "new-leads",
        title: "New Leads",
        value: "+186",
        change: "+12.4% from last month",
        icon: icons::USERS,
        accent: StatAccent::Purple,
        data: &[18.0, 26.0, 14.0, 30.0, 22.0, 34.0, 28.0, 24.0, 38.0, 32.0],
    },
    StatDef {
        id: "active-applications",
        title: "Active Applications",
        value: "312",
        change: "+4.8% from last month",
        icon: icons::FILE_TEXT,
        accent: StatAccent::Orange,
        data: &[60.0, 52.0, 66.0, 58.0, 74.0, 68.0, 80.0, 76.0],
    },
    StatDef {
        id: "approved-visas",
        title: "Approved Visas",
        value: "94",
        change: "-3.2% from last month",
        icon: icons::BADGE_CHECK,
        accent: StatAccent::Teal,
        data: &[12.0, 9.0, 15.0, 11.0, 17.0, 13.0, 10.0, 16.0, 14.0, 12.0],
    },
    StatDef {
        id: "system-performance",
        title: "System Performance",
        value: "99.8%",
        change: "+0.3% uptime from last month",
        icon: icons::ACTIVITY,
        accent: StatAccent::Teal,
        data: &[97.9, 98.6, 99.1, 98.4, 99.5, 99.2, 99.7, 99.8],
    },
];

/// Id of the card that shows the revenue charts when it is active.
const REVENUE_ID: &str = "total-revenue";
/// Id of the card that shows lead sources and the conversion funnel when it is active.
const LEADS_ID: &str = "new-leads";
/// Id of the card that shows the applications pipeline when it is active.
const APPLICATIONS_ID: &str = "active-applications";
/// Id of the card that shows approved visas by country when it is active.
const APPROVED_ID: &str = "approved-visas";
/// Id of the card that shows server resources, logs and health when it is active.
const PERFORMANCE_ID: &str = "system-performance";

// PLACEHOLDER DATA: example numbers only, until the dashboard API exists.
// Monthly revenue per department, January to December 2026, in dollars.
// The December column adds up to the Total Revenue card ($15,231.89).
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

/// One department line of the "Revenue by Department" chart.
struct Department {
    name: &'static str,
    /// CSS color (see the --chart-* variables in design.css).
    color: &'static str,
    monthly: [f64; 12],
}

const DEPARTMENTS: [Department; 4] = [
    Department {
        name: "Visa Processing",
        color: "var(--chart-blue)",
        monthly: [
            3100.0, 3250.0, 3400.0, 3550.0, 3600.0, 3850.0, 4100.0, 4300.0, 4600.0, 4850.0, 5250.0,
            6420.0,
        ],
    },
    Department {
        name: "Student Services",
        color: "var(--chart-purple)",
        monthly: [
            1600.0, 1550.0, 1850.0, 2100.0, 2600.0, 3300.0, 3900.0, 4200.0, 3600.0, 3300.0, 3500.0,
            4310.0,
        ],
    },
    Department {
        name: "Immigration Consulting",
        color: "var(--chart-orange)",
        monthly: [
            1900.0, 2000.0, 2050.0, 2150.0, 2300.0, 2250.0, 2400.0, 2550.0, 2600.0, 2700.0, 2750.0,
            2850.0,
        ],
    },
    Department {
        name: "Travel & Tours",
        color: "var(--chart-teal)",
        monthly: [
            850.0, 700.0, 950.0, 1100.0, 1250.0, 1600.0, 1400.0, 1200.0, 900.0, 1000.0, 1183.0,
            1651.89,
        ],
    },
];

/// One sample payment for the "Recent Transactions" table.
/// `dept` is an index into `DEPARTMENTS`, so the name and color match the chart.
struct SampleTransaction {
    client: &'static str,
    service: &'static str,
    dept: usize,
    amount: f64,
    /// ISO date, "YYYY-MM-DD".
    date: &'static str,
    status: TxStatus,
}

// SAMPLE DATA: example rows only, until the transactions API exists.
// Ten rows so the table lines up with Top Agents (also top 10).
const SAMPLE_TRANSACTIONS: [SampleTransaction; 10] = [
    SampleTransaction {
        client: "Maria Santos",
        service: "Tourist Visa",
        dept: 0,
        amount: 1250.0,
        date: "2026-12-10",
        status: TxStatus::Paid,
    },
    SampleTransaction {
        client: "James Carter",
        service: "Student Visa",
        dept: 1,
        amount: 2480.0,
        date: "2026-12-10",
        status: TxStatus::Pending,
    },
    SampleTransaction {
        client: "Aiko Tanaka",
        service: "Work Permit",
        dept: 0,
        amount: 3200.0,
        date: "2026-12-09",
        status: TxStatus::Paid,
    },
    SampleTransaction {
        client: "Liam O'Connor",
        service: "Travel Package",
        dept: 3,
        amount: 1890.5,
        date: "2026-12-08",
        status: TxStatus::Paid,
    },
    SampleTransaction {
        client: "Sofia Reyes",
        service: "Visa Consultation",
        dept: 2,
        amount: 450.0,
        date: "2026-12-07",
        status: TxStatus::Refunded,
    },
    SampleTransaction {
        client: "Daniel Kim",
        service: "Student Visa",
        dept: 1,
        amount: 1975.0,
        date: "2026-12-06",
        status: TxStatus::Paid,
    },
    SampleTransaction {
        client: "Priya Nair",
        service: "Work Permit",
        dept: 0,
        amount: 2760.0,
        date: "2026-12-05",
        status: TxStatus::Pending,
    },
    SampleTransaction {
        client: "Noah Williams",
        service: "Travel Package",
        dept: 3,
        amount: 980.0,
        date: "2026-12-04",
        status: TxStatus::Paid,
    },
    SampleTransaction {
        client: "Isabella Cruz",
        service: "Tourist Visa",
        dept: 0,
        amount: 1125.0,
        date: "2026-12-03",
        status: TxStatus::Paid,
    },
    SampleTransaction {
        client: "Kenji Watanabe",
        service: "Visa Consultation",
        dept: 2,
        amount: 520.0,
        date: "2026-12-02",
        status: TxStatus::Pending,
    },
];

/// One sample agent for the "Top Agents" list. `dept` is an index into `DEPARTMENTS`.
struct SampleAgent {
    name: &'static str,
    dept: usize,
    /// December revenue in dollars.
    revenue: f64,
}

// SAMPLE DATA: example rows only, until the agents API exists.
const SAMPLE_AGENTS: [SampleAgent; 10] = [
    SampleAgent {
        name: "Angela Cruz",
        dept: 0,
        revenue: 4250.0,
    },
    SampleAgent {
        name: "Marco Villanueva",
        dept: 1,
        revenue: 3480.0,
    },
    SampleAgent {
        name: "Hannah Lim",
        dept: 2,
        revenue: 2760.0,
    },
    SampleAgent {
        name: "Paolo Dizon",
        dept: 0,
        revenue: 2120.0,
    },
    SampleAgent {
        name: "Kristine Tan",
        dept: 3,
        revenue: 1540.0,
    },
    SampleAgent {
        name: "Julia Santos",
        dept: 1,
        revenue: 1320.0,
    },
    SampleAgent {
        name: "Ethan Reyes",
        dept: 0,
        revenue: 1180.0,
    },
    SampleAgent {
        name: "Bianca Gomez",
        dept: 2,
        revenue: 1040.0,
    },
    SampleAgent {
        name: "Carlo Mendoza",
        dept: 3,
        revenue: 910.0,
    },
    SampleAgent {
        name: "Denise Aquino",
        dept: 1,
        revenue: 780.0,
    },
];

/// One lead source line of the "New Leads by Source" chart.
struct LeadSource {
    name: &'static str,
    /// CSS color (see the --chart-* variables in design.css).
    color: &'static str,
    /// Monthly new leads, January to December 2026.
    monthly: [f64; 12],
}

// PLACEHOLDER DATA: monthly new leads per source.
// The December column adds up to the New Leads card (186); Nov→Dec is about +12%.
const LEAD_SOURCES: [LeadSource; 5] = [
    LeadSource {
        name: "Facebook",
        color: "var(--chart-blue)",
        monthly: [
            34.0, 36.0, 39.0, 41.0, 44.0, 47.0, 49.0, 52.0, 50.0, 54.0, 56.0, 62.0,
        ],
    },
    LeadSource {
        name: "Website",
        color: "var(--chart-purple)",
        monthly: [
            26.0, 27.0, 29.0, 31.0, 33.0, 36.0, 38.0, 40.0, 39.0, 42.0, 43.0, 48.0,
        ],
    },
    LeadSource {
        name: "Referral",
        color: "var(--chart-orange)",
        monthly: [
            20.0, 22.0, 21.0, 24.0, 26.0, 27.0, 29.0, 30.0, 31.0, 32.0, 33.0, 36.0,
        ],
    },
    LeadSource {
        name: "Walk-in",
        color: "var(--chart-teal)",
        monthly: [
            14.0, 13.0, 15.0, 16.0, 18.0, 20.0, 21.0, 19.0, 17.0, 18.0, 19.0, 22.0,
        ],
    },
    LeadSource {
        name: "Partner Agency",
        color: "var(--chart-navy)",
        monthly: [
            8.0, 9.0, 9.0, 10.0, 11.0, 12.0, 13.0, 14.0, 14.0, 15.0, 15.0, 18.0,
        ],
    },
];

/// One stage of the "Lead Conversion Funnel" chart.
struct LeadFunnelStage {
    name: &'static str,
    /// Word for the step into this stage, shown between the bars ("81% contacted").
    step: &'static str,
    /// December leads that got at least this far.
    count: f64,
    /// CSS color of the bar.
    color: &'static str,
}

// PLACEHOLDER DATA: December leads by the furthest stage they reached.
// The first stage matches the New Leads card (186). The colors are five even
// steps from --purple (#7c3aed) to --purple-400 (#a98bf5) in design.css.
const LEAD_FUNNEL: [LeadFunnelStage; 5] = [
    LeadFunnelStage {
        name: "New",
        step: "",
        count: 186.0,
        color: "#7c3aed",
    },
    LeadFunnelStage {
        name: "Contacted",
        step: "contacted",
        count: 151.0,
        color: "#874eef",
    },
    LeadFunnelStage {
        name: "Qualified",
        step: "qualified",
        count: 104.0,
        color: "#9363f1",
    },
    LeadFunnelStage {
        name: "Consultation",
        step: "booked",
        count: 67.0,
        color: "#9e77f3",
    },
    LeadFunnelStage {
        name: "Converted",
        step: "converted",
        count: 41.0,
        color: "#a98bf5",
    },
];

/// One sample row for the "Recent Leads" table.
/// `source` is an index into `LEAD_SOURCES`, so the name and color match the chart.
struct SampleLead {
    name: &'static str,
    /// Service the lead asked about.
    interest: &'static str,
    source: usize,
    /// Agent the lead is assigned to (a name from `SAMPLE_AGENTS`).
    agent: &'static str,
    /// ISO date, "YYYY-MM-DD".
    received: &'static str,
    status: LeadStatus,
}

// SAMPLE DATA: example rows only, until the leads API exists.
// Ten rows so the table lines up with Conversions by Agent (also top 10).
const SAMPLE_LEADS: [SampleLead; 10] = [
    SampleLead {
        name: "Miguel Santos",
        interest: "Student Visa",
        source: 0,
        agent: "Angela Cruz",
        received: "2026-12-10",
        status: LeadStatus::New,
    },
    SampleLead {
        name: "Jasmine Carter",
        interest: "Work Permit",
        source: 2,
        agent: "Hannah Lim",
        received: "2026-12-10",
        status: LeadStatus::Contacted,
    },
    SampleLead {
        name: "Akira Tanaka",
        interest: "Tourist Visa",
        source: 1,
        agent: "Paolo Dizon",
        received: "2026-12-09",
        status: LeadStatus::Qualified,
    },
    SampleLead {
        name: "Fatima Rahman",
        interest: "Student Visa",
        source: 4,
        agent: "Marco Villanueva",
        received: "2026-12-09",
        status: LeadStatus::Contacted,
    },
    SampleLead {
        name: "Diego Morales",
        interest: "Travel Package",
        source: 3,
        agent: "Kristine Tan",
        received: "2026-12-08",
        status: LeadStatus::New,
    },
    SampleLead {
        name: "Chloe Anderson",
        interest: "Visa Consultation",
        source: 1,
        agent: "Bianca Gomez",
        received: "2026-12-08",
        status: LeadStatus::Qualified,
    },
    SampleLead {
        name: "Samuel Osei",
        interest: "Work Permit",
        source: 0,
        agent: "Ethan Reyes",
        received: "2026-12-07",
        status: LeadStatus::Lost,
    },
    SampleLead {
        name: "Ingrid Larsen",
        interest: "Tourist Visa",
        source: 2,
        agent: "Julia Santos",
        received: "2026-12-06",
        status: LeadStatus::Contacted,
    },
    SampleLead {
        name: "Arjun Mehta",
        interest: "Student Visa",
        source: 0,
        agent: "Denise Aquino",
        received: "2026-12-05",
        status: LeadStatus::Qualified,
    },
    SampleLead {
        name: "Beatriz Lima",
        interest: "Travel Package",
        source: 3,
        agent: "Carlo Mendoza",
        received: "2026-12-04",
        status: LeadStatus::New,
    },
];

/// One sample agent for the "Conversions by Agent" list. `dept` indexes `DEPARTMENTS`.
struct SampleLeadConversions {
    name: &'static str,
    dept: usize,
    /// Leads turned into clients in December.
    converted_count: u32,
}

// SAMPLE DATA: example rows only, until the leads API exists.
// Same agents and departments as SAMPLE_AGENTS. The counts add up to the last
// stage of LEAD_FUNNEL (41 converted).
const SAMPLE_LEAD_CONVERSIONS: [SampleLeadConversions; 10] = [
    SampleLeadConversions {
        name: "Angela Cruz",
        dept: 0,
        converted_count: 8,
    },
    SampleLeadConversions {
        name: "Marco Villanueva",
        dept: 1,
        converted_count: 7,
    },
    SampleLeadConversions {
        name: "Hannah Lim",
        dept: 2,
        converted_count: 6,
    },
    SampleLeadConversions {
        name: "Paolo Dizon",
        dept: 0,
        converted_count: 5,
    },
    SampleLeadConversions {
        name: "Kristine Tan",
        dept: 3,
        converted_count: 4,
    },
    SampleLeadConversions {
        name: "Julia Santos",
        dept: 1,
        converted_count: 3,
    },
    SampleLeadConversions {
        name: "Ethan Reyes",
        dept: 0,
        converted_count: 3,
    },
    SampleLeadConversions {
        name: "Bianca Gomez",
        dept: 2,
        converted_count: 2,
    },
    SampleLeadConversions {
        name: "Carlo Mendoza",
        dept: 3,
        converted_count: 2,
    },
    SampleLeadConversions {
        name: "Denise Aquino",
        dept: 1,
        converted_count: 1,
    },
];

/// One pipeline stage for the "Applications by Stage" radial chart.
struct ApplicationStage {
    /// Full name shown in the legend and footer.
    full: &'static str,
    /// Active applications currently in this stage.
    count: f64,
    /// CSS color for the ring (see --chart-* in design.css).
    color: &'static str,
}

// PLACEHOLDER DATA: stage counts sum to the Active Applications card (312).
const APPLICATION_STAGES: [ApplicationStage; 6] = [
    ApplicationStage {
        full: "Document Collection",
        count: 78.0,
        color: "var(--chart-blue)",
    },
    ApplicationStage {
        full: "Ready to File",
        count: 42.0,
        color: "var(--chart-purple)",
    },
    ApplicationStage {
        full: "Submitted",
        count: 55.0,
        color: "var(--chart-orange)",
    },
    ApplicationStage {
        full: "Under Review",
        count: 87.0,
        color: "var(--chart-teal)",
    },
    ApplicationStage {
        full: "Additional Info Requested",
        count: 32.0,
        color: "var(--chart-navy)",
    },
    ApplicationStage {
        full: "Interview / Biometrics",
        count: 18.0,
        color: "var(--blue-400)",
    },
];

// PLACEHOLDER DATA: monthly active application counts, January to December 2026.
// December matches the Active Applications card (312); Nov→Dec is about +4.8%.
const ACTIVE_APPLICATIONS_TREND: [f64; 12] = [
    248.0, 255.0, 262.0, 270.0, 265.0, 278.0, 285.0, 292.0, 288.0, 295.0, 298.0, 312.0,
];

/// One destination country line of the "Approved Visas by Country" area chart.
struct VisaCountry {
    name: &'static str,
    /// CSS color (see the --chart-* variables in design.css).
    color: &'static str,
    /// Monthly approved counts, January to December 2026.
    monthly: [f64; 12],
}

// PLACEHOLDER DATA: monthly approved visas per destination country.
// December column adds up to the Approved Visas card (94).
// Hex colors (not CSS vars) so SVG gradient stops match each stroke reliably.
const VISA_COUNTRIES: [VisaCountry; 5] = [
    VisaCountry {
        name: "Canada",
        color: "#264dcd", // --chart-blue / --blue
        monthly: [
            18.0, 20.0, 19.0, 22.0, 24.0, 26.0, 25.0, 27.0, 28.0, 26.0, 29.0, 28.0,
        ],
    },
    VisaCountry {
        name: "Australia",
        color: "#7c3aed", // --chart-purple / --purple
        monthly: [
            14.0, 15.0, 16.0, 15.0, 17.0, 18.0, 19.0, 20.0, 18.0, 21.0, 23.0, 22.0,
        ],
    },
    VisaCountry {
        name: "USA",
        color: "#ea7a12", // --chart-orange / --orange
        monthly: [
            12.0, 11.0, 13.0, 14.0, 13.0, 15.0, 16.0, 15.0, 17.0, 16.0, 19.0, 18.0,
        ],
    },
    VisaCountry {
        name: "UK",
        color: "#0d9488", // --chart-teal / --teal
        monthly: [
            10.0, 11.0, 10.0, 12.0, 13.0, 12.0, 14.0, 13.0, 15.0, 14.0, 15.0, 16.0,
        ],
    },
    VisaCountry {
        name: "Japan",
        color: "#1c2a5e", // --chart-navy / --navy-deep
        monthly: [6.0, 7.0, 6.0, 8.0, 7.0, 9.0, 8.0, 10.0, 9.0, 11.0, 10.0, 10.0],
    },
];

/// One sample row for the "Needs Attention" table.
struct SampleAttention {
    client: &'static str,
    visa_type: &'static str,
    stage: &'static str,
    days_in_stage: u32,
    /// ISO date, "YYYY-MM-DD".
    due: &'static str,
    priority: AttentionPriority,
}

// SAMPLE DATA: example rows only, until the applications API exists.
// Ten rows so the table lines up with Caseload by Officer (also top 10).
const SAMPLE_ATTENTION: [SampleAttention; 10] = [
    SampleAttention {
        client: "Elena Vargas",
        visa_type: "Student Visa",
        stage: "Additional Info Requested",
        days_in_stage: 14,
        due: "2026-12-08",
        priority: AttentionPriority::Overdue,
    },
    SampleAttention {
        client: "Hiroshi Nakamura",
        visa_type: "Work Permit",
        stage: "Document Collection",
        days_in_stage: 21,
        due: "2026-12-09",
        priority: AttentionPriority::Overdue,
    },
    SampleAttention {
        client: "Amara Okafor",
        visa_type: "Tourist Visa",
        stage: "Under Review",
        days_in_stage: 9,
        due: "2026-12-12",
        priority: AttentionPriority::DueSoon,
    },
    SampleAttention {
        client: "Lucas Ferreira",
        visa_type: "Student Visa",
        stage: "Ready to File",
        days_in_stage: 5,
        due: "2026-12-13",
        priority: AttentionPriority::DueSoon,
    },
    SampleAttention {
        client: "Mei Chen",
        visa_type: "Work Permit",
        stage: "Interview / Biometrics",
        days_in_stage: 3,
        due: "2026-12-14",
        priority: AttentionPriority::DueSoon,
    },
    SampleAttention {
        client: "Omar Hassan",
        visa_type: "Student Visa",
        stage: "Submitted",
        days_in_stage: 11,
        due: "2026-12-18",
        priority: AttentionPriority::Waiting,
    },
    SampleAttention {
        client: "Sophie Dubois",
        visa_type: "Tourist Visa",
        stage: "Document Collection",
        days_in_stage: 7,
        due: "2026-12-20",
        priority: AttentionPriority::Waiting,
    },
    SampleAttention {
        client: "Raj Patel",
        visa_type: "Work Permit",
        stage: "Under Review",
        days_in_stage: 6,
        due: "2026-12-22",
        priority: AttentionPriority::Waiting,
    },
    SampleAttention {
        client: "Nina Volkov",
        visa_type: "Student Visa",
        stage: "Ready to File",
        days_in_stage: 4,
        due: "2026-12-23",
        priority: AttentionPriority::Waiting,
    },
    SampleAttention {
        client: "Yuki Sato",
        visa_type: "Tourist Visa",
        stage: "Submitted",
        days_in_stage: 2,
        due: "2026-12-24",
        priority: AttentionPriority::Waiting,
    },
];

/// One sample officer for the "Caseload by Officer" list. `dept` indexes `DEPARTMENTS`.
struct SampleOfficer {
    name: &'static str,
    dept: usize,
    open_count: u32,
}

// SAMPLE DATA: example rows only, until the applications API exists.
const SAMPLE_OFFICERS: [SampleOfficer; 10] = [
    SampleOfficer {
        name: "Angela Cruz",
        dept: 0,
        open_count: 48,
    },
    SampleOfficer {
        name: "Marco Villanueva",
        dept: 1,
        open_count: 41,
    },
    SampleOfficer {
        name: "Hannah Lim",
        dept: 2,
        open_count: 36,
    },
    SampleOfficer {
        name: "Paolo Dizon",
        dept: 0,
        open_count: 29,
    },
    SampleOfficer {
        name: "Kristine Tan",
        dept: 3,
        open_count: 22,
    },
    SampleOfficer {
        name: "Julia Santos",
        dept: 1,
        open_count: 19,
    },
    SampleOfficer {
        name: "Ethan Reyes",
        dept: 0,
        open_count: 16,
    },
    SampleOfficer {
        name: "Bianca Gomez",
        dept: 2,
        open_count: 13,
    },
    SampleOfficer {
        name: "Carlo Mendoza",
        dept: 3,
        open_count: 10,
    },
    SampleOfficer {
        name: "Denise Aquino",
        dept: 1,
        open_count: 8,
    },
];

/// One sample row for the "Recent Approvals" table.
/// `country` is an index into `VISA_COUNTRIES`, so the name and color match the chart.
struct SampleApproval {
    client: &'static str,
    visa_type: &'static str,
    country: usize,
    /// Officer who handled the application (a name from `SAMPLE_OFFICERS`).
    officer: &'static str,
    /// Days from filing to approval.
    processing_days: u32,
    /// ISO date, "YYYY-MM-DD".
    approved: &'static str,
}

// SAMPLE DATA: example rows only, until the approvals API exists.
// Ten rows so the table lines up with Approvals by Officer (also top 10).
const SAMPLE_APPROVALS: [SampleApproval; 10] = [
    SampleApproval {
        client: "Grace Mitchell",
        visa_type: "Student Visa",
        country: 0,
        officer: "Marco Villanueva",
        processing_days: 42,
        approved: "2026-12-10",
    },
    SampleApproval {
        client: "Rafael Domingo",
        visa_type: "Work Permit",
        country: 1,
        officer: "Angela Cruz",
        processing_days: 58,
        approved: "2026-12-09",
    },
    SampleApproval {
        client: "Hana Kobayashi",
        visa_type: "Tourist Visa",
        country: 4,
        officer: "Paolo Dizon",
        processing_days: 9,
        approved: "2026-12-09",
    },
    SampleApproval {
        client: "Oliver Bennett",
        visa_type: "Tourist Visa",
        country: 3,
        officer: "Ethan Reyes",
        processing_days: 21,
        approved: "2026-12-08",
    },
    SampleApproval {
        client: "Camille Navarro",
        visa_type: "Student Visa",
        country: 1,
        officer: "Julia Santos",
        processing_days: 37,
        approved: "2026-12-07",
    },
    SampleApproval {
        client: "Victor Chua",
        visa_type: "Work Permit",
        country: 0,
        officer: "Angela Cruz",
        processing_days: 64,
        approved: "2026-12-06",
    },
    SampleApproval {
        client: "Leah Fernandez",
        visa_type: "Tourist Visa",
        country: 2,
        officer: "Paolo Dizon",
        processing_days: 28,
        approved: "2026-12-05",
    },
    SampleApproval {
        client: "Tomas Garcia",
        visa_type: "Student Visa",
        country: 3,
        officer: "Denise Aquino",
        processing_days: 33,
        approved: "2026-12-04",
    },
    SampleApproval {
        client: "Andrea Lopez",
        visa_type: "Work Permit",
        country: 2,
        officer: "Ethan Reyes",
        processing_days: 71,
        approved: "2026-12-02",
    },
    SampleApproval {
        client: "Miguel Ramos",
        visa_type: "Student Visa",
        country: 0,
        officer: "Marco Villanueva",
        processing_days: 45,
        approved: "2026-12-01",
    },
];

/// One sample officer for the "Approvals by Officer" list. `dept` indexes `DEPARTMENTS`.
struct SampleOfficerApprovals {
    name: &'static str,
    dept: usize,
    /// Visas approved in December.
    approved_count: u32,
}

// SAMPLE DATA: example rows only, until the approvals API exists.
// Same officers and departments as SAMPLE_OFFICERS. The counts add up to the
// Approved Visas card (94).
const SAMPLE_OFFICER_APPROVALS: [SampleOfficerApprovals; 10] = [
    SampleOfficerApprovals {
        name: "Angela Cruz",
        dept: 0,
        approved_count: 18,
    },
    SampleOfficerApprovals {
        name: "Marco Villanueva",
        dept: 1,
        approved_count: 15,
    },
    SampleOfficerApprovals {
        name: "Hannah Lim",
        dept: 2,
        approved_count: 13,
    },
    SampleOfficerApprovals {
        name: "Paolo Dizon",
        dept: 0,
        approved_count: 11,
    },
    SampleOfficerApprovals {
        name: "Kristine Tan",
        dept: 3,
        approved_count: 9,
    },
    SampleOfficerApprovals {
        name: "Julia Santos",
        dept: 1,
        approved_count: 8,
    },
    SampleOfficerApprovals {
        name: "Ethan Reyes",
        dept: 0,
        approved_count: 7,
    },
    SampleOfficerApprovals {
        name: "Bianca Gomez",
        dept: 2,
        approved_count: 6,
    },
    SampleOfficerApprovals {
        name: "Carlo Mendoza",
        dept: 3,
        approved_count: 4,
    },
    SampleOfficerApprovals {
        name: "Denise Aquino",
        dept: 1,
        approved_count: 3,
    },
];

// ---------------------------------------------------------------------
// System Performance panel (PLACEHOLDER / SAMPLE DATA)
// ---------------------------------------------------------------------

/// Two-hour buckets for the last 24 hours on the Server Resources chart.
const RESOURCE_HOURS: [&str; 12] = [
    "00", "02", "04", "06", "08", "10", "12", "14", "16", "18", "20", "22",
];
const RESOURCE_HOURS_FULL: [&str; 12] = [
    "00:00", "02:00", "04:00", "06:00", "08:00", "10:00", "12:00", "14:00", "16:00", "18:00",
    "20:00", "22:00",
];

/// One resource line of the "Server Resources" chart.
struct ServerResource {
    name: &'static str,
    color: &'static str,
    /// Utilization percent per two-hour bucket.
    hourly: [f64; 12],
}

// PLACEHOLDER DATA: CPU / Memory / Disk utilization over the last 24 hours.
const SERVER_RESOURCES: [ServerResource; 3] = [
    ServerResource {
        name: "CPU",
        color: "#264dcd", // --chart-blue
        hourly: [
            22.0, 18.0, 15.0, 28.0, 42.0, 55.0, 61.0, 78.0, 64.0, 48.0, 36.0, 29.0,
        ],
    },
    ServerResource {
        name: "Memory",
        color: "#7c3aed", // --chart-purple
        hourly: [
            48.0, 47.0, 46.0, 49.0, 52.0, 58.0, 62.0, 68.0, 65.0, 60.0, 55.0, 51.0,
        ],
    },
    ServerResource {
        name: "Disk",
        color: "#0d9488", // --chart-teal
        hourly: [
            61.0, 61.0, 62.0, 62.0, 63.0, 63.0, 64.0, 64.0, 65.0, 65.0, 66.0, 66.0,
        ],
    },
];

/// Monthly log volume series for the Error / Warn / Info area chart.
struct LogVolumeSeries {
    name: &'static str,
    color: &'static str,
    monthly: [f64; 12],
}

// PLACEHOLDER DATA: monthly log counts by level, January to December 2026.
const LOG_VOLUMES: [LogVolumeSeries; 3] = [
    LogVolumeSeries {
        name: "Error",
        color: "#ef4444", // --badge-error
        monthly: [
            42.0, 38.0, 45.0, 51.0, 47.0, 40.0, 36.0, 44.0, 39.0, 33.0, 31.0, 28.0,
        ],
    },
    LogVolumeSeries {
        name: "Warn",
        color: "#ea7a12", // --chart-orange
        monthly: [
            96.0, 102.0, 110.0, 118.0, 108.0, 98.0, 92.0, 105.0, 99.0, 90.0, 86.0, 82.0,
        ],
    },
    LogVolumeSeries {
        name: "Info",
        color: "#264dcd", // --chart-blue
        monthly: [
            820.0, 845.0, 860.0, 890.0, 910.0, 880.0, 870.0, 900.0, 920.0, 940.0, 955.0, 980.0,
        ],
    },
];

// PLACEHOLDER DATA: errors fixed and retries per month, January to December 2026.
const ERRORS_FIXED_MONTHLY: [f64; 12] = [
    28.0, 31.0, 27.0, 35.0, 33.0, 30.0, 29.0, 36.0, 32.0, 34.0, 37.0, 40.0,
];
const RETRIES_MONTHLY: [f64; 12] = [
    64.0, 58.0, 72.0, 80.0, 70.0, 62.0, 55.0, 68.0, 60.0, 52.0, 48.0, 45.0,
];

/// One segment of the Live Health Snapshot radial chart.
struct HealthSegment {
    name: &'static str,
    /// Contribution toward the System Performance card uptime (sum = 99.8).
    value: f64,
    color: &'static str,
}

// PLACEHOLDER DATA: shares sum to the System Performance card (99.8%).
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

/// One sample row for the realtime System Logs feed.
struct SampleSystemLog {
    time: &'static str,
    level: LogLevel,
    service: &'static str,
    message: &'static str,
    retries: u32,
}

// SAMPLE DATA: newest first, until a live logs API / stream exists.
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

/// One sample service for the Retry Hotspots ranking.
struct SampleRetryHotspot {
    service: &'static str,
    category: &'static str,
    color: &'static str,
    retry_count: u32,
    last_failure: &'static str,
}

// SAMPLE DATA: example rows only, until a retries API exists.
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

/// Total revenue per month: the sum of all departments.
fn monthly_totals() -> Vec<f64> {
    (0..12)
        .map(|month: usize| -> f64 {
            DEPARTMENTS
                .iter()
                .map(|d: &Department| -> f64 { d.monthly[month] })
                .sum()
        })
        .collect()
}

// ---------------------------------------------------------------------
// localStorage helpers (browser only; silently do nothing if unavailable)
// ---------------------------------------------------------------------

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

/// The card with this id, if it still exists.
fn stat_by_id(id: &str) -> Option<&'static StatDef> {
    STATS
        .iter()
        .find(|stat: &&StatDef| -> bool { stat.id == id })
}

/// Turns a saved order into a valid one: unknown or repeated ids are dropped,
/// and cards that are not in the saved order (e.g. newly added cards) go at the end
/// in their default order. Missing or empty saved data gives the default order.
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

/// The saved active card if it still exists, otherwise the first card (Total Revenue).
fn initial_active() -> &'static str {
    read_stored(ACTIVE_KEY)
        .and_then(|id: String| -> Option<&'static StatDef> { stat_by_id(id.trim()) })
        .map(|stat: &StatDef| -> &'static str { stat.id })
        .unwrap_or(STATS[0].id)
}

/// Moves `from` to the position of `to` (the other cards shift over).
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

/// Moves a card one place left (-1) or right (+1). Does nothing at the edges.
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

// ---------------------------------------------------------------------
// Phone deck: on narrow screens the stat cards are a pile that is swiped
// left and right (see `is_deck_layout` and the 640px rules in design.css)
// ---------------------------------------------------------------------

/// How far a swipe must travel, in CSS pixels, before the deck moves to another card.
const SWIPE_THRESHOLD: f64 = 56.0;
/// A swiped card tilts one degree for every this many pixels, up to `SWIPE_MAX_TILT` degrees.
const SWIPE_TILT_STEP: f64 = 20.0;
const SWIPE_MAX_TILT: f64 = 6.0;
/// For this long (milliseconds) after a swipe, a click on a card is ignored.
/// A mouse fires a click on the swiped card right after the swipe ends.
const SWIPE_CLICK_GUARD_MS: f64 = 400.0;

/// Place of a card in the deck: 0 is the front (active) card, 1 is the next card
/// in the saved order, and so on, wrapping around at the end of the order.
fn deck_position(index: usize, active_index: usize, count: usize) -> usize {
    (index + count - active_index) % count
}

/// The card one place after (`step` = 1) or before (`step` = -1) `id` in the
/// order. The order loops: after the last card comes the first one.
fn neighbour_card(order: &[&'static str], id: &str, step: i64) -> Option<&'static str> {
    let count: i64 = order.len() as i64;
    let index: i64 = order.iter().position(|current: &&str| -> bool { *current == id })? as i64;
    order.get((index + step).rem_euclid(count) as usize).copied()
}

/// Forgets the swipe in progress, so the card springs back to its place.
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

/// Landing page inside the signed-in shell.
#[component]
pub fn Dashboard() -> Element {
    // Card order and active card, restored from localStorage.
    let mut order: Signal<Vec<&'static str>> =
        use_signal(|| -> Vec<&'static str> { normalize_order(read_stored(ORDER_KEY).as_deref()) });
    let mut active_id: Signal<&'static str> = use_signal(initial_active);
    // The card being dragged, and the card it is currently over.
    let mut dragging_id: Signal<Option<&'static str>> =
        use_signal(|| -> Option<&'static str> { None });
    let mut drop_target_id: Signal<Option<&'static str>> =
        use_signal(|| -> Option<&'static str> { None });
    // Phone deck swipe: where the finger went down (None when no swipe is in
    // progress), how far it has moved sideways, and when the last swipe ended.
    let mut swipe_start_x: Signal<Option<f64>> = use_signal(|| -> Option<f64> { None });
    let mut swipe_dx: Signal<f64> = use_signal(|| -> f64 { 0.0 });
    let mut swipe_ended_at: Signal<f64> = use_signal(|| -> f64 { 0.0 });

    // Makes a card the active one and remembers it for the next visit.
    let activate: Callback<&'static str> = use_callback(move |id: &'static str| {
        active_id.set(id);
        write_stored(ACTIVE_KEY, id);
    });

    let cards: Vec<&'static StatDef> = order
        .read()
        .iter()
        .filter_map(|id: &&'static str| -> Option<&'static StatDef> { stat_by_id(id) })
        .collect();

    // Phone deck: each card with its place in the pile and whether it is the
    // card that waits off screen (only when some cards are hidden anyway).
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

    // While a swipe is in progress the grid tells the CSS which way and how far.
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

    // Detail panels: only one active card shows its charts and lists at a time.
    let show_revenue: bool = active_id() == REVENUE_ID;
    let show_leads: bool = active_id() == LEADS_ID;
    let show_applications: bool = active_id() == APPLICATIONS_ID;
    let show_approved: bool = active_id() == APPROVED_ID;
    let show_performance: bool = active_id() == PERFORMANCE_ID;

    let labels: Vec<String> = MONTHS
        .iter()
        .map(|m: &&str| -> String { m.to_string() })
        .collect();
    let full_labels: Vec<String> = MONTHS_FULL
        .iter()
        .map(|m: &&str| -> String { m.to_string() })
        .collect();
    let totals: Vec<f64> = monthly_totals();
    let dept_series: Vec<ChartSeries> = DEPARTMENTS
        .iter()
        .map(|d: &Department| -> ChartSeries {
            ChartSeries::new(d.name, d.color, d.monthly.to_vec())
        })
        .collect();
    let total_series: Vec<ChartSeries> = vec![ChartSeries::new(
        "Total Revenue",
        "var(--chart-navy)",
        totals.clone(),
    )];
    let axis_format: Callback<f64, String> =
        Callback::new(|v: f64| -> String { format_compact_currency(v) });
    let tip_format: Callback<f64, String> =
        Callback::new(|v: f64| -> String { format_currency(v) });

    // Recent Transactions and Top Agents (SAMPLE DATA). Department name and color
    // come from DEPARTMENTS so they always match the Revenue by Department chart.
    let transactions: Vec<Transaction> = SAMPLE_TRANSACTIONS
        .iter()
        .map(|t: &SampleTransaction| -> Transaction {
            let d: &Department = &DEPARTMENTS[t.dept];
            Transaction {
                client: t.client.to_string(),
                service: t.service.to_string(),
                department: d.name.to_string(),
                department_color: d.color.to_string(),
                amount: t.amount,
                date: t.date.to_string(),
                status: t.status,
            }
        })
        .collect();
    let agents: Vec<AgentRevenue> = SAMPLE_AGENTS
        .iter()
        .map(|a: &SampleAgent| -> AgentRevenue {
            let d: &Department = &DEPARTMENTS[a.dept];
            AgentRevenue {
                name: a.name.to_string(),
                department: d.name.to_string(),
                department_color: d.color.to_string(),
                revenue: a.revenue,
            }
        })
        .collect();

    // New Leads panel (PLACEHOLDER / SAMPLE DATA): one line per lead source and a
    // funnel of the December leads.
    let lead_series: Vec<ChartSeries> = LEAD_SOURCES
        .iter()
        .map(|s: &LeadSource| -> ChartSeries {
            ChartSeries::new(s.name, s.color, s.monthly.to_vec())
        })
        .collect();
    let leads_axis_format: Callback<f64, String> =
        Callback::new(|v: f64| -> String { format_compact_number(v) });
    let leads_tip_format: Callback<f64, String> = Callback::new(|v: f64| -> String {
        if v.fract() == 0.0 {
            format!("{:.0}", v)
        } else {
            format_compact_number(v)
        }
    });
    let leads_dec_total: f64 = LEAD_SOURCES
        .iter()
        .map(|s: &LeadSource| -> f64 { s.monthly[11] })
        .sum();
    let top_source: Option<&LeadSource> =
        LEAD_SOURCES
            .iter()
            .max_by(|a: &&LeadSource, b: &&LeadSource| {
                a.monthly[11]
                    .partial_cmp(&b.monthly[11])
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
    let source_footer: String = match top_source {
        Some(s) if leads_dec_total > 0.0 => format!(
            "{} leads with {:.0}% of December leads",
            s.name,
            s.monthly[11] / leads_dec_total * 100.0
        ),
        _ => String::new(),
    };
    let funnel_stages: Vec<FunnelStage> = LEAD_FUNNEL
        .iter()
        .map(|s: &LeadFunnelStage| -> FunnelStage {
            FunnelStage::new(s.name, s.step, s.count, s.color)
        })
        .collect();
    let funnel_new: f64 = LEAD_FUNNEL
        .first()
        .map(|s: &LeadFunnelStage| -> f64 { s.count })
        .unwrap_or(0.0);
    let funnel_converted: f64 = LEAD_FUNNEL
        .last()
        .map(|s: &LeadFunnelStage| -> f64 { s.count })
        .unwrap_or(0.0);
    let funnel_footer: String = if funnel_new > 0.0 {
        format!(
            "{:.0}% of December leads became clients",
            funnel_converted / funnel_new * 100.0
        )
    } else {
        String::new()
    };
    let funnel_footer_note: String =
        format!("Percents of {} new leads", format_compact_number(funnel_new));

    // Recent Leads and Conversions by Agent (SAMPLE DATA). Source name and color
    // come from LEAD_SOURCES so they always match the New Leads by Source chart;
    // department name and color come from DEPARTMENTS like the other agent lists.
    let leads: Vec<Lead> = SAMPLE_LEADS
        .iter()
        .map(|l: &SampleLead| -> Lead {
            let s: &LeadSource = &LEAD_SOURCES[l.source];
            Lead {
                name: l.name.to_string(),
                interest: l.interest.to_string(),
                source: s.name.to_string(),
                source_color: s.color.to_string(),
                assigned_to: l.agent.to_string(),
                received: l.received.to_string(),
                status: l.status,
            }
        })
        .collect();
    let lead_conversions: Vec<AgentConversions> = SAMPLE_LEAD_CONVERSIONS
        .iter()
        .map(|a: &SampleLeadConversions| -> AgentConversions {
            let d: &Department = &DEPARTMENTS[a.dept];
            AgentConversions {
                name: a.name.to_string(),
                department: d.name.to_string(),
                department_color: d.color.to_string(),
                converted_count: a.converted_count,
            }
        })
        .collect();

    // Applications panel (PLACEHOLDER / SAMPLE DATA).
    let stage_total: f64 = APPLICATION_STAGES
        .iter()
        .map(|s: &ApplicationStage| -> f64 { s.count })
        .sum();
    let stage_segments: Vec<RadialSegment> = APPLICATION_STAGES
        .iter()
        .map(|s: &ApplicationStage| -> RadialSegment {
            RadialSegment::new(s.full, s.count, s.color)
        })
        .collect();
    let apps_axis_format: Callback<f64, String> =
        Callback::new(|v: f64| -> String { format_compact_number(v) });
    let apps_tip_format: Callback<f64, String> = Callback::new(|v: f64| -> String {
        if v.fract() == 0.0 {
            format!("{:.0}", v)
        } else {
            format_compact_number(v)
        }
    });
    let trend_series: Vec<ChartSeries> = vec![ChartSeries::new(
        "Active Applications",
        "var(--chart-orange)",
        ACTIVE_APPLICATIONS_TREND.to_vec(),
    )];
    let top_stage: Option<&ApplicationStage> = APPLICATION_STAGES.iter().max_by(
        |a: &&ApplicationStage, b: &&ApplicationStage| {
            a.count
                .partial_cmp(&b.count)
                .unwrap_or(std::cmp::Ordering::Equal)
        },
    );
    let stage_footer: String = match top_stage {
        Some(s) if stage_total > 0.0 => format!(
            "{} holds {:.0}% of active volume",
            s.full,
            s.count / stage_total * 100.0
        ),
        _ => String::new(),
    };
    let stage_footer_note: String = format!(
        "Percents of {} active applications",
        format_compact_number(stage_total)
    );
    let last_apps: f64 = ACTIVE_APPLICATIONS_TREND
        .last()
        .copied()
        .unwrap_or(0.0);
    let prev_apps: f64 = if ACTIVE_APPLICATIONS_TREND.len() >= 2 {
        ACTIVE_APPLICATIONS_TREND[ACTIVE_APPLICATIONS_TREND.len() - 2]
    } else {
        0.0
    };
    let apps_change_pct: f64 = if prev_apps > 0.0 {
        (last_apps / prev_apps - 1.0) * 100.0
    } else {
        0.0
    };
    let apps_trend_footer: String = if apps_change_pct >= 0.0 {
        format!("Trending up by {apps_change_pct:.1}% this month")
    } else {
        format!("Trending down by {:.1}% this month", -apps_change_pct)
    };
    let apps_trend_footer_icon: &'static str = if apps_change_pct >= 0.0 {
        icons::TRENDING_UP
    } else {
        icons::TRENDING_DOWN
    };
    let attention_items: Vec<AttentionItem> = SAMPLE_ATTENTION
        .iter()
        .map(|a: &SampleAttention| -> AttentionItem {
            AttentionItem {
                client: a.client.to_string(),
                visa_type: a.visa_type.to_string(),
                stage: a.stage.to_string(),
                days_in_stage: a.days_in_stage,
                due: a.due.to_string(),
                priority: a.priority,
            }
        })
        .collect();
    let officers: Vec<OfficerCaseload> = SAMPLE_OFFICERS
        .iter()
        .map(|o: &SampleOfficer| -> OfficerCaseload {
            let d: &Department = &DEPARTMENTS[o.dept];
            OfficerCaseload {
                name: o.name.to_string(),
                department: d.name.to_string(),
                department_color: d.color.to_string(),
                open_count: o.open_count,
            }
        })
        .collect();

    // Approved Visas panel (PLACEHOLDER DATA): one area series per destination country.
    let approved_series: Vec<ChartSeries> = VISA_COUNTRIES
        .iter()
        .map(|c: &VisaCountry| -> ChartSeries {
            ChartSeries::new(c.name, c.color, c.monthly.to_vec())
        })
        .collect();
    let approved_axis_format: Callback<f64, String> =
        Callback::new(|v: f64| -> String { format_compact_number(v) });
    let approved_tip_format: Callback<f64, String> = Callback::new(|v: f64| -> String {
        if v.fract() == 0.0 {
            format!("{:.0}", v)
        } else {
            format_compact_number(v)
        }
    });
    let approved_dec_total: f64 = VISA_COUNTRIES
        .iter()
        .map(|c: &VisaCountry| -> f64 { c.monthly[11] })
        .sum();
    let approved_nov_total: f64 = VISA_COUNTRIES
        .iter()
        .map(|c: &VisaCountry| -> f64 { c.monthly[10] })
        .sum();
    let approved_change_pct: f64 = if approved_nov_total > 0.0 {
        (approved_dec_total / approved_nov_total - 1.0) * 100.0
    } else {
        0.0
    };
    let approved_footer: String = if approved_change_pct >= 0.0 {
        format!("Trending up by {approved_change_pct:.1}% this month")
    } else {
        format!(
            "Trending down by {:.1}% this month",
            -approved_change_pct
        )
    };
    let approved_footer_icon: &'static str = if approved_change_pct >= 0.0 {
        icons::TRENDING_UP
    } else {
        icons::TRENDING_DOWN
    };
    let top_country: Option<&VisaCountry> =
        VISA_COUNTRIES
            .iter()
            .max_by(|a: &&VisaCountry, b: &&VisaCountry| {
                a.monthly[11]
                    .partial_cmp(&b.monthly[11])
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
    let approved_footer_note: String = match top_country {
        Some(c) if approved_dec_total > 0.0 => format!(
            "{} leads with {:.0}% of December approvals",
            c.name,
            c.monthly[11] / approved_dec_total * 100.0
        ),
        _ => "Example numbers, not live data".to_string(),
    };

    // Grouped bar chart: monthly Approved (sum of countries) vs Applications.
    let approved_monthly: Vec<f64> = (0..12)
        .map(|month: usize| -> f64 {
            VISA_COUNTRIES
                .iter()
                .map(|c: &VisaCountry| -> f64 { c.monthly[month] })
                .sum()
        })
        .collect();
    let bar_series: Vec<ChartSeries> = vec![
        ChartSeries::new("Approved", "#264dcd", approved_monthly),
        ChartSeries::new(
            "Applications",
            "#ea7a12",
            ACTIVE_APPLICATIONS_TREND.to_vec(),
        ),
    ];
    let bar_footer: String = format!(
        "{} approvals vs {} active applications in December",
        format_compact_number(approved_dec_total),
        format_compact_number(ACTIVE_APPLICATIONS_TREND[11])
    );

    // Recent Approvals and Approvals by Officer (SAMPLE DATA). Destination name and
    // color come from VISA_COUNTRIES so they always match the area chart; department
    // name and color come from DEPARTMENTS like the other officer lists.
    let approvals: Vec<Approval> = SAMPLE_APPROVALS
        .iter()
        .map(|a: &SampleApproval| -> Approval {
            let c: &VisaCountry = &VISA_COUNTRIES[a.country];
            Approval {
                client: a.client.to_string(),
                visa_type: a.visa_type.to_string(),
                destination: c.name.to_string(),
                destination_color: c.color.to_string(),
                officer: a.officer.to_string(),
                processing_days: a.processing_days,
                approved: a.approved.to_string(),
            }
        })
        .collect();
    let officer_approvals: Vec<OfficerApprovals> = SAMPLE_OFFICER_APPROVALS
        .iter()
        .map(|o: &SampleOfficerApprovals| -> OfficerApprovals {
            let d: &Department = &DEPARTMENTS[o.dept];
            OfficerApprovals {
                name: o.name.to_string(),
                department: d.name.to_string(),
                department_color: d.color.to_string(),
                approved_count: o.approved_count,
            }
        })
        .collect();

    // System Performance panel (PLACEHOLDER / SAMPLE DATA).
    let resource_labels: Vec<String> = RESOURCE_HOURS
        .iter()
        .map(|h: &&str| -> String { h.to_string() })
        .collect();
    let resource_full_labels: Vec<String> = RESOURCE_HOURS_FULL
        .iter()
        .map(|h: &&str| -> String { h.to_string() })
        .collect();
    let resource_series: Vec<ChartSeries> = SERVER_RESOURCES
        .iter()
        .map(|r: &ServerResource| -> ChartSeries {
            ChartSeries::new(r.name, r.color, r.hourly.to_vec())
        })
        .collect();
    let resource_axis_format: Callback<f64, String> =
        Callback::new(|v: f64| -> String { format!("{v:.0}%") });
    let resource_tip_format: Callback<f64, String> =
        Callback::new(|v: f64| -> String { format!("{v:.1}%") });
    let cpu: &ServerResource = &SERVER_RESOURCES[0];
    let (cpu_peak, cpu_peak_idx): (f64, usize) = cpu
        .hourly
        .iter()
        .enumerate()
        .max_by(|(_, a): &(usize, &f64), (_, b): &(usize, &f64)| {
            a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|(i, v): (usize, &f64)| -> (f64, usize) { (*v, i) })
        .unwrap_or((0.0, 0));
    let resource_footer: String = format!(
        "CPU peaked at {cpu_peak:.0}% at {}",
        RESOURCE_HOURS_FULL[cpu_peak_idx]
    );

    let log_series: Vec<ChartSeries> = LOG_VOLUMES
        .iter()
        .map(|s: &LogVolumeSeries| -> ChartSeries {
            ChartSeries::new(s.name, s.color, s.monthly.to_vec())
        })
        .collect();
    let log_axis_format: Callback<f64, String> =
        Callback::new(|v: f64| -> String { format_compact_number(v) });
    let log_tip_format: Callback<f64, String> = Callback::new(|v: f64| -> String {
        if v.fract() == 0.0 {
            format!("{:.0}", v)
        } else {
            format_compact_number(v)
        }
    });
    let errors_dec: f64 = LOG_VOLUMES[0].monthly[11];
    let errors_nov: f64 = LOG_VOLUMES[0].monthly[10];
    let errors_change_pct: f64 = if errors_nov > 0.0 {
        (errors_dec / errors_nov - 1.0) * 100.0
    } else {
        0.0
    };
    let log_footer: String = if errors_change_pct <= 0.0 {
        format!(
            "Errors down by {:.1}% this month",
            -errors_change_pct
        )
    } else {
        format!("Errors up by {errors_change_pct:.1}% this month")
    };
    let log_footer_icon: &'static str = if errors_change_pct <= 0.0 {
        icons::TRENDING_DOWN
    } else {
        icons::TRENDING_UP
    };
    let log_footer_note: String = format!(
        "{} errors, {} warns, {} info in December",
        format_compact_number(errors_dec),
        format_compact_number(LOG_VOLUMES[1].monthly[11]),
        format_compact_number(LOG_VOLUMES[2].monthly[11])
    );

    let fix_retry_series: Vec<ChartSeries> = vec![
        ChartSeries::new("Errors Fixed", "#0d9488", ERRORS_FIXED_MONTHLY.to_vec()),
        ChartSeries::new("Retries", "#ea7a12", RETRIES_MONTHLY.to_vec()),
    ];
    let fix_retry_footer: String = format!(
        "{} fixes vs {} retries in December",
        format_compact_number(ERRORS_FIXED_MONTHLY[11]),
        format_compact_number(RETRIES_MONTHLY[11])
    );

    let health_segments: Vec<RadialSegment> = HEALTH_SEGMENTS
        .iter()
        .map(|s: &HealthSegment| -> RadialSegment {
            RadialSegment::new(s.name, s.value, s.color)
        })
        .collect();
    let health_total: f64 = HEALTH_SEGMENTS
        .iter()
        .map(|s: &HealthSegment| -> f64 { s.value })
        .sum();
    let top_health: Option<&HealthSegment> =
        HEALTH_SEGMENTS
            .iter()
            .max_by(|a: &&HealthSegment, b: &&HealthSegment| {
                a.value
                    .partial_cmp(&b.value)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
    let health_footer: String = match top_health {
        Some(s) if health_total > 0.0 => format!(
            "{} accounts for {:.0}% of uptime share",
            s.name,
            s.value / health_total * 100.0
        ),
        _ => String::new(),
    };
    let health_footer_note: String = format!(
        "Segments sum to {health_total:.1}% uptime"
    );

    let system_logs: Vec<SystemLog> = SAMPLE_SYSTEM_LOGS
        .iter()
        .map(|l: &SampleSystemLog| -> SystemLog {
            SystemLog {
                time: l.time.to_string(),
                level: l.level,
                service: l.service.to_string(),
                message: l.message.to_string(),
                retries: l.retries,
            }
        })
        .collect();
    let retry_hotspots: Vec<RetryHotspot> = SAMPLE_RETRY_HOTSPOTS
        .iter()
        .map(|h: &SampleRetryHotspot| -> RetryHotspot {
            RetryHotspot {
                service: h.service.to_string(),
                category: h.category.to_string(),
                category_color: h.color.to_string(),
                retry_count: h.retry_count,
                last_failure: h.last_failure.to_string(),
            }
        })
        .collect();

    // Footer text worked out from the revenue data above.
    let last_total: f64 = totals.last().copied().unwrap_or(0.0);
    let prev_total: f64 = if totals.len() >= 2 {
        totals[totals.len() - 2]
    } else {
        0.0
    };
    let change_pct: f64 = if prev_total > 0.0 {
        (last_total / prev_total - 1.0) * 100.0
    } else {
        0.0
    };
    let total_footer: String = if change_pct >= 0.0 {
        format!("Trending up by {change_pct:.1}% this month")
    } else {
        format!("Trending down by {:.1}% this month", -change_pct)
    };
    let total_footer_icon: &'static str = if change_pct >= 0.0 {
        icons::TRENDING_UP
    } else {
        icons::TRENDING_DOWN
    };
    let top_dept: Option<&Department> =
        DEPARTMENTS
            .iter()
            .max_by(|a: &&Department, b: &&Department| {
                a.monthly[11]
                    .partial_cmp(&b.monthly[11])
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
    let dept_footer: String = match top_dept {
        Some(d) if last_total > 0.0 => format!(
            "{} leads with {:.0}% of December revenue",
            d.name,
            d.monthly[11] / last_total * 100.0
        ),
        _ => String::new(),
    };

    rsx! {
        section { class: "page page--overview",
            div { class: "page-header",
                h1 { class: "page-title", "Overview" }
                p { class: "page-sub", "Company-wide snapshot across departments and operations." }
            }
            // PLACEHOLDER DATA: example numbers only, until the dashboard API exists.
            div {
                class: "{grid_class}",
                style: "{grid_style}",

                // Phone deck: a sideways swipe moves to the next or previous card.
                // These do nothing on wider screens, where a swipe never starts.
                onpointerdown: move |evt: PointerEvent| {
                    if !evt.is_primary() {
                        return;
                    }
                    // A new press always starts fresh, even if the last swipe never
                    // got its "pointer up" (e.g. the window was resized in between).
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
                        // The button was let go somewhere we did not see (e.g. outside the window).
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
                        // Too short: the card springs back.
                        return;
                    }
                    // Swipe left shows the next card, swipe right the previous one.
                    let step: i64 = if dx < 0.0 { 1 } else { -1 };
                    let current: &'static str = *active_id.peek();
                    let target: Option<&'static str> = neighbour_card(&order.peek(), current, step);
                    if let Some(id) = target {
                        swipe_ended_at.set(js_sys::Date::now());
                        activate.call(id);
                    }
                },
                onpointercancel: move |_: PointerEvent| {
                    // The browser took over, e.g. to scroll the page up or down.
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
                            // The click right after a swipe would select the old card again.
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

            // Phone deck only (hidden on wider screens): one dot per card, in deck
            // order. Shows which card is in front and jumps to a card when tapped.
            div {
                class: "stat-deck-dots",
                role: "group",
                "aria-label": "Stat cards",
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

            if show_revenue {
                // PLACEHOLDER DATA: example numbers only, until the dashboard API exists.
                div { class: "chart-grid",
                    LineChart {
                        title: "Revenue by Department",
                        description: "Monthly revenue per department, January - December 2026",
                        tag: "Placeholder data",
                        labels: labels.clone(),
                        full_labels: full_labels.clone(),
                        series: dept_series,
                        format_value: axis_format,
                        format_tooltip: tip_format,
                        footer: dept_footer,
                        footer_note: "Example numbers, not live data",
                        footer_icon: icons::TRENDING_UP,
                    }
                    LineChart {
                        title: "Total Revenue",
                        description: "Monthly total, January - December 2026",
                        tag: "Placeholder data",
                        labels: labels.clone(),
                        full_labels: full_labels.clone(),
                        series: total_series,
                        format_value: axis_format,
                        format_tooltip: tip_format,
                        footer: total_footer,
                        footer_note: "Sum of all departments",
                        footer_icon: total_footer_icon,
                    }
                }
                // SAMPLE DATA: example rows only, until the transactions and agents APIs exist.
                div { class: "detail-grid",
                    RecentTransactions {
                        title: "Recent Transactions",
                        description: "Latest client payments, December 2026",
                        tag: "Sample data",
                        transactions,
                        // TODO: go to the transactions page once that route exists.
                        on_view_all: move |_: ()| {},
                    }
                    TopAgents {
                        title: "Top Agents",
                        description: "Revenue closed in December 2026",
                        tag: "Sample data",
                        agents,
                    }
                }
            }

            if show_leads {
                // PLACEHOLDER DATA: example numbers only, until the leads API exists.
                div { class: "chart-grid",
                    LineChart {
                        title: "New Leads by Source",
                        description: "Monthly new leads per source, January - December 2026",
                        tag: "Placeholder data",
                        labels: labels.clone(),
                        full_labels: full_labels.clone(),
                        series: lead_series,
                        format_value: leads_axis_format,
                        format_tooltip: leads_tip_format,
                        footer: source_footer,
                        footer_note: "Example numbers, not live data",
                        footer_icon: icons::TRENDING_UP,
                    }
                    FunnelChart {
                        title: "Lead Conversion Funnel",
                        description: "December 2026 leads by furthest stage reached",
                        tag: "Placeholder data",
                        stages: funnel_stages,
                        footer: funnel_footer,
                        footer_note: funnel_footer_note,
                        footer_icon: icons::BADGE_CHECK,
                    }
                }
                // SAMPLE DATA: example rows only, until the leads API exists.
                div { class: "detail-grid",
                    RecentLeads {
                        title: "Recent Leads",
                        description: "Latest enquiries, December 2026",
                        tag: "Sample data",
                        leads,
                        // TODO: go to the leads page once that route exists.
                        on_view_all: move |_: ()| {},
                    }
                    LeadConversions {
                        title: "Conversions by Agent",
                        description: "Leads converted in December 2026",
                        tag: "Sample data",
                        agents: lead_conversions,
                    }
                }
            }

            if show_applications {
                // PLACEHOLDER DATA: example numbers only, until the applications API exists.
                div { class: "chart-grid",
                    RadialChart {
                        title: "Applications by Stage",
                        description: "Share of active applications per pipeline stage",
                        tag: "Placeholder data",
                        segments: stage_segments,
                        center_label: "Active",
                        footer: stage_footer,
                        footer_note: stage_footer_note,
                        footer_icon: icons::TRENDING_UP,
                    }
                    LineChart {
                        title: "Active Applications Trend",
                        description: "Monthly active count, January - December 2026",
                        tag: "Placeholder data",
                        labels: labels.clone(),
                        full_labels: full_labels.clone(),
                        series: trend_series,
                        format_value: apps_axis_format,
                        format_tooltip: apps_tip_format,
                        footer: apps_trend_footer,
                        footer_note: "Matches the Active Applications card",
                        footer_icon: apps_trend_footer_icon,
                    }
                }
                // SAMPLE DATA: example rows only, until the applications API exists.
                div { class: "detail-grid",
                    NeedsAttention {
                        title: "Needs Attention",
                        description: "Applications past SLA or approaching a deadline",
                        tag: "Sample data",
                        items: attention_items,
                        // TODO: go to the applications page once that route exists.
                        on_view_all: move |_: ()| {},
                    }
                    Caseload {
                        title: "Caseload by Officer",
                        description: "Open applications assigned right now",
                        tag: "Sample data",
                        officers,
                    }
                }
            }

            if show_approved {
                // PLACEHOLDER DATA: example numbers only, until the approvals API exists.
                div { class: "chart-grid",
                    AreaChart {
                        title: "Approved Visas by Country",
                        description: "Monthly approved visas per destination, January - December 2026",
                        tag: "Placeholder data",
                        labels: labels.clone(),
                        full_labels: full_labels.clone(),
                        series: approved_series,
                        format_value: approved_axis_format,
                        format_tooltip: approved_tip_format.clone(),
                        footer: approved_footer,
                        footer_note: approved_footer_note,
                        footer_icon: approved_footer_icon,
                    }
                    BarChart {
                        title: "Approved vs Applications",
                        description: "Monthly approved visas and active applications, January - December 2026",
                        tag: "Placeholder data",
                        labels: labels.clone(),
                        full_labels: full_labels.clone(),
                        series: bar_series,
                        format_value: apps_axis_format,
                        format_tooltip: approved_tip_format,
                        footer: bar_footer,
                        footer_note: "Approved is the sum of all destination countries",
                        footer_icon: approved_footer_icon,
                    }
                }
                // SAMPLE DATA: example rows only, until the approvals API exists.
                div { class: "detail-grid",
                    RecentApprovals {
                        title: "Recent Approvals",
                        description: "Latest approved visas, December 2026",
                        tag: "Sample data",
                        approvals,
                        // TODO: go to the approvals page once that route exists.
                        on_view_all: move |_: ()| {},
                    }
                    ApprovalsByOfficer {
                        title: "Approvals by Officer",
                        description: "Visas approved in December 2026",
                        tag: "Sample data",
                        officers: officer_approvals,
                    }
                }
            }

            if show_performance {
                // PLACEHOLDER DATA: example numbers only, until the metrics / logs API exists.
                div { class: "chart-grid",
                    LineChart {
                        title: "Server Resources",
                        description: "CPU, memory and disk utilization over the last 24 hours",
                        tag: "Placeholder data",
                        labels: resource_labels,
                        full_labels: resource_full_labels,
                        series: resource_series,
                        format_value: resource_axis_format,
                        format_tooltip: resource_tip_format,
                        footer: resource_footer,
                        footer_note: "Two-hour buckets, percent used",
                        footer_icon: icons::ACTIVITY,
                    }
                    AreaChart {
                        title: "Error vs Info Logs",
                        description: "Monthly log volume by level, January - December 2026",
                        tag: "Placeholder data",
                        labels: labels.clone(),
                        full_labels: full_labels.clone(),
                        series: log_series,
                        format_value: log_axis_format.clone(),
                        format_tooltip: log_tip_format.clone(),
                        footer: log_footer,
                        footer_note: log_footer_note,
                        footer_icon: log_footer_icon,
                    }
                }
                div { class: "chart-grid",
                    BarChart {
                        title: "Errors Fixed vs Retries",
                        description: "Monthly errors fixed and retry attempts, January - December 2026",
                        tag: "Placeholder data",
                        labels,
                        full_labels,
                        series: fix_retry_series,
                        format_value: log_axis_format,
                        format_tooltip: log_tip_format,
                        footer: fix_retry_footer,
                        footer_note: "Retries include background jobs and webhooks",
                        footer_icon: icons::ACTIVITY,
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
                // SAMPLE DATA: example rows only, until the logs / retries APIs exist.
                div { class: "detail-grid",
                    SystemLogs {
                        title: "Realtime System Logs",
                        description: "Latest events across API, workers and data stores",
                        tag: "Sample data",
                        logs: system_logs,
                        // TODO: go to the system logs page once that route exists.
                        on_view_all: move |_: ()| {},
                    }
                    RetryHotspots {
                        title: "Retry Hotspots",
                        description: "Services with the most retries today",
                        tag: "Sample data",
                        hotspots: retry_hotspots,
                    }
                }
            }
        }
    }
}
