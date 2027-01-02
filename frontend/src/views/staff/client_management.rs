//! Client management submenu, for administrators and department managers.
//!
//! Pages: List All Clients, List Confirmed Clients, Assign to Docu Officer,
//! List Client Assignments, PO Clients, AO Clients, Clients Reassignment.
//! The route guard in `access.rs` keeps officers out, and every API endpoint
//! rejects them too.
//!
//! PO is the Processing Officer and AO is the Admission Officer
//! (`client_assignments.assignment_role` = `processing` / `admission`).
//! A confirmed client has at least one confirmed (accepted) proposal.

use dioxus::prelude::*;
use serde_json::{json, Value};

use crate::admin_api;
use crate::components::buttons::{PrimaryButton, SecondaryButton};
use crate::components::icons::{self, Icon};
use crate::components::portal_form::Notice;
use crate::hooks::use_auth::{use_auth, AuthStatus};

const PAGE_SIZE_OPTIONS: [usize; 4] = [10, 25, 50, 100];

fn text(row: &Value, key: &str) -> String {
    match row.get(key) {
        Some(Value::String(value)) => value.clone(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    }
}

fn or_dash(value: String) -> String {
    if value.trim().is_empty() {
        "—".to_owned()
    } else {
        value
    }
}

fn status_label(status: &str) -> String {
    let mut chars = status.replace('_', " ");
    if let Some(first) = chars.get_mut(0..1) {
        first.make_ascii_uppercase();
    }
    chars
}

fn matches_search(row: &Value, search: &str, keys: &[&str]) -> bool {
    if search.is_empty() {
        return true;
    }
    let needle = search.to_lowercase();
    keys.iter()
        .any(|key| text(row, key).to_lowercase().contains(&needle))
}

/// Page numbers around the current page (at most 7, with 0 meaning an ellipsis).
fn page_window(current: usize, total_pages: usize) -> Vec<usize> {
    if total_pages <= 7 {
        return (1..=total_pages).collect();
    }
    let mut pages = vec![1usize];
    let start = current.saturating_sub(1).max(2);
    let end = (current + 1).min(total_pages - 1);
    if start > 2 {
        pages.push(0);
    }
    for candidate in start..=end {
        pages.push(candidate);
    }
    if end < total_pages - 1 {
        pages.push(0);
    }
    pages.push(total_pages);
    pages
}

/// The access token, but only once the session is signed in. While a stored
/// token is being refreshed (Restoring) the stored token is expired, so pages
/// wait instead of sending it.
fn signed_in_token(auth: &crate::hooks::use_auth::Auth) -> Option<String> {
    if auth.status() != AuthStatus::SignedIn {
        return None;
    }
    auth.session().map(|session| session.access_token)
}

fn rows_of(value: Value) -> Vec<Value> {
    value
        .get("rows")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

/// Which client list a page shows.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ClientListKind {
    All,
    Confirmed,
    Po,
    Ao,
}

impl ClientListKind {
    fn endpoint(self) -> &'static str {
        match self {
            Self::All => "/api/client-management/all-clients",
            Self::Confirmed => "/api/client-management/confirmed-clients",
            Self::Po => "/api/client-management/po-clients",
            Self::Ao => "/api/client-management/ao-clients",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::All => "List All Clients",
            Self::Confirmed => "List Confirmed Clients",
            Self::Po => "PO Clients",
            Self::Ao => "AO Clients",
        }
    }

    fn subtitle(self) -> &'static str {
        match self {
            Self::All => "Every client, with their status, stage, case officer, and branch.",
            Self::Confirmed => "Clients with a confirmed proposal.",
            Self::Po => "Clients assigned to a processing officer (PO).",
            Self::Ao => "Clients assigned to an admission officer (AO).",
        }
    }

    fn empty(self) -> &'static str {
        match self {
            Self::All => "No clients yet.",
            Self::Confirmed => "No clients have a confirmed proposal yet.",
            Self::Po => "No clients are assigned to a processing officer yet.",
            Self::Ao => "No clients are assigned to an admission officer yet.",
        }
    }

    fn columns(self) -> Vec<&'static str> {
        let mut columns = vec![
            "Client #",
            "Name",
            "Email",
            "Status",
            "Stage",
            "Case officer",
        ];
        match self {
            Self::All => {}
            Self::Confirmed => columns.extend(["Confirmed proposal", "Confirmed on"]),
            Self::Po => columns.push("Processing officer (PO)"),
            Self::Ao => columns.push("Admission officer (AO)"),
        }
        columns.extend(["Branch", "Country", "Created"]);
        columns
    }

    fn cells(self, row: &Value) -> Vec<String> {
        let mut cells = vec![
            text(row, "ref"),
            text(row, "name"),
            text(row, "email"),
            status_label(&text(row, "status")),
            text(row, "stage"),
            text(row, "owner"),
        ];
        match self {
            Self::All => {}
            Self::Confirmed => {
                cells.push(text(row, "confirmed_proposal"));
                cells.push(text(row, "confirmed_at"));
            }
            Self::Po => cells.push(text(row, "processing_officer")),
            Self::Ao => cells.push(text(row, "admission_officer")),
        }
        cells.extend([
            text(row, "branch"),
            text(row, "country"),
            text(row, "created"),
        ]);
        cells
    }
}

