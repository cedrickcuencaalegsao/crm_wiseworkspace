use dioxus::prelude::*;

use crate::access::{use_access, Access};
use crate::components::buttons::{PrimaryButton, SecondaryButton};
use crate::components::icons::{self, Icon};
use crate::components::portal_form::Notice;
use crate::components::record_table::{Cell, FilterBar, RecordTable, TableRow};
use crate::hooks::use_auth::use_auth;
use crate::leads_api::{
    fetch_co_assignment_counts, fetch_co_engagement_counts, fetch_engagement_feed, fetch_lead_list,
    fetch_officers, fetch_reassignment_history, format_manila_timestamp, reassign_lead,
    use_new_lead_refresh, CoAssignmentCountItem, CoAssignmentCountResponse, CoEngagementCountItem,
    CoEngagementCountResponse, EngagementFeedFilter, EngagementFeedItem, EngagementFeedResponse,
    LeadListFilter, LeadListItem, LeadListResponse, ReassignmentHistoryFilter,
    ReassignmentHistoryItem, ReassignmentHistoryResponse, SOURCES,
};
use crate::routes::Route;
use crate::state::LEAD_STAGES;
use crate::views::staff::sales::SalesLeads;

const ENGAGEMENT_KINDS: [&str; 7] = ["All", "call", "meeting", "email", "chat", "visit", "other"];

/// Picks the lead detail route the signed-in user is permitted to open.
pub fn lead_detail_route(access: &Access, id: String) -> Route {
    if access.sales {
        Route::SalesLead { id }
    } else {
        Route::MarketingLead { id }
    }
}

fn format_engagement_kind(kind: &str) -> String {
    match kind.to_ascii_lowercase().as_str() {
        "call" => "Call".to_owned(),
        "meeting" => "Meeting".to_owned(),
        "email" => "Email".to_owned(),
        "chat" => "Chat".to_owned(),
        "visit" => "Visit".to_owned(),
        "other" => "Other".to_owned(),
        other => other.to_owned(),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LeadTableMode {
    Encoded,
    Assigned,
    Top50,
    MyTop50,
    Unassigned,
    MyAssigned,
}

impl LeadTableMode {
    fn sort_param(self) -> &'static str {
        match self {
            Self::Encoded | Self::Unassigned => "encoded",
            Self::Assigned | Self::MyAssigned => "assigned",
            Self::Top50 | Self::MyTop50 => "top50",
        }
    }

    fn scope_param(self) -> &'static str {
        match self {
            Self::Encoded | Self::Assigned | Self::Top50 => "all",
            Self::MyTop50 => "mine",
            Self::Unassigned => "unassigned",
            Self::MyAssigned => "my_assigned",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Encoded => "Recently encoded",
            Self::Assigned => "Recently assigned",
            Self::Top50 => "Top-50 Leads",
            Self::MyTop50 => "My Top-50 Leads",
            Self::Unassigned => "Unassigned Leads",
            Self::MyAssigned => "My Assigned Leads",
        }
    }

    fn subtitle(self) -> &'static str {
        match self {
            Self::Encoded => "Latest leads added to the system, newest first.",
            Self::Assigned => "Leads ordered by their most recent assignment.",
            Self::Top50 => {
                "Top 50 active leads ranked by lead score (excluding converted and lost leads)."
            }
            Self::MyTop50 => {
                "Your top 50 active leads ranked by lead score (assigned to you or captured by you)."
            }
            Self::Unassigned => "Leads with no assigned case officer yet, newest first.",
            Self::MyAssigned => "Leads currently assigned to you, ordered by latest assignment.",
        }
    }

    fn date_label(self) -> &'static str {
        match self {
            Self::Encoded | Self::Top50 | Self::MyTop50 | Self::Unassigned => "Encoded",
            Self::Assigned | Self::MyAssigned => "Assigned",
        }
    }

    fn is_top50(self) -> bool {
        matches!(self, Self::Top50 | Self::MyTop50)
    }
}

/// Lead management -> Leads: reuses the kanban workspace with stage counts,
/// summary stat cards, and stage graphs.
#[component]
pub fn LeadManagementLeads() -> Element {
    rsx! {
        SalesLeads { show_graphs: true }
    }
}

/// Lead management -> Recently encoded: server-filtered REST table, newest created first.
#[component]
pub fn LeadManagementRecentlyEncoded() -> Element {
    rsx! {
        LeadManagementTableView { mode: LeadTableMode::Encoded }
    }
}

/// Lead management -> Recently assigned: server-filtered REST table, most recently assigned first.
#[component]
pub fn LeadManagementRecentlyAssigned() -> Element {
    rsx! {
        LeadManagementTableView { mode: LeadTableMode::Assigned }
    }
}

/// Lead management -> Top-50 Leads: active leads ranked by rank_score DESC.
#[component]
pub fn LeadManagementTop50() -> Element {
    rsx! {
        LeadManagementTableView { mode: LeadTableMode::Top50 }
    }
}

/// Lead management -> My Top-50 Leads: current user's active leads ranked by rank_score DESC.
#[component]
pub fn LeadManagementMyTop50() -> Element {
    rsx! {
        LeadManagementTableView { mode: LeadTableMode::MyTop50 }
    }
}

/// Lead management -> Unassigned Leads: leads with no assigned officer.
#[component]
pub fn LeadManagementUnassigned() -> Element {
    rsx! {
        LeadManagementTableView { mode: LeadTableMode::Unassigned }
    }
}

/// Lead management -> My Assigned Leads (Sales department only).
#[component]
pub fn LeadManagementMyAssigned() -> Element {
    rsx! {
        LeadManagementTableView { mode: LeadTableMode::MyAssigned }
    }
}

/// Lead management -> Recent Engagement.
#[component]
pub fn LeadManagementRecentEngagement() -> Element {
    rsx! {
        EngagementFeedView { mine: false }
    }
}

/// Lead management -> My Recent Engagement.
#[component]
pub fn LeadManagementMyRecentEngagement() -> Element {
    rsx! {
        EngagementFeedView { mine: true }
    }
}

