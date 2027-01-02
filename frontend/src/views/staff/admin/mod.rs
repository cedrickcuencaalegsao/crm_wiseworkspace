use crate::components::buttons::{PrimaryButton, SecondaryButton};
use crate::components::page_toolbar::PageToolbar;
use crate::components::portal_form::{Notice, SelectField, TextField};
use crate::components::record_table::{Cell, FilterBar, RecordTable, TableRow};
use crate::hooks::use_auth::{use_auth, Session};
use crate::routes::Route;
use crate::state::{
    format_money, use_workspace, ApiKey, BackupRun, MasterItem, PackageService, StaffUser, TODAY,
};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

mod live;
mod user_edit;

pub use user_edit::AdminUserLive;
pub use live::{AdminBranches, AdminClients, AdminInstitutions, AdminReports, AdminSettings};

#[component]
pub fn AdminHome() -> Element {
    let ws = use_workspace().snapshot();
    rsx! {
        section { class: "portal-stack admin-page admin-home admin-screen",
            div { class: "page-header",
                h1 { class: "page-title", "Admin" }
                p { class: "page-sub",
                    "Masterlists, people, records, audit, archive, backups, errors, workflows, and the API."
                }
            }
            ul { class: "admin-home-counts",
                li {
                    strong { "{ws.leads.len()}" }
                    span { "Leads" }
                }
                li {
                    strong { "{ws.clients.len()}" }
                    span { "Clients" }
                }
                li {
                    strong { "{ws.proposals.len()}" }
                    span { "Proposals" }
                }
                li {
                    strong { "{ws.staff.len()}" }
                    span { "Staff" }
                }
            }
            div { class: "admin-home-groups",
                section { class: "admin-home-group", aria_label: "People and organisations",
                    h2 { class: "admin-home-group-title", "People and organisations" }
                    ul { class: "admin-home-list",
                        AdminHomeLink { label: "Users", route: Route::AdminUsers { tab: None } }
                        AdminHomeLink { label: "Access requests", route: Route::AdminAccessRequests { request: None } }
                        AdminHomeLink { label: "Clients", route: Route::AdminClients {} }
                        AdminHomeLink { label: "Institutions", route: Route::AdminInstitutions {} }
                    }
                }
                section { class: "admin-home-group", aria_label: "Setup",
                    h2 { class: "admin-home-group-title", "Setup" }
                    ul { class: "admin-home-list",
                        AdminHomeLink { label: "Masterlists", route: Route::AdminMasterlists {} }
                        AdminHomeLink { label: "Branches", route: Route::AdminBranches {} }
                        AdminHomeLink { label: "Settings", route: Route::AdminSettings {} }
                        AdminHomeLink { label: "Packages", route: Route::AdminPackages {} }
                    }
                }
                section { class: "admin-home-group", aria_label: "Oversight",
                    h2 { class: "admin-home-group-title", "Oversight" }
                    ul { class: "admin-home-list",
                        AdminHomeLink { label: "Records", route: Route::AdminRecords {} }
                        AdminHomeLink { label: "Reports", route: Route::AdminReports {} }
                        AdminHomeLink { label: "Audit", route: Route::AdminAudit {} }
                        AdminHomeLink { label: "System performance", route: Route::SystemDashboard {} }
                        AdminHomeLink { label: "Archive", route: Route::AdminArchive {} }
                        AdminHomeLink { label: "Backups", route: Route::AdminBackups {} }
                        AdminHomeLink { label: "Errors", route: Route::AdminErrors {} }
                        AdminHomeLink { label: "Workflows", route: Route::AdminWorkflows {} }
                        AdminHomeLink { label: "API", route: Route::AdminApi {} }
                    }
                }
            }
            live::AdminHomeTools {}
            MaintenanceCard {}
        }
    }
}