const CLIENT_SEARCH_KEYS: [&str; 10] = [
    "ref",
    "name",
    "email",
    "owner",
    "branch",
    "country",
    "admission_officer",
    "processing_officer",
    "confirmed_proposal",
    "stage",
];

#[component]
fn ClientListView(kind: ClientListKind) -> Element {
    let auth = use_auth();
    let mut rows = use_signal(Vec::<Value>::new);
    let mut loading = use_signal(|| true);
    let mut error = use_signal(String::new);
    let mut reload = use_signal(|| 0u32);
    let mut search_input = use_signal(String::new);
    let mut search = use_signal(String::new);
    let mut status = use_signal(|| "All".to_owned());
    let mut branch = use_signal(|| "All".to_owned());
    let mut page = use_signal(|| 1usize);
    let mut per_page = use_signal(|| 25usize);

    let status_now = auth.status();
    use_effect(use_reactive!(|(status_now, kind)| {
        let _tick = reload();
        let _ = status_now;
        let Some(token) = signed_in_token(&auth) else {
            return;
        };
        loading.set(true);
        error.set(String::new());
        spawn(async move {
            match admin_api::get(&token, kind.endpoint()).await {
                Ok(value) => rows.set(rows_of(value)),
                Err(message) => {
                    rows.set(Vec::new());
                    error.set(message);
                }
            }
            loading.set(false);
        });
    }));

    let all = rows();
    let mut statuses: Vec<String> = Vec::new();
    let mut branches: Vec<String> = Vec::new();
    for row in &all {
        let s = text(row, "status");
        if !s.is_empty() && !statuses.contains(&s) {
            statuses.push(s);
        }
        let b = text(row, "branch");
        if !b.is_empty() && !branches.contains(&b) {
            branches.push(b);
        }
    }
    statuses.sort();
    branches.sort();

    let current_search = search();
    let current_status = status();
    let current_branch = branch();
    let filtered: Vec<Value> = all
        .iter()
        .filter(|row| matches_search(row, current_search.trim(), &CLIENT_SEARCH_KEYS))
        .filter(|row| current_status == "All" || text(row, "status") == current_status)
        .filter(|row| current_branch == "All" || text(row, "branch") == current_branch)
        .cloned()
        .collect();

    let total = filtered.len();
    let rows_per_page = per_page().max(1);
    let total_pages = total.div_ceil(rows_per_page).max(1);
    let current_page = page().clamp(1, total_pages);
    let start = (current_page - 1) * rows_per_page;
    let shown: Vec<Value> = filtered
        .iter()
        .skip(start)
        .take(rows_per_page)
        .cloned()
        .collect();
    let shown_count = shown.len();
    let failed = !error().is_empty();
    let has_filters =
        !current_search.trim().is_empty() || current_status != "All" || current_branch != "All";

    let empty_text = if loading() {
        "Loading clients...".to_owned()
    } else if failed {
        "Clients could not be loaded.".to_owned()
    } else if has_filters {
        "No clients match the current filters.".to_owned()
    } else {
        kind.empty().to_owned()
    };
    let page_summary = if loading() {
        "Loading clients...".to_owned()
    } else if failed {
        "Could not load clients".to_owned()
    } else if shown_count == 0 {
        format!("Showing 0 of {total}")
    } else {
        format!(
            "Showing {} to {} of {total}",
            start + 1,
            start + shown_count
        )
    };
    let pages = page_window(current_page, total_pages);
    let columns = kind.columns();
    let column_count = columns.len().to_string();

    rsx! {
        section { class: "portal-stack lead-page lead-mgmt-page",
            div { class: "lead-board-bar",
                div { class: "page-header",
                    h1 { class: "page-title", "{kind.title()}" }
                    p { class: "page-sub", "{kind.subtitle()}" }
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
                form {
                    class: "lead-mgmt-filter-grid lead-mgmt-filter-grid-wide",
                    onsubmit: move |event: FormEvent| {
                        event.prevent_default();
                        search.set(search_input().trim().to_owned());
                        page.set(1);
                    },
                    label { class: "portal-field lead-mgmt-search-field",
                        span { "Search clients" }
                        input {
                            r#type: "search",
                            value: "{search_input}",
                            placeholder: "Name, client #, email, officer, or branch",
                            oninput: move |event: FormEvent| {
                                search_input.set(event.value());
                            },
                        }
                    }
                    label { class: "portal-field",
                        span { "Status" }
                        select {
                            value: "{current_status}",
                            onchange: move |event: FormEvent| {
                                status.set(event.value());
                                page.set(1);
                            },
                            option { value: "All", "All statuses" }
                            for option_status in statuses {
                                option { key: "{option_status}", value: "{option_status}", "{status_label(&option_status)}" }
                            }
                        }
                    }
                    label { class: "portal-field",
                        span { "Branch" }
                        select {
                            value: "{current_branch}",
                            onchange: move |event: FormEvent| {
                                branch.set(event.value());
                                page.set(1);
                            },
                            option { value: "All", "All branches" }
                            for option_branch in branches {
                                option { key: "{option_branch}", value: "{option_branch}", "{option_branch}" }
                            }
                        }
                    }
                    div { class: "lead-mgmt-filter-actions",
                        PrimaryButton { kind: "submit", "Search" }
                        if has_filters || !search_input().is_empty() {
                            SecondaryButton {
                                onclick: move |_: MouseEvent| {
                                    search_input.set(String::new());
                                    search.set(String::new());
                                    status.set("All".to_owned());
                                    branch.set("All".to_owned());
                                    page.set(1);
                                },
                                "Clear filters"
                            }
                        }
                    }
                }
            }

            if failed {
                Notice { tone: "error", text: error() }
            }

            div { class: "lead-mgmt-table",
                table { class: "record-table",
                    thead {
                        tr {
                            for column in columns {
                                th { key: "{column}", "{column}" }
                            }
                        }
                    }
                    tbody {
                        if shown.is_empty() {
                            tr { td { colspan: "{column_count}", "{empty_text}" } }
                        }
                        for row in shown {
                            tr { key: "{text(&row, \"id\")}",
                                for (index, cell) in kind.cells(&row).into_iter().enumerate() {
                                    td { key: "{index}", "{or_dash(cell.clone())}" }
                                }
                            }
                        }
                    }
                }
            }

            Pager {
                page_summary,
                rows_per_page,
                current_page,
                total_pages,
                pages,
                loading: loading(),
                on_per_page: move |value: usize| {
                    per_page.set(value);
                    page.set(1);
                },
                on_page: move |value: usize| page.set(value),
            }
        }
    }
}

#[component]
fn Pager(
    page_summary: String,
    rows_per_page: usize,
    current_page: usize,
    total_pages: usize,
    pages: Vec<usize>,
    loading: bool,
    on_per_page: EventHandler<usize>,
    on_page: EventHandler<usize>,
) -> Element {
    rsx! {
        div { class: "lead-mgmt-pager",
            div { class: "lead-mgmt-pager-left",
                span { class: "lead-mgmt-pager-meta", "{page_summary}" }
                label { class: "lead-mgmt-per-page",
                    span { "Rows per page" }
                    select {
                        value: "{rows_per_page}",
                        onchange: move |event: FormEvent| {
                            if let Ok(value) = event.value().parse::<usize>() {
                                if PAGE_SIZE_OPTIONS.contains(&value) {
                                    on_per_page.call(value);
                                }
                            }
                        },
                        for size in PAGE_SIZE_OPTIONS {
                            option { key: "{size}", value: "{size}", "{size}" }
                        }
                    }
                }
            }
            nav { class: "lead-mgmt-pager-buttons", "aria-label": "Pagination",
                SecondaryButton {
                    disabled: loading || current_page <= 1,
                    onclick: move |_: MouseEvent| {
                        on_page.call(current_page.saturating_sub(1).max(1));
                    },
                    "Previous"
                }
                div { class: "lead-mgmt-page-numbers",
                    for (index, number) in pages.iter().copied().enumerate() {
                        if number == 0 {
                            span { key: "gap-{index}", class: "lead-mgmt-page-gap", "…" }
                        } else {
                            button {
                                key: "page-{number}",
                                r#type: "button",
                                class: if number == current_page { "lead-mgmt-page-number is-active" } else { "lead-mgmt-page-number" },
                                "aria-current": if number == current_page { "page" } else { "false" },
                                "aria-label": "Page {number}",
                                disabled: loading,
                                onclick: move |_: MouseEvent| {
                                    on_page.call(number);
                                },
                                "{number}"
                            }
                        }
                    }
                }
                span { class: "lead-mgmt-pager-meta lead-mgmt-page-label", "Page {current_page} of {total_pages}" }
                SecondaryButton {
                    disabled: loading || current_page >= total_pages,
                    onclick: move |_: MouseEvent| {
                        on_page.call((current_page + 1).min(total_pages));
                    },
                    "Next"
                }
            }
        }
    }
}

/// Client management (and List All Clients).
#[component]
pub fn ClientManagement() -> Element {
    rsx! { ClientListView { kind: ClientListKind::All } }
}

#[component]
pub fn ClientManagementAllClients() -> Element {
    rsx! { ClientListView { kind: ClientListKind::All } }
}

#[component]
pub fn ClientManagementConfirmedClients() -> Element {
    rsx! { ClientListView { kind: ClientListKind::Confirmed } }
}

#[component]
pub fn ClientManagementPoClients() -> Element {
    rsx! { ClientListView { kind: ClientListKind::Po } }
}

#[component]
pub fn ClientManagementAoClients() -> Element {
    rsx! { ClientListView { kind: ClientListKind::Ao } }
}

// ---------------------------------------------------------------------------
// Simple paged table shared by List Client Assignments and the reassignment history.
// ---------------------------------------------------------------------------

#[derive(Clone, PartialEq)]
struct SimpleColumn {
    label: &'static str,
    key: &'static str,
}

#[component]
fn SimpleTablePage(
    title: &'static str,
    subtitle: &'static str,
    endpoint: &'static str,
    columns: Vec<SimpleColumn>,
    empty: &'static str,
    reload_tick: u32,
) -> Element {
    let auth = use_auth();
    let mut rows = use_signal(Vec::<Value>::new);
    let mut loading = use_signal(|| true);
    let mut error = use_signal(String::new);
    let mut reload = use_signal(|| 0u32);
    let mut search_input = use_signal(String::new);
    let mut search = use_signal(String::new);
    let mut page = use_signal(|| 1usize);
    let mut per_page = use_signal(|| 25usize);

    let status_now = auth.status();
    use_effect(use_reactive!(|(status_now, reload_tick)| {
        let _tick = reload();
        let _ = (status_now, reload_tick);
        let Some(token) = signed_in_token(&auth) else {
            return;
        };
        loading.set(true);
        error.set(String::new());
        spawn(async move {
            match admin_api::get(&token, endpoint).await {
                Ok(value) => rows.set(rows_of(value)),
                Err(message) => {
                    rows.set(Vec::new());
                    error.set(message);
                }
            }
            loading.set(false);
        });
    }));

    let keys: Vec<&str> = columns.iter().map(|column| column.key).collect();
    let current_search = search();
    let filtered: Vec<Value> = rows()
        .iter()
        .filter(|row| matches_search(row, current_search.trim(), &keys))
        .cloned()
        .collect();
    let total = filtered.len();
    let rows_per_page = per_page().max(1);
    let total_pages = total.div_ceil(rows_per_page).max(1);
    let current_page = page().clamp(1, total_pages);
    let start = (current_page - 1) * rows_per_page;
    let shown: Vec<Value> = filtered
        .iter()
        .skip(start)
        .take(rows_per_page)
        .cloned()
        .collect();
    let shown_count = shown.len();
    let failed = !error().is_empty();
    let empty_text = if loading() {
        "Loading...".to_owned()
    } else if failed {
        "The list could not be loaded.".to_owned()
    } else if !current_search.trim().is_empty() {
        "No rows match the search.".to_owned()
    } else {
        empty.to_owned()
    };
    let page_summary = if shown_count == 0 {
        format!("Showing 0 of {total}")
    } else {
        format!(
            "Showing {} to {} of {total}",
            start + 1,
            start + shown_count
        )
    };
    let pages = page_window(current_page, total_pages);
    let column_count = columns.len().to_string();

    rsx! {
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
            form {
                class: "lead-mgmt-filter-grid",
                onsubmit: move |event: FormEvent| {
                    event.prevent_default();
                    search.set(search_input().trim().to_owned());
                    page.set(1);
                },
                label { class: "portal-field lead-mgmt-search-field",
                    span { "Search" }
                    input {
                        r#type: "search",
                        value: "{search_input}",
                        placeholder: "Client, officer, or assignment",
                        oninput: move |event: FormEvent| search_input.set(event.value()),
                    }
                }
                div { class: "lead-mgmt-filter-actions",
                    PrimaryButton { kind: "submit", "Search" }
                    if !current_search.trim().is_empty() || !search_input().is_empty() {
                        SecondaryButton {
                            onclick: move |_: MouseEvent| {
                                search_input.set(String::new());
                                search.set(String::new());
                                page.set(1);
                            },
                            "Clear"
                        }
                    }
                }
            }
        }
        if failed {
            Notice { tone: "error", text: error() }
        }
        div { class: "lead-mgmt-table",
            table { class: "record-table",
                thead {
                    tr {
                        for column in columns.iter() {
                            th { key: "{column.key}", "{column.label}" }
                        }
                    }
                }
                tbody {
                    if shown.is_empty() {
                        tr { td { colspan: "{column_count}", "{empty_text}" } }
                    }
                    for row in shown {
                        tr { key: "{text(&row, \"id\")}",
                            for column in columns.iter() {
                                td { key: "{column.key}", "{or_dash(text(&row, column.key))}" }
                            }
                        }
                    }
                }
            }
        }
        Pager {
            page_summary,
            rows_per_page,
            current_page,
            total_pages,
            pages,
            loading: loading(),
            on_per_page: move |value: usize| {
                per_page.set(value);
                page.set(1);
            },
            on_page: move |value: usize| page.set(value),
        }
    }
}