fn build_rows(mode: LeadTableMode, items: &[LeadListItem]) -> Vec<TableRow> {
    items
        .iter()
        .enumerate()
        .map(|(idx, lead): (usize, &LeadListItem)| -> TableRow {
            let assignee = if lead.assignee_name.trim().is_empty() {
                "Unassigned".to_owned()
            } else {
                lead.assignee_name.clone()
            };
            let source = if lead.source.trim().is_empty() {
                "—".to_owned()
            } else {
                lead.source.clone()
            };
            let encoded_by = if lead.created_by_name.trim().is_empty() {
                "—".to_owned()
            } else {
                lead.created_by_name.clone()
            };
            let assigned_by = if lead.assigned_by_name.trim().is_empty() {
                "—".to_owned()
            } else {
                lead.assigned_by_name.clone()
            };
            let cells = match mode {
                LeadTableMode::Encoded => vec![
                    Cell::text(lead.lead_no.clone()),
                    Cell::text(lead.name()),
                    Cell::badge(lead.stage.clone()),
                    Cell::text(source),
                    Cell::text(lead.score.to_string()),
                    Cell::text(encoded_by),
                    Cell::text(assignee),
                    Cell::text(format_manila_timestamp(&lead.created_at)),
                ],
                LeadTableMode::Assigned => vec![
                    Cell::text(lead.lead_no.clone()),
                    Cell::text(lead.name()),
                    Cell::badge(lead.stage.clone()),
                    Cell::text(source),
                    Cell::text(lead.score.to_string()),
                    Cell::text(assignee),
                    Cell::text(assigned_by),
                    Cell::text(format_manila_timestamp(&lead.assigned_at)),
                ],
                LeadTableMode::Top50 | LeadTableMode::MyTop50 => vec![
                    Cell::text(format!("#{}", idx + 1)),
                    Cell::text(lead.lead_no.clone()),
                    Cell::text(lead.name()),
                    Cell::badge(lead.stage.clone()),
                    Cell::text(source),
                    Cell::text(lead.score.to_string()),
                    Cell::text(assignee),
                    Cell::text(format_manila_timestamp(&lead.created_at)),
                ],
                LeadTableMode::Unassigned => vec![
                    Cell::text(lead.lead_no.clone()),
                    Cell::text(lead.name()),
                    Cell::badge(lead.stage.clone()),
                    Cell::text(source),
                    Cell::text(lead.score.to_string()),
                    Cell::text(encoded_by),
                    Cell::text(format_manila_timestamp(&lead.created_at)),
                ],
                LeadTableMode::MyAssigned => vec![
                    Cell::text(lead.lead_no.clone()),
                    Cell::text(lead.name()),
                    Cell::badge(lead.stage.clone()),
                    Cell::text(source),
                    Cell::text(lead.score.to_string()),
                    Cell::text(assigned_by),
                    Cell::text(format_manila_timestamp(&lead.assigned_at)),
                ],
            };
            TableRow {
                id: lead.id.clone(),
                cells,
            }
        })
        .collect()
}

