use dioxus::prelude::*;

use crate::access::use_access;
use crate::components::avatar::Avatar;
use crate::components::bar_chart::BarChart;
use crate::components::buttons::{PrimaryButton, SecondaryButton};
use crate::components::calendar::{hour_later, CalEvent, CalendarView};
use crate::components::funnel_chart::{FunnelChart, FunnelStage};
use crate::components::icons;
use crate::components::lead_board::LeadBoard;
use crate::components::line_chart::{format_compact_number, ChartSeries};
use crate::components::page_toolbar::PageToolbar;
use crate::components::portal_form::{AreaField, CheckField, Notice, SelectField, TextField};
use crate::components::record_table::{Cell, FilterBar, LeadActionBar, RecordTable, TableRow};
use crate::components::stat_card::{StatAccent, StatCard};
use crate::components::topbar::use_shell_search;
use crate::hooks::use_auth::use_auth;
use crate::routes::Route;
use crate::state::{restore_order, use_workspace, CalendarItem, Lead, LEAD_STAGES};

fn officers(ws: &crate::state::Workspace) -> Vec<(String, String)> {
    let mut people = vec![("".into(), "Unassigned".into())];
    people.extend(ws.people("case_officer"));
    people
}

fn looks_like_email(value: &str) -> bool {
    let value = value.trim();
    if value.contains(' ') {
        return false;
    }
    let Some((local, domain)) = value.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && !domain.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
}

/// How many officer faces show before the rest collapse into +N.
const OFFICER_FACES: usize = 4;

struct ActiveOfficer {
    id: String,
    name: String,
}

/// Case officers who still have an open lead on the board.
fn active_officers(leads: &[crate::leads_api::BoardLead]) -> Vec<ActiveOfficer> {
    let mut seen = Vec::new();
    let mut officers = Vec::new();
    for lead in leads {
        if lead.assigned_to.is_empty() || lead.stage == "Converted" || lead.stage == "Lost" {
            continue;
        }
        if seen.iter().any(|id: &String| id == &lead.assigned_to) {
            continue;
        }
        seen.push(lead.assigned_to.clone());
        let name = if lead.assignee_name.is_empty() {
            "Case officer".to_owned()
        } else {
            lead.assignee_name.clone()
        };
        officers.push(ActiveOfficer {
            id: lead.assigned_to.clone(),
            name,
        });
    }
    officers
}

fn local_duplicates(
    leads: &[crate::leads_api::BoardLead],
    email: &str,
    phone: &str,
) -> Vec<String> {
    let email = email.trim().to_ascii_lowercase();
    let phone = phone.trim().to_owned();
    leads
        .iter()
        .filter(|lead| {
            (!email.is_empty() && lead.email.to_ascii_lowercase() == email)
                || (!phone.is_empty() && lead.phone == phone)
        })
        .map(|lead| lead.lead_no.clone())
        .collect()
}

fn named_options(items: &[&str]) -> Vec<(String, String)> {
    items
        .iter()
        .map(|item| ((*item).to_owned(), (*item).to_owned()))
        .collect()
}

fn lead_matches(lead: &crate::leads_api::BoardLead, query: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    let needle = query.to_ascii_lowercase();
    lead.name().to_ascii_lowercase().contains(&needle)
        || lead.source.to_ascii_lowercase().contains(&needle)
}

const LEAD_STAT_IDS: &[&str] = &["open-leads", "average-score", "unassigned", "converted"];
const LEAD_STAT_ORDER_KEY: &str = "wise.leads.statOrder";

fn lead_stat_storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

fn read_lead_stat_order() -> Option<String> {
    lead_stat_storage()?.get_item(LEAD_STAT_ORDER_KEY).ok()?
}

fn save_lead_stat_order(order: &[&str]) {
    if let Some(storage) = lead_stat_storage() {
        let _ = storage.set_item(LEAD_STAT_ORDER_KEY, &order.join(","));
    }
}

fn move_lead_stat(order: &mut Vec<&'static str>, from: &str, to: &str) {
    let from_index = order.iter().position(|id| *id == from);
    let to_index = order.iter().position(|id| *id == to);
    if let (Some(from_index), Some(to_index)) = (from_index, to_index) {
        if from_index != to_index {
            let moved = order.remove(from_index);
            order.insert(to_index, moved);
        }
    }
}

fn shift_lead_stat(order: &mut Vec<&'static str>, id: &str, step: i32) {
    if let Some(index) = order.iter().position(|current| *current == id) {
        let target = index as i64 + step as i64;
        if target >= 0 && (target as usize) < order.len() {
            order.swap(index, target as usize);
        }
    }
}

struct LeadStat {
    id: &'static str,
    title: &'static str,
    value: String,
    icon: &'static str,
    accent: StatAccent,
}