fn col(label: &'static str, key: &'static str) -> SimpleColumn {
    SimpleColumn { label, key }
}

/// List Client Assignments.
#[component]
pub fn ClientManagementAssignments() -> Element {
    rsx! {
        section { class: "portal-stack lead-page lead-mgmt-page",
            SimpleTablePage {
                title: "List Client Assignments",
                subtitle: "Current case officer, admission officer (AO), and processing officer (PO) assignments.",
                endpoint: "/api/client-management/assignments",
                columns: vec![
                    col("Client #", "ref"),
                    col("Client", "client_name"),
                    col("Assignment", "assignment_label"),
                    col("Officer", "officer"),
                    col("Department", "department"),
                    col("Assigned by", "assigned_by"),
                    col("Assigned at", "assigned_at"),
                    col("Branch", "branch"),
                ],
                empty: "No client assignments yet.",
                reload_tick: 0,
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Assign to Docu Officer and Clients Reassignment forms.
// ---------------------------------------------------------------------------

fn client_options(rows: &[Value]) -> Vec<(String, String)> {
    rows.iter()
        .map(|row| {
            let reference = text(row, "ref");
            let name = text(row, "name");
            let label = if reference.is_empty() {
                name
            } else {
                format!("{reference} · {name}")
            };
            (text(row, "id"), label)
        })
        .collect()
}

fn officer_options(rows: &[Value]) -> Vec<(String, String)> {
    rows.iter()
        .map(|row| {
            let branch = text(row, "branch");
            let name = text(row, "name");
            let label = if branch.is_empty() {
                name
            } else {
                format!("{name} · {branch}")
            };
            (text(row, "id"), label)
        })
        .collect()
}

/// Assign to Docu Officer.
#[component]
pub fn ClientManagementAssignDocuOfficer() -> Element {
    let auth = use_auth();
    let mut clients = use_signal(Vec::<Value>::new);
    let mut officers = use_signal(Vec::<Value>::new);
    let mut load_error = use_signal(String::new);
    let mut client_id = use_signal(String::new);
    let mut assignment_role = use_signal(|| "admission".to_owned());
    let mut officer_id = use_signal(String::new);
    let mut submitting = use_signal(|| false);
    let mut action_error = use_signal(String::new);
    let mut action_ok = use_signal(String::new);
    let mut reload = use_signal(|| 0u32);

    let status_now = auth.status();
    use_effect(use_reactive!(|status_now| {
        let _tick = reload();
        let _ = status_now;
        let Some(token) = signed_in_token(&auth) else {
            return;
        };
        spawn(async move {
            load_error.set(String::new());
            match admin_api::get(&token, "/api/client-management/all-clients").await {
                Ok(value) => clients.set(rows_of(value)),
                Err(message) => load_error.set(message),
            }
            match admin_api::get(&token, "/api/client-management/officers?kind=documentation").await
            {
                Ok(value) => officers.set(rows_of(value)),
                Err(message) => load_error.set(message),
            }
        });
    }));

    let client_rows = clients();
    let officer_rows = officers();
    let selected_client = client_rows
        .iter()
        .find(|row| text(row, "id") == client_id())
        .cloned();
    let role_now = assignment_role();
    let current_for_role = selected_client.as_ref().map(|row| {
        let key = if role_now == "processing" {
            "processing_officer"
        } else {
            "admission_officer"
        };
        text(row, key)
    });

    rsx! {
        section { class: "portal-stack lead-page lead-mgmt-page",
            div { class: "lead-board-bar",
                div { class: "page-header",
                    h1 { class: "page-title", "Assign to Docu Officer" }
                    p { class: "page-sub", "Assign a client to a documentation officer as admission officer (AO) or processing officer (PO)." }
                }
            }
            if !load_error().is_empty() {
                Notice { tone: "error", text: load_error() }
            }
            div { class: "lead-mgmt-reassign-card",
                h2 { class: "maint-card-title", "Assign a client" }
                p { class: "maint-card-sub", "Choose the client, the assignment type, and the documentation officer." }
                form {
                    class: "lead-mgmt-reassign-grid",
                    onsubmit: move |event: FormEvent| {
                        event.prevent_default();
                        action_error.set(String::new());
                        action_ok.set(String::new());
                        if client_id().is_empty() {
                            action_error.set("Choose a client.".to_owned());
                            return;
                        }
                        if officer_id().is_empty() {
                            action_error.set("Choose a documentation officer.".to_owned());
                            return;
                        }
                        let Some(token) = signed_in_token(&auth) else {
                            action_error.set("Sign in to continue.".to_owned());
                            return;
                        };
                        let body = json!({
                            "client_id": client_id(),
                            "officer_id": officer_id(),
                            "assignment_role": assignment_role(),
                        });
                        submitting.set(true);
                        spawn(async move {
                            match admin_api::send(
                                reqwest::Method::POST,
                                &token,
                                "/api/client-management/assign-docu-officer",
                                Some(body),
                            )
                            .await
                            {
                                Ok(value) => {
                                    let message = text(&value, "message");
                                    action_ok.set(if message.is_empty() { "Officer assigned.".to_owned() } else { message });
                                    officer_id.set(String::new());
                                    reload.set(reload().saturating_add(1));
                                }
                                Err(message) => action_error.set(message),
                            }
                            submitting.set(false);
                        });
                    },
                    label { class: "portal-field",
                        span { "Client" }
                        select {
                            value: "{client_id}",
                            onchange: move |event: FormEvent| client_id.set(event.value()),
                            option { value: "", "Choose a client" }
                            for (id, label) in client_options(&client_rows) {
                                option { key: "{id}", value: "{id}", "{label}" }
                            }
                        }
                    }
                    label { class: "portal-field",
                        span { "Assignment type" }
                        select {
                            value: "{assignment_role}",
                            onchange: move |event: FormEvent| assignment_role.set(event.value()),
                            option { value: "admission", "Admission officer (AO)" }
                            option { value: "processing", "Processing officer (PO)" }
                        }
                    }
                    label { class: "portal-field",
                        span { "Documentation officer" }
                        select {
                            value: "{officer_id}",
                            onchange: move |event: FormEvent| officer_id.set(event.value()),
                            option { value: "", "Choose a documentation officer" }
                            for (id, label) in officer_options(&officer_rows) {
                                option { key: "{id}", value: "{id}", "{label}" }
                            }
                        }
                    }
                    div { class: "lead-mgmt-filter-actions",
                        PrimaryButton { kind: "submit", disabled: submitting(),
                            if submitting() { "Assigning..." } else { "Assign officer" }
                        }
                    }
                }
                if officer_rows.is_empty() && load_error().is_empty() {
                    p { class: "page-sub", "No active documentation officers yet. Create them in user management." }
                }
                if let Some(current) = current_for_role {
                    p { class: "page-sub",
                        if current.trim().is_empty() {
                            "This client has no officer for this assignment type yet."
                        } else {
                            "Current officer for this assignment type: {current}. Use Clients Reassignment to change it."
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
        }
    }
}

/// Clients Reassignment.
#[component]
pub fn ClientManagementReassignment() -> Element {
    let auth = use_auth();
    let mut assignments = use_signal(Vec::<Value>::new);
    let mut docu_officers = use_signal(Vec::<Value>::new);
    let mut case_officers = use_signal(Vec::<Value>::new);
    let mut load_error = use_signal(String::new);
    let mut assignment_role = use_signal(|| "case_officer".to_owned());
    let mut client_id = use_signal(String::new);
    let mut officer_id = use_signal(String::new);
    let mut reason = use_signal(String::new);
    let mut submitting = use_signal(|| false);
    let mut action_error = use_signal(String::new);
    let mut action_ok = use_signal(String::new);
    let mut reload = use_signal(|| 0u32);

    let status_now = auth.status();
    use_effect(use_reactive!(|status_now| {
        let _tick = reload();
        let _ = status_now;
        let Some(token) = signed_in_token(&auth) else {
            return;
        };
        spawn(async move {
            load_error.set(String::new());
            match admin_api::get(&token, "/api/client-management/assignments").await {
                Ok(value) => assignments.set(rows_of(value)),
                Err(message) => load_error.set(message),
            }
            match admin_api::get(&token, "/api/client-management/officers?kind=documentation").await
            {
                Ok(value) => docu_officers.set(rows_of(value)),
                Err(message) => load_error.set(message),
            }
            match admin_api::get(&token, "/api/client-management/officers?kind=case_officer").await
            {
                Ok(value) => case_officers.set(rows_of(value)),
                Err(message) => load_error.set(message),
            }
        });
    }));

    let role_now = assignment_role();
    let assignment_rows: Vec<Value> = assignments()
        .iter()
        .filter(|row| text(row, "assignment_role") == role_now)
        .cloned()
        .collect();
    let client_choices: Vec<(String, String)> = assignment_rows
        .iter()
        .map(|row| {
            let reference = text(row, "ref");
            let label = format!(
                "{reference} · {} (now: {})",
                text(row, "client_name"),
                text(row, "officer")
            );
            (text(row, "client_id"), label)
        })
        .collect();
    let current_officer_id = assignment_rows
        .iter()
        .find(|row| text(row, "client_id") == client_id())
        .map(|row| text(row, "officer_id"))
        .unwrap_or_default();
    let officer_rows: Vec<Value> = if role_now == "case_officer" {
        case_officers()
    } else {
        docu_officers()
    };
    let officer_choices: Vec<(String, String)> = officer_options(&officer_rows)
        .into_iter()
        .filter(|(id, _)| *id != current_officer_id)
        .collect();
    let history_tick = reload();

    rsx! {
        section { class: "portal-stack lead-page lead-mgmt-page",
            div { class: "lead-board-bar",
                div { class: "page-header",
                    h1 { class: "page-title", "Clients Reassignment" }
                    p { class: "page-sub", "Move a client from one officer to another and review the reassignment history." }
                }
            }
            if !load_error().is_empty() {
                Notice { tone: "error", text: load_error() }
            }
            div { class: "lead-mgmt-reassign-card",
                h2 { class: "maint-card-title", "Reassign a client" }
                p { class: "maint-card-sub", "Choose the assignment type, the client, the new officer, and the reason." }
                form {
                    class: "lead-mgmt-reassign-grid",
                    onsubmit: move |event: FormEvent| {
                        event.prevent_default();
                        action_error.set(String::new());
                        action_ok.set(String::new());
                        if client_id().is_empty() {
                            action_error.set("Choose a client.".to_owned());
                            return;
                        }
                        if officer_id().is_empty() {
                            action_error.set("Choose the new officer.".to_owned());
                            return;
                        }
                        let Some(token) = signed_in_token(&auth) else {
                            action_error.set("Sign in to continue.".to_owned());
                            return;
                        };
                        let body = json!({
                            "client_id": client_id(),
                            "officer_id": officer_id(),
                            "assignment_role": assignment_role(),
                            "reason": reason().trim(),
                        });
                        submitting.set(true);
                        spawn(async move {
                            match admin_api::send(
                                reqwest::Method::POST,
                                &token,
                                "/api/client-management/reassign",
                                Some(body),
                            )
                            .await
                            {
                                Ok(value) => {
                                    let message = text(&value, "message");
                                    action_ok.set(if message.is_empty() { "Client reassigned.".to_owned() } else { message });
                                    client_id.set(String::new());
                                    officer_id.set(String::new());
                                    reason.set(String::new());
                                    reload.set(reload().saturating_add(1));
                                }
                                Err(message) => action_error.set(message),
                            }
                            submitting.set(false);
                        });
                    },
                    label { class: "portal-field",
                        span { "Assignment type" }
                        select {
                            value: "{assignment_role}",
                            onchange: move |event: FormEvent| {
                                assignment_role.set(event.value());
                                client_id.set(String::new());
                                officer_id.set(String::new());
                            },
                            option { value: "case_officer", "Case officer" }
                            option { value: "admission", "Admission officer (AO)" }
                            option { value: "processing", "Processing officer (PO)" }
                        }
                    }
                    label { class: "portal-field",
                        span { "Client" }
                        select {
                            value: "{client_id}",
                            onchange: move |event: FormEvent| {
                                client_id.set(event.value());
                                officer_id.set(String::new());
                            },
                            option { value: "", "Choose a client" }
                            for (id, label) in client_choices {
                                option { key: "{id}", value: "{id}", "{label}" }
                            }
                        }
                    }
                    label { class: "portal-field",
                        span { "New officer" }
                        select {
                            value: "{officer_id}",
                            onchange: move |event: FormEvent| officer_id.set(event.value()),
                            option { value: "", "Choose the new officer" }
                            for (id, label) in officer_choices {
                                option { key: "{id}", value: "{id}", "{label}" }
                            }
                        }
                    }
                    label { class: "portal-field",
                        span { "Reason (optional)" }
                        textarea {
                            value: "{reason}",
                            maxlength: "500",
                            rows: "3",
                            oninput: move |event: FormEvent| reason.set(event.value()),
                        }
                    }
                    div { class: "lead-mgmt-filter-actions",
                        PrimaryButton { kind: "submit", disabled: submitting(),
                            if submitting() { "Reassigning..." } else { "Reassign client" }
                        }
                    }
                }
                if assignment_rows.is_empty() && load_error().is_empty() {
                    p { class: "page-sub", "No clients have this assignment type yet." }
                }
                if !action_error().is_empty() {
                    Notice { tone: "error", text: action_error() }
                }
                if !action_ok().is_empty() {
                    Notice { tone: "ok", text: action_ok() }
                }
            }

            SimpleTablePage {
                title: "Reassignment history",
                subtitle: "Clients moved from one officer to another.",
                endpoint: "/api/client-management/reassignments",
                columns: vec![
                    col("Client #", "ref"),
                    col("Client", "client_name"),
                    col("Assignment", "assignment_label"),
                    col("From", "from_officer"),
                    col("To", "to_officer"),
                    col("Reassigned by", "assigned_by"),
                    col("Reason", "reason"),
                    col("Reassigned at", "reassigned_at"),
                ],
                empty: "No client reassignments yet.",
                reload_tick: history_tick,
            }
        }
    }
}
