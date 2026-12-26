use dioxus::prelude::*;

use crate::access::{use_access, Access};
use crate::components::buttons::{PrimaryButton, SecondaryButton};
use crate::components::icons::{self, Icon};
use crate::components::portal_form::Notice;
use crate::components::record_table::{Cell, FilterBar, RecordTable, TableRow};
use crate::hooks::use_auth::use_auth;
use crate::leads_api::{
    fetch_lead_list, format_manila_timestamp, use_new_lead_refresh, LeadListFilter, LeadListItem,
    LeadListResponse, SOURCES,
};
use crate::routes::Route;
use crate::state::LEAD_STAGES;
use crate::views::staff::sales::SalesLeads;

/// Picks the lead detail route the signed-in user is permitted to open.
pub fn lead_detail_route(access: &Access, id: String) -> Route {
    if access.sales {
        Route::SalesLead { id }
    } else {
        Route::MarketingLead { id }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LeadTableMode {
    Encoded,
    Assigned,
}

impl LeadTableMode {
    fn sort_param(self) -> &'static str {
        match self {
            Self::Encoded => "encoded",
            Self::Assigned => "assigned",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Encoded => "Recently encoded",
            Self::Assigned => "Recently assigned",
        }
    }

    fn subtitle(self) -> &'static str {
        match self {
            Self::Encoded => "Latest leads added to the system, newest first.",
            Self::Assigned => "Leads ordered by their most recent assignment.",
        }
    }

    fn date_label(self) -> &'static str {
        match self {
            Self::Encoded => "Encoded",
            Self::Assigned => "Assigned",
        }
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

fn build_rows(mode: LeadTableMode, items: &[LeadListItem]) -> Vec<TableRow> {
    items
        .iter()
        .map(|lead: &LeadListItem| -> TableRow {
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
            let cells = match mode {
                LeadTableMode::Encoded => {
                    let encoded_by = if lead.created_by_name.trim().is_empty() {
                        "—".to_owned()
                    } else {
                        lead.created_by_name.clone()
                    };
                    vec![
                        Cell::text(lead.lead_no.clone()),
                        Cell::text(lead.name()),
                        Cell::badge(lead.stage.clone()),
                        Cell::text(source),
                        Cell::text(lead.score.to_string()),
                        Cell::text(encoded_by),
                        Cell::text(assignee),
                        Cell::text(format_manila_timestamp(&lead.created_at)),
                    ]
                }
                LeadTableMode::Assigned => {
                    let assigned_by = if lead.assigned_by_name.trim().is_empty() {
                        "—".to_owned()
                    } else {
                        lead.assigned_by_name.clone()
                    };
                    vec![
                        Cell::text(lead.lead_no.clone()),
                        Cell::text(lead.name()),
                        Cell::badge(lead.stage.clone()),
                        Cell::text(source),
                        Cell::text(lead.score.to_string()),
                        Cell::text(assignee),
                        Cell::text(assigned_by),
                        Cell::text(format_manila_timestamp(&lead.assigned_at)),
                    ]
                }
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
            q: applied_search(),
            stage: stage(),
            source: source(),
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
        format!("Page {current_page} · Loading...")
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
                            for item in SOURCES.iter() {
                                option { key: "{item}", value: "{item}", "{item}" }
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
                        PrimaryButton {
                            onclick: move |_: MouseEvent| {
                                applied_search.set(search_input().trim().to_owned());
                                page.set(1);
                            },
                            "Apply"
                        }
                        if has_filters {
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

            // RecordTable keeps its own client-side search box and pager over the
            // rows it is given. The wrapper hides both (see design.css) so only the
            // server-side search above and the server-side pager below are shown.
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