#[component]
pub fn SalesLeads(
    /// Shows the stage graphs under the summary cards (Lead management -> Leads only).
    #[props(default)]
    show_graphs: bool,
) -> Element {
    let nav = navigator();
    let access = use_access();
    let auth = use_auth();
    let counts = crate::leads_api::use_new_lead_refresh();
    let mut board = use_signal(crate::leads_api::KanbanPage::default);
    let mut board_loading = use_signal(|| true);
    let mut reload = use_signal(|| 0u32);
    let mut saving = use_signal(|| false);
    let mut view = use_signal(|| "Board".to_owned());
    let mut entry_open = use_signal(|| false);
    let mut first = use_signal(String::new);
    let mut last = use_signal(String::new);
    let mut email = use_signal(String::new);
    let mut phone = use_signal(String::new);
    let mut source = use_signal(|| "Website".to_owned());
    let mut interest = use_signal(|| "Student Visa".to_owned());
    let mut schedule_on = use_signal(crate::leads_api::manila_today);
    let mut starts_at = use_signal(|| "09:00".to_owned());
    let mut fsw = use_signal(|| false);
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let mut force = use_signal(|| false);
    let mut mode = use_signal(|| "All".to_owned());
    let mut officer_filter = use_signal(String::new);
    let mut board_chip = use_signal(String::new);
    let mut faces_open = use_signal(|| false);
    let mut stat_order =
        use_signal(|| restore_order(read_lead_stat_order().as_deref(), LEAD_STAT_IDS));
    let mut dragging_stat = use_signal(|| None::<&'static str>);
    let mut drop_stat = use_signal(|| None::<&'static str>);

    let _needle = use_shell_search().get();
    use_effect(move || {
        let _tick = reload();
        let _live = counts.generation();
        let filter = crate::leads_api::KanbanFilter {
            search: use_shell_search().get(),
            officer: officer_filter(),
            chip: board_chip(),
        };
        let Some(token) = auth.session().map(|session| session.access_token) else {
            board_loading.set(false);
            return;
        };
        spawn(async move {
            match crate::leads_api::fetch_kanban(&token, &filter).await {
                Ok(rows) => board.set(rows),
                Err(message) => {
                    tone.set("error");
                    notice.set(message);
                }
            }
            board_loading.set(false);
        });
    });

    let page = board();
    let loaded = page.leads.clone();
    let officers = active_officers(&loaded);
    let face_limit = if faces_open() {
        officers.len()
    } else {
        OFFICER_FACES.min(officers.len())
    };
    let hidden_officers = officers.len().saturating_sub(face_limit);
    let needle = use_shell_search().get();
    let selected_officer = officer_filter();
    let chip = board_chip();
    let open_leads: usize = page
        .totals
        .iter()
        .filter(|total| total.stage != "Converted" && total.stage != "Lost")
        .map(|total| total.total as usize)
        .sum();
    let all_leads: i64 = page.totals.iter().map(|total| i64::from(total.total)).sum();
    let board_avg = if all_leads == 0 {
        0
    } else {
        (page
            .totals
            .iter()
            .map(|total| i64::from(total.average_score) * i64::from(total.total))
            .sum::<i64>()
            / all_leads) as i32
    };
    let unassigned_count: usize = page
        .totals
        .iter()
        .map(|total| total.unassigned as usize)
        .sum();
    let converted_count: usize = page
        .totals
        .iter()
        .filter(|total| total.stage == "Converted")
        .map(|total| total.total as usize)
        .sum();

    let mut list_leads = loaded.clone();
    if mode() == "Top 50" {
        list_leads.sort_by(|a, b| b.score.cmp(&a.score));
        list_leads.truncate(50);
    } else if mode() == "Assignments" {
        list_leads.retain(|lead| !lead.assigned_to.is_empty());
    } else if mode() == "Engagements" {
        list_leads.clear();
    }
    let rows: Vec<TableRow> = list_leads
        .iter()
        .map(|lead| TableRow {
            id: lead.id.clone(),
            cells: vec![
                Cell::text(lead.name()),
                Cell::text(lead.score.to_string()),
                Cell::text(if lead.created_by_name.trim().is_empty() {
                    "—".to_owned()
                } else {
                    lead.created_by_name.clone()
                }),
                Cell::text(if lead.assignee_name.is_empty() {
                    "Unassigned".to_owned()
                } else {
                    lead.assignee_name.clone()
                }),
                Cell::text(String::new()),
                Cell::text("0".to_owned()),
                Cell::badge(lead.stage.clone()),
            ],
        })
        .collect();
    let export_source: Vec<_> = if view() == "Board" {
        loaded.clone()
    } else {
        list_leads.clone()
    };
    let export_rows: Vec<Vec<String>> = export_source
        .iter()
        .map(|lead| {
            vec![
                lead.name(),
                lead.score.to_string(),
                if lead.created_by_name.trim().is_empty() {
                    "—".to_owned()
                } else {
                    lead.created_by_name.clone()
                },
                if lead.assignee_name.is_empty() {
                    "Unassigned".to_owned()
                } else {
                    lead.assignee_name.clone()
                },
                String::new(),
                "0".to_owned(),
                lead.stage.clone(),
            ]
        })
        .collect();
    // Marketing users can add leads on Marketing Leads, so they keep that action
    // on Lead management -> Leads. /sales/leads keeps its original rule.
    let can_add = access.admin || access.sales_manager || (show_graphs && access.marketing);
    let sources = crate::leads_api::source_options();
    let interests = named_options(&[
        "Student Visa",
        "Tourist Visa",
        "Work Permit",
        "Study Program",
        "Permanent Residence",
    ]);
    let lead_stats: Vec<LeadStat> = stat_order()
        .iter()
        .filter_map(|id| {
            let (title, value, icon, accent) = match *id {
                "open-leads" => (
                    "Open leads",
                    open_leads.to_string(),
                    icons::USERS,
                    StatAccent::Blue,
                ),
                "average-score" => (
                    "Average score",
                    board_avg.to_string(),
                    icons::CHART_COLUMN,
                    StatAccent::Purple,
                ),
                "unassigned" => (
                    "Unassigned",
                    unassigned_count.to_string(),
                    icons::USER,
                    StatAccent::Orange,
                ),
                "converted" => (
                    "Converted",
                    converted_count.to_string(),
                    icons::BADGE_CHECK,
                    StatAccent::Teal,
                ),
                _ => return None,
            };
            Some(LeadStat {
                id,
                title,
                value,
                icon,
                accent,
            })
        })
        .collect();
    let stage_total = |name: &str| -> (f64, f64) {
        page.totals
            .iter()
            .find(|t: &&crate::leads_api::StageTotal| t.stage.eq_ignore_ascii_case(name))
            .map(|t: &crate::leads_api::StageTotal| (f64::from(t.total), f64::from(t.unassigned)))
            .unwrap_or((0.0, 0.0))
    };
    let chart_labels: Vec<String> = LEAD_STAGES
        .iter()
        .map(|s: &&str| -> String { (*s).to_owned() })
        .collect();
    let stage_total_values: Vec<f64> = LEAD_STAGES
        .iter()
        .map(|s: &&str| -> f64 { stage_total(s).0 })
        .collect();
    let stage_unassigned_values: Vec<f64> = LEAD_STAGES
        .iter()
        .map(|s: &&str| -> f64 { stage_total(s).1 })
        .collect();
    let stage_bar_series: Vec<ChartSeries> = vec![
        ChartSeries {
            name: "Total leads".to_owned(),
            color: "var(--chart-blue)".to_owned(),
            data: stage_total_values,
        },
        ChartSeries {
            name: "Unassigned".to_owned(),
            color: "var(--chart-orange)".to_owned(),
            data: stage_unassigned_values,
        },
    ];
    let lost_count = stage_total("Lost").0 as i64;
    let funnel_stages: Vec<FunnelStage> = vec![
        FunnelStage::new("New", "new", stage_total("New").0, "var(--chart-blue)"),
        FunnelStage::new(
            "Contacted",
            "contacted",
            stage_total("Contacted").0,
            "var(--chart-purple)",
        ),
        FunnelStage::new(
            "Qualified",
            "qualified",
            stage_total("Qualified").0,
            "var(--chart-orange)",
        ),
        FunnelStage::new(
            "Converted",
            "converted",
            stage_total("Converted").0,
            "var(--chart-teal)",
        ),
    ];
    let bar_footer = format!(
        "{} leads across {} stages",
        format_compact_number(all_leads as f64),
        LEAD_STAGES.len()
    );
    let bar_footer_note = format!("Average score: {board_avg} · Unassigned: {unassigned_count}");
    let funnel_footer = if all_leads > 0 {
        let pct = (converted_count as f64 / all_leads as f64) * 100.0;
        format!("{pct:.1}% of leads converted ({converted_count})")
    } else {
        "No leads in the current view".to_owned()
    };
    let funnel_footer_note = format!("Lost: {lost_count} · Open: {open_leads}");
    rsx! {
        section { class: "portal-stack lead-page",
            div { class: "lead-board-bar",
                div { class: "page-header",
                    h1 { class: "page-title", "Leads" }
                    p { class: "page-sub",
                        if view() == "Board" {
                            "Drag a card to change its stage."
                        } else {
                            "Listings, assignments, engagements, and the top 50 by score."
                        }
                    }
                }
                FilterBar {
                    options: vec!["Board".into(), "List".into()],
                    current: view(),
                    on_pick: move |value| view.set(value),
                }
            }

            if view() == "Board" {
                div { class: "lead-metrics",
                    for stat in lead_stats {
                        StatCard {
                            key: "{stat.id}",
                            id: stat.id,
                            title: stat.title.to_owned(),
                            value: stat.value.clone(),
                            loading: board_loading(),
                            icon: stat.icon,
                            accent: stat.accent,
                            dragging: dragging_stat() == Some(stat.id),
                            drop_target: drop_stat() == Some(stat.id)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            && dragging_stat().is_some()
                                && dragging_stat() != Some(stat.id),
                            on_activate: move |_| {},
                            on_drag_start: move |id: &'static str| {
                                dragging_stat.set(Some(id));
                                drop_stat.set(None);
                            },
                            on_drag_over: move |id: &'static str| {
                                if dragging_stat.peek().is_some() && *drop_stat.peek() != Some(id) {
                                    drop_stat.set(Some(id));
                                }
                            },
                            on_drop: move |id: &'static str| {
                                if let Some(from) = *dragging_stat.peek() {
                                    move_lead_stat(&mut stat_order.write(), from, id);
                                    save_lead_stat_order(&stat_order.read());
                                }
                                dragging_stat.set(None);
                                drop_stat.set(None);
                            },
                            on_drag_end: move |_| {
                                dragging_stat.set(None);
                                drop_stat.set(None);
                            },
                            on_move: move |(id, step): (&'static str, i32)| {
                                shift_lead_stat(&mut stat_order.write(), id, step);
                                save_lead_stat_order(&stat_order.read());
                            },
                        }
                    }
                }
                if show_graphs {
                    if board_loading() {
                        div {
                            class: "chart-grid lead-mgmt-charts",
                            "aria-busy": "true",
                            "aria-label": "Loading lead charts",
                            figure { class: "line-chart bar-chart chart-skeleton-card",
                                figcaption { class: "line-chart-head",
                                    div { class: "line-chart-head-text",
                                        span { class: "kanban-skeleton chart-skeleton-title" }
                                        span { class: "kanban-skeleton chart-skeleton-desc" }
                                    }
                                }
                                div {
                                    class: "chart-skeleton-bars",
                                    "aria-hidden": "true",
                                    for (idx , pct) in [68, 42, 86, 54, 74, 36, 62, 48].iter().enumerate() {
                                        div {
                                            key: "{idx}",
                                            class: "chart-skeleton-bar-col",
                                            span {
                                                class: "kanban-skeleton chart-skeleton-bar",
                                                style: "height: {pct}%",
                                            }
                                            span { class: "kanban-skeleton chart-skeleton-tick" }
                                        }
                                    }
                                }
                                div { class: "line-chart-footer",
                                    span { class: "kanban-skeleton chart-skeleton-foot-main" }
                                    span { class: "kanban-skeleton chart-skeleton-foot-note" }
                                }
                            }
                            figure { class: "line-chart funnel-chart chart-skeleton-card",
                                figcaption { class: "line-chart-head",
                                    div { class: "line-chart-head-text",
                                        span { class: "kanban-skeleton chart-skeleton-title" }
                                        span { class: "kanban-skeleton chart-skeleton-desc" }
                                    }
                                }
                                div {
                                    class: "chart-skeleton-funnel",
                                    "aria-hidden": "true",
                                    for (idx , pct) in [96, 74, 52, 32].iter().enumerate() {
                                        div {
                                            key: "{idx}",
                                            class: "chart-skeleton-funnel-row",
                                            span { class: "kanban-skeleton chart-skeleton-funnel-label" }
                                            span { class: "chart-skeleton-funnel-track",
                                                span {
                                                    class: "kanban-skeleton chart-skeleton-funnel-bar",
                                                    style: "width: {pct}%",
                                                }
                                            }
                                            span { class: "kanban-skeleton chart-skeleton-funnel-val" }
                                        }
                                    }
                                }
                                div { class: "line-chart-footer",
                                    span { class: "kanban-skeleton chart-skeleton-foot-main" }
                                    span { class: "kanban-skeleton chart-skeleton-foot-note" }
                                }
                            }
                        }
                    } else if !page.totals.is_empty() {
                        div { class: "chart-grid lead-mgmt-charts",
                            BarChart {
                                title: "Leads by stage".to_owned(),
                                description: "Live per-stage totals and unassigned count".to_owned(),
                                labels: chart_labels.clone(),
                                full_labels: chart_labels,
                                series: stage_bar_series,
                                footer: bar_footer,
                                footer_note: bar_footer_note,
                                footer_icon: icons::CHART_COLUMN,
                            }
                            FunnelChart {
                                title: "Pipeline funnel".to_owned(),
                                description: "Active progression from New through Converted".to_owned(),
                                stages: funnel_stages,
                                footer: funnel_footer,
                                footer_note: funnel_footer_note,
                                footer_icon: icons::TRENDING_UP,
                            }
                        }
                    }
                }
                div { class: "lead-board-tools",
                    if !officers.is_empty() {
                        div {
                            class: "officer-stack",
                            aria_label: "Case officers working open leads",
                            for (index , officer) in officers.iter().take(face_limit).enumerate() {
                                button {
                                    key: "{officer.id}",
                                    r#type: "button",
                                    class: if selected_officer == officer.id { "officer-stack-btn is-active" } else { "officer-stack-btn" },
                                    title: "{officer.name}",
                                    aria_label: "Show leads for {officer.name}",
                                    aria_pressed: selected_officer == officer.id,
                                    onclick: {
                                        let id = officer.id.clone();
                                        move |_| {
                                            if officer_filter() == id {
                                                officer_filter.set(String::new());
                                            } else {
                                                officer_filter.set(id.clone());
                                            }
                                        }
                                    },
                                    Avatar { name: officer.name.clone(), index }
                                }
                            }
                            if hidden_officers > 0 {
                                button {
                                    r#type: "button",
                                    class: "officer-stack-more",
                                    title: "Show every case officer",
                                    aria_label: "{hidden_officers} more case officers",
                                    onclick: move |_| faces_open.set(true),
                                    "+{hidden_officers}"
                                }
                            }
                        }
                    }
                }
                div {
                    class: "lead-chip-row",
                    role: "group",
                    aria_label: "Filter the board",
                    button {
                        r#type: "button",
                        class: if chip.is_empty() { "lead-filter-chip is-active" } else { "lead-filter-chip" },
                        aria_pressed: chip.is_empty(),
                        onclick: move |_| board_chip.set(String::new()),
                        "All"
                    }
                    button {
                        r#type: "button",
                        class: if chip == "unassigned" { "lead-filter-chip is-active" } else { "lead-filter-chip" },
                        aria_pressed: chip == "unassigned",
                        onclick: move |_| {
                            if board_chip() == "unassigned" {
                                board_chip.set(String::new());
                            } else {
                                board_chip.set("unassigned".into());
                            }
                        },
                        "Unassigned"
                    }
                    button {
                        r#type: "button",
                        class: if chip == "fsw" { "lead-filter-chip is-active" } else { "lead-filter-chip" },
                        aria_pressed: chip == "fsw",
                        onclick: move |_| {
                            if board_chip() == "fsw" {
                                board_chip.set(String::new());
                            } else {
                                board_chip.set("fsw".into());
                            }
                        },
                        "FSW"
                    }
                    button {
                        r#type: "button",
                        class: if chip == "score" { "lead-filter-chip is-active" } else { "lead-filter-chip" },
                        aria_pressed: chip == "score",
                        onclick: move |_| {
                            if board_chip() == "score" {
                                board_chip.set(String::new());
                            } else {
                                board_chip.set("score".into());
                            }
                        },
                        "Score 70+"
                    }
                }
                {
                    let shown: Vec<_> = loaded
                        .iter()
                        .filter(|lead| {
                            selected_officer.is_empty() || lead.assigned_to == selected_officer
                        })
                        .filter(|lead| lead_matches(lead, &needle))
                        .filter(|lead| match chip.as_str() {
                            "unassigned" => lead.assigned_to.is_empty(),
                            "fsw" => lead.is_fsw,
                            "score" => lead.score >= 70,
                            _ => true,
                        })
                        .cloned()
                        .collect();
                    rsx! {
                        LeadBoard {
                            leads: shown,
                            totals: page.totals.clone(),
                            loading: board_loading(),
                            on_open: {
                                let access = access.clone();
                                move |id: String| {
                                    nav.push(
                                        crate::views::staff::lead_management::lead_detail_route(&access, id),
                                    );
                                }
                            },
                            on_error: move |message: String| {
                                tone.set("error");
                                notice.set(message);
                            },
                        }
                    }
                }
            } else {
                PageToolbar {
                    title: "Sales leads".to_owned(),
                    subtitle: "Listings, assignments, engagements, and the top 50 by score.".to_owned(),
                    export_name: "sales-leads".to_owned(),
                    export_headers: vec![
                        "Name".into(),
                        "Score".into(),
                        "Captured by".into(),
                        "Assigned to".into(),
                        "Schedule".into(),
                        "Engagements".into(),
                        "Stage".into(),
                    ],
                    export_rows: export_rows.clone(),
                    show_exports: false,
                }
                FilterBar {
                    options: vec!["All".into(), "Assignments".into(), "Engagements".into(), "Top 50".into()],
                    current: mode(),
                    on_pick: move |value| mode.set(value),
                }
                RecordTable {
                    columns: vec![
                        "Name".into(),
                        "Score".into(),
                        "Captured by".into(),
                        "Assigned to".into(),
                        "Schedule".into(),
                        "Engagements".into(),
                        "Stage".into(),
                    ],
                    rows,
                    on_open: {
                        let access = access.clone();
                        move |id: String| {
                            nav.push(
                                crate::views::staff::lead_management::lead_detail_route(&access, id),
                            );
                        }
                    },
                }
            }
            if can_add && !entry_open() && !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            if can_add {
                LeadActionBar {
                    title: "Leads".to_owned(),
                    export_name: "sales-leads".to_owned(),
                    export_headers: vec![
                        "Name".into(),
                        "Score".into(),
                        "Captured by".into(),
                        "Assigned to".into(),
                        "Schedule".into(),
                        "Engagements".into(),
                        "Stage".into(),
                    ],
                    export_rows,
                    on_add: move |_| {
                        notice.set(String::new());
                        force.set(false);
                        entry_open.set(true);
                    },
                }
            }
            if can_add && entry_open() {
                div {
                    class: "lead-modal-scrim",
                    onclick: move |_| {
                        entry_open.set(false);
                        force.set(false);
                        if tone() != "ok" {
                            notice.set(String::new());
                        }
                    },
                    onkeydown: move |event: KeyboardEvent| {
                        if event.key() == Key::Escape {
                            event.prevent_default();
                            entry_open.set(false);
                            force.set(false);
                            if tone() != "ok" {
                                notice.set(String::new());
                            }
                        }
                    },
                    div {
                        class: "lead-modal",
                        role: "dialog",
                        aria_modal: "true",
                        aria_labelledby: "lead-entry-title",
                        tabindex: "-1",
                        autofocus: true,
                        onclick: move |event: MouseEvent| event.stop_propagation(),
                        div { class: "lead-modal-head",
                            h2 { id: "lead-entry-title", "New lead" }
                        }
                        if !notice().is_empty() {
                            Notice { tone: tone(), text: notice() }
                        }
                        div { class: "portal-form",
                            TextField {
                                label: "First name".to_owned(),
                                value: first(),
                                on_input: move |value| first.set(value),
                            }
                            TextField {
                                label: "Last name".to_owned(),
                                value: last(),
                                on_input: move |value| last.set(value),
                            }
                            TextField {
                                label: "Email".to_owned(),
                                value: email(),
                                input_type: "email".to_owned(),
                                placeholder: "name@company.com".to_owned(),
                                on_input: move |value| {
                                    force.set(false);
                                    email.set(value);
                                },
                            }
                            TextField {
                                label: "Phone".to_owned(),
                                value: phone(),
                                on_input: move |value| {
                                    force.set(false);
                                    phone.set(value);
                                },
                            }
                            SelectField {
                                label: "Source".to_owned(),
                                value: source(),
                                options: sources.clone(),
                                on_input: move |value| source.set(value),
                            }
                            SelectField {
                                label: "Interest".to_owned(),
                                value: interest(),
                                options: interests.clone(),
                                on_input: move |value| interest.set(value),
                            }
                            TextField {
                                label: "Date".to_owned(),
                                value: schedule_on(),
                                input_type: "date".to_owned(),
                                on_input: move |value| schedule_on.set(value),
                            }
                            TextField {
                                label: "Start".to_owned(),
                                value: starts_at(),
                                input_type: "time".to_owned(),
                                on_input: move |value| starts_at.set(value),
                            }
                            CheckField {
                                label: "FSW lead".to_owned(),
                                checked: fsw(),
                                on_change: move |value| fsw.set(value),
                            }
                        }
                        div { class: "portal-inline lead-modal-actions",
                            PrimaryButton {
                                disabled: saving(),
                                onclick: move |_| {
                                    if saving() {
                                        return;
                                    }
                                    let dupes = local_duplicates(&board().leads, &email(), &phone());
                                    if !dupes.is_empty() && !force() {
                                        force.set(true);
                                        tone.set("warn");
                                        notice
                                            .set(
                                                format!(
                                                    "Possible duplicate: {}. Press Create again to save it anyway.",
                                                    dupes.join(", "),
                                                ),
                                            );
                                        return;
                                    }
                                    if first().trim().is_empty() || last().trim().is_empty() {
                                        tone.set("error");
                                        notice.set("First name and last name are required.".to_owned());
                                        return;
                                    }
                                    if !looks_like_email(&email()) {
                                        tone.set("error");
                                        notice.set("A valid email is required.".to_owned());
                                        return;
                                    }
                                    let Some(token) = auth.session().map(|session| session.access_token) else {
                                        tone.set("error");
                                        notice.set("Sign in to continue.".to_owned());
                                        return;
                                    };
                                    let body = serde_json::json!(
                                        { "first_name" : first().trim(), "last_name" : last().trim(), "email" :
                                        email().trim(), "phone" : phone().trim(), "source" : source(), "interest" :
                                        interest(), "is_fsw" : fsw(), "schedule_on" : schedule_on(), "starts_at" :
                                        starts_at(), "confirm_duplicate" : force(), }
                                    );
                                    saving.set(true);
                                    spawn(async move {
                                        match crate::leads_api::create_lead(&token, body).await {
                                            Ok(saved) => {
                                                entry_open.set(false);
                                                force.set(false);
                                                tone.set("ok");
                                                notice
                                                    .set(
                                                        if saved.assignment_note.is_empty() {
                                                            "Lead saved.".to_owned()
                                                        } else {
                                                            saved.assignment_note
                                                        },
                                                    );
                                                first.set(String::new());
                                                last.set(String::new());
                                                email.set(String::new());
                                                phone.set(String::new());
                                                source.set("Website".to_owned());
                                                interest.set("Student Visa".to_owned());
                                                schedule_on.set(crate::leads_api::manila_today());
                                                starts_at.set("09:00".to_owned());
                                                fsw.set(false);
                                                reload.with_mut(|tick| *tick += 1);
                                                counts.bump();
                                            }
                                            Err(error) => {
                                                if error.status == 409 {
                                                    force.set(true);
                                                    tone.set("warn");
                                                } else {
                                                    tone.set("error");
                                                }
                                                notice.set(error.message);
                                            }
                                        }
                                        saving.set(false);
                                    });
                                },
                                "Create lead"
                            }
                            SecondaryButton {
                                onclick: move |_| {
                                    entry_open.set(false);
                                    force.set(false);
                                    if tone() != "ok" {
                                        notice.set(String::new());
                                    }
                                },
                                "Cancel"
                            }
                        }
                    }
                }
            }
        }
    }
}