#[component]
fn LeadManagementTableView(mode: LeadTableMode) -> Element {
    let nav = navigator();
    let access = use_access();
    let auth = use_auth();
    let counts = use_new_lead_refresh();

    let mut search_input = use_signal(String::new);
    let mut applied_search = use_signal(String::new);
    let mut stage = use_signal(|| "All".to_owned());
    let mut source = use_signal(|| "All".to_owned());
    let mut date_from = use_signal(String::new);
    let mut date_to = use_signal(String::new);
    let mut page = use_signal(|| 1u32);
    let mut reload = use_signal(|| 0u32);

    let mut data = use_signal(LeadListResponse::default);
    let mut loading = use_signal(|| true);
    let mut error = use_signal(String::new);

    use_effect(move || {
        let _tick = reload();
        let _live = counts.generation();
        let filter = LeadListFilter {
            sort: mode.sort_param().to_owned(),
            scope: mode.scope_param().to_owned(),
            q: applied_search(),
            stage: stage(),
            source: source(),
            date_from: date_from(),
            date_to: date_to(),
            page: if mode.is_top50() { 1 } else { page() },
            limit: 50,
        };
        let Some(token) = auth.session().map(|session| session.access_token) else {
            loading.set(false);
            return;
        };
        loading.set(true);
        error.set(String::new());
        spawn(async move {
            match fetch_lead_list(&token, &filter).await {
                Ok(response) => data.set(response),
                Err(failure) => error.set(failure.message),
            }
            loading.set(false);
        });
    });

    let mut stage_options: Vec<String> = vec!["All".to_owned()];
    stage_options.extend(
        LEAD_STAGES
            .iter()
            .filter(|s: &&&str| !mode.is_top50() || (**s != "Converted" && **s != "Lost"))
            .map(|s: &&str| -> String { (*s).to_owned() }),
    );

    let columns: Vec<String> = match mode {
        LeadTableMode::Encoded => vec![
            "Lead #".to_owned(),
            "Name".to_owned(),
            "Stage".to_owned(),
            "Source".to_owned(),
            "Score".to_owned(),
            "Encoded by".to_owned(),
            "Assigned to".to_owned(),
            "Encoded at".to_owned(),
        ],
        LeadTableMode::Assigned => vec![
            "Lead #".to_owned(),
            "Name".to_owned(),
            "Stage".to_owned(),
            "Source".to_owned(),
            "Score".to_owned(),
            "Assigned to".to_owned(),
            "Assigned by".to_owned(),
            "Assigned at".to_owned(),
        ],
        LeadTableMode::Top50 | LeadTableMode::MyTop50 => vec![
            "Rank".to_owned(),
            "Lead #".to_owned(),
            "Name".to_owned(),
            "Stage".to_owned(),
            "Source".to_owned(),
            "Score".to_owned(),
            "Assigned to".to_owned(),
            "Encoded at".to_owned(),
        ],
        LeadTableMode::Unassigned => vec![
            "Lead #".to_owned(),
            "Name".to_owned(),
            "Stage".to_owned(),
            "Source".to_owned(),
            "Score".to_owned(),
            "Encoded by".to_owned(),
            "Encoded at".to_owned(),
        ],
        LeadTableMode::MyAssigned => vec![
            "Lead #".to_owned(),
            "Name".to_owned(),
            "Stage".to_owned(),
            "Source".to_owned(),
            "Score".to_owned(),
            "Assigned by".to_owned(),
            "Assigned at".to_owned(),
        ],
    };

    let response = data();
    let rows = build_rows(mode, &response.items);
    let current_page = page();
    let has_filters = !applied_search().is_empty()
        || stage() != "All"
        || source() != "All"
        || !date_from().is_empty()
        || !date_to().is_empty();
    let empty_text = if loading() {
        "Loading leads...".to_owned()
    } else if has_filters {
        "No leads match the current filters.".to_owned()
    } else {
        "No leads found.".to_owned()
    };

    let date_label = mode.date_label();
    let shown_count = response.items.len();
    let page_summary = if loading() {
        if mode.is_top50() {
            "Loading Top 50...".to_owned()
        } else {
            format!("Page {current_page} · Loading...")
        }
    } else if mode.is_top50() {
        format!("Showing top {shown_count} active leads ranked by score")
    } else if response.has_more {
        format!("Page {current_page} · Showing {shown_count} leads (more available)")
    } else {
        format!("Page {current_page} · Showing {shown_count} leads")
    };

    rsx! {
        section { class: "portal-stack lead-page",
            div { class: "lead-board-bar",
                div { class: "page-header",
                    h1 { class: "page-title", "{mode.title()}" }
                    p { class: "page-sub", "{mode.subtitle()}" }
                }
                div { class: "lead-mgmt-header-actions",
                    SecondaryButton {
                        onclick: move |_: MouseEvent| {
                            reload.set(reload().saturating_add(1));
                        },
                        Icon { svg: icons::REFRESH_CW, size: 15 }
                        "Refresh"
                    }
                }
            }

            div { class: "lead-mgmt-filters",
                div { class: "lead-mgmt-stage-row",
                    span { class: "lead-mgmt-filter-label", "Stage" }
                    FilterBar {
                        options: stage_options,
                        current: stage(),
                        on_pick: move |value: String| {
                            stage.set(value);
                            page.set(1);
                        },
                    }
                }

                form {
                    class: "lead-mgmt-filter-grid",
                    onsubmit: move |event: FormEvent| {
                        event.prevent_default();
                        applied_search.set(search_input().trim().to_owned());
                        page.set(1);
                    },
                    label { class: "portal-field",
                        span { "Search leads" }
                        input {
                            r#type: "search",
                            value: "{search_input}",
                            placeholder: "Name, lead #, email, or phone",
                            oninput: move |event: FormEvent| {
                                search_input.set(event.value());
                            },
                        }
                    }

                    label { class: "portal-field",
                        span { "Source" }
                        select {
                            value: "{source}",
                            onchange: move |event: FormEvent| {
                                source.set(event.value());
                                page.set(1);
                            },
                            option { value: "All", "All sources" }
                            for option_source in SOURCES {
                                option { value: "{option_source}", "{option_source}" }
                            }
                        }
                    }

                    label { class: "portal-field",
                        span { "{date_label} from" }
                        input {
                            r#type: "date",
                            value: "{date_from}",
                            onchange: move |event: FormEvent| {
                                date_from.set(event.value());
                                page.set(1);
                            },
                        }
                    }

                    label { class: "portal-field",
                        span { "{date_label} to" }
                        input {
                            r#type: "date",
                            value: "{date_to}",
                            onchange: move |event: FormEvent| {
                                date_to.set(event.value());
                                page.set(1);
                            },
                        }
                    }

                    div { class: "lead-mgmt-filter-actions",
                        PrimaryButton { kind: "submit", "Search" }
                        if has_filters || !search_input().is_empty() {
                            SecondaryButton {
                                onclick: move |_: MouseEvent| {
                                    search_input.set(String::new());
                                    applied_search.set(String::new());
                                    stage.set("All".to_owned());
                                    source.set("All".to_owned());
                                    date_from.set(String::new());
                                    date_to.set(String::new());
                                    page.set(1);
                                },
                                "Clear"
                            }
                        }
                    }
                }
            }

            if !error().is_empty() {
                Notice { tone: "error", text: error() }
            }

            div { class: "lead-mgmt-table",
                RecordTable {
                    columns,
                    rows,
                    empty: empty_text,
                    on_open: move |id: String| {
                        nav.push(lead_detail_route(&access, id));
                    },
                }
            }

            div { class: "lead-mgmt-pager",
                span { class: "lead-mgmt-pager-meta", "{page_summary}" }
                if !mode.is_top50() {
                    div { class: "lead-mgmt-pager-buttons",
                        SecondaryButton {
                            disabled: loading() || current_page <= 1,
                            onclick: move |_: MouseEvent| {
                                page.set(current_page.saturating_sub(1).max(1));
                            },
                            "Previous page"
                        }
                        SecondaryButton {
                            disabled: loading() || !response.has_more,
                            onclick: move |_: MouseEvent| {
                                page.set(current_page.saturating_add(1));
                            },
                            "Next page"
                        }
                    }
                }
            }
        }
    }
}