#[component]
fn AdminHomeLink(label: &'static str, route: Route) -> Element {
    let nav = navigator();
    rsx! {
        li {
            button {
                class: "admin-home-row",
                r#type: "button",
                onclick: move |_| {
                    nav.push(route.clone());
                },
                span { class: "admin-home-row-text",
                    span { class: "admin-home-row-label", "{label}" }
                }
                svg {
                    class: "admin-home-chevron",
                    view_box: "0 0 16 16",
                    width: "16",
                    height: "16",
                    fill: "none",
                    stroke: "currentColor",
                    stroke_width: "1.5",
                    stroke_linecap: "round",
                    stroke_linejoin: "round",
                    "aria-hidden": "true",
                    path { d: "M6 3.5 10.5 8 6 12.5" }
                }
            }
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct MaintenancePayload {
    enabled: bool,
    message: String,
    retry_after_secs: u64,
}

fn maintenance_api_url(path: &str) -> String {
    let origin = web_sys::window()
        .and_then(|w: web_sys::Window| w.location().origin().ok())
        .unwrap_or_default();
    format!("{origin}{path}")
}

#[component]
fn MaintenanceCard() -> Element {
    let auth = use_auth();
    let mut enabled = use_signal(|| false);
    let mut message = use_signal(|| {
        "Wise Workspace is undergoing scheduled maintenance. Please try again shortly.".to_owned()
    });
    let mut retry_after = use_signal(|| "120".to_owned());
    let mut loading = use_signal(|| true);
    let mut saving = use_signal(|| false);
    let mut notice = use_signal(String::new);
    let mut notice_tone = use_signal(|| "ok");

    use_effect(move || {
        let token = auth.session().map(|s: Session| s.access_token);
        spawn(async move {
            let Some(token) = token else {
                loading.set(false);
                return;
            };
            let client = reqwest::Client::new();
            let resp = client
                .get(maintenance_api_url("/api/admin/maintenance"))
                .bearer_auth(token)
                .send()
                .await;
            if let Ok(res) = resp {
                if let Ok(data) = res.json::<MaintenancePayload>().await {
                    enabled.set(data.enabled);
                    message.set(data.message);
                    retry_after.set(data.retry_after_secs.to_string());
                }
            }
            loading.set(false);
        });
    });

    let toggle = use_callback(move |next_enabled: bool| {
        if saving() {
            return;
        }
        let Some(token) = auth.session().map(|s: Session| s.access_token) else {
            notice_tone.set("warn");
            notice.set("Sign in as an administrator first.".to_owned());
            return;
        };
        let secs = retry_after()
            .trim()
            .parse::<u64>()
            .unwrap_or(120)
            .clamp(10, 86_400);
        let payload = MaintenancePayload {
            enabled: next_enabled,
            message: message(),
            retry_after_secs: secs,
        };
        saving.set(true);
        notice.set(String::new());
        spawn(async move {
            let client = reqwest::Client::new();
            let resp = client
                .put(maintenance_api_url("/api/admin/maintenance"))
                .bearer_auth(token)
                .json(&payload)
                .send()
                .await;
            match resp {
                Ok(res) if res.status().is_success() => {
                    if let Ok(updated) = res.json::<MaintenancePayload>().await {
                        enabled.set(updated.enabled);
                        message.set(updated.message);
                        retry_after.set(updated.retry_after_secs.to_string());
                        notice_tone.set("ok");
                        notice.set(if updated.enabled {
                            "Maintenance mode enabled. Non-admin API requests now receive HTTP 503."
                                .to_owned()
                        } else {
                            "Maintenance mode disabled. Normal traffic restored.".to_owned()
                        });
                    }
                }
                Ok(res) => {
                    notice_tone.set("warn");
                    notice.set(format!(
                        "Could not update maintenance mode (HTTP {}).",
                        res.status().as_u16()
                    ));
                }
                Err(err) => {
                    notice_tone.set("warn");
                    notice.set(format!("Request failed: {err}"));
                }
            }
            saving.set(false);
        });
    });

    let status_class = if enabled() {
        "maint-badge is-active"
    } else {
        "maint-badge is-live"
    };
    let status_label = if loading() {
        "Checking status..."
    } else if enabled() {
        "Maintenance active (HTTP 503)"
    } else {
        "Live — normal traffic"
    };

    rsx! {
        div { class: "maint-card",
            div { class: "maint-card-head",
                div {
                    h2 { class: "maint-card-title", "Application Maintenance Mode" }
                    p { class: "maint-card-sub",
                        "Pause non-admin API traffic with HTTP 503 while Docker remains running. Administrators stay signed in."
                    }
                }
                span { class: "{status_class}", "{status_label}" }
            }
            if !notice().is_empty() {
                Notice { tone: notice_tone(), text: notice() }
            }
            div { class: "maint-card-fields",
                TextField {
                    label: "Maintenance message".to_owned(),
                    value: message(),
                    on_input: move |v: String| message.set(v),
                }
                TextField {
                    label: "Retry-After (seconds)".to_owned(),
                    value: retry_after(),
                    on_input: move |v: String| retry_after.set(v),
                }
            }
            div { class: "maint-card-actions",
                if enabled() {
                    PrimaryButton { onclick: move |_| toggle.call(false),
                        if saving() {
                            "Updating..."
                        } else {
                            "Disable maintenance mode"
                        }
                    }
                    SecondaryButton { onclick: move |_| toggle.call(true), "Save message" }
                } else {
                    PrimaryButton { onclick: move |_| toggle.call(true),
                        if saving() {
                            "Updating..."
                        } else {
                            "Enable maintenance mode"
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub fn AdminMasterlistsLegacy() -> Element {
    let store = use_workspace();
    let ws = store.snapshot();
    let lists = [
        "document_types",
        "stages",
        "programs",
        "schools",
        "lead_sources",
        "countries",
    ];
    let mut list = use_signal(|| "document_types".to_owned());
    let mut name = use_signal(String::new);
    let mut notice = use_signal(String::new);
    let options: Vec<(String, String)> = lists
        .iter()
        .map(|l| (l.to_string(), l.replace('_', " ")))
        .collect();
    let rows: Vec<TableRow> = ws
        .master
        .iter()
        .filter(|item| item.list == list())
        .map(|item| TableRow {
            id: item.id.clone(),
            cells: vec![Cell::text(item.code.clone()), Cell::text(item.name.clone())],
        })
        .collect();
    rsx! {
        section { class: "portal-stack admin-page admin-screen",
            div { class: "page-header",
                h1 { class: "page-title", "Masterlists" }
                p { class: "page-sub",
                    "Document types, stages, programs, schools, lead sources, and countries."
                }
            }
            if !notice().is_empty() {
                Notice { tone: "ok", text: notice() }
            }
            SelectField {
                label: "List".to_owned(),
                value: list(),
                options,
                on_input: move |v| list.set(v),
            }
            div { class: "portal-inline",
                TextField {
                    label: "Name".to_owned(),
                    value: name(),
                    on_input: move |v| name.set(v),
                }
                PrimaryButton {
                    onclick: move |_| {
                        if name().trim().is_empty() {
                            return;
                        }
                        store
                            .update(|ws| {
                                let id = ws.alloc("MS");
                                ws.master
                                    .insert(
                                        0,
                                        MasterItem {
                                            id,
                                            list: list(),
                                            name: name().trim().to_owned(),
                                            code: name().trim().to_ascii_lowercase().replace(' ', "-"),
                                        },
                                    );
                                ws.audit("changed", "added a masterlist row");
                            });
                        name.set(String::new());
                        notice.set("Saved.".into());
                    },
                    "Add"
                }
            }
            RecordTable {
                columns: vec!["Code".into(), "Name".into()],
                rows,
                on_open: move |id: String| {
                    store
                        .update(move |ws| {
                            ws.master.retain(|item| item.id != id);
                            ws.audit("changed", &format!("removed master {id}"));
                        });
                },
            }
        }
    }
}

#[component]
pub fn AdminUsersLegacy() -> Element {
    let store = use_workspace();
    let ws = store.snapshot();
    let mut name = use_signal(String::new);
    let mut email = use_signal(String::new);
    let mut role = use_signal(|| "case_officer".to_owned());
    let mut departments = use_signal(|| "sales".to_owned());
    let mut notice = use_signal(String::new);
    let roles = [
        "admin",
        "sales_manager",
        "case_officer",
        "accountant",
        "documentation_officer",
        "marketing_officer",
    ]
    .into_iter()
    .map(|r| (r.to_owned(), r.to_owned()))
    .collect::<Vec<_>>();
    let rows: Vec<TableRow> = ws
        .staff
        .iter()
        .map(|s| TableRow {
            id: s.id.clone(),
            cells: vec![
                Cell::text(s.name.clone()),
                Cell::text(s.email.clone()),
                Cell::text(s.roles.join(", ")),
                Cell::text(s.departments.join(", ")),
                Cell::text(s.branch.clone()),
            ],
        })
        .collect();
    rsx! {
        section { class: "portal-stack admin-page admin-screen",
            div { class: "page-header",
                h1 { class: "page-title", "Users and roles" }
                p { class: "page-sub",
                    "A person can belong to more than one department. Separate department codes with a comma."
                }
            }
            if !notice().is_empty() {
                Notice { tone: "ok", text: notice() }
            }
            div { class: "portal-form",
                TextField {
                    label: "Name".to_owned(),
                    value: name(),
                    on_input: move |v| name.set(v),
                }
                TextField {
                    label: "Email".to_owned(),
                    value: email(),
                    on_input: move |v| email.set(v),
                }
                SelectField {
                    label: "Role".to_owned(),
                    value: role(),
                    options: roles,
                    on_input: move |v| role.set(v),
                }
                TextField {
                    label: "Departments".to_owned(),
                    value: departments(),
                    on_input: move |v| departments.set(v),
                    placeholder: "sales, documentation".to_owned(),
                }
            }
            PrimaryButton {
                onclick: move |_| {
                    store
                        .update(|ws| {
                            let id = ws.alloc("ST");
                            ws.staff
                                .insert(
                                    0,
                                    StaffUser {
                                        id,
                                        name: name(),
                                        email: email(),
                                        roles: vec![role()],
                                        departments: departments()
                                            .split(',')
                                            .map(|d| d.trim().to_owned())
                                            .filter(|d| !d.is_empty())
                                            .collect(),
                                        branch: "Manila".into(),
                                    },
                                );
                            ws.audit("changed", "added a staff user");
                        });
                    notice.set("User saved.".into());
                },
                "Add user"
            }
            RecordTable {
                columns: vec![
                    "Name".into(),
                    "Email".into(),
                    "Roles".into(),
                    "Departments".into(),
                    "Branch".into(),
                ],
                rows,
                on_open: move |id: String| {
                    store
                        .update(move |ws| {
                            if let Some(user) = ws.staff.iter_mut().find(|s| s.id == id) {
                                if !user.departments.iter().any(|d| d == "documentation") {
                                    user.departments.push("documentation".into());
                                }
                                if !user.roles.iter().any(|r| r == "documentation_officer") {
                                    user.roles.push("documentation_officer".into());
                                }
                            }
                            ws.audit("changed", &format!("added a department on {id}"));
                        });
                    notice.set("Added Documentation to that user.".into());
                },
            }
        }
    }
}

#[component]
pub fn AdminPackagesLegacy() -> Element {
    let store = use_workspace();
    let ws = store.snapshot();
    let mut name = use_signal(String::new);
    let mut kind = use_signal(|| "package".to_owned());
    let mut price = use_signal(|| "15000".to_owned());
    let mut notice = use_signal(String::new);
    let rows: Vec<TableRow> = ws
        .catalog
        .iter()
        .map(|item| TableRow {
            id: item.id.clone(),
            cells: vec![
                Cell::text(item.name.clone()),
                Cell::badge(item.kind.clone()),
                Cell::text(format_money(item.price, &item.currency)),
            ],
        })
        .collect();
    rsx! {
        section { class: "portal-stack admin-page admin-screen",
            div { class: "page-header",
                h1 { class: "page-title", "Packages and services" }
            }
            if !notice().is_empty() {
                Notice { tone: "ok", text: notice() }
            }
            div { class: "portal-form",
                TextField {
                    label: "Name".to_owned(),
                    value: name(),
                    on_input: move |v| name.set(v),
                }
                SelectField {
                    label: "Kind".to_owned(),
                    value: kind(),
                    options: vec![("package".into(), "Package".into()), ("service".into(), "Service".into())],
                    on_input: move |v| kind.set(v),
                }
                TextField {
                    label: "Price".to_owned(),
                    value: price(),
                    on_input: move |v| price.set(v),
                }
            }
            PrimaryButton {
                onclick: move |_| {
                    let Some(amount) = crate::state::parse_money(&price()) else {
                        return;
                    };
                    store
                        .update(|ws| {
                            let id = ws.alloc("PK");
                            ws.catalog
                                .insert(
                                    0,
                                    PackageService {
                                        id,
                                        kind: kind(),
                                        name: name(),
                                        price: amount,
                                        currency: "PHP".into(),
                                    },
                                );
                            ws.audit("changed", "added a package");
                        });
                    notice.set("Saved.".into());
                },
                "Add"
            }
            RecordTable {
                columns: vec!["Name".into(), "Kind".into(), "Price".into()],
                rows,
                on_open: move |_| {},
            }
        }
    }
}

#[component]
pub fn AdminRecordsLegacy() -> Element {
    let store = use_workspace();
    let nav = navigator();
    let ws = store.snapshot();
    let mut tab = use_signal(|| "Leads".to_owned());
    let mut notice = use_signal(String::new);
    let (kind, rows) = match tab().as_str() {
        "Clients" => (
            "client",
            ws.clients
                .iter()
                .map(|c| TableRow {
                    id: c.id.clone(),
                    cells: vec![Cell::text(c.name.clone()), Cell::text(c.email.clone())],
                })
                .collect(),
        ),
        "Proposals" => (
            "proposal",
            ws.proposals
                .iter()
                .map(|p| TableRow {
                    id: p.id.clone(),
                    cells: vec![Cell::text(p.title.clone()), Cell::badge(p.status.clone())],
                })
                .collect(),
        ),
        "Payments" => (
            "invoice",
            ws.invoices
                .iter()
                .map(|i| TableRow {
                    id: i.id.clone(),
                    cells: vec![
                        Cell::text(ws.client_name(&i.client_id)),
                        Cell::text(format_money(i.total, &i.currency)),
                    ],
                })
                .collect(),
        ),
        "Contracts" => (
            "contract",
            ws.contracts
                .iter()
                .map(|c| TableRow {
                    id: c.id.clone(),
                    cells: vec![
                        Cell::text(c.title.clone()),
                        Cell::text(ws.client_name(&c.client_id)),
                    ],
                })
                .collect(),
        ),
        _ => (
            "lead",
            ws.leads
                .iter()
                .map(|l| TableRow {
                    id: l.id.clone(),
                    cells: vec![Cell::text(l.name()), Cell::text(l.email.clone())],
                })
                .collect(),
        ),
    };
    rsx! {
        section { class: "portal-stack admin-page admin-screen",
            div { class: "page-header",
                h1 { class: "page-title", "Records" }
                p { class: "page-sub",
                    "Open a row to move it to the archive. Restore it from Archive."
                }
            }
            if !notice().is_empty() {
                Notice { tone: "ok", text: notice() }
            }
            FilterBar {
                options: vec![
                    "Leads".into(),
                    "Clients".into(),
                    "Proposals".into(),
                    "Payments".into(),
                    "Contracts".into(),
                ],
                current: tab(),
                on_pick: move |v| tab.set(v),
            }
            RecordTable {
                columns: vec!["Record".into(), "Detail".into()],
                rows,
                on_open: move |id: String| {
                    let kind = kind.to_owned();
                    match store.update(move |ws| ws.archive_record(&kind, &id, "Archived by admin"))
                    {
                        Ok(()) => notice.set("Moved to the archive.".into()),
                        Err(err) => notice.set(err),
                    }
                },
            }
            SecondaryButton {
                onclick: move |_| {
                    nav.push(Route::AdminArchive {});
                },
                "Open archive"
            }
        }
    }
}
#[component]
pub fn AdminArchiveLegacy() -> Element {
    let store = use_workspace();
    let ws = store.snapshot();
    let mut notice = use_signal(String::new);
    let rows: Vec<TableRow> = ws
        .archive
        .iter()
        .map(|a| TableRow {
            id: a.id.clone(),
            cells: vec![
                Cell::text(a.label.clone()),
                Cell::text(a.reason.clone()),
                Cell::text(a.at.clone()),
            ],
        })
        .collect();
    rsx! {
        section { class: "portal-stack admin-page admin-screen",
            div { class: "page-header",
                h1 { class: "page-title", "Archive" }
                p { class: "page-sub", "Deleted records wait here and can be restored." }
            }
            if !notice().is_empty() {
                Notice { tone: "ok", text: notice() }
            }
            RecordTable {
                columns: vec!["Record".into(), "Reason".into(), "When".into()],
                rows,
                empty: "The archive is empty.".to_owned(),
                on_open: move |id: String| {
                    match store.update(|ws| ws.restore(&id)) {
                        Ok(()) => notice.set("Restored.".into()),
                        Err(err) => notice.set(err),
                    }
                },
            }
        }
    }
}

#[component]
pub fn AdminBackups() -> Element {
    let store = use_workspace();
    let ws = store.snapshot();
    let rows: Vec<TableRow> = ws
        .backups
        .iter()
        .map(|b| TableRow {
            id: b.id.clone(),
            cells: vec![Cell::text(b.at.clone()), Cell::badge(b.status.clone())],
        })
        .collect();
    rsx! {
        section { class: "portal-stack admin-page admin-screen",
            div { class: "page-header",
                h1 { class: "page-title", "Backups" }
                p { class: "page-sub",
                    "Automatic backup every 3 hours. This screen records a sample run only."
                }
            }
            div { class: "admin-split",
                div { class: "admin-panel admin-split-side",
                    h2 { class: "admin-panel-title", "Run a backup" }
                    p { class: "page-sub", "Record a backup run now. Scheduled backups run every 3 hours." }
            PrimaryButton {
                onclick: move |_| {
                    store
                        .update(|ws| {
                            let id = ws.alloc("BK");
                            ws.backups
                                .insert(
                                    0,
                                    BackupRun {
                                        id,
                                        at: format!("{TODAY} 15:00"),
                                        status: "verified".into(),
                                    },
                                );
                            ws.audit("changed", "ran a backup");
                        });
                },
                "Run backup now"
            }
                }
                div { class: "admin-panel admin-split-main",
                    h2 { class: "admin-panel-title", "Backup runs" }
            RecordTable {
                columns: vec!["When".into(), "Status".into()],
                rows,
                on_open: move |_| {},
            }
                }
            }
        }
    }
}

#[component]
pub fn AdminErrors() -> Element {
    let ws = use_workspace().snapshot();
    let mut selected = use_signal(|| ws.errors.first().map(|e| e.id.clone()).unwrap_or_default());
    let rows: Vec<TableRow> = ws
        .errors
        .iter()
        .map(|e| TableRow {
            id: e.id.clone(),
            cells: vec![
                Cell::text(e.title.clone()),
                Cell::text(e.count.to_string()),
                Cell::text(e.at.clone()),
            ],
        })
        .collect();
    let detail = ws.errors.iter().find(|e| e.id == selected()).cloned();
    rsx! {
        section { class: "portal-stack admin-page admin-screen",
            div { class: "page-header",
                h1 { class: "page-title", "Error reports" }
                p { class: "page-sub",
                    "Each error has a detailed email report and a short SMS alert."
                }
            }
            div { class: "admin-split is-detail-right",
                div { class: "admin-panel admin-split-main",
                    h2 { class: "admin-panel-title", "Errors" }
            RecordTable {
                columns: vec!["Error".into(), "Count".into(), "When".into()],
                rows,
                on_open: move |id: String| selected.set(id),
            }
                }
                div { class: "admin-split-detail",
            if let Some(error) = detail {
                article { class: "admin-panel admin-error-detail",
                    h2 { class: "admin-panel-title", "Error details" }
                    h3 { class: "card-title", "{error.title}" }
                    p { "{error.detail}" }
                    p { "{error.sms}" }
                }
            } else {
                    div { class: "admin-panel admin-access-placeholder",
                        h2 { class: "admin-panel-title", "Error details" }
                        p { class: "page-sub", "Select an error to see its report." }
                    }
                }
                }
                }
        }
    }
}

#[component]
pub fn AdminWorkflows() -> Element {
    let store = use_workspace();
    let ws = store.snapshot();
    let mut notice = use_signal(String::new);
    let rows: Vec<TableRow> = ws
        .workflows
        .iter()
        .map(|w| TableRow {
            id: w.id.clone(),
            cells: vec![
                Cell::text(w.name.clone()),
                Cell::text(w.condition.clone()),
                Cell::text(w.action.clone()),
                Cell::badge(if w.enabled { "enabled" } else { "disabled" }),
            ],
        })
        .collect();
    rsx! {
        section { class: "portal-stack admin-page admin-screen",
            div { class: "page-header",
                h1 { class: "page-title", "Workflows" }
                p { class: "page-sub", "Open a rule to toggle it. Edit the condition below." }
            }
            if !notice().is_empty() {
                Notice { tone: "ok", text: notice() }
            }
            div { class: "admin-panel",
                h2 { class: "admin-panel-title", "Rules" }
            RecordTable {
                columns: vec!["Rule".into(), "Condition".into(), "Action".into(), "State".into()],
                rows,
                on_open: move |id: String| {
                    store
                        .update(move |ws| {
                            if let Some(rule) = ws.workflows.iter_mut().find(|w| w.id == id) {
                                rule.enabled = !rule.enabled;
                                if rule.condition.contains("90 days") {
                                    rule.condition = "Passport expires within 60 days".into();
                                }
                            }
                            ws.audit("changed", &format!("workflow {id}"));
                        });
                    notice.set("Workflow updated.".into());
                },
            }
            }
        }
    }
}

#[component]
pub fn AdminApi() -> Element {
    let store = use_workspace();
    let ws = store.snapshot();
    let mut name = use_signal(|| "Partner import".to_owned());
    let mut notice = use_signal(String::new);
    let rows: Vec<TableRow> = ws
        .api_keys
        .iter()
        .map(|k| TableRow {
            id: k.id.clone(),
            cells: vec![
                Cell::text(k.name.clone()),
                Cell::text(k.token.clone()),
                Cell::text(k.created.clone()),
            ],
        })
        .collect();
    rsx! {
        section { class: "portal-stack admin-page admin-screen",
            PageToolbar {
                title: "API and transfer".to_owned(),
                subtitle: "Create a key, or export and import a JSON snapshot of leads.".to_owned(),
                export_name: "api-keys".to_owned(),
                export_headers: vec!["Name".into(), "Token".into(), "Created".into()],
                export_rows: rows.iter().map(|r| r.cells.iter().map(|c| c.text.clone()).collect()).collect(),
            }
            if !notice().is_empty() {
                Notice { tone: "ok", text: notice() }
            }
            div { class: "admin-split",
                div { class: "admin-panel admin-split-side",
                    h2 { class: "admin-panel-title", "Create a key or export" }
            div { class: "portal-inline",
                TextField {
                    label: "Key name".to_owned(),
                    value: name(),
                    on_input: move |v| name.set(v),
                }
                PrimaryButton {
                    onclick: move |_| {
                        store
                            .update(|ws| {
                                let id = ws.alloc("AK");
                                let token = format!("wise_live_{}", &id);
                                ws.api_keys
                                    .insert(
                                        0,
                                        ApiKey {
                                            id,
                                            name: name(),
                                            token,
                                            created: TODAY.into(),
                                        },
                                    );
                                ws.audit("changed", "created an API key");
                            });
                        notice.set("Key created. It is only stored in this browser session.".into());
                    },
                    "Create key"
                }
                SecondaryButton {
                    onclick: move |_| {
                        let payload = store
                            .map(|ws| {
                                ws.leads
                                    .iter()
                                    .take(5)
                                    .map(|l| format!("{},{},{}", l.first_name, l.last_name, l.email))
                                    .collect::<Vec<_>>()
                                    .join("\n")
                            });
                        notice.set(format!("Export sample:\n{payload}"));
                        store.update(|ws| ws.audit("exported", "lead json sample"));
                    },
                    "Export sample"
                }
            }
                }
                div { class: "admin-panel admin-split-main",
                    h2 { class: "admin-panel-title", "API keys" }
            RecordTable {
                columns: vec!["Name".into(), "Token".into(), "Created".into()],
                rows,
                on_open: move |_| {},
            }
                }
            }
        }
    }
}

#[component]
pub fn AdminMasterlists() -> Element {
    rsx! { live::AdminMasterlistsLive {} }
}

#[component]
pub fn AdminUsers(tab: Option<String>) -> Element {
    rsx! { live::AdminUsersLive { tab } }
}

#[component]
pub fn AdminUser(id: String) -> Element {
    rsx! { AdminUserLive { id } }
}

#[component]
pub fn AdminRole(id: String) -> Element {
    rsx! { live::AdminRoleLive { id } }
}

#[component]
pub fn AdminAccessRequests(request: Option<String>) -> Element {
    rsx! { live::AdminAccessRequestsLive { request } }
}

#[component]
pub fn AdminPackages() -> Element {
    rsx! { live::AdminPackagesLive {} }
}

#[component]
pub fn AdminRecords() -> Element {
    rsx! { live::AdminRecordsLive {} }
}

#[component]
pub fn AdminAudit() -> Element {
    rsx! { live::AdminAuditLive {} }
}

#[component]
pub fn AdminArchive() -> Element {
    rsx! { live::AdminArchiveLive {} }
}