fn shown(value: &str) -> String {
    let value = value.trim();
    if value.is_empty() {
        "—".to_owned()
    } else {
        value.replace('_', " ")
    }
}

fn shown_partner(name: &str, kind: &str) -> String {
    let name = name.trim();
    if name.is_empty() {
        return "—".to_owned();
    }
    let kind = match kind.trim() {
        "school" => "School",
        "company" => "Company",
        other if other.is_empty() => return name.to_owned(),
        other => other,
    };
    format!("{name} ({kind})")
}

fn shown_time(value: &str) -> String {
    let value = value.trim();
    if value.is_empty() {
        "—".to_owned()
    } else {
        value.trim_end_matches('Z').replace('T', " ")
    }
}

#[derive(Clone, PartialEq)]
struct ProfileItem {
    sort: String,
    time: String,
    title: String,
    detail: String,
}

fn schedule_title(starts_at: &str, ends_at: &str) -> String {
    let start = shown_time(starts_at);
    let end = shown_time(ends_at);
    match (start.split_once(' '), end.split_once(' ')) {
        (Some((start_date, start_clock)), Some((end_date, end_clock)))
            if start_date == end_date =>
        {
            format!("{start_clock} – {end_clock}")
        }
        _ => format!("{start} – {end}"),
    }
}