/// Lead management -> CO Assignment Count: counts of assigned leads and assignment events per case officer.
#[component]
pub fn LeadManagementCoAssignmentCount() -> Element {
    let auth = use_auth();
    let counts = use_new_lead_refresh();

    let mut search_input = use_signal(String::new);
    let mut applied_search = use_signal(String::new);
    let mut date_from = use_signal(String::new);
    let mut date_to = use_signal(String::new);
    let mut reload = use_signal(|| 0u32);

    let mut data = use_signal(CoAssignmentCountResponse::default);
    let mut loading = use_signal(|| true);
    let mut error = use_signal(String::new);

    use_effect(move || {
        let _tick = reload();
        let _live = counts.generation();
        let q = applied_search();
        let df = date_from();
        let dt = date_to();
        let Some(token) = auth.session().map(|session| session.access_token) else {
            loading.set(false);
            return;
        };
        loading.set(true);
        error.set(String::new());
        spawn(async move {
            match fetch_co_assignment_counts(&token, &q, &df, &dt).await {
                Ok(response) => data.set(response),
                Err(failure) => error.set(failure.message),
            }
            loading.set(false);
        });
    });

    let response = data();
    let columns = vec![
        "Case officer".to_owned(),
        "Email".to_owned(),
        "Active leads".to_owned(),
        "Converted".to_owned(),
        "Total assigned".to_owned(),
        "Assignment events".to_owned(),
        "Last assigned".to_owned(),
    ];
    let rows: Vec<TableRow> = response
        .items
        .iter()
        .map(|item: &CoAssignmentCountItem| -> TableRow {
            TableRow {
                id: item.staff_id.clone(),
                cells: vec![
                    Cell::text(item.officer_name.clone()),
                    Cell::text(if item.email.trim().is_empty() {
                        "—".to_owned()
                    } else {
                        item.email.clone()
                    }),
                    Cell::text(item.active_leads.to_string()),
                    Cell::text(item.converted_leads.to_string()),
                    Cell::text(item.total_assigned_leads.to_string()),
                    Cell::text(item.assignment_events.to_string()),
                    Cell::text(format_manila_timestamp(&item.last_assigned_at)),
                ],
            }
        })
        .collect();

    let has_filters =
        !applied_search().is_empty() || !date_from().is_empty() || !date_to().is_empty();
    let empty_text = if loading() {
        "Loading case officer assignment counts...".to_owned()
    } else if has_filters {
        "No case officers match the current filters.".to_owned()
    } else {
        "No case officers found in this branch.".to_owned()
    };

    rsx! {
        section { class: "portal-stack lead-page",
            div { class: "lead-board-bar",
                div { class: "page-header",
                    h1 { class: "page-title", "CO Assignment Count" }
                    p { class: "page-sub", "Assigned lead load and assignment history counts per case officer." }
                }
                div { class: "lead-mgmt-header-actions",
                    SecondaryButton {
                        onclick: move |_: MouseEvent| {
                            reload.set(reload().saturating_add(1));
                        },
                        Icon { svg: icons::REFRESH_CW, size: 15 }
                        "Refresh"
                    }
                }
            }

            div { class: "lead-mgmt-stats",
                div { class: "lead-mgmt-stat",
                    span { class: "lead-mgmt-stat-label", "Case officers" }
                    strong { class: "lead-mgmt-stat-value", "{response.total_officers}" }
                }
                div { class: "lead-mgmt-stat",
                    span { class: "lead-mgmt-stat-label", "Active assigned leads" }
                    strong { class: "lead-mgmt-stat-value", "{response.total_active_leads}" }
                }
                div { class: "lead-mgmt-stat",
                    span { class: "lead-mgmt-stat-label", "Total assigned leads" }
                    strong { class: "lead-mgmt-stat-value", "{response.total_assigned_leads}" }
                }
                div { class: "lead-mgmt-stat",
                    span { class: "lead-mgmt-stat-label", "Assignment events" }
                    strong { class: "lead-mgmt-stat-value", "{response.total_assignment_events}" }
                }
            }

            div { class: "lead-mgmt-filters",
                form {
                    class: "lead-mgmt-filter-grid",
                    onsubmit: move |event: FormEvent| {
                        event.prevent_default();
                        applied_search.set(search_input().trim().to_owned());
                    },
                    label { class: "portal-field",
                        span { "Search case officer" }
                        input {
                            r#type: "search",
                            value: "{search_input}",
                            placeholder: "Officer name or email",
                            oninput: move |event: FormEvent| {
                                search_input.set(event.value());
                            },
                        }
                    }

                    label { class: "portal-field",
                        span { "Events from" }
                        input {
                            r#type: "date",
                            value: "{date_from}",
                            onchange: move |event: FormEvent| {
                                date_from.set(event.value());
                            },
                        }
                    }

                    label { class: "portal-field",
                        span { "Events to" }
                        input {
                            r#type: "date",
                            value: "{date_to}",
                            onchange: move |event: FormEvent| {
                                date_to.set(event.value());
                            },
                        }
                    }

                    div { class: "lead-mgmt-filter-actions",
                        PrimaryButton { kind: "submit", "Search" }
                        if has_filters || !search_input().is_empty() {
                            SecondaryButton {
                                onclick: move |_: MouseEvent| {
                                    search_input.set(String::new());
                                    applied_search.set(String::new());
                                    date_from.set(String::new());
                                    date_to.set(String::new());
                                },
                                "Clear"
                            }
                        }
                    }
                }
            }

            if !error().is_empty() {
                Notice { tone: "error", text: error() }
            }

            div { class: "lead-mgmt-table",
                RecordTable {
                    columns,
                    rows,
                    empty: empty_text,
                    on_open: move |_: String| {},
                }
            }
        }
    }
}

/// Lead management -> CO Engagement Count: counts of logged lead engagements per case officer.
#[component]
pub fn LeadManagementCoEngagementCount() -> Element {
    let auth = use_auth();
    let counts = use_new_lead_refresh();

    let mut search_input = use_signal(String::new);
    let mut applied_search = use_signal(String::new);
    let mut kind = use_signal(|| "All".to_owned());
    let mut date_from = use_signal(String::new);
    let mut date_to = use_signal(String::new);
    let mut reload = use_signal(|| 0u32);

    let mut data = use_signal(CoEngagementCountResponse::default);
    let mut loading = use_signal(|| true);
    let mut error = use_signal(String::new);

    use_effect(move || {
        let _tick = reload();
        let _live = counts.generation();
        let q = applied_search();
        let k = kind();
        let df = date_from();
        let dt = date_to();
        let Some(token) = auth.session().map(|session| session.access_token) else {
            loading.set(false);
            return;
        };
        loading.set(true);
        error.set(String::new());
        spawn(async move {
            match fetch_co_engagement_counts(&token, &q, &k, &df, &dt).await {
                Ok(response) => data.set(response),
                Err(failure) => error.set(failure.message),
            }
            loading.set(false);
        });
    });

    let response = data();
    let kind_options: Vec<String> = ENGAGEMENT_KINDS
        .iter()
        .map(|k: &&str| -> String { (*k).to_owned() })
        .collect();
    let columns = vec![
        "Case officer".to_owned(),
        "Total engagements".to_owned(),
        "Leads engaged".to_owned(),
        "Calls".to_owned(),
        "Meetings".to_owned(),
        "Emails".to_owned(),
        "Chats".to_owned(),
        "Visits".to_owned(),
        "Other".to_owned(),
        "Last engaged".to_owned(),
    ];
    let rows: Vec<TableRow> = response
        .items
        .iter()
        .map(|item: &CoEngagementCountItem| -> TableRow {
            TableRow {
                id: item.staff_id.clone(),
                cells: vec![
                    Cell::text(item.officer_name.clone()),
                    Cell::text(item.total_engagements.to_string()),
                    Cell::text(item.leads_engaged.to_string()),
                    Cell::text(item.calls.to_string()),
                    Cell::text(item.meetings.to_string()),
                    Cell::text(item.emails.to_string()),
                    Cell::text(item.chats.to_string()),
                    Cell::text(item.visits.to_string()),
                    Cell::text(item.other.to_string()),
                    Cell::text(format_manila_timestamp(&item.last_engaged_at)),
                ],
            }
        })
        .collect();

    let has_filters = !applied_search().is_empty()
        || kind() != "All"
        || !date_from().is_empty()
        || !date_to().is_empty();
    let empty_text = if loading() {
        "Loading case officer engagement counts...".to_owned()
    } else if has_filters {
        "No case officers match the current filters.".to_owned()
    } else {
        "No case officers found in this branch.".to_owned()
    };

    rsx! {
        section { class: "portal-stack lead-page",
            div { class: "lead-board-bar",
                div { class: "page-header",
                    h1 { class: "page-title", "CO Engagement Count" }
                    p { class: "page-sub", "Lead engagements logged per case officer, broken down by interaction type." }
                }
                div { class: "lead-mgmt-header-actions",
                    SecondaryButton {
                        onclick: move |_: MouseEvent| {
                            reload.set(reload().saturating_add(1));
                        },
                        Icon { svg: icons::REFRESH_CW, size: 15 }
                        "Refresh"
                    }
                }
            }

            div { class: "lead-mgmt-stats",
                div { class: "lead-mgmt-stat",
                    span { class: "lead-mgmt-stat-label", "Case officers" }
                    strong { class: "lead-mgmt-stat-value", "{response.total_officers}" }
                }
                div { class: "lead-mgmt-stat",
                    span { class: "lead-mgmt-stat-label", "Total engagements" }
                    strong { class: "lead-mgmt-stat-value", "{response.total_engagements}" }
                }
            }

            div { class: "lead-mgmt-filters",
                div { class: "lead-mgmt-stage-row",
                    span { class: "lead-mgmt-filter-label", "Type" }
                    FilterBar {
                        options: kind_options,
                        current: kind(),
                        on_pick: move |value: String| {
                            kind.set(value);
                        },
                    }
                }

                form {
                    class: "lead-mgmt-filter-grid",
                    onsubmit: move |event: FormEvent| {
                        event.prevent_default();
                        applied_search.set(search_input().trim().to_owned());
                    },
                    label { class: "portal-field",
                        span { "Search case officer" }
                        input {
                            r#type: "search",
                            value: "{search_input}",
                            placeholder: "Officer name or email",
                            oninput: move |event: FormEvent| {
                                search_input.set(event.value());
                            },
                        }
                    }

                    label { class: "portal-field",
                        span { "Engaged from" }
                        input {
                            r#type: "date",
                            value: "{date_from}",
                            onchange: move |event: FormEvent| {
                                date_from.set(event.value());
                            },
                        }
                    }

                    label { class: "portal-field",
                        span { "Engaged to" }
                        input {
                            r#type: "date",
                            value: "{date_to}",
                            onchange: move |event: FormEvent| {
                                date_to.set(event.value());
                            },
                        }
                    }

                    div { class: "lead-mgmt-filter-actions",
                        PrimaryButton { kind: "submit", "Search" }
                        if has_filters || !search_input().is_empty() {
                            SecondaryButton {
                                onclick: move |_: MouseEvent| {
                                    search_input.set(String::new());
                                    applied_search.set(String::new());
                                    kind.set("All".to_owned());
                                    date_from.set(String::new());
                                    date_to.set(String::new());
                                },
                                "Clear"
                            }
                        }
                    }
                }
            }

            if !error().is_empty() {
                Notice { tone: "error", text: error() }
            }

            div { class: "lead-mgmt-table",
                RecordTable {
                    columns,
                    rows,
                    empty: empty_text,
                    on_open: move |_: String| {},
                }
            }
        }
    }
}