fn activity(row: &crate::leads_api::LeadRecord) -> Vec<ProfileItem> {
    let mut items = Vec::new();
    for item in &row.comments {
        let time = shown_time(&item.created_at);
        items.push(ProfileItem {
            sort: time.clone(),
            time,
            title: item.body.clone(),
            detail: shown(&item.author),
        });
    }
    for item in &row.assignments {
        let from = if item.from_name.trim().is_empty() {
            "Unassigned".to_owned()
        } else {
            item.from_name.clone()
        };
        let time = shown_time(&item.assigned_at);
        items.push(ProfileItem {
            sort: time.clone(),
            time,
            title: format!("{from} → {}", shown(&item.to_name)),
            detail: format!("{} · by {}", shown(&item.reason), shown(&item.assigned_by)),
        });
    }
    for item in &row.schedules {
        let time = shown_time(&item.starts_at);
        items.push(ProfileItem {
            sort: time.clone(),
            time,
            title: schedule_title(&item.starts_at, &item.ends_at),
            detail: format!(
                "{} · {} · {} · {}",
                shown(&item.officer),
                shown(&item.status),
                shown(&item.location),
                shown(&item.notes),
            ),
        });
    }
    for item in &row.engagements {
        let time = shown_time(&item.occurred_at);
        items.push(ProfileItem {
            sort: time.clone(),
            time,
            title: item.summary.clone(),
            detail: format!("{} · {}", shown(&item.kind), shown(&item.staff)),
        });
    }
    for item in &row.events {
        let time = shown_time(&item.registered_at);
        items.push(ProfileItem {
            sort: time.clone(),
            time,
            title: item.name.clone(),
            detail: if item.attended {
                "Attended".to_owned()
            } else {
                "Registered".to_owned()
            },
        });
    }
    items.sort_by(|left, right| right.sort.cmp(&left.sort));
    items
}