#[component]
fn EngagementFeedView(mine: bool) -> Element {
    let nav = navigator();
    let access = use_access();
    let auth = use_auth();
    let counts = use_new_lead_refresh();

    let mut search_input = use_signal(String::new);
    let mut applied_search = use_signal(String::new);
    let mut kind = use_signal(|| "All".to_owned());
    let mut date_from = use_signal(String::new);
    let mut date_to = use_signal(String::new);
    let mut page = use_signal(|| 1u32);
    let mut reload = use_signal(|| 0u32);

    let mut data = use_signal(EngagementFeedResponse::default);
    let mut loading = use_signal(|| true);
    let mut error = use_signal(String::new);

    use_effect(move || {
        let _tick = reload();
        let _live = counts.generation();
        let filter = EngagementFeedFilter {
            scope: if mine {
                "mine".to_owned()
            } else {
                "all".to_owned()
            },
            q: applied_search(),
            kind: kind(),
            date_from: date_from(),
            date_to: date_to(),
            page: page(),
            limit: 50,
        };
        let Some(token) = auth.session().map(|session| session.access_token) else {
            loading.set(false);
            return;
        };
        loading.set(true);
        error.set(String::new());
        spawn(async move {
            match fetch_engagement_feed(&token, &filter).await {
                Ok(response) => data.set(response),
                Err(failure) => error.set(failure.message),
            }
            loading.set(false);
        });
    });

    let response = data();
    let kind_options: Vec<String> = ENGAGEMENT_KINDS
        .iter()
        .map(|k: &&str| -> String { (*k).to_owned() })
        .collect();
    let columns = vec![
        "Lead #".to_owned(),
        "Lead".to_owned(),
        "Stage".to_owned(),
        "Type".to_owned(),
        "Summary".to_owned(),
        "Logged by".to_owned(),
        "Assigned to".to_owned(),
        "Occurred at".to_owned(),
    ];
    let rows: Vec<TableRow> = response
        .items
        .iter()
        .map(|item: &EngagementFeedItem| -> TableRow {
            let assignee = if item.assignee_name.trim().is_empty() {
                "Unassigned".to_owned()
            } else {
                item.assignee_name.clone()
            };
            TableRow {
                id: item.lead_id.clone(),
                cells: vec![
                    Cell::text(item.lead_no.clone()),
                    Cell::text(item.lead_name.clone()),
                    Cell::badge(item.stage.clone()),
                    Cell::badge(format_engagement_kind(&item.kind)),
                    Cell::text(item.summary.clone()),
                    Cell::text(item.staff_name.clone()),
                    Cell::text(assignee),
                    Cell::text(format_manila_timestamp(&item.occurred_at)),
                ],
            }
        })
        .collect();

    let current_page = page();
    let has_filters = !applied_search().is_empty()
        || kind() != "All"
        || !date_from().is_empty()
        || !date_to().is_empty();
    let empty_text = if loading() {
        "Loading engagements...".to_owned()
    } else if has_filters {
        "No engagements match the current filters.".to_owned()
    } else if mine {
        "No engagements logged by you or on your assigned leads yet.".to_owned()
    } else {
        "No lead engagements recorded yet.".to_owned()
    };

    let shown_count = response.items.len();
    let page_summary = if loading() {
        format!("Page {current_page} · Loading...")
    } else if response.has_more {
        format!("Page {current_page} · Showing {shown_count} engagements (more available)")
    } else {
        format!("Page {current_page} · Showing {shown_count} engagements")
    };

    let title = if mine {
        "My Recent Engagement"
    } else {
        "Recent Engagement"
    };
    let subtitle = if mine {
        "Latest engagements logged by you or on leads assigned to you."
    } else {
        "Latest lead interactions across the branch, newest first."
    };

    rsx! {
        section { class: "portal-stack lead-page",
            div { class: "lead-board-bar",
                div { class: "page-header",
                    h1 { class: "page-title", "{title}" }
                    p { class: "page-sub", "{subtitle}" }
                }
                div { class: "lead-mgmt-header-actions",
                    SecondaryButton {
                        onclick: move |_: MouseEvent| {
                            reload.set(reload().saturating_add(1));
                        },
                        Icon { svg: icons::REFRESH_CW, size: 15 }
                        "Refresh"
                    }
                }
            }

            div { class: "lead-mgmt-filters",
                div { class: "lead-mgmt-stage-row",
                    span { class: "lead-mgmt-filter-label", "Type" }
                    FilterBar {
                        options: kind_options,
                        current: kind(),
                        on_pick: move |value: String| {
                            kind.set(value);
                            page.set(1);
                        },
                    }
                }

                form {
                    class: "lead-mgmt-filter-grid",
                    onsubmit: move |event: FormEvent| {
                        event.prevent_default();
                        applied_search.set(search_input().trim().to_owned());
                        page.set(1);
                    },
                    label { class: "portal-field",
                        span { "Search engagements" }
                        input {
                            r#type: "search",
                            value: "{search_input}",
                            placeholder: "Lead name, lead #, officer, or summary",
                            oninput: move |event: FormEvent| {
                                search_input.set(event.value());
                            },
                        }
                    }

                    label { class: "portal-field",
                        span { "Occurred from" }
                        input {
                            r#type: "date",
                            value: "{date_from}",
                            onchange: move |event: FormEvent| {
                                date_from.set(event.value());
                                page.set(1);
                            },
                        }
                    }

                    label { class: "portal-field",
                        span { "Occurred to" }
                        input {
                            r#type: "date",
                            value: "{date_to}",
                            onchange: move |event: FormEvent| {
                                date_to.set(event.value());
                                page.set(1);
                            },
                        }
                    }

                    div { class: "lead-mgmt-filter-actions",
                        PrimaryButton { kind: "submit", "Search" }
                        if has_filters || !search_input().is_empty() {
                            SecondaryButton {
                                onclick: move |_: MouseEvent| {
                                    search_input.set(String::new());
                                    applied_search.set(String::new());
                                    kind.set("All".to_owned());
                                    date_from.set(String::new());
                                    date_to.set(String::new());
                                    page.set(1);
                                },
                                "Clear"
                            }
                        }
                    }
                }
            }

            if !error().is_empty() {
                Notice { tone: "error", text: error() }
            }

            div { class: "lead-mgmt-table",
                RecordTable {
                    columns,
                    rows,
                    empty: empty_text,
                    on_open: move |lead_id: String| {
                        nav.push(lead_detail_route(&access, lead_id));
                    },
                }
            }

            div { class: "lead-mgmt-pager",
                span { class: "lead-mgmt-pager-meta", "{page_summary}" }
                div { class: "lead-mgmt-pager-buttons",
                    SecondaryButton {
                        disabled: loading() || current_page <= 1,
                        onclick: move |_: MouseEvent| {
                            page.set(current_page.saturating_sub(1).max(1));
                        },
                        "Previous page"
                    }
                    SecondaryButton {
                        disabled: loading() || !response.has_more,
                        onclick: move |_: MouseEvent| {
                            page.set(current_page.saturating_add(1));
                        },
                        "Next page"
                    }
                }
            }
        }
    }
}