#[component]
fn ProfileFacts(rows: Vec<(String, String)>) -> Element {
    rsx! {
        div { class: "lead-profile-fields",
            for (index , row) in rows.iter().enumerate() {
                div { key: "{index}", class: "lead-profile-row",
                    span { class: "lead-profile-label", "{row.0}" }
                    span { class: "lead-profile-value", "{row.1}" }
                }
            }
        }
    }
}

#[component]
fn ProfileList(empty: String, items: Vec<ProfileItem>) -> Element {
    rsx! {
        if items.is_empty() {
            p { class: "page-sub", "{empty}" }
        } else {
            ul { class: "lead-profile-timeline",
                for (index , item) in items.iter().enumerate() {
                    li { key: "{index}", class: "lead-profile-item",
                        div { class: "lead-profile-item-copy",
                            p { class: "lead-profile-title", "{item.title}" }
                            if !item.detail.is_empty() {
                                p { class: "lead-profile-detail", "{item.detail}" }
                            }
                        }
                        p { class: "lead-profile-time", "{item.time}" }
                    }
                }
            }
        }
    }
}

#[component]
pub fn SalesLead(id: String) -> Element {
    let store = use_workspace();
    let nav = navigator();
    let access = use_access();
    let auth = use_auth();
    let counts = crate::leads_api::use_new_lead_refresh();
    let mut remote = use_signal(|| None::<crate::leads_api::LeadRecord>);
    let mut missing = use_signal(|| false);
    let mut saving = use_signal(|| false);
    let mut schedule = use_signal(String::new);
    let mut officer = use_signal(String::new);
    let mut next_officer = use_signal(String::new);
    let mut officer_rows = use_signal(Vec::<(String, String)>::new);
    let mut reason = use_signal(String::new);
    let mut kind = use_signal(|| "call".to_owned());
    let mut note = use_signal(String::new);
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let record_id = use_signal(|| id.clone());

    use_effect(use_reactive!(|id| {
        let ws = store.peek_clone();
        if let Some(lead) = ws.leads.iter().find(|lead| lead.id == id) {
            schedule.set(lead.schedule.clone());
        }
        let Some(token) = auth.session().map(|session| session.access_token) else {
            missing.set(true);
            return;
        };
        let id = id.clone();
        spawn(async move {
            match crate::leads_api::get_lead(&token, &id).await {
                Ok(row) => {
                    let assigned = row.assigned_to.clone().unwrap_or_default();
                    officer.set(assigned.clone());
                    next_officer.set(assigned);
                    remote.set(Some(row));
                    missing.set(false);
                }
                Err(_) => missing.set(true),
            }
        });
    }));

    use_effect(move || {
        let Some(token) = auth.session().map(|session| session.access_token) else {
            return;
        };
        spawn(async move {
            if let Ok(rows) = crate::leads_api::fetch_officers(&token, "case_officer").await {
                officer_rows.set(rows);
            }
        });
    });

    let ws = store.snapshot();
    let remote_lead = remote();
    let local = ws.leads.iter().find(|lead| lead.id == record_id()).cloned();
    if remote_lead.is_none() && local.is_none() {
        if missing() {
            return rsx! {
                p { class: "page-sub", "Lead not found." }
            };
        }
        return rsx! {
            p { class: "page-sub", "Loading lead." }
        };
    }
    let lead = local.clone().unwrap_or_else(|| Lead {
        id: record_id(),
        first_name: remote_lead
            .as_ref()
            .map(|row| row.first_name.clone())
            .unwrap_or_default(),
        last_name: remote_lead
            .as_ref()
            .map(|row| row.last_name.clone())
            .unwrap_or_default(),
        email: remote_lead
            .as_ref()
            .map(|row| row.email.clone())
            .unwrap_or_default(),
        phone: remote_lead
            .as_ref()
            .map(|row| row.phone.clone())
            .unwrap_or_default(),
        source: remote_lead
            .as_ref()
            .map(|row| row.source.clone())
            .unwrap_or_default(),
        interest: String::new(),
        stage: remote_lead
            .as_ref()
            .map(|row| row.stage.clone())
            .unwrap_or_else(|| "New".to_owned()),
        fsw: remote_lead.as_ref().is_some_and(|row| row.is_fsw),
        form_id: None,
        assigned_to: remote_lead
            .as_ref()
            .and_then(|row| row.assigned_to.clone())
            .unwrap_or_default(),
        schedule: schedule(),
        score: remote_lead
            .as_ref()
            .map(|row| row.score.max(0) as u32)
            .unwrap_or(0),
        client_id: None,
        comments: Vec::new(),
        history: Vec::new(),
        engagements: Vec::new(),
        created_on: remote_lead
            .as_ref()
            .map(|row| row.created_at.clone())
            .unwrap_or_default(),
    });
    let title = remote_lead
        .as_ref()
        .map(|row| row.name())
        .unwrap_or_else(|| lead.name());
    let lead_no = remote_lead
        .as_ref()
        .map(|row| row.lead_no.clone())
        .unwrap_or_default();
    let profile = remote_lead.clone();
    let stage_label = remote_lead
        .as_ref()
        .map(|row| row.stage.clone())
        .unwrap_or_else(|| lead.stage.clone());
    let converted = remote_lead
        .as_ref()
        .is_some_and(|row| row.status == "converted" || row.stage == "Converted");
    let locked = converted && !access.manages_leads();
    let score_label = remote_lead
        .as_ref()
        .map(|row| row.score)
        .unwrap_or(lead.score as i32);
    let people = crate::leads_api::with_current_assignee(
        crate::leads_api::officer_choices(officer_rows()),
        &lead.assigned_to,
        remote_lead
            .as_ref()
            .map(|row| row.assignee_name.as_str())
            .unwrap_or(""),
    );
    let kinds = vec![
        ("call".into(), "Call".into()),
        ("meeting".into(), "Meeting".into()),
        ("email".into(), "Email".into()),
    ];
    let slots: Vec<(String, String)> = crate::state::SCHEDULES
        .iter()
        .map(|s| (s.to_string(), s.to_string()))
        .collect();

    rsx! {
        section { class: "portal-stack lead-detail",
            header { class: "lead-detail-head",
                div { class: "lead-detail-id",
                    button {
                        class: "card-link",
                        r#type: "button",
                        onclick: move |_| {
                            nav.push(Route::SalesLeads {});
                        },
                        "Back to leads"
                    }
                    h1 { class: "page-title", "{title}" }
                    if !lead_no.is_empty() {
                        p { class: "page-sub lead-detail-no", "{lead_no}" }
                    }
                    div { class: "lead-card-chips",
                        span { class: "lead-chip", "{stage_label}" }
                        span { class: "lead-chip", "Score {score_label}" }
                    }
                }
                SecondaryButton {
                    disabled: saving() || locked,
                    onclick: move |_| {
                        if saving() || locked {
                            return;
                        }
                        let Some(token) = auth.session().map(|session| session.access_token) else {
                            tone.set("error");
                            notice.set("Sign in to continue.".to_owned());
                            return;
                        };
                        let id = record_id();
                        saving.set(true);
                        spawn(async move {
                            match crate::leads_api::delete_lead(&token, &id).await {
                                Ok(()) => {
                                    counts.bump();
                                    nav.push(Route::SalesLeads {});
                                }
                                Err(error) => {
                                    tone.set("error");
                                    notice.set(error.message);
                                    saving.set(false);
                                }
                            }
                        });
                    },
                    "Delete lead"
                }
            }
            if locked {
                p { class: "page-sub", "This converted lead is read-only." }
            }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            if let Some(row) = profile {
                div { class: "lead-profile-layout",
                    div { class: "card lead-profile-person",
                        img {
                            class: "lead-profile-photo",
                            src: crate::assets::OWLY,
                            alt: "Owly, a placeholder portrait",
                        }
                        h3 { class: "lead-profile-name", "{row.full_name()}" }
                        p { class: "page-sub", "{row.lead_no}" }
                        ProfileFacts {
                            rows: vec![
                                ("Email".into(), shown(&row.email)),
                                ("Phone".into(), shown(&row.phone)),
                                ("Source".into(), shown(&row.source)),
                                ("Interest".into(), shown(&row.interest)),
                                ("Partner".into(), shown_partner(&row.partner_name, &row.partner_kind)),
                                ("Nationality".into(), shown(&row.nationality)),
                                ("Residence".into(), shown(&row.residence)),
                                ("Language".into(), shown(&row.preferred_language)),
                                ("Timezone".into(), shown(&row.timezone)),
                                ("FSW".into(), if row.is_fsw { "Yes".into() } else { "No".into() }),
                                ("Stage".into(), shown(&row.stage)),
                                ("Status".into(), shown(&row.status)),
                                ("Captured by".into(), shown(&row.created_by_name)),
                                ("Assigned to".into(), shown(&row.assignee_name)),
                                ("Created".into(), shown_time(&row.created_at)),
                                ("Updated".into(), shown_time(&row.updated_at)),
                                ("Client folio".into(), shown(&row.client_no)),
                            ],
                        }
                    }
                    div { class: "lead-profile-main",
                        div { class: "lead-profile-summary",
                            div { class: "card",
                                p { class: "lead-profile-label", "Stage" }
                                p { class: "lead-profile-stat", "{shown(&row.stage)}" }
                            }
                            div { class: "card",
                                p { class: "lead-profile-label", "Score" }
                                p { class: "lead-profile-stat", "{row.score}" }
                            }
                        }
                        div { class: "card",
                            h3 { class: "lead-profile-heading", "Activity" }
                            ProfileList {
                                empty: "No activity.".to_owned(),
                                items: activity(&row),
                            }
                        }
                    }
                }
            }
            div { class: "lead-detail-split",
                div { class: "card",
                    h3 { class: "card-title", "Details" }
                    if let Some(client_id) = lead.client_id.clone() {
                        p { class: "page-sub", "Client folio {client_id}" }
                    }
                    fieldset { class: "portal-form", disabled: locked,
                        SelectField {
                            label: "Schedule".to_owned(),
                            value: schedule(),
                            options: slots,
                            on_input: move |slot: String| {
                                schedule.set(slot.clone());
                                if saving() || locked || slot.trim().is_empty() {
                                    return;
                                }
                                let Some(token) = auth.session().map(|session| session.access_token) else {
                                    tone.set("error");
                                    notice.set("Sign in to continue.".to_owned());
                                    return;
                                };
                                let id = record_id();
                                saving.set(true);
                                spawn(async move {
                                    match crate::leads_api::schedule_lead(&token, &id, slot.trim()).await {
                                        Ok(saved) => {
                                            remote.set(Some(saved));
                                            tone.set("ok");
                                            notice.set("Schedule saved.".to_owned());
                                        }
                                        Err(error) => {
                                            tone.set("error");
                                            notice.set(error.message);
                                        }
                                    }
                                    saving.set(false);
                                });
                            },
                        }
                        SelectField {
                            label: "Officer".to_owned(),
                            value: officer(),
                            options: people.clone(),
                            on_input: move |v| officer.set(v),
                        }
                    }
                    SecondaryButton {
                        disabled: saving() || locked,
                        onclick: move |_| {
                            if saving() || locked {
                                return;
                            }
                            let id = record_id();
                            let chosen = officer();
                            if !chosen.is_empty() && !crate::leads_api::is_staff_id(&chosen) {
                                tone.set("error");
                                notice.set("That officer is not on this branch.".to_owned());
                                return;
                            }
                            let Some(token) = auth.session().map(|session| session.access_token) else {
                                tone.set("error");
                                notice.set("Sign in to continue.".to_owned());
                                return;
                            };
                            let assigned = if chosen.is_empty() {
                                serde_json::Value::Null
                            } else {
                                serde_json::Value::String(chosen)
                            };
                            saving.set(true);
                            spawn(async move {
                                match crate::leads_api::patch_lead(
                                        &token,
                                        &id,
                                        serde_json::json!({ "assigned_to" : assigned }),
                                    )
                                    .await
                                {
                                    Ok(saved) => {
                                        remote.set(Some(saved));
                                        tone.set("ok");
                                        notice.set("Officer saved.".to_owned());
                                    }
                                    Err(error) => {
                                        tone.set("error");
                                        notice.set(error.message);
                                    }
                                }
                                saving.set(false);
                            });
                        },
                        "Save officer"
                    }
                }
                if access.sales_manager {
                    div { class: "card",
                        h3 { class: "card-title", "Reassign" }
                        div { class: "portal-form",
                            SelectField {
                                label: "New officer".to_owned(),
                                value: next_officer(),
                                options: people,
                                on_input: move |v| next_officer.set(v),
                            }
                            TextField {
                                label: "Reason".to_owned(),
                                value: reason(),
                                on_input: move |v| reason.set(v),
                            }
                        }
                        SecondaryButton {
                            onclick: move |_| {
                                let chosen = next_officer();
                                if !crate::leads_api::is_staff_id(&chosen) {
                                    tone.set("error");
                                    notice.set("That officer is not on this branch.".to_owned());
                                    return;
                                }
                                let Some(token) = auth.session().map(|session| session.access_token) else {
                                    tone.set("error");
                                    notice.set("Sign in to continue.".to_owned());
                                    return;
                                };
                                let id = record_id();
                                let why = reason();
                                saving.set(true);
                                spawn(async move {
                                    match crate::leads_api::reassign_lead(&token, &id, &chosen, why.trim()).await
                                    {
                                        Ok(saved) => {
                                            let assigned = saved.assigned_to.clone().unwrap_or_default();
                                            officer.set(assigned.clone());
                                            next_officer.set(assigned);
                                            remote.set(Some(saved));
                                            reason.set(String::new());
                                            tone.set("ok");
                                            notice.set("Lead reassigned.".to_owned());
                                        }
                                        Err(error) => {
                                            tone.set("error");
                                            notice.set(error.message);
                                        }
                                    }
                                    saving.set(false);
                                });
                            },
                            "Reassign"
                        }
                    }
                }
            }
            div { class: "card",
                h3 { class: "card-title", "Engagements" }
                ul { class: "lead-detail-list",
                    for item in remote_lead.as_ref().map(|row| row.engagements.clone()).unwrap_or_default().iter() {
                        li { key: "{item.id}",
                            "{item.occurred_at} · {item.kind} · {item.staff}: {item.summary}"
                        }
                    }
                }
                fieldset { class: "portal-form", disabled: locked,
                    SelectField {
                        label: "Kind".to_owned(),
                        value: kind(),
                        options: kinds,
                        on_input: move |v| kind.set(v),
                    }
                    AreaField {
                        label: "Note".to_owned(),
                        value: note(),
                        on_input: move |v| note.set(v),
                    }
                }
                SecondaryButton {
                    disabled: locked,
                    onclick: move |_| {
                        if locked {
                            return;
                        }
                        if note().trim().is_empty() {
                            tone.set("error");
                            notice.set("Add a note for the engagement.".to_owned());
                            return;
                        }
                        let Some(token) = auth.session().map(|session| session.access_token) else {
                            tone.set("error");
                            notice.set("Sign in to continue.".to_owned());
                            return;
                        };
                        let id = record_id();
                        let kind = kind();
                        let summary = note().trim().to_owned();
                        saving.set(true);
                        spawn(async move {
                            match crate::leads_api::engage_lead(&token, &id, &kind, &summary).await {
                                Ok(saved) => {
                                    remote.set(Some(saved));
                                    note.set(String::new());
                                    tone.set("ok");
                                    notice.set("Engagement added.".to_owned());
                                }
                                Err(error) => {
                                    tone.set("error");
                                    notice.set(error.message);
                                }
                            }
                            saving.set(false);
                        });
                    },
                    "Add engagement"
                }
                PrimaryButton {
                    disabled: locked,
                    onclick: move |_| {
                        if locked {
                            return;
                        }
                        let Some(token) = auth.session().map(|session| session.access_token) else {
                            tone.set("error");
                            notice.set("Sign in to continue.".to_owned());
                            return;
                        };
                        let id = record_id();
                        saving.set(true);
                        spawn(async move {
                            match crate::leads_api::convert_lead(&token, &id).await {
                                Ok(client) => {
                                    tone.set("ok");
                                    notice.set(format!("Converted to client {}.", client.client_no));
                                    nav.push(Route::SalesClient {
                                        id: client.id,
                                    });
                                }
                                Err(error) => {
                                    tone.set("error");
                                    notice.set(error.message);
                                    saving.set(false);
                                }
                            }
                        });
                    },
                    "Convert to client folio"
                }
            }
        }
    }
}