/// Lead management -> Lead Reassignment: reassign a lead and browse reassignment history.
#[component]
pub fn LeadManagementReassignment() -> Element {
    let nav = navigator();
    let access = use_access();
    let auth = use_auth();
    let counts = use_new_lead_refresh();

    // Reassign form state
    let mut lead_query = use_signal(String::new);
    let mut lead_options = use_signal(Vec::<LeadListItem>::new);
    let mut selected_lead = use_signal(String::new);
    let mut officers = use_signal(Vec::<(String, String)>::new);
    let mut selected_officer = use_signal(String::new);
    let mut reason = use_signal(String::new);
    let mut submitting = use_signal(|| false);
    let mut action_error = use_signal(String::new);
    let mut action_ok = use_signal(String::new);

    // History table state
    let mut search_input = use_signal(String::new);
    let mut applied_search = use_signal(String::new);
    let mut date_from = use_signal(String::new);
    let mut date_to = use_signal(String::new);
    let mut page = use_signal(|| 1u32);
    let mut reload = use_signal(|| 0u32);

    let mut data = use_signal(ReassignmentHistoryResponse::default);
    let mut loading = use_signal(|| true);
    let mut error = use_signal(String::new);

    // Load officers once
    use_effect(move || {
        let Some(token) = auth.session().map(|session| session.access_token) else {
            return;
        };
        spawn(async move {
            if let Ok(list) = fetch_officers(&token, "case_officer").await {
                officers.set(list);
            }
        });
    });

    // Load selectable leads for the reassignment form
    use_effect(move || {
        let _tick = reload();
        let q = lead_query();
        let Some(token) = auth.session().map(|session| session.access_token) else {
            return;
        };
        spawn(async move {
            let filter = LeadListFilter {
                sort: "encoded".to_owned(),
                scope: "all".to_owned(),
                q,
                stage: "All".to_owned(),
                source: "All".to_owned(),
                date_from: String::new(),
                date_to: String::new(),
                page: 1,
                limit: 50,
            };
            if let Ok(res) = fetch_lead_list(&token, &filter).await {
                lead_options.set(res.items);
            }
        });
    });

    // Load reassignment history
    use_effect(move || {
        let _tick = reload();
        let _live = counts.generation();
        let filter = ReassignmentHistoryFilter {
            q: applied_search(),
            date_from: date_from(),
            date_to: date_to(),
            page: page(),
            limit: 50,
        };
        let Some(token) = auth.session().map(|session| session.access_token) else {
            loading.set(false);
            return;
        };
        loading.set(true);
        error.set(String::new());
        spawn(async move {
            match fetch_reassignment_history(&token, &filter).await {
                Ok(response) => data.set(response),
                Err(failure) => error.set(failure.message),
            }
            loading.set(false);
        });
    });

    let response = data();
    let columns = vec![
        "Lead #".to_owned(),
        "Lead".to_owned(),
        "Stage".to_owned(),
        "From".to_owned(),
        "To".to_owned(),
        "Assigned by".to_owned(),
        "Reason".to_owned(),
        "Assigned at".to_owned(),
    ];
    let rows: Vec<TableRow> = response
        .items
        .iter()
        .map(|item: &ReassignmentHistoryItem| -> TableRow {
            let from_name = if item.from_staff_name.trim().is_empty() {
                "Unassigned".to_owned()
            } else {
                item.from_staff_name.clone()
            };
            let reason_text = if item.reason.trim().is_empty() {
                "—".to_owned()
            } else {
                item.reason.clone()
            };
            TableRow {
                id: item.lead_id.clone(),
                cells: vec![
                    Cell::text(item.lead_no.clone()),
                    Cell::text(item.lead_name.clone()),
                    Cell::badge(item.stage.clone()),
                    Cell::text(from_name),
                    Cell::text(item.to_staff_name.clone()),
                    Cell::text(item.assigned_by_name.clone()),
                    Cell::text(reason_text),
                    Cell::text(format_manila_timestamp(&item.assigned_at)),
                ],
            }
        })
        .collect();

    let current_page = page();
    let has_filters =
        !applied_search().is_empty() || !date_from().is_empty() || !date_to().is_empty();
    let empty_text = if loading() {
        "Loading reassignment history...".to_owned()
    } else if has_filters {
        "No reassignments match the current filters.".to_owned()
    } else {
        "No lead assignments recorded yet.".to_owned()
    };
    let shown_count = response.items.len();
    let page_summary = if loading() {
        format!("Page {current_page} · Loading...")
    } else if response.has_more {
        format!("Page {current_page} · Showing {shown_count} records (more available)")
    } else {
        format!("Page {current_page} · Showing {shown_count} records")
    };

    rsx! {
        section { class: "portal-stack lead-page",
            div { class: "lead-board-bar",
                div { class: "page-header",
                    h1 { class: "page-title", "Lead Reassignment" }
                    p { class: "page-sub", "Reassign leads between case officers and review assignment history." }
                }
                div { class: "lead-mgmt-header-actions",
                    SecondaryButton {
                        onclick: move |_: MouseEvent| {
                            reload.set(reload().saturating_add(1));
                        },
                        Icon { svg: icons::REFRESH_CW, size: 15 }
                        "Refresh"
                    }
                }
            }

            div { class: "lead-mgmt-reassign-card",
                h2 { class: "maint-card-title", "Reassign a lead" }
                p { class: "maint-card-sub", "Select a lead, choose the new case officer, and record the reason." }
                form {
                    class: "lead-mgmt-reassign-grid",
                    onsubmit: move |event: FormEvent| {
                        event.prevent_default();
                        action_error.set(String::new());
                        action_ok.set(String::new());
                        let lead_id = selected_lead();
                        let to_officer = selected_officer();
                        let why = reason().trim().to_owned();
                        if lead_id.is_empty() {
                            action_error.set("Select a lead to reassign.".to_owned());
                            return;
                        }
                        if to_officer.is_empty() {
                            action_error.set("Choose a case officer.".to_owned());
                            return;
                        }
                        if why.is_empty() {
                            action_error.set("Enter a reason for the reassignment.".to_owned());
                            return;
                        }
                        let Some(token) = auth.session().map(|session| session.access_token) else {
                            action_error.set("Your session has expired. Please sign in again.".to_owned());
                            return;
                        };
                        submitting.set(true);
                        spawn(async move {
                            match reassign_lead(&token, &lead_id, &to_officer, &why).await {
                                Ok(updated) => {
                                    action_ok.set(format!(
                                        "Reassigned {} ({} {}) to {}.",
                                        updated.lead_no,
                                        updated.first_name,
                                        updated.last_name,
                                        updated.assignee_name
                                    ));
                                    selected_lead.set(String::new());
                                    selected_officer.set(String::new());
                                    reason.set(String::new());
                                    counts.bump();
                                    reload.set(reload().saturating_add(1));
                                }
                                Err(failure) => action_error.set(failure.message),
                            }
                            submitting.set(false);
                        });
                    },

                    label { class: "portal-field",
                        span { "Filter lead list" }
                        input {
                            r#type: "search",
                            value: "{lead_query}",
                            placeholder: "Type name or lead #",
                            oninput: move |event: FormEvent| {
                                lead_query.set(event.value());
                            },
                        }
                    }

                    label { class: "portal-field",
                        span { "Lead" }
                        select {
                            value: "{selected_lead}",
                            onchange: move |event: FormEvent| {
                                selected_lead.set(event.value());
                            },
                            option { value: "", "Select a lead..." }
                            for lead in lead_options() {
                                {
                                    let current_owner = if lead.assignee_name.is_empty() {
                                        "Unassigned"
                                    } else {
                                        lead.assignee_name.as_str()
                                    };
                                    let label = format!(
                                        "{} — {} {} ({})",
                                        lead.lead_no, lead.first_name, lead.last_name, current_owner
                                    );
                                    rsx! {
                                        option { value: "{lead.id}", "{label}" }
                                    }
                                }
                            }
                        }
                    }

                    label { class: "portal-field",
                        span { "New case officer" }
                        select {
                            value: "{selected_officer}",
                            onchange: move |event: FormEvent| {
                                selected_officer.set(event.value());
                            },
                            option { value: "", "Select case officer..." }
                            for (oid, oname) in officers() {
                                option { value: "{oid}", "{oname}" }
                            }
                        }
                    }

                    label { class: "portal-field",
                        span { "Reason" }
                        input {
                            r#type: "text",
                            value: "{reason}",
                            placeholder: "Reason for reassignment",
                            oninput: move |event: FormEvent| {
                                reason.set(event.value());
                            },
                        }
                    }

                    div { class: "lead-mgmt-filter-actions",
                        PrimaryButton {
                            kind: "submit",
                            disabled: submitting(),
                            if submitting() { "Reassigning..." } else { "Reassign lead" }
                        }
                    }
                }

                if !action_error().is_empty() {
                    Notice { tone: "error", text: action_error() }
                }
                if !action_ok().is_empty() {
                    Notice { tone: "ok", text: action_ok() }
                }
            }

            div { class: "lead-mgmt-filters",
                form {
                    class: "lead-mgmt-filter-grid",
                    onsubmit: move |event: FormEvent| {
                        event.prevent_default();
                        applied_search.set(search_input().trim().to_owned());
                        page.set(1);
                    },
                    label { class: "portal-field",
                        span { "Search history" }
                        input {
                            r#type: "search",
                            value: "{search_input}",
                            placeholder: "Lead name, lead #, officer, or reason",
                            oninput: move |event: FormEvent| {
                                search_input.set(event.value());
                            },
                        }
                    }

                    label { class: "portal-field",
                        span { "Assigned from" }
                        input {
                            r#type: "date",
                            value: "{date_from}",
                            onchange: move |event: FormEvent| {
                                date_from.set(event.value());
                                page.set(1);
                            },
                        }
                    }

                    label { class: "portal-field",
                        span { "Assigned to" }
                        input {
                            r#type: "date",
                            value: "{date_to}",
                            onchange: move |event: FormEvent| {
                                date_to.set(event.value());
                                page.set(1);
                            },
                        }
                    }

                    div { class: "lead-mgmt-filter-actions",
                        PrimaryButton { kind: "submit", "Search" }
                        if has_filters || !search_input().is_empty() {
                            SecondaryButton {
                                onclick: move |_: MouseEvent| {
                                    search_input.set(String::new());
                                    applied_search.set(String::new());
                                    date_from.set(String::new());
                                    date_to.set(String::new());
                                    page.set(1);
                                },
                                "Clear"
                            }
                        }
                    }
                }
            }

            if !error().is_empty() {
                Notice { tone: "error", text: error() }
            }

            div { class: "lead-mgmt-table",
                RecordTable {
                    columns,
                    rows,
                    empty: empty_text,
                    on_open: move |lead_id: String| {
                        nav.push(lead_detail_route(&access, lead_id));
                    },
                }
            }

            div { class: "lead-mgmt-pager",
                span { class: "lead-mgmt-pager-meta", "{page_summary}" }
                div { class: "lead-mgmt-pager-buttons",
                    SecondaryButton {
                        disabled: loading() || current_page <= 1,
                        onclick: move |_: MouseEvent| {
                            page.set(current_page.saturating_sub(1).max(1));
                        },
                        "Previous page"
                    }
                    SecondaryButton {
                        disabled: loading() || !response.has_more,
                        onclick: move |_: MouseEvent| {
                            page.set(current_page.saturating_add(1));
                        },
                        "Next page"
                    }
                }
            }
        }
    }
}