#[component]
pub fn SalesPipeline() -> Element {
    let store = use_workspace();
    let auth = use_auth();
    let mut board = use_signal(|| "Leads".to_owned());
    let mut leads = use_signal(Vec::<crate::leads_api::BoardLead>::new);
    let mut leads_loading = use_signal(|| true);
    let mut reload = use_signal(|| 0u32);
    let mut notice = use_signal(String::new);
    let ws = store.snapshot();
    let lead_stages: Vec<String> = LEAD_STAGES.iter().map(|s| s.to_string()).collect();

    use_effect(move || {
        let _tick = reload();
        let Some(token) = auth.session().map(|session| session.access_token) else {
            leads_loading.set(false);
            return;
        };
        spawn(async move {
            match crate::leads_api::fetch_kanban(&token, &crate::leads_api::KanbanFilter::default())
                .await
            {
                Ok(page) => leads.set(page.leads),
                Err(message) => notice.set(message),
            }
            leads_loading.set(false);
        });
    });

    let client_stages: Vec<String> = crate::state::CLIENT_STAGES
        .iter()
        .map(|s| s.to_string())
        .collect();

    rsx! {
        section { class: "portal-stack",
            div { class: "page-header",
                h1 { class: "page-title", "Pipeline" }
                p { class: "page-sub", "Move a card to update its stage." }
            }
            if !notice().is_empty() {
                Notice { tone: "error", text: notice() }
            }
            FilterBar {
                options: vec!["Leads".into(), "Clients".into()],
                current: board(),
                on_pick: move |v| board.set(v),
            }
            if board() == "Leads" {
                div {
                    class: "kanban",
                    "aria-busy": if leads_loading() { "true" } else { "false" },
                    "aria-label": if leads_loading() { "Loading leads" } else { "Lead pipeline" },
                    for stage in lead_stages.iter() {
                        div { key: "{stage}", class: "kanban-col",
                            strong { "{stage}" }
                            if leads_loading() {
                                crate::components::lead_board::KanbanSkeletonCards { cards: 3 }
                            }
                            for lead in leads().iter().filter(|l| l.stage == *stage) {
                                div { key: "{lead.id}", class: "kanban-card",
                                    span { "{lead.name()}" }
                                    select {
                                        value: "{lead.stage}",
                                        onchange: {
                                            let id = lead.id.clone();
                                            let current = lead.stage.clone();
                                            move |e: FormEvent| {
                                                let stage = e.value();
                                                if stage.eq_ignore_ascii_case("converted")
                                                    && !current.eq_ignore_ascii_case("converted")
                                                {
                                                    notice.set(crate::leads_api::CONVERT_ON_LEAD.to_owned());
                                                    return;
                                                }
                                                let id = id.clone();
                                                let Some(token) = auth.session().map(|session| session.access_token) else {
                                                    notice.set("Sign in to continue.".to_owned());
                                                    return;
                                                };
                                                spawn(async move {
                                                    match crate::leads_api::patch_lead(
                                                            &token,
                                                            &id,
                                                            serde_json::json!({ "stage" : stage }),
                                                        )
                                                        .await
                                                    {
                                                        Ok(_) => reload.with_mut(|tick| *tick += 1),
                                                        Err(error) => notice.set(error.message),
                                                    }
                                                });
                                            }
                                        },
                                        for option in lead_stages
                                            .iter()
                                            .filter(|option| { **option != "Converted" || lead.stage == "Converted" })
                                        {
                                            option {
                                                key: "{lead.id}-{option}",
                                                value: "{option}",
                                                "{option}"
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            } else {
                div { class: "kanban",
                    for stage in client_stages.iter() {
                        div { key: "{stage}", class: "kanban-col",
                            strong { "{stage}" }
                            for client in ws.clients.iter().filter(|c| c.stage == *stage) {
                                div { key: "{client.id}", class: "kanban-card",
                                    span { "{client.name}" }
                                    select {
                                        value: "{client.stage}",
                                        onchange: {
                                            let id = client.id.clone();
                                            move |e: FormEvent| {
                                                let stage = e.value();
                                                let id = id.clone();
                                                store
                                                    .update(move |ws| {
                                                        if let Some(row) = ws.clients.iter_mut().find(|c| c.id == id) {
                                                            row.stage = stage;
                                                        }
                                                        ws.audit("changed", &format!("moved client {id}"));
                                                    });
                                            }
                                        },
                                        for option in client_stages.iter() {
                                            option {
                                                key: "{client.id}-{option}",
                                                value: "{option}",
                                                "{option}"
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub fn SalesAppointments() -> Element {
    let store = use_workspace();
    let ws = store.snapshot();
    let staff_id = use_auth()
        .session()
        .map(|session| session.staff.id)
        .unwrap_or_default();
    let mut title = use_signal(|| "Consultation".to_owned());
    let mut date = use_signal(|| "2026-12-16".to_owned());
    let mut start = use_signal(|| "09:30".to_owned());
    let mut end = use_signal(|| "10:30".to_owned());
    let mut officer = use_signal(|| "ST-0003".to_owned());
    let mut client_id = use_signal(|| ws.clients.first().map(|c| c.id.clone()).unwrap_or_default());
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let mut composer_open = use_signal(|| false);
    let people = officers(&ws);
    let clients: Vec<(String, String)> = ws
        .clients
        .iter()
        .map(|c| (c.id.clone(), c.name.clone()))
        .collect();
    let events: Vec<CalEvent> = ws
        .calendar
        .iter()
        .filter(|item| item.officer == staff_id)
        .map(|item| {
            let officer_name = if item.officer.is_empty() {
                String::new()
            } else {
                ws.staff_name(&item.officer)
            };
            let client = ws.client_name(&item.client_id);
            let detail = match (officer_name.is_empty(), client.is_empty()) {
                (true, true) => item.kind.clone(),
                (false, true) => officer_name,
                (true, false) => client,
                (false, false) => format!("{officer_name} · {client}"),
            };
            CalEvent {
                id: item.id.clone(),
                title: item.title.clone(),
                date: item.date.clone(),
                start: item.start.clone(),
                end: item.end.clone(),
                detail,
                officer: item.officer.clone(),
                tone: String::new(),
                lead_id: String::new(),
                locked: false,
            }
        })
        .collect();

    rsx! {
        CalendarView {
            events,
            roster: Vec::new(),
            composer_open,
            notices: Vec::new(),
            officers: Vec::new(),
            on_mark_absent: move |_: (String, String)| {},
            on_clear_absent: move |_: (String, String)| {},
            on_open_lead: move |_: String| {},
            on_focus: move |_| {},
            on_open: move |slot: Option<(String, String)>| {
                notice.set(String::new());
                if let Some((next_date, next_start)) = slot {
                    date.set(next_date);
                    start.set(next_start.clone());
                    end.set(hour_later(&next_start));
                }
            },
            div { class: "cal-form",
                p { class: "cal-hint",
                    "A booking is refused when that officer already has an overlapping slot."
                }
                if !notice().is_empty() {
                    Notice { tone: tone(), text: notice() }
                }
                div { class: "portal-form",
                    TextField {
                        label: "Title".to_owned(),
                        value: title(),
                        on_input: move |v| title.set(v),
                    }
                    TextField {
                        label: "Date".to_owned(),
                        value: date(),
                        on_input: move |v| date.set(v),
                    }
                    TextField {
                        label: "Start".to_owned(),
                        value: start(),
                        on_input: move |v| start.set(v),
                    }
                    TextField {
                        label: "End".to_owned(),
                        value: end(),
                        on_input: move |v| end.set(v),
                    }
                    SelectField {
                        label: "Officer".to_owned(),
                        value: officer(),
                        options: people,
                        on_input: move |v| officer.set(v),
                    }
                    SelectField {
                        label: "Client".to_owned(),
                        value: client_id(),
                        options: clients,
                        on_input: move |v| client_id.set(v),
                    }
                }
                PrimaryButton {
                    onclick: move |_| {
                        let id = store
                            .map(|ws| {
                                let mut seq = ws.seq;
                                seq += 1;
                                format!("preview-{seq}")
                            });
                        let item = CalendarItem {
                            id,
                            title: title(),
                            date: date(),
                            start: start(),
                            end: end(),
                            officer: officer(),
                            client_id: client_id(),
                            kind: "team".into(),
                        };
                        match store
                            .update(|ws| {
                                let id = ws.alloc("CA");
                                let mut item = item;
                                item.id = id;
                                ws.book_appointment(item)
                            })
                        {
                            Ok(()) => {
                                tone.set("ok");
                                notice.set("Appointment booked.".to_owned());
                                composer_open.set(false);
                            }
                            Err(err) => {
                                tone.set("error");
                                notice.set(err);
                            }
                        }
                    },
                    "Book"
                }
            }
        }
    }
}

#[component]
pub fn SalesFollowUps() -> Element {
    let store = use_workspace();
    let ws = store.snapshot();
    let rows: Vec<TableRow> = ws
        .tasks
        .iter()
        .filter(|t| t.kind == "follow_up" || t.link_kind == "proposal")
        .map(|task| TableRow {
            id: task.id.clone(),
            cells: vec![
                Cell::text(task.title.clone()),
                Cell::text(task.due.clone()),
                Cell::text(task.link_id.clone()),
                Cell::badge(if task.done { "completed" } else { "pending" }),
            ],
        })
        .collect();
    rsx! {
        section { class: "portal-stack",
            div { class: "page-header",
                h1 { class: "page-title", "Follow-ups" }
                p { class: "page-sub",
                    "A team task is created when a proposal is marked sent or viewed."
                }
            }
            RecordTable {
                columns: vec!["Task".into(), "Due".into(), "Proposal".into(), "Status".into()],
                rows,
                empty: "No follow-ups yet. Mark a proposal sent to create one.".to_owned(),
                on_open: move |id: String| {
                    store
                        .update(move |ws| {
                            if let Some(task) = ws.tasks.iter_mut().find(|t| t.id == id) {
                                task.done = !task.done;
                            }
                        });
                },
            }
        }
    }
}

#[component]
pub fn SalesApprovals() -> Element {
    let nav = navigator();
    let auth = use_auth();
    let mut proposals = use_signal(Vec::<crate::proposals_api::ProposalRecord>::new);
    let mut loading = use_signal(|| true);
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let session_token = auth.session().map(|session| session.access_token);
    use_effect(move || {
        let Some(token) = session_token.clone() else {
            loading.set(false);
            tone.set("error");
            notice.set("Sign in to continue.".to_owned());
            return;
        };
        spawn(async move {
            match crate::proposals_api::list_proposals(&token).await {
                Ok(rows) => proposals.set(rows),
                Err(err) => {
                    tone.set("error");
                    notice.set(err.message);
                }
            }
            loading.set(false);
        });
    });
    let loaded = proposals();
    let rows: Vec<TableRow> = loaded
        .iter()
        .filter(|proposal| {
            proposal.status == "pending"
                || proposal.status == "draft"
                || proposal.approvals_done < proposal.approvals_needed
        })
        .map(|proposal| TableRow {
            id: proposal.id.clone(),
            cells: vec![
                Cell::text(proposal.title.clone()),
                Cell::text(proposal.client_name.clone()),
                Cell::text(crate::state::format_money(
                    proposal.price,
                    &proposal.currency,
                )),
                Cell::text(format!("{}%", proposal.discount_pct)),
                Cell::text(format!(
                    "{}/{}",
                    proposal.approvals_done, proposal.approvals_needed
                )),
                Cell::badge(proposal.status.clone()),
            ],
        })
        .collect();
    rsx! {
        section { class: "portal-stack",
            div { class: "page-header",
                h1 { class: "page-title", "Approvals" }
                p { class: "page-sub",
                    "Sales managers approve proposals. A 15% discount or a price of PHP 150,000 or more needs a second approval."
                }
            }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            if loading() && loaded.is_empty() {
                p { class: "page-sub", "Loading proposals." }
            } else {
                RecordTable {
                    columns: vec![
                        "Proposal".into(),
                        "Client".into(),
                        "Price".into(),
                        "Discount".into(),
                        "Approvals".into(),
                        "Status".into(),
                    ],
                    rows,
                    empty: "No proposals to approve.".to_owned(),
                    on_open: move |id: String| {
                        nav.push(Route::SalesProposal { id });
                    },
                }
            }
        }
    }
}

#[component]
pub fn SalesRankings() -> Element {
    let store = use_workspace();
    let ws = store.snapshot();
    let mut ranks: Vec<(String, usize, usize)> = ws
        .people("case_officer")
        .into_iter()
        .map(|(id, name)| {
            let conversions = ws
                .leads
                .iter()
                .filter(|l| l.assigned_to == id && l.stage == "Converted")
                .count();
            let clients = ws.clients.iter().filter(|c| c.case_officer == id).count();
            (name, conversions, clients)
        })
        .collect();
    ranks.sort_by(|a, b| b.1.cmp(&a.1).then(b.2.cmp(&a.2)));
    let rows: Vec<TableRow> = ranks
        .iter()
        .enumerate()
        .map(|(index, (name, conversions, clients))| TableRow {
            id: name.clone(),
            cells: vec![
                Cell::text((index + 1).to_string()),
                Cell::text(name.clone()),
                Cell::text(conversions.to_string()),
                Cell::text(clients.to_string()),
            ],
        })
        .collect();
    rsx! {
        section { class: "portal-stack",
            PageToolbar {
                title: "Team rankings".to_owned(),
                subtitle: "Case officers by converted leads, then active clients.".to_owned(),
                export_name: "sales-rankings".to_owned(),
                export_headers: vec!["Rank".into(), "Officer".into(), "Conversions".into(), "Clients".into()],
                export_rows: rows.iter().map(|r| r.cells.iter().map(|c| c.text.clone()).collect()).collect(),
            }
            RecordTable {
                columns: vec!["Rank".into(), "Officer".into(), "Conversions".into(), "Clients".into()],
                rows,
                on_open: move |_| {},
            }
        }
    }
}

#[component]
pub fn SalesLookups() -> Element {
    let store = use_workspace();
    let ws = store.snapshot();
    let staff_id = use_auth()
        .session()
        .map(|session| session.staff.id)
        .unwrap_or_default();
    let mut tab = use_signal(|| "Appointments".to_owned());
    let rows = match tab().as_str() {
        "Schools and programs" => ws
            .schools
            .iter()
            .map(|s| TableRow {
                id: s.id.clone(),
                cells: vec![
                    Cell::text(s.school.clone()),
                    Cell::text(s.program.clone()),
                    Cell::text(s.country.clone()),
                ],
            })
            .collect(),
        "Contracts" => ws
            .contracts
            .iter()
            .map(|c| TableRow {
                id: c.id.clone(),
                cells: vec![
                    Cell::text(c.title.clone()),
                    Cell::text(ws.client_name(&c.client_id)),
                    Cell::text(crate::state::contract_label(&c.kind)),
                    Cell::badge(c.status.clone()),
                ],
            })
            .collect(),
        "Payments" => ws
            .payments
            .iter()
            .map(|p| TableRow {
                id: p.id.clone(),
                cells: vec![
                    Cell::text(ws.client_name(&p.client_id)),
                    Cell::text(crate::state::format_money(p.amount, &p.currency)),
                    Cell::text(p.at.clone()),
                    Cell::badge(p.kind.clone()),
                ],
            })
            .collect(),
        _ => ws
            .calendar
            .iter()
            .filter(|item| item.officer == staff_id)
            .map(|item| TableRow {
                id: item.id.clone(),
                cells: vec![
                    Cell::text(item.title.clone()),
                    Cell::text(item.date.clone()),
                    Cell::text(ws.staff_name(&item.officer)),
                    Cell::text(ws.client_name(&item.client_id)),
                ],
            })
            .collect(),
    };
    let columns = match tab().as_str() {
        "Schools and programs" => vec!["School".into(), "Program".into(), "Country".into()],
        "Contracts" => vec![
            "Contract".into(),
            "Client".into(),
            "Type".into(),
            "Status".into(),
        ],
        "Payments" => vec![
            "Client".into(),
            "Amount".into(),
            "Date".into(),
            "Kind".into(),
        ],
        _ => vec![
            "Title".into(),
            "Date".into(),
            "Officer".into(),
            "Client".into(),
        ],
    };
    rsx! {
        section { class: "portal-stack",
            div { class: "page-header",
                h1 { class: "page-title", "Lookups" }
                p { class: "page-sub", "Appointments, schools and programs, contracts, and payments." }
            }
            FilterBar {
                options: vec![
                    "Appointments".into(),
                    "Schools and programs".into(),
                    "Contracts".into(),
                    "Payments".into(),
                ],
                current: tab(),
                on_pick: move |v| tab.set(v),
            }
            RecordTable { columns, rows, on_open: move |_| {} }
        }
    }
}
