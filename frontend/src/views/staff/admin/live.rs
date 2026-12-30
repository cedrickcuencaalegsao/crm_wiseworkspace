//! Live admin pages backed by the admin API (features.md A.4 to A.16).

use dioxus::prelude::*;
use serde_json::{json, Value};

use crate::admin_api::{self, arr, b, enc, list, money, s};
use crate::components::buttons::{PrimaryButton, SecondaryButton};
use crate::components::portal_form::{AreaField, CheckField, Notice, SelectField, TextField};
use crate::components::record_table::{Cell, FilterBar, RecordTable, TableRow};

pub fn token_or_empty() -> String {
    admin_api::token().unwrap_or_default()
}

pub fn options_with_blank(items: &[Value], id_key: &str, label_key: &str, blank: &str) -> Vec<(String, String)> {
    let mut out = vec![(String::new(), blank.to_owned())];
    for item in items {
        out.push((s(item, id_key), s(item, label_key)));
    }
    out
}

#[component]
pub fn PageHead(title: String, subtitle: String) -> Element {
    rsx! {
        div { class: "page-header",
            h1 { class: "page-title", "{title}" }
            p { class: "page-sub", "{subtitle}" }
        }
    }
}

#[component]
pub fn ExportRow(dataset: String, #[props(default)] branch: String) -> Element {
    let mut notice = use_signal(String::new);
    let buttons = [("csv", "Spreadsheet"), ("xlsx", "Excel"), ("pdf", "PDF")];
    rsx! {
        div { class: "portal-inline admin-export-row",
            for (format, label) in buttons {
                SecondaryButton {
                    key: "{format}",
                    onclick: {
                        let dataset = dataset.clone();
                        let branch = branch.clone();
                        move |_| {
                            let dataset = dataset.clone();
                            let branch = branch.clone();
                            let token = token_or_empty();
                            spawn(async move {
                                match admin_api::download(&token, &dataset, format, &branch).await {
                                    Ok(()) => notice.set(format!("{label} downloaded.")),
                                    Err(message) => notice.set(message),
                                }
                            });
                        }
                    },
                    "{label}"
                }
            }
            if !notice().is_empty() {
                span { class: "page-sub", "{notice}" }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Admin home additions: links and dashboard export (A.11)
// ---------------------------------------------------------------------------

#[component]
pub fn AdminHomeTools() -> Element {
    rsx! {
        div { class: "admin-home-export",
            div { class: "admin-home-export-text",
                h2 { class: "admin-home-export-title", "Dashboard export" }
                p { class: "page-sub", "Export the main dashboard, journey funnel and consultant leaderboard." }
            }
            ExportRow { dataset: "dashboard".to_owned() }
        }
    }
}

// ---------------------------------------------------------------------------
// A.4 Users, roles and departments
// ---------------------------------------------------------------------------

#[derive(Clone, PartialEq, Default)]
struct AssignmentDraft {
    role_id: String,
    department_id: String,
    branch_id: String,
}

#[component]
pub fn AdminUsersLive(tab: Option<String>) -> Element {
    let initial_tab = match tab.as_deref() {
        Some(t) if t.eq_ignore_ascii_case("roles") => "Roles",
        Some(t) if t.eq_ignore_ascii_case("departments") => "Departments",
        _ => "Users",
    };
    let mut tab = use_signal(|| initial_tab.to_owned());
    let mut users = use_signal(Vec::<Value>::new);
    let mut lookups = use_signal(|| Value::Null);
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let mut reload = use_signal(|| 0u32);

    let mut first = use_signal(String::new);
    let mut last = use_signal(String::new);
    let mut email = use_signal(String::new);
    let mut password = use_signal(String::new);
    let mut drafts = use_signal(|| vec![AssignmentDraft::default()]);
    let mut editing = use_signal(String::new);
    let mut edit_status = use_signal(|| "active".to_owned());
    let mut new_password = use_signal(String::new);

    use_effect(move || {
        let _ = reload();
        spawn(async move {
            let token = token_or_empty();
            match admin_api::get(&token, "/api/admin/users").await {
                Ok(value) => users.set(list(&value, "users")),
                Err(message) => {
                    tone.set("error");
                    notice.set(message);
                }
            }
            if let Ok(value) = admin_api::get(&token, "/api/admin/lookups").await {
                lookups.set(value);
            }
        });
    });

    let roles = list(&lookups(), "roles");
    let departments = list(&lookups(), "departments");
    let branches = list(&lookups(), "branches");

    let rows: Vec<TableRow> = users()
        .iter()
        .map(|u| {
            let assignments = list(u, "assignments");
            let join = |key: &str| {
                let mut values: Vec<String> = Vec::new();
                for a in &assignments {
                    let v = s(a, key);
                    if !v.is_empty() && !values.contains(&v) {
                        values.push(v);
                    }
                }
                values.join(", ")
            };
            TableRow {
                id: s(u, "id"),
                cells: vec![
                    Cell::text(s(u, "name")),
                    Cell::text(s(u, "email")),
                    Cell::text(join("role_name")),
                    Cell::text(join("department_name")),
                    Cell::text(join("branch")),
                    Cell::badge(s(u, "status")),
                    Cell::text(if b(u, "mfa_enabled") { "On" } else { "Off" }),
                ],
            }
        })
        .collect();

    let editing_user = users().into_iter().find(|u| s(u, "id") == editing());

    rsx! {
        section { class: "portal-stack admin-page admin-screen",
            PageHead {
                title: "Users and roles".to_owned(),
                subtitle: "Staff accounts from the database. A person can belong to several departments and branches; each row is one role, department and branch.".to_owned(),
            }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            FilterBar {
                options: vec!["Users".into(), "Roles".into(), "Departments".into()],
                current: tab(),
                on_pick: move |v| tab.set(v),
            }
            if tab() == "Roles" {
                RolesPanel {}
            } else if tab() == "Departments" {
                DepartmentsPanel {}
            } else {
                div { class: "admin-split",
                    div { class: "admin-panel admin-split-side",
                        h2 { class: "admin-panel-title",
                            if editing().is_empty() { "Add a staff account" } else { "Edit staff account" }
                        }
                div { class: "portal-form",
                    TextField { label: "First name".to_owned(), value: first(), on_input: move |v| first.set(v) }
                    TextField { label: "Last name".to_owned(), value: last(), on_input: move |v| last.set(v) }
                    TextField { label: "Email".to_owned(), value: email(), on_input: move |v| email.set(v) }
                    TextField { label: "Temporary password".to_owned(), value: password(), input_type: "password".to_owned(), on_input: move |v| password.set(v) }
                }
                h3 { class: "card-title",
                    if editing().is_empty() { "Roles, departments and branches" } else { "Roles, departments and branches for the selected user" }
                }
                for (index, draft) in drafts().into_iter().enumerate() {
                    div { class: "portal-form", key: "{index}",
                        SelectField {
                            label: "Role".to_owned(),
                            value: draft.role_id.clone(),
                            options: options_with_blank(&roles, "id", "name", "Choose a role"),
                            on_input: move |v| drafts.write()[index].role_id = v,
                        }
                        SelectField {
                            label: "Department".to_owned(),
                            value: draft.department_id.clone(),
                            options: options_with_blank(&departments, "id", "name", "Choose a department"),
                            on_input: move |v| drafts.write()[index].department_id = v,
                        }
                        SelectField {
                            label: "Branch".to_owned(),
                            value: draft.branch_id.clone(),
                            options: options_with_blank(&branches, "id", "name", "Choose a branch"),
                            on_input: move |v| drafts.write()[index].branch_id = v,
                        }
                        if drafts().len() > 1 {
                            SecondaryButton {
                                onclick: move |_| {
                                    drafts.write().remove(index);
                                },
                                "Remove row"
                            }
                        }
                    }
                }
                div { class: "portal-inline",
                    SecondaryButton {
                        onclick: move |_| drafts.write().push(AssignmentDraft::default()),
                        "Add another department"
                    }
                    if editing().is_empty() {
                        PrimaryButton {
                            onclick: move |_| {
                                let assignments: Vec<Value> = drafts()
                                    .iter()
                                    .map(|d| json!({ "role_id": d.role_id, "department_id": d.department_id, "branch_id": d.branch_id }))
                                    .collect();
                                let body = json!({
                                    "first_name": first(),
                                    "last_name": last(),
                                    "email": email(),
                                    "password": password(),
                                    "assignments": assignments,
                                });
                                spawn(async move {
                                    let token = token_or_empty();
                                    match admin_api::send(reqwest::Method::POST, &token, "/api/admin/users", Some(body)).await {
                                        Ok(_) => {
                                            tone.set("ok");
                                            notice.set("User created.".into());
                                            first.set(String::new());
                                            last.set(String::new());
                                            email.set(String::new());
                                            password.set(String::new());
                                            reload.set(reload() + 1);
                                        }
                                        Err(message) => {
                                            tone.set("error");
                                            notice.set(message);
                                        }
                                    }
                                });
                            },
                            "Add user"
                        }
                    } else {
                        PrimaryButton {
                            onclick: move |_| {
                                let assignments: Vec<Value> = drafts()
                                    .iter()
                                    .map(|d| json!({ "role_id": d.role_id, "department_id": d.department_id, "branch_id": d.branch_id }))
                                    .collect();
                                let body = json!({ "assignments": assignments, "status": edit_status() });
                                let id = editing();
                                spawn(async move {
                                    let token = token_or_empty();
                                    match admin_api::send(reqwest::Method::PATCH, &token, &format!("/api/admin/users/{id}"), Some(body)).await {
                                        Ok(_) => {
                                            tone.set("ok");
                                            notice.set("User updated.".into());
                                            reload.set(reload() + 1);
                                        }
                                        Err(message) => {
                                            tone.set("error");
                                            notice.set(message);
                                        }
                                    }
                                });
                            },
                            "Save changes"
                        }
                        SecondaryButton {
                            onclick: move |_| {
                                editing.set(String::new());
                                drafts.set(vec![AssignmentDraft::default()]);
                            },
                            "Cancel"
                        }
                    }
                }
                if let Some(user) = editing_user {
                    div { class: "portal-form",
                        SelectField {
                            label: format!("Status of {}", s(&user, "name")),
                            value: edit_status(),
                            options: vec![("active".into(), "Active".into()), ("suspended".into(), "Suspended".into()), ("invited".into(), "Invited".into())],
                            on_input: move |v| edit_status.set(v),
                        }
                        TextField { label: "New password".to_owned(), value: new_password(), input_type: "password".to_owned(), on_input: move |v| new_password.set(v) }
                        SecondaryButton {
                            onclick: move |_| {
                                let id = editing();
                                let body = json!({ "password": new_password() });
                                spawn(async move {
                                    let token = token_or_empty();
                                    match admin_api::send(reqwest::Method::POST, &token, &format!("/api/admin/users/{id}/password"), Some(body)).await {
                                        Ok(_) => {
                                            tone.set("ok");
                                            notice.set("Password reset.".into());
                                            new_password.set(String::new());
                                        }
                                        Err(message) => {
                                            tone.set("error");
                                            notice.set(message);
                                        }
                                    }
                                });
                            },
                            "Reset password"
                        }
                    }
                }
                    }
                    div { class: "admin-panel admin-split-main",
                        h2 { class: "admin-panel-title", "Staff accounts" }
                p { class: "page-sub", "Open a user to change their roles, departments, branches, status or password." }
                RecordTable {
                    columns: vec!["Name".into(), "Email".into(), "Roles".into(), "Departments".into(), "Branches".into(), "Status".into(), "MFA".into()],
                    rows,
                    on_open: move |id: String| {
                        if let Some(user) = users().into_iter().find(|u| s(u, "id") == id) {
                            let mut next: Vec<AssignmentDraft> = list(&user, "assignments")
                                .iter()
                                .map(|a| AssignmentDraft {
                                    role_id: s(a, "role_id"),
                                    department_id: s(a, "department_id"),
                                    branch_id: s(a, "branch_id"),
                                })
                                .collect();
                            if next.is_empty() {
                                next.push(AssignmentDraft::default());
                            }
                            drafts.set(next);
                            edit_status.set(s(&user, "status"));
                            editing.set(id);
                            notice.set(String::new());
                        }
                    },
                }
                    }
                }
            }
        }
    }
}

#[component]
fn RolesPanel() -> Element {
    let nav = navigator();
    let mut roles = use_signal(Vec::<Value>::new);
    let mut name = use_signal(String::new);
    let mut description = use_signal(String::new);
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let reload = use_signal(|| 0u32);
    use_effect(move || {
        let _ = reload();
        spawn(async move {
            if let Ok(value) = admin_api::get(&token_or_empty(), "/api/admin/roles").await {
                roles.set(list(&value, "roles"));
            }
        });
    });
    // Administrator first, then the other roles by name.
    let mut sorted = roles();
    sorted.sort_by(|a, b| {
        let a_admin = s(a, "code").eq_ignore_ascii_case("admin");
        let b_admin = s(b, "code").eq_ignore_ascii_case("admin");
        b_admin
            .cmp(&a_admin)
            .then_with(|| s(a, "name").to_lowercase().cmp(&s(b, "name").to_lowercase()))
    });
    let rows: Vec<TableRow> = sorted
        .iter()
        .map(|r| {
            let description = s(r, "description");
            TableRow {
                id: s(r, "id"),
                cells: vec![
                    Cell::text(s(r, "name")),
                    Cell::text(if description.is_empty() { "—".to_owned() } else { description }),
                    Cell::text(s(r, "code")),
                    Cell::text(s(r, "users")),
                    Cell::text(arr(r.get("permissions").unwrap_or(&Value::Null)).len().to_string()),
                    Cell::badge(if b(r, "is_system") { "built-in".to_owned() } else { "custom".to_owned() }),
                ],
            }
        })
        .collect();
    rsx! {
        div { class: "admin-split",
            div { class: "admin-panel admin-split-side",
                h2 { class: "admin-panel-title", "Add a role" }
                div { class: "portal-form",
                    TextField { label: "Role name".to_owned(), value: name(), on_input: move |v| name.set(v) }
                    AreaField { label: "Description".to_owned(), value: description(), on_input: move |v| description.set(v) }
                }
                PrimaryButton {
                    onclick: move |_| {
                        if name().trim().is_empty() {
                            tone.set("error");
                            notice.set("Enter the role name.".into());
                            return;
                        }
                        let body = json!({ "name": name(), "description": description() });
                        spawn(async move {
                            let mut reload = reload;
                            match admin_api::send(reqwest::Method::POST, &token_or_empty(), "/api/admin/roles", Some(body)).await {
                                Ok(_) => {
                                    tone.set("ok");
                                    notice.set("Role added.".into());
                                    name.set(String::new());
                                    description.set(String::new());
                                    reload.set(reload() + 1);
                                }
                                Err(message) => {
                                    tone.set("error");
                                    notice.set(message);
                                }
                            }
                        });
                    },
                    "Add role"
                }
                if !notice().is_empty() {
                    Notice { tone: tone(), text: notice() }
                }
            }
            div { class: "admin-panel admin-split-main admin-roles-table",
                h2 { class: "admin-panel-title", "Roles" }
                p { class: "page-sub", "Select a role to manage its permissions and the users allowed to use it." }
                RecordTable {
                    columns: vec!["Role".into(), "Description".into(), "Code".into(), "Users".into(), "Permissions".into(), "Type".into()],
                    rows,
                    page_size_choice: true,
                    on_open: move |id: String| {
                        nav.push(crate::routes::Route::AdminRole { id });
                    },
                }
            }
        }
    }
}

#[component]
fn DepartmentsPanel() -> Element {
    let mut departments = use_signal(Vec::<Value>::new);
    let mut name = use_signal(String::new);
    let mut notice = use_signal(String::new);
    let mut reload = use_signal(|| 0u32);
    use_effect(move || {
        let _ = reload();
        spawn(async move {
            if let Ok(value) = admin_api::get(&token_or_empty(), "/api/admin/departments").await {
                departments.set(list(&value, "departments"));
            }
        });
    });
    let rows: Vec<TableRow> = departments()
        .iter()
        .map(|d| TableRow {
            id: s(d, "id"),
            cells: vec![
                Cell::text(s(d, "name")),
                Cell::text(s(d, "code")),
                Cell::text(s(d, "users")),
                Cell::badge(if b(d, "is_active") { "active".to_owned() } else { "disabled".to_owned() }),
            ],
        })
        .collect();
    rsx! {
        div { class: "admin-split",
            div { class: "admin-panel admin-split-side",
                h2 { class: "admin-panel-title", "Add a department" }
        div { class: "portal-form",
            TextField { label: "Department name".to_owned(), value: name(), on_input: move |v| name.set(v) }
        }
        PrimaryButton {
            onclick: move |_| {
                let body = json!({ "name": name() });
                spawn(async move {
                    match admin_api::send(reqwest::Method::POST, &token_or_empty(), "/api/admin/departments", Some(body)).await {
                        Ok(_) => {
                            notice.set("Department added.".into());
                            name.set(String::new());
                            reload.set(reload() + 1);
                        }
                        Err(message) => notice.set(message),
                    }
                });
            },
            "Add department"
        }
        if !notice().is_empty() {
            Notice { tone: "ok", text: notice() }
        }
            }
            div { class: "admin-panel admin-split-main",
                h2 { class: "admin-panel-title", "Departments" }
        p { class: "page-sub", "Open a department to turn it on or off." }
        RecordTable {
            columns: vec!["Department".into(), "Code".into(), "Users".into(), "State".into()],
            rows,
            on_open: move |id: String| {
                let active = departments().iter().find(|d| s(d, "id") == id).map(|d| b(d, "is_active")).unwrap_or(true);
                spawn(async move {
                    match admin_api::send(reqwest::Method::PATCH, &token_or_empty(), &format!("/api/admin/departments/{id}"), Some(json!({ "is_active": !active }))).await {
                        Ok(_) => {
                            notice.set("Department updated.".into());
                            reload.set(reload() + 1);
                        }
                        Err(message) => notice.set(message),
                    }
                });
            },
        }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// A.7 Masterlists (stages are also the application stages of A.9)
// ---------------------------------------------------------------------------

const MASTER_LISTS: [(&str, &str); 6] = [
    ("document_types", "Document types"),
    ("stages", "Stages"),
    ("programs", "Programs"),
    ("schools", "Schools"),
    ("lead_sources", "Lead sources"),
    ("countries", "Countries"),
];

#[component]
pub fn AdminMasterlistsLive() -> Element {
    let mut list_key = use_signal(|| "document_types".to_owned());
    let mut rows_data = use_signal(Vec::<Value>::new);
    let mut lookups = use_signal(|| Value::Null);
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let mut reload = use_signal(|| 0u32);

    let mut name = use_signal(String::new);
    let mut code = use_signal(String::new);
    let mut scope = use_signal(|| "client".to_owned());
    let mut sort_order = use_signal(|| "0".to_owned());
    let mut school_id = use_signal(String::new);
    let mut country_id = use_signal(String::new);
    let mut city = use_signal(String::new);
    let mut level = use_signal(String::new);
    let mut tuition = use_signal(String::new);
    let mut dial_code = use_signal(String::new);
    let mut flag = use_signal(|| false);
    let mut editing = use_signal(String::new);
    let mut edit_name = use_signal(String::new);

    use_effect(move || {
        let _ = reload();
        let key = list_key();
        spawn(async move {
            let token = token_or_empty();
            match admin_api::get(&token, &format!("/api/admin/masterlists/{key}")).await {
                Ok(value) => rows_data.set(list(&value, "rows")),
                Err(message) => {
                    tone.set("error");
                    notice.set(message);
                }
            }
            if let Ok(value) = admin_api::get(&token, "/api/admin/lookups").await {
                lookups.set(value);
            }
        });
    });

    let schools = use_signal(Vec::<Value>::new);
    let mut schools = schools;
    use_effect(move || {
        let _ = reload();
        spawn(async move {
            if let Ok(value) = admin_api::get(&token_or_empty(), "/api/admin/masterlists/schools").await {
                schools.set(list(&value, "rows"));
            }
        });
    });

    let key = list_key();
    let countries = list(&lookups(), "countries");
    let columns: Vec<String> = match key.as_str() {
        "document_types" => vec!["Code".into(), "Name".into(), "Expiry".into(), "Sensitive".into(), "State".into()],
        "stages" => vec!["Scope".into(), "Order".into(), "Code".into(), "Name".into(), "Department".into(), "State".into()],
        "programs" => vec!["Program".into(), "School".into(), "Level".into(), "Tuition".into(), "State".into()],
        "schools" => vec!["School".into(), "Country".into(), "City".into(), "State".into()],
        "lead_sources" => vec!["Code".into(), "Name".into(), "State".into()],
        _ => vec!["Code".into(), "Name".into(), "Dial code".into(), "Destination".into(), "State".into()],
    };
    let state_cell = |row: &Value| Cell::badge(if b(row, "is_active") { "active".to_owned() } else { "disabled".to_owned() });
    let rows: Vec<TableRow> = rows_data()
        .iter()
        .map(|r| {
            let cells = match key.as_str() {
                "document_types" => vec![
                    Cell::text(s(r, "code")),
                    Cell::text(s(r, "name")),
                    Cell::text(if b(r, "requires_expiry") { "Yes" } else { "No" }),
                    Cell::text(if b(r, "is_sensitive") { "Yes" } else { "No" }),
                    state_cell(r),
                ],
                "stages" => vec![
                    Cell::text(s(r, "scope")),
                    Cell::text(s(r, "sort_order")),
                    Cell::text(s(r, "code")),
                    Cell::text(s(r, "name")),
                    Cell::text(s(r, "department")),
                    state_cell(r),
                ],
                "programs" => vec![
                    Cell::text(s(r, "name")),
                    Cell::text(s(r, "school")),
                    Cell::text(s(r, "level")),
                    Cell::text(money(r, "tuition", "currency")),
                    state_cell(r),
                ],
                "schools" => vec![
                    Cell::text(s(r, "name")),
                    Cell::text(s(r, "country")),
                    Cell::text(s(r, "city")),
                    state_cell(r),
                ],
                "lead_sources" => vec![Cell::text(s(r, "code")), Cell::text(s(r, "name")), state_cell(r)],
                _ => vec![
                    Cell::text(s(r, "code")),
                    Cell::text(s(r, "name")),
                    Cell::text(s(r, "dial_code")),
                    Cell::text(if b(r, "is_destination") { "Yes" } else { "No" }),
                    state_cell(r),
                ],
            };
            TableRow { id: s(r, "id"), cells }
        })
        .collect();

    let selected = rows_data().into_iter().find(|r| s(r, "id") == editing());

    rsx! {
        section { class: "portal-stack admin-page admin-screen",
            PageHead {
                title: "Masterlists".to_owned(),
                subtitle: "Document types, stages, programs, schools, lead sources and countries, saved in the database.".to_owned(),
            }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            FilterBar {
                options: MASTER_LISTS.iter().map(|(_, label)| label.to_string()).collect(),
                current: MASTER_LISTS.iter().find(|(k, _)| *k == list_key()).map(|(_, l)| l.to_string()).unwrap_or_default(),
                on_pick: move |label: String| {
                    if let Some((k, _)) = MASTER_LISTS.iter().find(|(_, l)| *l == label) {
                        list_key.set(k.to_string());
                        editing.set(String::new());
                        notice.set(String::new());
                    }
                },
            }
            div { class: "admin-split",
                div { class: "admin-panel admin-split-side",
                    h2 { class: "admin-panel-title", "Add to this list" }
            div { class: "portal-form",
                TextField { label: "Name".to_owned(), value: name(), on_input: move |v| name.set(v) }
                if matches!(key.as_str(), "document_types" | "stages" | "lead_sources" | "countries") {
                    TextField {
                        label: if key == "countries" { "ISO code (2 letters)".to_owned() } else { "Code (optional)".to_owned() },
                        value: code(),
                        on_input: move |v| code.set(v),
                    }
                }
                if key == "stages" {
                    SelectField {
                        label: "Scope".to_owned(),
                        value: scope(),
                        options: vec![("client".into(), "Client / application".into()), ("lead".into(), "Lead".into())],
                        on_input: move |v| scope.set(v),
                    }
                    TextField { label: "Order".to_owned(), value: sort_order(), on_input: move |v| sort_order.set(v) }
                }
                if key == "programs" {
                    SelectField {
                        label: "School".to_owned(),
                        value: school_id(),
                        options: options_with_blank(&schools(), "id", "name", "Choose a school"),
                        on_input: move |v| school_id.set(v),
                    }
                    TextField { label: "Level".to_owned(), value: level(), on_input: move |v| level.set(v) }
                    TextField { label: "Tuition".to_owned(), value: tuition(), on_input: move |v| tuition.set(v) }
                }
                if key == "schools" {
                    SelectField {
                        label: "Country".to_owned(),
                        value: country_id(),
                        options: options_with_blank(&countries, "id", "name", "Choose a country"),
                        on_input: move |v| country_id.set(v),
                    }
                    TextField { label: "City".to_owned(), value: city(), on_input: move |v| city.set(v) }
                }
                if key == "countries" {
                    TextField { label: "Dial code".to_owned(), value: dial_code(), on_input: move |v| dial_code.set(v) }
                }
                if matches!(key.as_str(), "countries" | "document_types") {
                    CheckField {
                        label: if key == "countries" { "Destination country".to_owned() } else { "Requires expiry date".to_owned() },
                        checked: flag(),
                        on_change: move |v| flag.set(v),
                    }
                }
            }
            PrimaryButton {
                onclick: move |_| {
                    let key = list_key();
                    let body = json!({
                        "name": name(),
                        "code": code(),
                        "scope": scope(),
                        "sort_order": sort_order(),
                        "school_id": school_id(),
                        "country_id": country_id(),
                        "city": city(),
                        "level": level(),
                        "tuition": tuition(),
                        "dial_code": dial_code(),
                        "is_destination": flag(),
                        "requires_expiry": flag(),
                    });
                    spawn(async move {
                        match admin_api::send(reqwest::Method::POST, &token_or_empty(), &format!("/api/admin/masterlists/{key}"), Some(body)).await {
                            Ok(value) => {
                                rows_data.set(list(&value, "rows"));
                                tone.set("ok");
                                notice.set("Saved.".into());
                                name.set(String::new());
                                code.set(String::new());
                                reload.set(reload() + 1);
                            }
                            Err(message) => {
                                tone.set("error");
                                notice.set(message);
                            }
                        }
                    });
                },
                "Add"
            }
            div { class: "admin-edit-block",
                h3 { class: "admin-panel-subtitle", "Selected row" }
            if let Some(row) = selected.as_ref() {
                div { class: "portal-form",
                    TextField { label: format!("Rename {}", s(&row, "name")), value: edit_name(), on_input: move |v| edit_name.set(v) }
                }
                div { class: "portal-inline",
                    PrimaryButton {
                        onclick: move |_| {
                            let key = list_key();
                            let id = editing();
                            let body = json!({ "name": edit_name() });
                            spawn(async move {
                                match admin_api::send(reqwest::Method::PATCH, &token_or_empty(), &format!("/api/admin/masterlists/{key}/{id}"), Some(body)).await {
                                    Ok(value) => {
                                        rows_data.set(list(&value, "rows"));
                                        tone.set("ok");
                                        notice.set("Renamed.".into());
                                    }
                                    Err(message) => {
                                        tone.set("error");
                                        notice.set(message);
                                    }
                                }
                            });
                        },
                        "Save name"
                    }
                    SecondaryButton {
                        onclick: move |_| {
                            let key = list_key();
                            let id = editing();
                            let active = rows_data().iter().find(|r| s(r, "id") == id).map(|r| b(r, "is_active")).unwrap_or(true);
                            spawn(async move {
                                match admin_api::send(reqwest::Method::PATCH, &token_or_empty(), &format!("/api/admin/masterlists/{key}/{id}"), Some(json!({ "is_active": !active }))).await {
                                    Ok(value) => {
                                        rows_data.set(list(&value, "rows"));
                                        tone.set("ok");
                                        notice.set(if active { "Deactivated.".into() } else { "Activated.".into() });
                                    }
                                    Err(message) => {
                                        tone.set("error");
                                        notice.set(message);
                                    }
                                }
                            });
                        },
                        if selected.as_ref().map(|r| b(r, "is_active")).unwrap_or(true) { "Deactivate" } else { "Activate" }
                    }
                    SecondaryButton {
                        onclick: move |_| {
                            let key = list_key();
                            let id = editing();
                            spawn(async move {
                                match admin_api::send(reqwest::Method::DELETE, &token_or_empty(), &format!("/api/admin/masterlists/{key}/{id}"), None).await {
                                    Ok(value) => {
                                        rows_data.set(list(&value, "rows"));
                                        editing.set(String::new());
                                        tone.set("ok");
                                        notice.set("Deleted. Rows with an archive copy can be restored from Archive.".into());
                                        reload.set(reload() + 1);
                                    }
                                    Err(message) => {
                                        tone.set("error");
                                        notice.set(message);
                                    }
                                }
                            });
                        },
                        "Delete"
                    }
                    SecondaryButton {
                        onclick: move |_| editing.set(String::new()),
                        "Close"
                    }
                }
            }
            }
                }
                div { class: "admin-panel admin-split-main",
                    h2 { class: "admin-panel-title", "Entries in this list" }
            p { class: "page-sub", "Open a row to rename, deactivate or delete it." }
            RecordTable {
                columns,
                rows,
                on_open: move |id: String| {
                    if let Some(row) = rows_data().into_iter().find(|r| s(r, "id") == id) {
                        edit_name.set(s(&row, "name"));
                    }
                    editing.set(id);
                },
            }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// A.6 Packages and services
// ---------------------------------------------------------------------------

#[component]
pub fn AdminPackagesLive() -> Element {
    let mut data = use_signal(|| Value::Null);
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let mut reload = use_signal(|| 0u32);
    let mut name = use_signal(String::new);
    let mut kind = use_signal(|| "package".to_owned());
    let mut price = use_signal(String::new);
    let mut currency = use_signal(|| "PHP".to_owned());
    let mut description = use_signal(String::new);
    let mut chosen = use_signal(Vec::<String>::new);
    let mut editing = use_signal(String::new);
    let mut editing_kind = use_signal(String::new);

    use_effect(move || {
        let _ = reload();
        spawn(async move {
            match admin_api::get(&token_or_empty(), "/api/admin/catalog").await {
                Ok(value) => data.set(value),
                Err(message) => {
                    tone.set("error");
                    notice.set(message);
                }
            }
        });
    });

    let packages = list(&data(), "packages");
    let services = list(&data(), "services");
    let mut rows: Vec<TableRow> = Vec::new();
    for p in &packages {
        rows.push(TableRow {
            id: format!("package:{}", s(p, "id")),
            cells: vec![
                Cell::text(s(p, "name")),
                Cell::badge("package".to_owned()),
                Cell::text(money(p, "price", "currency")),
                Cell::text(arr(p.get("services").unwrap_or(&Value::Null)).iter().filter_map(|v| v.as_str().map(str::to_owned)).collect::<Vec<_>>().join(", ")),
                Cell::badge(if b(p, "is_active") { "active".to_owned() } else { "disabled".to_owned() }),
            ],
        });
    }
    for p in &services {
        rows.push(TableRow {
            id: format!("service:{}", s(p, "id")),
            cells: vec![
                Cell::text(s(p, "name")),
                Cell::badge("service".to_owned()),
                Cell::text(money(p, "price", "currency")),
                Cell::text(s(p, "description")),
                Cell::badge(if b(p, "is_active") { "active".to_owned() } else { "disabled".to_owned() }),
            ],
        });
    }

    rsx! {
        section { class: "portal-stack admin-page admin-screen",
            PageHead { title: "Packages and services".to_owned(), subtitle: "Catalog saved in the database. A package can include several services.".to_owned() }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            div { class: "admin-split",
                div { class: "admin-panel admin-split-side",
                    h2 { class: "admin-panel-title", "Add or edit a package or service" }
            div { class: "portal-form",
                TextField { label: "Name".to_owned(), value: name(), on_input: move |v| name.set(v) }
                SelectField {
                    label: "Kind".to_owned(),
                    value: kind(),
                    options: vec![("package".into(), "Package".into()), ("service".into(), "Service".into())],
                    on_input: move |v| kind.set(v),
                }
                TextField { label: "Price".to_owned(), value: price(), on_input: move |v| price.set(v) }
                TextField { label: "Currency".to_owned(), value: currency(), on_input: move |v| currency.set(v) }
                TextField { label: "Description".to_owned(), value: description(), on_input: move |v| description.set(v) }
            }
            if kind() == "package" && !services.is_empty() {
                p { class: "page-sub", "Services in this package" }
                div { class: "portal-inline",
                    for service in services.iter() {
                        CheckField {
                            key: "{s(service, \"id\")}",
                            label: s(service, "name"),
                            checked: chosen().contains(&s(service, "id")),
                            on_change: {
                                let id = s(service, "id");
                                move |on: bool| {
                                    let mut next = chosen();
                                    if on && !next.contains(&id) {
                                        next.push(id.clone());
                                    } else if !on {
                                        next.retain(|x| x != &id);
                                    }
                                    chosen.set(next);
                                }
                            },
                        }
                    }
                }
            }
            div { class: "portal-inline",
                PrimaryButton {
                    onclick: move |_| {
                        let body = json!({
                            "kind": kind(),
                            "name": name(),
                            "price": price(),
                            "currency": currency(),
                            "description": description(),
                            "service_ids": chosen(),
                        });
                        let editing_id = editing();
                        let editing_k = editing_kind();
                        spawn(async move {
                            let result = if editing_id.is_empty() {
                                admin_api::send(reqwest::Method::POST, &token_or_empty(), "/api/admin/catalog", Some(body)).await
                            } else {
                                admin_api::send(reqwest::Method::PATCH, &token_or_empty(), &format!("/api/admin/catalog/{editing_k}/{editing_id}"), Some(body)).await
                            };
                            match result {
                                Ok(_) => {
                                    tone.set("ok");
                                    notice.set("Saved.".into());
                                    name.set(String::new());
                                    price.set(String::new());
                                    description.set(String::new());
                                    chosen.set(Vec::new());
                                    editing.set(String::new());
                                    reload.set(reload() + 1);
                                }
                                Err(message) => {
                                    tone.set("error");
                                    notice.set(message);
                                }
                            }
                        });
                    },
                    if editing().is_empty() { "Add" } else { "Save changes" }
                }
                if !editing().is_empty() {
                    SecondaryButton {
                        onclick: move |_| {
                            let id = editing();
                            let k = editing_kind();
                            let all: Vec<Value> = list(&data(), "packages").into_iter().chain(list(&data(), "services")).collect();
                            let active = all.iter().find(|p| s(p, "id") == id).map(|p| b(p, "is_active")).unwrap_or(true);
                            spawn(async move {
                                match admin_api::send(reqwest::Method::PATCH, &token_or_empty(), &format!("/api/admin/catalog/{k}/{id}"), Some(json!({ "is_active": !active }))).await {
                                    Ok(_) => {
                                        notice.set("Updated.".into());
                                        reload.set(reload() + 1);
                                    }
                                    Err(message) => {
                                        tone.set("error");
                                        notice.set(message);
                                    }
                                }
                            });
                        },
                        "Activate / deactivate"
                    }
                    SecondaryButton {
                        onclick: move |_| {
                            let id = editing();
                            let k = editing_kind();
                            spawn(async move {
                                match admin_api::send(reqwest::Method::DELETE, &token_or_empty(), &format!("/api/admin/catalog/{k}/{id}"), None).await {
                                    Ok(_) => {
                                        tone.set("ok");
                                        notice.set("Deleted. It can be restored from Archive.".into());
                                        editing.set(String::new());
                                        reload.set(reload() + 1);
                                    }
                                    Err(message) => {
                                        tone.set("error");
                                        notice.set(message);
                                    }
                                }
                            });
                        },
                        "Delete"
                    }
                    SecondaryButton {
                        onclick: move |_| {
                            editing.set(String::new());
                            name.set(String::new());
                        },
                        "Cancel"
                    }
                }
            }
                }
                div { class: "admin-panel admin-split-main",
                    h2 { class: "admin-panel-title", "Catalog" }
            p { class: "page-sub", "Open a row to edit it." }
            RecordTable {
                columns: vec!["Name".into(), "Kind".into(), "Price".into(), "Services / description".into(), "State".into()],
                rows,
                on_open: move |id: String| {
                    let (k, real) = id.split_once(':').map(|(a, b)| (a.to_owned(), b.to_owned())).unwrap_or_default();
                    let all: Vec<Value> = list(&data(), "packages").into_iter().chain(list(&data(), "services")).collect();
                    if let Some(item) = all.iter().find(|p| s(p, "id") == real) {
                        name.set(s(item, "name"));
                        price.set(s(item, "price"));
                        currency.set(s(item, "currency"));
                        description.set(s(item, "description"));
                        kind.set(k.clone());
                        chosen.set(arr(item.get("service_ids").unwrap_or(&Value::Null)).iter().filter_map(|v| v.as_str().map(str::to_owned)).collect());
                    }
                    editing_kind.set(k);
                    editing.set(real);
                },
            }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// A.6 Records and A.16 branch / country on every record
// ---------------------------------------------------------------------------

const RECORD_KINDS: [(&str, &str); 6] = [
    ("leads", "Leads"),
    ("clients", "Clients"),
    ("proposals", "Proposals"),
    ("payments", "Payments"),
    ("contracts", "Contracts"),
    ("invoices", "Invoices"),
];

fn statuses_for(kind: &str) -> Vec<(String, String)> {
    let list: &[&str] = match kind {
        "leads" => &["new", "contacted", "qualified", "converted", "lost"],
        "clients" => &["active", "on_hold", "completed", "closed"],
        "proposals" => &["draft", "pending_approval", "approved", "sent", "viewed", "negotiation", "accepted", "rejected", "expired"],
        "payments" => &["pending", "succeeded", "failed", "refunded", "partially_refunded"],
        "contracts" => &["draft", "sent", "signed", "active", "expired", "cancelled"],
        _ => &["draft", "issued", "partially_paid", "paid", "void"],
    };
    list.iter().map(|v| (v.to_string(), v.replace('_', " "))).collect()
}

#[component]
pub fn AdminRecordsLive() -> Element {
    let nav = navigator();
    let mut kind = use_signal(|| "leads".to_owned());
    let mut branch = use_signal(String::new);
    let mut data = use_signal(Vec::<Value>::new);
    let mut lookups = use_signal(|| Value::Null);
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let mut reload = use_signal(|| 0u32);
    let mut editing = use_signal(String::new);
    let mut status = use_signal(String::new);
    let mut edit_branch = use_signal(String::new);
    let mut edit_country = use_signal(String::new);
    let mut owner = use_signal(String::new);
    let mut confirm_delete = use_signal(|| false);

    use_effect(move || {
        let _ = reload();
        let k = kind();
        let br = branch();
        spawn(async move {
            let token = token_or_empty();
            let path = if br.is_empty() {
                format!("/api/admin/records/{k}")
            } else {
                format!("/api/admin/records/{k}?branch_id={br}")
            };
            match admin_api::get(&token, &path).await {
                Ok(value) => data.set(list(&value, "rows")),
                Err(message) => {
                    tone.set("error");
                    notice.set(message);
                }
            }
            if let Ok(value) = admin_api::get(&token, "/api/admin/lookups").await {
                lookups.set(value);
            }
        });
    });

    let k = kind();
    let branches = list(&lookups(), "branches");
    let countries = list(&lookups(), "countries");
    let officers = list(&lookups(), "officers");
    let has_owner = matches!(k.as_str(), "leads" | "clients" | "proposals");
    let rows: Vec<TableRow> = data()
        .iter()
        .map(|r| {
            let mut cells = vec![Cell::text(s(r, "ref")), Cell::text(s(r, "name")), Cell::badge(s(r, "status"))];
            if matches!(k.as_str(), "proposals" | "payments" | "invoices") {
                cells.push(Cell::text(money(r, "amount", "currency")));
            }
            if has_owner {
                cells.push(Cell::text(s(r, "owner")));
            }
            cells.push(Cell::text(s(r, "branch")));
            cells.push(Cell::text(s(r, "country")));
            cells.push(Cell::text(s(r, "created")));
            TableRow { id: s(r, "id"), cells }
        })
        .collect();
    let mut columns: Vec<String> = vec!["Reference".into(), "Name".into(), "Status".into()];
    if matches!(k.as_str(), "proposals" | "payments" | "invoices") {
        columns.push("Amount".into());
    }
    if has_owner {
        columns.push(if k == "clients" { "Case officer".into() } else { "Owner".into() });
    }
    columns.extend(["Branch".into(), "Country".into(), "Created".into()]);
    let selected = data().into_iter().find(|r| s(r, "id") == editing());

    rsx! {
        section { class: "portal-stack admin-page admin-screen",
            PageHead {
                title: "Records".to_owned(),
                subtitle: "Leads, clients, proposals, payments, contracts and invoices across every branch, with their branch and country.".to_owned(),
            }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            FilterBar {
                options: RECORD_KINDS.iter().map(|(_, l)| l.to_string()).collect(),
                current: RECORD_KINDS.iter().find(|(key, _)| *key == kind()).map(|(_, l)| l.to_string()).unwrap_or_default(),
                on_pick: move |label: String| {
                    if let Some((key, _)) = RECORD_KINDS.iter().find(|(_, l)| *l == label) {
                        kind.set(key.to_string());
                        editing.set(String::new());
                        confirm_delete.set(false);
                    }
                },
            }
            div { class: "admin-toolbar",
            div { class: "portal-form",
                SelectField {
                    label: "Branch".to_owned(),
                    value: branch(),
                    options: options_with_blank(&branches, "id", "name", "All branches"),
                    on_input: move |v| branch.set(v),
                }
            }
            ExportRow { dataset: kind(), branch: branch() }
            }
            div { class: "admin-panel admin-edit-block",
            if let Some(row) = selected.as_ref() {
                h3 { class: "card-title", "{s(&row, \"ref\")} · {s(&row, \"name\")}" }
                div { class: "portal-form",
                    SelectField {
                        label: "Status".to_owned(),
                        value: status(),
                        options: statuses_for(&k),
                        on_input: move |v| status.set(v),
                    }
                    SelectField {
                        label: "Branch".to_owned(),
                        value: edit_branch(),
                        options: options_with_blank(&branches, "id", "name", "No branch"),
                        on_input: move |v| edit_branch.set(v),
                    }
                    SelectField {
                        label: "Country".to_owned(),
                        value: edit_country(),
                        options: options_with_blank(&countries, "id", "name", "No country"),
                        on_input: move |v| edit_country.set(v),
                    }
                    if has_owner {
                        SelectField {
                            label: if k == "clients" { "Case officer".to_owned() } else { "Owner".to_owned() },
                            value: owner(),
                            options: options_with_blank(&officers, "id", "name", "Unassigned"),
                            on_input: move |v| owner.set(v),
                        }
                    }
                }
                div { class: "portal-inline",
                    PrimaryButton {
                        onclick: move |_| {
                            let k = kind();
                            let id = editing();
                            let mut body = json!({
                                "status": status(),
                                "branch_id": edit_branch(),
                                "country_id": edit_country(),
                            });
                            if matches!(k.as_str(), "leads" | "clients" | "proposals") {
                                body["owner_id"] = json!(owner());
                            }
                            spawn(async move {
                                match admin_api::send(reqwest::Method::PATCH, &token_or_empty(), &format!("/api/admin/records/{k}/{id}"), Some(body)).await {
                                    Ok(_) => {
                                        tone.set("ok");
                                        notice.set("Record saved.".into());
                                        reload.set(reload() + 1);
                                    }
                                    Err(message) => {
                                        tone.set("error");
                                        notice.set(message);
                                    }
                                }
                            });
                        },
                        "Save"
                    }
                    if confirm_delete() {
                        SecondaryButton {
                            onclick: move |_| {
                                let k = kind();
                                let id = editing();
                                spawn(async move {
                                    match admin_api::send(reqwest::Method::DELETE, &token_or_empty(), &format!("/api/admin/records/{k}/{id}"), None).await {
                                        Ok(_) => {
                                            tone.set("ok");
                                            notice.set("Moved to the archive.".into());
                                            editing.set(String::new());
                                            confirm_delete.set(false);
                                            reload.set(reload() + 1);
                                        }
                                        Err(message) => {
                                            tone.set("error");
                                            notice.set(message);
                                            confirm_delete.set(false);
                                        }
                                    }
                                });
                            },
                            "Confirm delete"
                        }
                    } else {
                        SecondaryButton {
                            onclick: move |_| confirm_delete.set(true),
                            "Delete (move to archive)"
                        }
                    }
                    SecondaryButton {
                        onclick: move |_| {
                            editing.set(String::new());
                            confirm_delete.set(false);
                        },
                        "Close"
                    }
                }
            }
            }
            div { class: "admin-panel",
                h2 { class: "admin-panel-title", "Records" }
            p { class: "page-sub", "Open a row to change its status, branch, country or owner, or to move it to the archive." }
            RecordTable {
                columns,
                rows,
                on_open: move |id: String| {
                    if let Some(row) = data().into_iter().find(|r| s(r, "id") == id) {
                        status.set(s(&row, "status"));
                        edit_branch.set(s(&row, "branch_id"));
                        edit_country.set(s(&row, "country_id"));
                        owner.set(s(&row, "owner_id"));
                    }
                    editing.set(id);
                    confirm_delete.set(false);
                },
            }
            SecondaryButton {
                onclick: move |_| {
                    nav.push(crate::routes::Route::AdminArchive {});
                },
                "Open archive"
            }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// A.5 Audit log viewer and MFA policy
// ---------------------------------------------------------------------------

#[component]
pub fn AdminAuditLive() -> Element {
    let mut tab = use_signal(|| "Audit log".to_owned());
    let mut rows_data = use_signal(Vec::<Value>::new);
    let mut actions = use_signal(Vec::<Value>::new);
    let mut entities = use_signal(Vec::<Value>::new);
    let mut lookups = use_signal(|| Value::Null);
    let mut action = use_signal(String::new);
    let mut entity = use_signal(String::new);
    let mut branch = use_signal(String::new);
    let mut from = use_signal(String::new);
    let mut to = use_signal(String::new);
    let mut q = use_signal(String::new);
    let mut notice = use_signal(String::new);
    let reload = use_signal(|| 0u32);

    use_effect(move || {
        let _ = reload();
        let path = format!(
            "/api/admin/audit?action={}&entity_type={}&branch_id={}&from={}&to={}&q={}",
            enc(&action()),
            enc(&entity()),
            enc(&branch()),
            enc(&from()),
            enc(&to()),
            enc(&q())
        );
        spawn(async move {
            let token = token_or_empty();
            match admin_api::get(&token, &path).await {
                Ok(value) => {
                    rows_data.set(list(&value, "rows"));
                    actions.set(arr(value.get("actions").unwrap_or(&Value::Null)));
                    entities.set(arr(value.get("entity_types").unwrap_or(&Value::Null)));
                }
                Err(message) => notice.set(message),
            }
            if let Ok(value) = admin_api::get(&token, "/api/admin/lookups").await {
                lookups.set(value);
            }
        });
    });

    let action_options = {
        let mut out = vec![(String::new(), "All actions".to_owned())];
        for a in actions() {
            if let Some(text) = a.as_str() {
                out.push((text.to_owned(), text.to_owned()));
            }
        }
        out
    };
    let entity_options = {
        let mut out = vec![(String::new(), "All record types".to_owned())];
        for a in entities() {
            if let Some(text) = a.as_str() {
                out.push((text.to_owned(), text.to_owned()));
            }
        }
        out
    };
    let rows: Vec<TableRow> = rows_data()
        .iter()
        .map(|r| TableRow {
            id: s(r, "id"),
            cells: vec![
                Cell::text(s(r, "at")),
                Cell::text(s(r, "actor")),
                Cell::badge(s(r, "action")),
                Cell::text(format!("{} {}", s(r, "entity_type"), s(r, "entity_id"))),
                Cell::text(s(r, "branch")),
                Cell::text(s(r, "ip")),
            ],
        })
        .collect();

    rsx! {
        section { class: "portal-stack admin-page admin-screen",
            PageHead {
                title: "Audit log".to_owned(),
                subtitle: "Who viewed, changed, deleted, restored or exported records, and who tried to open a page they cannot use.".to_owned(),
            }
            if !notice().is_empty() {
                Notice { tone: "error", text: notice() }
            }
            FilterBar {
                options: vec!["Audit log".into(), "MFA policy".into()],
                current: tab(),
                on_pick: move |v| tab.set(v),
            }
            if tab() == "MFA policy" {
                MfaPolicyPanel {}
            } else {
                div { class: "admin-toolbar",
                div { class: "portal-form",
                    SelectField { label: "Action".to_owned(), value: action(), options: action_options, on_input: move |v| action.set(v) }
                    SelectField { label: "Record type".to_owned(), value: entity(), options: entity_options, on_input: move |v| entity.set(v) }
                    SelectField {
                        label: "Branch".to_owned(),
                        value: branch(),
                        options: options_with_blank(&list(&lookups(), "branches"), "id", "name", "All branches"),
                        on_input: move |v| branch.set(v),
                    }
                    TextField { label: "From".to_owned(), value: from(), input_type: "date".to_owned(), on_input: move |v| from.set(v) }
                    TextField { label: "To".to_owned(), value: to(), input_type: "date".to_owned(), on_input: move |v| to.set(v) }
                    TextField { label: "Search".to_owned(), value: q(), on_input: move |v| q.set(v) }
                }
                ExportRow { dataset: "audit".to_owned(), branch: branch() }
                }
                div { class: "admin-panel",
                    h2 { class: "admin-panel-title", "Audit entries" }
                RecordTable {
                    columns: vec!["When".into(), "Who".into(), "Action".into(), "Record".into(), "Branch".into(), "IP".into()],
                    rows,
                    empty: "No audit entries match.".to_owned(),
                    on_open: move |_| {},
                }
                }
            }
        }
    }
}

#[component]
fn MfaPolicyPanel() -> Element {
    let mut data = use_signal(|| Value::Null);
    let mut mode = use_signal(|| "optional".to_owned());
    let mut notice = use_signal(String::new);
    let reload = use_signal(|| 0u32);
    use_effect(move || {
        let _ = reload();
        spawn(async move {
            match admin_api::get(&token_or_empty(), "/api/admin/mfa-policy").await {
                Ok(value) => {
                    mode.set(s(&value, "mode"));
                    data.set(value);
                }
                Err(message) => notice.set(message),
            }
        });
    });
    let users = list(&data(), "users");
    let rows: Vec<TableRow> = users
        .iter()
        .map(|u| TableRow {
            id: s(u, "id"),
            cells: vec![
                Cell::text(s(u, "name")),
                Cell::text(s(u, "email")),
                Cell::text(if b(u, "is_admin") { "Admin" } else { "Staff" }),
                Cell::badge(if b(u, "mfa_enabled") { "required".to_owned() } else { "off".to_owned() }),
            ],
        })
        .collect();
    rsx! {
        div { class: "admin-split",
            div { class: "admin-panel admin-split-side",
                h2 { class: "admin-panel-title", "Policy" }
        if !notice().is_empty() {
            Notice { tone: "ok", text: notice() }
        }
        div { class: "portal-form",
            SelectField {
                label: "MFA policy".to_owned(),
                value: mode(),
                options: vec![
                    ("optional".into(), "Optional".into()),
                    ("required_admins".into(), "Required for administrators".into()),
                    ("required_all".into(), "Required for all staff".into()),
                ],
                on_input: move |v| mode.set(v),
            }
        }
        PrimaryButton {
            onclick: move |_| {
                let body = json!({ "mode": mode() });
                spawn(async move {
                    match admin_api::send(reqwest::Method::PUT, &token_or_empty(), "/api/admin/mfa-policy", Some(body)).await {
                        Ok(value) => {
                            data.set(value);
                            notice.set("MFA policy saved.".into());
                        }
                        Err(message) => notice.set(message),
                    }
                });
            },
            "Save policy"
        }
        p { class: "page-sub",
            "{s(&data(), \"enabled_count\")} of {s(&data(), \"total\")} accounts are marked for MFA. {s(&data(), \"note\")}"
        }
            }
            div { class: "admin-panel admin-split-main",
                h2 { class: "admin-panel-title", "Accounts" }
        p { class: "page-sub", "Open a user to mark MFA as required or turn it off for that account." }
        RecordTable {
            columns: vec!["Name".into(), "Email".into(), "Type".into(), "MFA".into()],
            rows,
            on_open: move |id: String| {
                let enabled = list(&data(), "users").iter().find(|u| s(u, "id") == id).map(|u| b(u, "mfa_enabled")).unwrap_or(false);
                spawn(async move {
                    match admin_api::send(reqwest::Method::PUT, &token_or_empty(), &format!("/api/admin/users/{id}/mfa"), Some(json!({ "enabled": !enabled }))).await {
                        Ok(value) => {
                            data.set(value);
                            notice.set("MFA setting saved.".into());
                        }
                        Err(message) => notice.set(message),
                    }
                });
            },
        }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// A.15 Archive recovery
// ---------------------------------------------------------------------------

#[component]
pub fn AdminArchiveLive() -> Element {
    let mut data = use_signal(Vec::<Value>::new);
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let mut reload = use_signal(|| 0u32);
    let mut filter = use_signal(|| "All".to_owned());
    use_effect(move || {
        let _ = reload();
        spawn(async move {
            match admin_api::get(&token_or_empty(), "/api/admin/archive").await {
                Ok(value) => data.set(list(&value, "rows")),
                Err(message) => {
                    tone.set("error");
                    notice.set(message);
                }
            }
        });
    });
    let mut tables: Vec<String> = vec!["All".into()];
    for row in data() {
        let t = s(&row, "source_table");
        if !tables.contains(&t) {
            tables.push(t);
        }
    }
    let rows: Vec<TableRow> = data()
        .iter()
        .filter(|r| filter() == "All" || s(r, "source_table") == filter())
        .map(|r| TableRow {
            id: s(r, "id"),
            cells: vec![
                Cell::text(s(r, "source_table").replace('_', " ")),
                Cell::text(s(r, "label")),
                Cell::text(s(r, "deleted_by")),
                Cell::text(s(r, "deleted_at")),
            ],
        })
        .collect();
    rsx! {
        section { class: "portal-stack admin-page admin-screen",
            PageHead {
                title: "Archive".to_owned(),
                subtitle: "Deleted records are kept here. Open a row to restore it.".to_owned(),
            }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            div { class: "admin-panel",
                h2 { class: "admin-panel-title", "Archived records" }
            FilterBar {
                options: tables,
                current: filter(),
                on_pick: move |v| filter.set(v),
            }
            RecordTable {
                columns: vec!["Type".into(), "Record".into(), "Deleted by".into(), "Deleted".into()],
                rows,
                empty: "The archive is empty.".to_owned(),
                on_open: move |id: String| {
                    spawn(async move {
                        match admin_api::send(reqwest::Method::POST, &token_or_empty(), &format!("/api/admin/archive/{id}/restore"), None).await {
                            Ok(_) => {
                                tone.set("ok");
                                notice.set("Restored.".into());
                                reload.set(reload() + 1);
                            }
                            Err(message) => {
                                tone.set("error");
                                notice.set(message);
                            }
                        }
                    });
                },
            }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// A.8 Institutions
// ---------------------------------------------------------------------------

#[component]
pub fn AdminInstitutions() -> Element {
    let mut items = use_signal(Vec::<Value>::new);
    let mut lookups = use_signal(|| Value::Null);
    let mut detail = use_signal(|| Value::Null);
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let mut reload = use_signal(|| 0u32);

    let mut name = use_signal(String::new);
    let mut country_id = use_signal(String::new);
    let mut city = use_signal(String::new);
    let mut website = use_signal(String::new);
    let mut commission = use_signal(String::new);
    let mut commission_note = use_signal(String::new);
    let mut fee = use_signal(String::new);
    let mut fee_currency = use_signal(|| "PHP".to_owned());
    let mut requirements = use_signal(String::new);

    let mut program_name = use_signal(String::new);
    let mut program_level = use_signal(String::new);
    let mut program_tuition = use_signal(String::new);
    let mut intake_program = use_signal(String::new);
    let mut intake_name = use_signal(String::new);
    let mut intake_start = use_signal(String::new);
    let mut intake_close = use_signal(String::new);

    use_effect(move || {
        let _ = reload();
        spawn(async move {
            let token = token_or_empty();
            match admin_api::get(&token, "/api/admin/institutions").await {
                Ok(value) => items.set(list(&value, "institutions")),
                Err(message) => {
                    tone.set("error");
                    notice.set(message);
                }
            }
            if let Ok(value) = admin_api::get(&token, "/api/admin/lookups").await {
                lookups.set(value);
            }
        });
    });

    let countries = list(&lookups(), "countries");
    let rows: Vec<TableRow> = items()
        .iter()
        .map(|r| TableRow {
            id: s(r, "id"),
            cells: vec![
                Cell::text(s(r, "name")),
                Cell::text(s(r, "country")),
                Cell::text(s(r, "city")),
                Cell::text(s(r, "program_count")),
                Cell::text(if s(r, "commission_rate").is_empty() { String::new() } else { format!("{}%", s(r, "commission_rate")) }),
                Cell::text(money(r, "application_fee", "fee_currency")),
                Cell::badge(if b(r, "is_active") { "active".to_owned() } else { "disabled".to_owned() }),
            ],
        })
        .collect();
    let selected_id = s(&detail(), "id");
    let programs = list(&detail(), "programs");

    rsx! {
        section { class: "portal-stack admin-page admin-screen",
            PageHead {
                title: "Institutions".to_owned(),
                subtitle: "Universities and schools, with courses, fees, intakes, commission rates and entry requirements.".to_owned(),
            }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            div { class: "admin-split",
                div { class: "admin-panel admin-split-side",
                    h2 { class: "admin-panel-title", "Institution details" }
            div { class: "portal-form",
                TextField { label: "Institution name".to_owned(), value: name(), on_input: move |v| name.set(v) }
                SelectField {
                    label: "Country".to_owned(),
                    value: country_id(),
                    options: options_with_blank(&countries, "id", "name", "Choose a country"),
                    on_input: move |v| country_id.set(v),
                }
                TextField { label: "City".to_owned(), value: city(), on_input: move |v| city.set(v) }
                TextField { label: "Website".to_owned(), value: website(), on_input: move |v| website.set(v) }
                TextField { label: "Commission rate (%)".to_owned(), value: commission(), on_input: move |v| commission.set(v) }
                TextField { label: "Commission note".to_owned(), value: commission_note(), on_input: move |v| commission_note.set(v) }
                TextField { label: "Application fee".to_owned(), value: fee(), on_input: move |v| fee.set(v) }
                TextField { label: "Fee currency".to_owned(), value: fee_currency(), on_input: move |v| fee_currency.set(v) }
            }
            label { class: "portal-field portal-span-2",
                span { "Entry requirements" }
                textarea { rows: "3", value: "{requirements}", oninput: move |e: FormEvent| requirements.set(e.value()) }
            }
            div { class: "portal-inline",
                PrimaryButton {
                    onclick: move |_| {
                        let body = json!({
                            "name": name(),
                            "country_id": country_id(),
                            "city": city(),
                            "website": website(),
                            "commission_rate": commission(),
                            "commission_note": commission_note(),
                            "application_fee": fee(),
                            "fee_currency": fee_currency(),
                            "entry_requirements": requirements(),
                        });
                        let id = s(&detail(), "id");
                        spawn(async move {
                            let result = if id.is_empty() {
                                admin_api::send(reqwest::Method::POST, &token_or_empty(), "/api/admin/institutions", Some(body)).await
                            } else {
                                admin_api::send(reqwest::Method::PATCH, &token_or_empty(), &format!("/api/admin/institutions/{id}"), Some(body)).await
                            };
                            match result {
                                Ok(value) => {
                                    detail.set(value);
                                    tone.set("ok");
                                    notice.set("Institution saved.".into());
                                    reload.set(reload() + 1);
                                }
                                Err(message) => {
                                    tone.set("error");
                                    notice.set(message);
                                }
                            }
                        });
                    },
                    if selected_id.is_empty() { "Add institution" } else { "Save institution" }
                }
                if !selected_id.is_empty() {
                    SecondaryButton {
                        onclick: move |_| {
                            let id = s(&detail(), "id");
                            let active = b(&detail(), "is_active");
                            spawn(async move {
                                match admin_api::send(reqwest::Method::PATCH, &token_or_empty(), &format!("/api/admin/institutions/{id}"), Some(json!({ "is_active": !active }))).await {
                                    Ok(value) => {
                                        detail.set(value);
                                        reload.set(reload() + 1);
                                    }
                                    Err(message) => {
                                        tone.set("error");
                                        notice.set(message);
                                    }
                                }
                            });
                        },
                        if b(&detail(), "is_active") { "Deactivate" } else { "Activate" }
                    }
                    SecondaryButton {
                        onclick: move |_| {
                            detail.set(Value::Null);
                            name.set(String::new());
                            country_id.set(String::new());
                            city.set(String::new());
                            website.set(String::new());
                            commission.set(String::new());
                            commission_note.set(String::new());
                            fee.set(String::new());
                            requirements.set(String::new());
                        },
                        "New institution"
                    }
                }
            }
            if !selected_id.is_empty() {
                h3 { class: "card-title", "Courses at {s(&detail(), \"name\")}" }
                if !s(&detail(), "entry_requirements").is_empty() {
                    p { class: "page-sub", "Entry requirements: {s(&detail(), \"entry_requirements\")}" }
                }
                div { class: "portal-form",
                    TextField { label: "Course name".to_owned(), value: program_name(), on_input: move |v| program_name.set(v) }
                    TextField { label: "Level".to_owned(), value: program_level(), on_input: move |v| program_level.set(v) }
                    TextField { label: "Tuition".to_owned(), value: program_tuition(), on_input: move |v| program_tuition.set(v) }
                }
                PrimaryButton {
                    onclick: move |_| {
                        let id = s(&detail(), "id");
                        let body = json!({ "name": program_name(), "level": program_level(), "tuition": program_tuition(), "currency": "PHP" });
                        spawn(async move {
                            match admin_api::send(reqwest::Method::POST, &token_or_empty(), &format!("/api/admin/institutions/{id}/programs"), Some(body)).await {
                                Ok(value) => {
                                    detail.set(value);
                                    program_name.set(String::new());
                                    tone.set("ok");
                                    notice.set("Course added.".into());
                                    reload.set(reload() + 1);
                                }
                                Err(message) => {
                                    tone.set("error");
                                    notice.set(message);
                                }
                            }
                        });
                    },
                    "Add course"
                }
                RecordTable {
                    columns: vec!["Course".into(), "Level".into(), "Tuition".into(), "Intakes".into(), "State".into()],
                    rows: programs.iter().map(|p| TableRow {
                        id: s(p, "id"),
                        cells: vec![
                            Cell::text(s(p, "name")),
                            Cell::text(s(p, "level")),
                            Cell::text(money(p, "tuition", "currency")),
                            Cell::text(list(p, "intakes").iter().map(|i| {
                                let start = s(i, "starts_on");
                                if start.is_empty() { s(i, "name") } else { format!("{} ({})", s(i, "name"), start) }
                            }).collect::<Vec<_>>().join(", ")),
                            Cell::badge(if b(p, "is_active") { "active".to_owned() } else { "disabled".to_owned() }),
                        ],
                    }).collect::<Vec<_>>(),
                    empty: "No courses yet.".to_owned(),
                    on_open: move |id: String| intake_program.set(id),
                }
                if !intake_program().is_empty() {
                    p { class: "page-sub",
                        "Add an intake for {programs.iter().find(|p| s(p, \"id\") == intake_program()).map(|p| s(p, \"name\")).unwrap_or_default()}"
                    }
                    div { class: "portal-form",
                        TextField { label: "Intake name".to_owned(), value: intake_name(), placeholder: "September 2027".to_owned(), on_input: move |v| intake_name.set(v) }
                        TextField { label: "Starts on".to_owned(), value: intake_start(), input_type: "date".to_owned(), on_input: move |v| intake_start.set(v) }
                        TextField { label: "Applications close".to_owned(), value: intake_close(), input_type: "date".to_owned(), on_input: move |v| intake_close.set(v) }
                    }
                    div { class: "portal-inline",
                        PrimaryButton {
                            onclick: move |_| {
                                let pid = intake_program();
                                let body = json!({ "name": intake_name(), "starts_on": intake_start(), "closes_on": intake_close() });
                                spawn(async move {
                                    match admin_api::send(reqwest::Method::POST, &token_or_empty(), &format!("/api/admin/programs/{pid}/intakes"), Some(body)).await {
                                        Ok(value) => {
                                            detail.set(value);
                                            intake_name.set(String::new());
                                            tone.set("ok");
                                            notice.set("Intake added.".into());
                                        }
                                        Err(message) => {
                                            tone.set("error");
                                            notice.set(message);
                                        }
                                    }
                                });
                            },
                            "Add intake"
                        }
                        SecondaryButton {
                            onclick: move |_| {
                                let pid = intake_program();
                                spawn(async move {
                                    match admin_api::send(reqwest::Method::DELETE, &token_or_empty(), &format!("/api/admin/programs/{pid}"), None).await {
                                        Ok(value) => {
                                            detail.set(value);
                                            intake_program.set(String::new());
                                            notice.set("Course deleted.".into());
                                            reload.set(reload() + 1);
                                        }
                                        Err(message) => {
                                            tone.set("error");
                                            notice.set(message);
                                        }
                                    }
                                });
                            },
                            "Delete course"
                        }
                    }
                    {
                        let intakes = programs.iter().find(|p| s(p, "id") == intake_program()).map(|p| list(p, "intakes")).unwrap_or_default();
                        rsx! {
                            if !intakes.is_empty() {
                                ul { class: "portal-inline",
                                    for intake in intakes {
                                        li { key: "{s(&intake, \"id\")}",
                                            button {
                                                class: "card-link",
                                                r#type: "button",
                                                title: "Remove intake",
                                                onclick: {
                                                    let iid = s(&intake, "id");
                                                    move |_| {
                                                        let iid = iid.clone();
                                                        spawn(async move {
                                                            match admin_api::send(reqwest::Method::DELETE, &token_or_empty(), &format!("/api/admin/intakes/{iid}"), None).await {
                                                                Ok(value) => {
                                                                    detail.set(value);
                                                                    notice.set("Intake removed.".into());
                                                                }
                                                                Err(message) => notice.set(message),
                                                            }
                                                        });
                                                    }
                                                },
                                                "{s(&intake, \"name\")} ×"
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
                div { class: "admin-panel admin-split-main",
                    h2 { class: "admin-panel-title", "Institutions" }
            p { class: "page-sub", "Open an institution to edit it and manage its courses and intakes." }
            RecordTable {
                columns: vec!["Institution".into(), "Country".into(), "City".into(), "Courses".into(), "Commission".into(), "Application fee".into(), "State".into()],
                rows,
                empty: "No institutions yet.".to_owned(),
                on_open: move |id: String| {
                    spawn(async move {
                        match admin_api::get(&token_or_empty(), &format!("/api/admin/institutions/{id}")).await {
                            Ok(value) => {
                                name.set(s(&value, "name"));
                                country_id.set(s(&value, "country_id"));
                                city.set(s(&value, "city"));
                                website.set(s(&value, "website"));
                                commission.set(s(&value, "commission_rate"));
                                commission_note.set(s(&value, "commission_note"));
                                fee.set(s(&value, "application_fee"));
                                let c = s(&value, "fee_currency");
                                fee_currency.set(if c.is_empty() { "PHP".into() } else { c });
                                requirements.set(s(&value, "entry_requirements"));
                                detail.set(value);
                                intake_program.set(String::new());
                            }
                            Err(message) => {
                                tone.set("error");
                                notice.set(message);
                            }
                        }
                    });
                },
            }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// A.9 Settings
// ---------------------------------------------------------------------------

#[component]
pub fn AdminSettings() -> Element {
    let mut tab = use_signal(|| "Checklists".to_owned());
    let mut data = use_signal(|| Value::Null);
    let mut lookups = use_signal(|| Value::Null);
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let mut reload = use_signal(|| 0u32);

    let mut country = use_signal(String::new);
    let mut kind = use_signal(|| "document".to_owned());
    let mut label = use_signal(String::new);
    let mut doc_type = use_signal(String::new);
    let mut required = use_signal(|| true);

    let mut fee_name = use_signal(String::new);
    let mut fee_amount = use_signal(String::new);
    let mut fee_currency = use_signal(|| "PHP".to_owned());
    let mut fee_country = use_signal(String::new);
    let mut fee_branch = use_signal(String::new);

    let mut company = use_signal(String::new);
    let mut color = use_signal(|| "#264dcd".to_owned());
    let mut logo = use_signal(String::new);
    let mut support = use_signal(String::new);

    use_effect(move || {
        let _ = reload();
        spawn(async move {
            let token = token_or_empty();
            match admin_api::get(&token, "/api/admin/settings").await {
                Ok(value) => {
                    let branding = value.get("branding").cloned().unwrap_or(Value::Null);
                    if !branding.is_null() {
                        company.set(s(&branding, "company_name"));
                        let c = s(&branding, "primary_color");
                        if !c.is_empty() {
                            color.set(c);
                        }
                        logo.set(s(&branding, "logo_url"));
                        support.set(s(&branding, "support_email"));
                    }
                    data.set(value);
                }
                Err(message) => {
                    tone.set("error");
                    notice.set(message);
                }
            }
            if let Ok(value) = admin_api::get(&token, "/api/admin/lookups").await {
                lookups.set(value);
            }
        });
    });

    let countries = list(&lookups(), "countries");
    let branches = list(&lookups(), "branches");
    let doc_types = list(&lookups(), "document_types");
    let checklists: Vec<Value> = list(&data(), "checklists")
        .into_iter()
        .filter(|c| country().is_empty() || s(c, "country_id") == country())
        .filter(|c| s(c, "kind") == kind())
        .collect();
    let checklist_rows: Vec<TableRow> = checklists
        .iter()
        .map(|c| TableRow {
            id: s(c, "id"),
            cells: vec![
                Cell::text(s(c, "country")),
                Cell::text(s(c, "label")),
                Cell::text(s(c, "document_type")),
                Cell::text(if b(c, "is_required") { "Required" } else { "Optional" }),
            ],
        })
        .collect();
    let stage_rows: Vec<TableRow> = list(&data(), "stages")
        .iter()
        .filter(|st| s(st, "scope") == "client")
        .map(|st| TableRow {
            id: s(st, "id"),
            cells: vec![
                Cell::text(s(st, "sort_order")),
                Cell::text(s(st, "name")),
                Cell::text(s(st, "department")),
                Cell::badge(if b(st, "is_active") { "active".to_owned() } else { "disabled".to_owned() }),
            ],
        })
        .collect();
    let fee_rows: Vec<TableRow> = list(&data(), "fees")
        .iter()
        .map(|f| TableRow {
            id: s(f, "id"),
            cells: vec![
                Cell::text(s(f, "name")),
                Cell::text(money(f, "amount", "currency")),
                Cell::text(s(f, "country")),
                Cell::text(s(f, "branch")),
                Cell::badge(if b(f, "is_active") { "active".to_owned() } else { "disabled".to_owned() }),
            ],
        })
        .collect();
    let nav = navigator();

    rsx! {
        section { class: "portal-stack admin-page admin-screen",
            PageHead {
                title: "Settings".to_owned(),
                subtitle: "Document checklists per country, visa checklists, application stages, fees and branding.".to_owned(),
            }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            FilterBar {
                options: vec!["Checklists".into(), "Application stages".into(), "Fees".into(), "Branding".into()],
                current: tab(),
                on_pick: move |v| tab.set(v),
            }
            if tab() == "Checklists" {
                div { class: "admin-split",
                    div { class: "admin-panel admin-split-side",
                        h2 { class: "admin-panel-title", "Add a checklist item" }
                div { class: "portal-form",
                    SelectField {
                        label: "Country".to_owned(),
                        value: country(),
                        options: options_with_blank(&countries, "id", "name", "All countries"),
                        on_input: move |v| country.set(v),
                    }
                    SelectField {
                        label: "Checklist".to_owned(),
                        value: kind(),
                        options: vec![("document".into(), "Document checklist".into()), ("visa".into(), "Visa checklist".into())],
                        on_input: move |v| kind.set(v),
                    }
                    TextField { label: "Checklist item".to_owned(), value: label(), on_input: move |v| label.set(v) }
                    SelectField {
                        label: "Document type".to_owned(),
                        value: doc_type(),
                        options: options_with_blank(&doc_types, "id", "name", "None"),
                        on_input: move |v| doc_type.set(v),
                    }
                    CheckField { label: "Required".to_owned(), checked: required(), on_change: move |v| required.set(v) }
                }
                PrimaryButton {
                    onclick: move |_| {
                        if country().is_empty() {
                            tone.set("error");
                            notice.set("Choose the country for this checklist item.".into());
                            return;
                        }
                        let body = json!({
                            "country_id": country(),
                            "kind": kind(),
                            "label": label(),
                            "document_type_id": doc_type(),
                            "is_required": required(),
                        });
                        spawn(async move {
                            match admin_api::send(reqwest::Method::POST, &token_or_empty(), "/api/admin/checklists", Some(body)).await {
                                Ok(_) => {
                                    tone.set("ok");
                                    notice.set("Checklist item added.".into());
                                    label.set(String::new());
                                    reload.set(reload() + 1);
                                }
                                Err(message) => {
                                    tone.set("error");
                                    notice.set(message);
                                }
                            }
                        });
                    },
                    "Add item"
                }
                    }
                    div { class: "admin-panel admin-split-main",
                        h2 { class: "admin-panel-title", "Checklist items" }
                p { class: "page-sub", "Open an item to remove it from the checklist." }
                RecordTable {
                    columns: vec!["Country".into(), "Item".into(), "Document type".into(), "Required".into()],
                    rows: checklist_rows,
                    empty: "No checklist items yet.".to_owned(),
                    on_open: move |id: String| {
                        spawn(async move {
                            match admin_api::send(reqwest::Method::DELETE, &token_or_empty(), &format!("/api/admin/checklists/{id}"), None).await {
                                Ok(_) => {
                                    tone.set("ok");
                                    notice.set("Checklist item removed.".into());
                                    reload.set(reload() + 1);
                                }
                                Err(message) => {
                                    tone.set("error");
                                    notice.set(message);
                                }
                            }
                        });
                    },
                }
                    }
                }
            } else if tab() == "Application stages" {
                div { class: "admin-panel",
                    h2 { class: "admin-panel-title", "Application stages" }
                p { class: "page-sub", "Application stages are the client stages. Add, rename, reorder or deactivate them in Masterlists, under Stages." }
                SecondaryButton {
                    onclick: move |_| {
                        nav.push(crate::routes::Route::AdminMasterlists {});
                    },
                    "Open Masterlists"
                }
                RecordTable {
                    columns: vec!["Order".into(), "Stage".into(), "Department".into(), "State".into()],
                    rows: stage_rows,
                    empty: "No application stages yet.".to_owned(),
                    on_open: move |_| {},
                }
                }
            } else if tab() == "Fees" {
                div { class: "admin-split",
                    div { class: "admin-panel admin-split-side",
                        h2 { class: "admin-panel-title", "Add a fee" }
                div { class: "portal-form",
                    TextField { label: "Fee name".to_owned(), value: fee_name(), on_input: move |v| fee_name.set(v) }
                    TextField { label: "Amount".to_owned(), value: fee_amount(), on_input: move |v| fee_amount.set(v) }
                    TextField { label: "Currency".to_owned(), value: fee_currency(), on_input: move |v| fee_currency.set(v) }
                    SelectField {
                        label: "Country".to_owned(),
                        value: fee_country(),
                        options: options_with_blank(&countries, "id", "name", "All countries"),
                        on_input: move |v| fee_country.set(v),
                    }
                    SelectField {
                        label: "Branch".to_owned(),
                        value: fee_branch(),
                        options: options_with_blank(&branches, "id", "name", "All branches"),
                        on_input: move |v| fee_branch.set(v),
                    }
                }
                PrimaryButton {
                    onclick: move |_| {
                        let body = json!({
                            "name": fee_name(),
                            "amount": fee_amount(),
                            "currency": fee_currency(),
                            "country_id": fee_country(),
                            "branch_id": fee_branch(),
                        });
                        spawn(async move {
                            match admin_api::send(reqwest::Method::POST, &token_or_empty(), "/api/admin/fees", Some(body)).await {
                                Ok(_) => {
                                    tone.set("ok");
                                    notice.set("Fee added.".into());
                                    fee_name.set(String::new());
                                    fee_amount.set(String::new());
                                    reload.set(reload() + 1);
                                }
                                Err(message) => {
                                    tone.set("error");
                                    notice.set(message);
                                }
                            }
                        });
                    },
                    "Add fee"
                }
                    }
                    div { class: "admin-panel admin-split-main",
                        h2 { class: "admin-panel-title", "Fees" }
                p { class: "page-sub", "Open a fee to remove it." }
                RecordTable {
                    columns: vec!["Fee".into(), "Amount".into(), "Country".into(), "Branch".into(), "State".into()],
                    rows: fee_rows,
                    empty: "No fees yet.".to_owned(),
                    on_open: move |id: String| {
                        spawn(async move {
                            match admin_api::send(reqwest::Method::DELETE, &token_or_empty(), &format!("/api/admin/fees/{id}"), None).await {
                                Ok(_) => {
                                    notice.set("Fee removed.".into());
                                    reload.set(reload() + 1);
                                }
                                Err(message) => {
                                    tone.set("error");
                                    notice.set(message);
                                }
                            }
                        });
                    },
                }
                    }
                }
            } else {
                div { class: "admin-panel admin-panel-narrow",
                    h2 { class: "admin-panel-title", "Branding" }
                div { class: "portal-form",
                    TextField { label: "Company name".to_owned(), value: company(), on_input: move |v| company.set(v) }
                    TextField { label: "Primary color".to_owned(), value: color(), on_input: move |v| color.set(v) }
                    TextField { label: "Logo URL".to_owned(), value: logo(), on_input: move |v| logo.set(v) }
                    TextField { label: "Support email".to_owned(), value: support(), on_input: move |v| support.set(v) }
                }
                PrimaryButton {
                    onclick: move |_| {
                        let body = json!({
                            "company_name": company(),
                            "primary_color": color(),
                            "logo_url": logo(),
                            "support_email": support(),
                        });
                        spawn(async move {
                            match admin_api::send(reqwest::Method::PUT, &token_or_empty(), "/api/admin/settings/branding", Some(body)).await {
                                Ok(_) => {
                                    tone.set("ok");
                                    notice.set("Branding saved.".into());
                                }
                                Err(message) => {
                                    tone.set("error");
                                    notice.set(message);
                                }
                            }
                        });
                    },
                    "Save branding"
                }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// A.12 Reports
// ---------------------------------------------------------------------------

#[component]
pub fn AdminReports() -> Element {
    let mut data = use_signal(|| Value::Null);
    let mut lookups = use_signal(|| Value::Null);
    let mut branch = use_signal(String::new);
    let mut from = use_signal(String::new);
    let mut to = use_signal(String::new);
    let mut notice = use_signal(String::new);
    let reload = use_signal(|| 0u32);

    use_effect(move || {
        let _ = reload();
        let path = format!("/api/admin/reports?branch_id={}&from={}&to={}", enc(&branch()), enc(&from()), enc(&to()));
        spawn(async move {
            let token = token_or_empty();
            match admin_api::get(&token, &path).await {
                Ok(value) => data.set(value),
                Err(message) => notice.set(message),
            }
            if let Ok(value) = admin_api::get(&token, "/api/admin/lookups").await {
                lookups.set(value);
            }
        });
    });

    let conversions = data().get("conversions").cloned().unwrap_or(Value::Null);
    let source_rows: Vec<TableRow> = list(&data(), "lead_sources").iter().map(|r| TableRow {
        id: s(r, "source"),
        cells: vec![Cell::text(s(r, "source")), Cell::text(s(r, "leads")), Cell::text(s(r, "converted")), Cell::text(format!("{}%", s(r, "conversion_rate")))],
    }).collect();
    let revenue_rows: Vec<TableRow> = list(&data(), "revenue").iter().enumerate().map(|(i, r)| TableRow {
        id: format!("rev-{i}"),
        cells: vec![Cell::text(s(r, "month")), Cell::text(s(r, "currency")), Cell::text(s(r, "collected")), Cell::text(s(r, "payments"))],
    }).collect();
    let commission_rows: Vec<TableRow> = list(&data(), "commission").iter().map(|r| TableRow {
        id: s(r, "institution"),
        cells: vec![
            Cell::text(s(r, "institution")),
            Cell::text(s(r, "country")),
            Cell::text(if s(r, "commission_rate").is_empty() { "Not set".to_owned() } else { format!("{}%", s(r, "commission_rate")) }),
            Cell::text(s(r, "applications")),
            Cell::text(s(r, "enrolled")),
        ],
    }).collect();
    let proposal_rows: Vec<TableRow> = list(&data(), "proposals").iter().enumerate().map(|(i, r)| TableRow {
        id: format!("prop-{i}"),
        cells: vec![Cell::badge(s(r, "status")), Cell::text(s(r, "currency")), Cell::text(s(r, "count")), Cell::text(s(r, "value"))],
    }).collect();
    let branch_rows: Vec<TableRow> = list(&data(), "branches").iter().map(|r| TableRow {
        id: s(r, "id"),
        cells: vec![Cell::text(s(r, "name")), Cell::text(s(r, "leads")), Cell::text(s(r, "converted")), Cell::text(s(r, "clients")), Cell::text(s(r, "collected"))],
    }).collect();

    rsx! {
        section { class: "portal-stack admin-page admin-screen",
            PageHead {
                title: "Reports".to_owned(),
                subtitle: "Lead sources, conversions, revenue, commission and proposal performance.".to_owned(),
            }
            if !notice().is_empty() {
                Notice { tone: "error", text: notice() }
            }
            div { class: "admin-toolbar",
            div { class: "portal-form",
                SelectField {
                    label: "Branch".to_owned(),
                    value: branch(),
                    options: options_with_blank(&list(&lookups(), "branches"), "id", "name", "All branches"),
                    on_input: move |v| branch.set(v),
                }
                TextField { label: "From".to_owned(), value: from(), input_type: "date".to_owned(), on_input: move |v| from.set(v) }
                TextField { label: "To".to_owned(), value: to(), input_type: "date".to_owned(), on_input: move |v| to.set(v) }
            }
            ExportRow { dataset: "reports".to_owned(), branch: branch() }
            }

            div { class: "admin-panel",
                h2 { class: "admin-panel-title", "Conversions" }
            div { class: "portal-inline admin-metrics",
                for (label, key) in [("Leads", "leads"), ("Contacted", "contacted"), ("Qualified", "qualified"), ("Converted", "converted"), ("Lost", "lost"), ("Clients", "clients"), ("Completed clients", "completed_clients")] {
                    div { class: "admin-metric", key: "{key}",
                        span { class: "page-sub", "{label}" }
                        strong { "{s(&conversions, key)}" }
                    }
                }
            }
            }

            div { class: "admin-panel",
                h2 { class: "admin-panel-title", "Lead sources" }
            RecordTable {
                columns: vec!["Source".into(), "Leads".into(), "Converted".into(), "Conversion".into()],
                rows: source_rows,
                empty: "No leads in this period.".to_owned(),
                on_open: move |_| {},
            }
            }
            div { class: "admin-panel",
                h2 { class: "admin-panel-title", "Revenue" }
            RecordTable {
                columns: vec!["Month".into(), "Currency".into(), "Collected".into(), "Payments".into()],
                rows: revenue_rows,
                empty: "No payments in this period.".to_owned(),
                on_open: move |_| {},
            }
            }
            div { class: "admin-panel",
                h2 { class: "admin-panel-title", "Commission" }
            RecordTable {
                columns: vec!["Institution".into(), "Country".into(), "Commission rate".into(), "Applications".into(), "Enrolled".into()],
                rows: commission_rows,
                empty: "No institutions yet.".to_owned(),
                on_open: move |_| {},
            }
            }
            div { class: "admin-panel",
                h2 { class: "admin-panel-title", "Proposal performance" }
            RecordTable {
                columns: vec!["Status".into(), "Currency".into(), "Proposals".into(), "Value".into()],
                rows: proposal_rows,
                empty: "No proposals in this period.".to_owned(),
                on_open: move |_| {},
            }
            }
            div { class: "admin-panel",
                h2 { class: "admin-panel-title", "Results by branch" }
            RecordTable {
                columns: vec!["Branch".into(), "Leads".into(), "Converted".into(), "Clients".into(), "Collected".into()],
                rows: branch_rows,
                on_open: move |_| {},
            }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// A.13 Team and branches
// ---------------------------------------------------------------------------

#[component]
pub fn AdminBranches() -> Element {
    let mut data = use_signal(|| Value::Null);
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let mut reload = use_signal(|| 0u32);
    let mut name = use_signal(String::new);
    let mut code = use_signal(String::new);
    let mut country = use_signal(|| "PH".to_owned());
    let mut editing = use_signal(String::new);

    use_effect(move || {
        let _ = reload();
        spawn(async move {
            match admin_api::get(&token_or_empty(), "/api/admin/branches").await {
                Ok(value) => data.set(value),
                Err(message) => {
                    tone.set("error");
                    notice.set(message);
                }
            }
        });
    });

    let branches = list(&data(), "branches");
    let rows: Vec<TableRow> = branches.iter().map(|r| TableRow {
        id: s(r, "id"),
        cells: vec![
            Cell::text(s(r, "name")),
            Cell::text(s(r, "code")),
            Cell::text(s(r, "country_code")),
            Cell::text(s(r, "staff")),
            Cell::text(s(r, "leads")),
            Cell::text(s(r, "unassigned_leads")),
            Cell::text(s(r, "clients")),
            Cell::text(s(r, "active_clients")),
            Cell::text(s(r, "converted")),
            Cell::text(s(r, "proposals_accepted")),
            Cell::text(s(r, "collected")),
            Cell::badge(if b(r, "is_active") { "active".to_owned() } else { "disabled".to_owned() }),
        ],
    }).collect();
    let caseload: Vec<TableRow> = list(&data(), "caseload").iter().map(|r| TableRow {
        id: s(r, "id"),
        cells: vec![Cell::text(s(r, "name")), Cell::text(s(r, "branch")), Cell::text(s(r, "leads")), Cell::text(s(r, "clients")), Cell::text(s(r, "converted"))],
    }).collect();

    rsx! {
        section { class: "portal-stack admin-page admin-screen",
            PageHead {
                title: "Team and branches".to_owned(),
                subtitle: "Caseload and results across branches, and the staff caseload in each branch.".to_owned(),
            }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            div { class: "admin-split",
                div { class: "admin-panel admin-split-side",
                    h2 { class: "admin-panel-title", "Add or edit a branch" }
            div { class: "portal-form",
                TextField { label: "Branch name".to_owned(), value: name(), on_input: move |v| name.set(v) }
                TextField { label: "Code".to_owned(), value: code(), on_input: move |v| code.set(v) }
                TextField { label: "Country code".to_owned(), value: country(), on_input: move |v| country.set(v) }
            }
            div { class: "portal-inline",
                PrimaryButton {
                    onclick: move |_| {
                        let id = editing();
                        let body = json!({ "name": name(), "code": code(), "country_code": country() });
                        spawn(async move {
                            let result = if id.is_empty() {
                                admin_api::send(reqwest::Method::POST, &token_or_empty(), "/api/admin/branches", Some(body)).await
                            } else {
                                admin_api::send(reqwest::Method::PATCH, &token_or_empty(), &format!("/api/admin/branches/{id}"), Some(body)).await
                            };
                            match result {
                                Ok(_) => {
                                    tone.set("ok");
                                    notice.set("Branch saved.".into());
                                    name.set(String::new());
                                    code.set(String::new());
                                    editing.set(String::new());
                                    reload.set(reload() + 1);
                                }
                                Err(message) => {
                                    tone.set("error");
                                    notice.set(message);
                                }
                            }
                        });
                    },
                    if editing().is_empty() { "Add branch" } else { "Save branch" }
                }
                if !editing().is_empty() {
                    SecondaryButton {
                        onclick: move |_| {
                            let id = editing();
                            let active = list(&data(), "branches").iter().find(|r| s(r, "id") == id).map(|r| b(r, "is_active")).unwrap_or(true);
                            spawn(async move {
                                match admin_api::send(reqwest::Method::PATCH, &token_or_empty(), &format!("/api/admin/branches/{id}"), Some(json!({ "is_active": !active }))).await {
                                    Ok(_) => {
                                        notice.set("Branch updated.".into());
                                        reload.set(reload() + 1);
                                    }
                                    Err(message) => notice.set(message),
                                }
                            });
                        },
                        "Activate / deactivate"
                    }
                    SecondaryButton {
                        onclick: move |_| {
                            editing.set(String::new());
                            name.set(String::new());
                        },
                        "Cancel"
                    }
                }
            }
                }
                div { class: "admin-panel admin-split-main",
                    h2 { class: "admin-panel-title", "Branches" }
            ExportRow { dataset: "branches".to_owned() }
            p { class: "page-sub", "Open a branch to rename it or turn it off." }
            RecordTable {
                columns: vec!["Branch".into(), "Code".into(), "Country".into(), "Staff".into(), "Leads".into(), "Unassigned".into(), "Clients".into(), "Active clients".into(), "Converted".into(), "Accepted proposals".into(), "Collected".into(), "State".into()],
                rows,
                on_open: move |id: String| {
                    if let Some(row) = list(&data(), "branches").into_iter().find(|r| s(r, "id") == id) {
                        name.set(s(&row, "name"));
                        code.set(s(&row, "code"));
                        country.set(s(&row, "country_code"));
                    }
                    editing.set(id);
                },
            }
                }
            }
            div { class: "admin-panel",
                h2 { class: "admin-panel-title", "Staff caseload" }
            RecordTable {
                columns: vec!["Staff".into(), "Branch".into(), "Open leads".into(), "Active clients".into(), "Converted leads".into()],
                rows: caseload,
                empty: "No active staff.".to_owned(),
                on_open: move |_| {},
            }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// A.14 Clients: bulk reassign and Excel export
// ---------------------------------------------------------------------------

#[component]
pub fn AdminClients() -> Element {
    let mut data = use_signal(Vec::<Value>::new);
    let mut lookups = use_signal(|| Value::Null);
    let mut branch = use_signal(String::new);
    let mut selected = use_signal(Vec::<String>::new);
    let mut officer = use_signal(String::new);
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let mut reload = use_signal(|| 0u32);

    use_effect(move || {
        let _ = reload();
        let br = branch();
        spawn(async move {
            let token = token_or_empty();
            let path = if br.is_empty() { "/api/admin/clients".to_owned() } else { format!("/api/admin/clients?branch_id={br}") };
            match admin_api::get(&token, &path).await {
                Ok(value) => data.set(list(&value, "rows")),
                Err(message) => {
                    tone.set("error");
                    notice.set(message);
                }
            }
            if let Ok(value) = admin_api::get(&token, "/api/admin/lookups").await {
                lookups.set(value);
            }
        });
    });

    let all_ids: Vec<String> = data().iter().map(|r| s(r, "id")).collect();
    rsx! {
        section { class: "portal-stack admin-page admin-screen",
            PageHead {
                title: "Clients".to_owned(),
                subtitle: "Select clients to reassign them to a case officer, or export the list to Excel.".to_owned(),
            }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            div { class: "admin-toolbar admin-toolbar-actions",
            div { class: "portal-form",
                SelectField {
                    label: "Branch".to_owned(),
                    value: branch(),
                    options: options_with_blank(&list(&lookups(), "branches"), "id", "name", "All branches"),
                    on_input: move |v| {
                        branch.set(v);
                        selected.set(Vec::new());
                    },
                }
                SelectField {
                    label: "Reassign to".to_owned(),
                    value: officer(),
                    options: options_with_blank(&list(&lookups(), "officers"), "id", "name", "Choose a staff member"),
                    on_input: move |v| officer.set(v),
                }
            }
            div { class: "portal-inline",
                SecondaryButton {
                    onclick: {
                        let all_ids = all_ids.clone();
                        move |_| {
                        if selected().len() == all_ids.len() {
                            selected.set(Vec::new());
                        } else {
                            selected.set(all_ids.clone());
                        }
                        }
                    },
                    if selected().len() == all_ids.len() && !all_ids.is_empty() { "Clear selection" } else { "Select all" }
                }
                PrimaryButton {
                    onclick: move |_| {
                        if selected().is_empty() || officer().is_empty() {
                            tone.set("error");
                            notice.set("Select clients and the staff member to reassign them to.".into());
                            return;
                        }
                        let body = json!({ "client_ids": selected(), "staff_id": officer() });
                        spawn(async move {
                            match admin_api::send(reqwest::Method::POST, &token_or_empty(), "/api/admin/clients/reassign", Some(body)).await {
                                Ok(value) => {
                                    tone.set("ok");
                                    notice.set(format!("{} clients reassigned.", s(&value, "changed")));
                                    selected.set(Vec::new());
                                    reload.set(reload() + 1);
                                }
                                Err(message) => {
                                    tone.set("error");
                                    notice.set(message);
                                }
                            }
                        });
                    },
                    "Reassign {selected().len()} selected"
                }
            }
            ExportRow { dataset: "clients".to_owned(), branch: branch() }
            }
            div { class: "admin-panel",
                h2 { class: "admin-panel-title", "Clients" }
            div { class: "admin-select-table",
                table { class: "record-table",
                    thead {
                        tr {
                            th { "" }
                            th { "Client no" }
                            th { "Name" }
                            th { "Email" }
                            th { "Status" }
                            th { "Case officer" }
                            th { "Branch" }
                            th { "Country" }
                        }
                    }
                    tbody {
                        if data().is_empty() {
                            tr { td { colspan: "8", "No clients yet." } }
                        }
                        for row in data() {
                            tr { key: "{s(&row, \"id\")}",
                                td {
                                    input {
                                        r#type: "checkbox",
                                        checked: selected().contains(&s(&row, "id")),
                                        onchange: {
                                            let id = s(&row, "id");
                                            move |e: FormEvent| {
                                                let mut next = selected();
                                                if e.checked() {
                                                    if !next.contains(&id) {
                                                        next.push(id.clone());
                                                    }
                                                } else {
                                                    next.retain(|x| x != &id);
                                                }
                                                selected.set(next);
                                            }
                                        },
                                    }
                                }
                                td { "{s(&row, \"ref\")}" }
                                td { "{s(&row, \"name\")}" }
                                td { "{s(&row, \"email\")}" }
                                td { "{s(&row, \"status\")}" }
                                td { "{s(&row, \"owner\")}" }
                                td { "{s(&row, \"branch\")}" }
                                td { "{s(&row, \"country\")}" }
                            }
                        }
                    }
                }
            }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Staff access requests (from /auth/staff/request-access)
// ---------------------------------------------------------------------------

fn access_status_label(status: &str) -> String {
    match status {
        "pending" => "Pending".to_owned(),
        "approved" => "Approved".to_owned(),
        "rejected" => "Rejected".to_owned(),
        other => other.to_owned(),
    }
}

#[component]
pub fn AdminAccessRequestsLive(request: Option<String>) -> Element {
    // Opened from the administrator email link: /admin/access-requests?request=<id>.
    let linked_request = request
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());
    // Show every status when a request is linked, so it opens even if it was already reviewed.
    let mut filter = use_signal(|| {
        if linked_request.is_some() { "All".to_owned() } else { "Pending".to_owned() }
    });
    let mut requests = use_signal(Vec::<Value>::new);
    let mut counts = use_signal(|| Value::Null);
    let mut lookups = use_signal(|| Value::Null);
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let mut reload = use_signal(|| 0u32);
    let mut selected = use_signal(|| linked_request.clone().unwrap_or_default());
    let mut busy = use_signal(|| false);
    let mut link_checked = use_signal(|| false);

    let mut role_id = use_signal(String::new);
    let mut department_id = use_signal(String::new);
    let mut branch_id = use_signal(String::new);
    // Staff details the administrator edits before approving.
    let mut first_name = use_signal(String::new);
    let mut middle_name = use_signal(String::new);
    let mut last_name = use_signal(String::new);
    let mut edit_email = use_signal(String::new);
    let mut phone = use_signal(String::new);
    let mut team_edit = use_signal(String::new);
    let mut reason_edit = use_signal(String::new);
    // Which request the edit fields were last filled from.
    let mut filled_for = use_signal(String::new);
    // Shown inside the opened request, next to the approve button, so a click
    // that could not send is never silent.
    let mut form_error = use_signal(String::new);

    // The sign-in return path has done its job once this page is open.
    use_hook(crate::hooks::use_auth::clear_access_request_redirect);

    // Fill the edit fields from the opened request: saved edits if the admin made
    // some, otherwise what the person submitted.
    use_effect(move || {
        let id = selected();
        let all = requests();
        if id.is_empty() || filled_for.peek().as_str() == id {
            return;
        }
        let Some(request) = all.iter().find(|r| s(r, "id") == id) else {
            return;
        };
        let mut first = s(request, "first_name");
        let mut last = s(request, "last_name");
        if first.is_empty() && last.is_empty() {
            let full_name = s(request, "full_name");
            let parts: Vec<&str> = full_name.split_whitespace().collect();
            match parts.len() {
                0 => {}
                1 => {
                    first = parts[0].to_owned();
                    last = parts[0].to_owned();
                }
                _ => {
                    first = parts[0].to_owned();
                    last = parts[1..].join(" ");
                }
            }
        }
        first_name.set(first);
        middle_name.set(s(request, "middle_name"));
        last_name.set(last);
        edit_email.set(s(request, "email"));
        phone.set(s(request, "phone"));
        team_edit.set(s(request, "team"));
        reason_edit.set(s(request, "reason"));
        role_id.set(s(request, "role_id"));
        department_id.set(s(request, "department_id"));
        branch_id.set(s(request, "branch_id"));
        filled_for.set(id);
    });

    use_effect(move || {
        let _ = reload();
        let current = filter();
        let linked_for_load = linked_request.clone();
        spawn(async move {
            let token = token_or_empty();
            let status = match current.as_str() {
                "Pending" => "pending",
                "Approved" => "approved",
                "Rejected" => "rejected",
                _ => "",
            };
            let path = if status.is_empty() {
                "/api/admin/access-requests".to_owned()
            } else {
                format!("/api/admin/access-requests?status={status}")
            };
            match admin_api::get(&token, &path).await {
                Ok(value) => {
                    let loaded = list(&value, "requests");
                    if let Some(linked) = linked_for_load.as_ref() {
                        if !link_checked() {
                            link_checked.set(true);
                            if !loaded.iter().any(|r| s(r, "id") == *linked) {
                                tone.set("error");
                                notice.set("The access request from that email link was not found. It may have been removed.".to_owned());
                            }
                        }
                    }
                    requests.set(loaded);
                    counts.set(value.get("counts").cloned().unwrap_or(Value::Null));
                }
                Err(message) => {
                    tone.set("error");
                    notice.set(message);
                }
            }
            if let Ok(value) = admin_api::get(&token, "/api/admin/lookups").await {
                lookups.set(value);
            }
        });
    });

    let roles = list(&lookups(), "roles");
    let departments: Vec<Value> = list(&lookups(), "departments")
        .into_iter()
        .filter(|d| d.get("is_active").and_then(Value::as_bool).unwrap_or(true))
        .collect();
    let branches: Vec<Value> = list(&lookups(), "branches")
        .into_iter()
        .filter(|b| b.get("is_active").and_then(Value::as_bool).unwrap_or(true))
        .collect();

    let rows: Vec<TableRow> = requests()
        .iter()
        .map(|r| TableRow {
            id: s(r, "id"),
            cells: vec![
                Cell::text(s(r, "full_name")),
                Cell::text(s(r, "email")),
                Cell::text(s(r, "team")),
                Cell::text(s(r, "created_at")),
                Cell::badge(access_status_label(&s(r, "status"))),
            ],
        })
        .collect();

    let current = requests().into_iter().find(|r| s(r, "id") == selected());
    let pending_count = counts().get("pending").and_then(Value::as_i64).unwrap_or(0);

    rsx! {
        section { class: "portal-stack admin-page admin-screen",
            PageHead {
                title: "Access requests".to_owned(),
                subtitle: "People who asked for a staff account from the staff sign-in page. Check and edit the staff details, then approve to email the person a link to create their password. The staff account is created when they set it.".to_owned(),
            }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            ul { class: "admin-home-counts",
                li {
                    strong { "{pending_count}" }
                    span { "Pending" }
                }
                li {
                    strong { "{counts().get(\"approved\").and_then(Value::as_i64).unwrap_or(0)}" }
                    span { "Approved" }
                }
                li {
                    strong { "{counts().get(\"rejected\").and_then(Value::as_i64).unwrap_or(0)}" }
                    span { "Rejected" }
                }
            }
            FilterBar {
                options: vec!["Pending".into(), "Approved".into(), "Rejected".into(), "All".into()],
                current: filter(),
                on_pick: move |v| {
                    filter.set(v);
                    selected.set(String::new());
                },
            }
            div { class: "admin-split is-detail-right",
                div { class: "admin-panel admin-split-main",
                    h2 { class: "admin-panel-title", "Requests" }
            if rows.is_empty() {
                p { class: "page-sub", "No access requests here." }
            } else {
                p { class: "page-sub", "Open a request to approve or reject it." }
                RecordTable {
                    columns: vec!["Name".into(), "Email".into(), "Team".into(), "Requested".into(), "Status".into()],
                    rows,
                    on_open: move |id: String| {
                        selected.set(id);
                        role_id.set(String::new());
                        department_id.set(String::new());
                        branch_id.set(String::new());
                        notice.set(String::new());
                        form_error.set(String::new());
                    },
                }
            }
                }
                div { class: "admin-split-detail",
            if let Some(request) = current {
                {
                    let id = s(&request, "id");
                    let status = s(&request, "status");
                    let email = s(&request, "email");
                    let account_id = s(&request, "account_id");
                    let account_status = s(&request, "account_status");
                    let has_role = b(&request, "account_has_role");
                    let needs_assignment = account_id.is_empty() || !has_role;
                    let reason = s(&request, "reason");
                    let team = s(&request, "team");
                    let approve_id = id.clone();
                    let save_id = id.clone();
                    let reject_id = id.clone();
                    let resend_id = id.clone();
                    rsx! {
                        div { class: "portal-card admin-access-detail",
                            h3 { class: "card-title", "{s(&request, \"full_name\")}" }
                            dl { class: "admin-access-fields",
                                dt { "Email" }
                                dd { "{email}" }
                                dt { "Team" }
                                dd { if team.is_empty() { "Not given" } else { "{team}" } }
                                dt { "Reason" }
                                dd { if reason.is_empty() { "Not given" } else { "{reason}" } }
                                dt { "Requested" }
                                dd { "{s(&request, \"created_at\")}" }
                                dt { "Status" }
                                dd { "{access_status_label(&status)}" }
                                if status != "pending" {
                                    dt { "Reviewed" }
                                    dd {
                                        "{s(&request, \"reviewed_at\")}"
                                        if !s(&request, "reviewed_by").is_empty() {
                                            " by {s(&request, \"reviewed_by\")}"
                                        }
                                    }
                                }
                                dt { "Account" }
                                dd {
                                    if account_id.is_empty() && status == "approved" {
                                        "Not created yet. It is created when the person sets their password from the emailed link."
                                    } else if account_id.is_empty() {
                                        "No staff account yet"
                                    } else {
                                        "Existing staff account ({account_status})"
                                    }
                                }
                            }
                            if status == "pending" {
                                h3 { class: "card-title", "Staff details for the account" }
                                p { class: "page-sub", "These start from what the person submitted. Edit anything before approving. The account is created with these details when the person sets their password." }
                                div { class: "portal-form",
                                    TextField {
                                        label: "First name".to_owned(),
                                        value: first_name(),
                                        on_input: move |v| first_name.set(v),
                                    }
                                    TextField {
                                        label: "Middle name".to_owned(),
                                        value: middle_name(),
                                        on_input: move |v| middle_name.set(v),
                                    }
                                    TextField {
                                        label: "Last name".to_owned(),
                                        value: last_name(),
                                        on_input: move |v| last_name.set(v),
                                    }
                                    TextField {
                                        label: "Email".to_owned(),
                                        value: edit_email(),
                                        input_type: "email".to_owned(),
                                        on_input: move |v| edit_email.set(v),
                                    }
                                    TextField {
                                        label: "Phone".to_owned(),
                                        value: phone(),
                                        input_type: "tel".to_owned(),
                                        on_input: move |v| phone.set(v),
                                    }
                                    TextField {
                                        label: "Team".to_owned(),
                                        value: team_edit(),
                                        on_input: move |v| team_edit.set(v),
                                    }
                                    TextField {
                                        label: "Reason".to_owned(),
                                        value: reason_edit(),
                                        on_input: move |v| reason_edit.set(v),
                                    }
                                    SelectField {
                                        label: "Role".to_owned(),
                                        value: role_id(),
                                        options: options_with_blank(&roles, "id", "name", "Choose a role"),
                                        on_input: move |v| role_id.set(v),
                                    }
                                    SelectField {
                                        label: "Department".to_owned(),
                                        value: department_id(),
                                        options: options_with_blank(&departments, "id", "name", "Choose a department"),
                                        on_input: move |v| department_id.set(v),
                                    }
                                    SelectField {
                                        label: "Branch".to_owned(),
                                        value: branch_id(),
                                        options: options_with_blank(&branches, "id", "name", "Choose a branch"),
                                        on_input: move |v| branch_id.set(v),
                                    }
                                }
                                if !form_error().is_empty() {
                                    Notice { tone: "error", text: form_error() }
                                }
                                div { class: "portal-inline",
                                    SecondaryButton {
                                        disabled: busy(),
                                        onclick: move |_| {
                                            let body = json!({
                                                "first_name": first_name(),
                                                "middle_name": middle_name(),
                                                "last_name": last_name(),
                                                "email": edit_email(),
                                                "phone": phone(),
                                                "team": team_edit(),
                                                "reason": reason_edit(),
                                                "role_id": role_id(),
                                                "department_id": department_id(),
                                                "branch_id": branch_id(),
                                            });
                                            let path = format!("/api/admin/access-requests/{save_id}/details");
                                            busy.set(true);
                                            spawn(async move {
                                                let token = token_or_empty();
                                                match admin_api::send(reqwest::Method::PUT, &token, &path, Some(body)).await {
                                                    Ok(value) => {
                                                        tone.set("ok");
                                                        notice.set(s(&value, "message"));
                                                        form_error.set(String::new());
                                                        filled_for.set(String::new());
                                                        reload.set(reload() + 1);
                                                    }
                                                    Err(message) => {
                                                        tone.set("error");
                                                        notice.set(message.clone());
                                                        form_error.set(message);
                                                    }
                                                }
                                                busy.set(false);
                                            });
                                        },
                                        "Save details"
                                    }
                                    PrimaryButton {
                                        disabled: busy(),
                                        onclick: move |_| {
                                            let mut missing = Vec::new();
                                            if first_name().trim().is_empty() { missing.push("first name"); }
                                            if last_name().trim().is_empty() { missing.push("last name"); }
                                            if !edit_email().contains('@') { missing.push("valid email"); }
                                            if needs_assignment {
                                                if role_id().is_empty() { missing.push("role"); }
                                                if department_id().is_empty() { missing.push("department"); }
                                                if branch_id().is_empty() { missing.push("branch"); }
                                            }
                                            if !missing.is_empty() {
                                                let message = format!(
                                                    "No email was sent. Fill in the {} above, then click \"Approve and email password link\" again.",
                                                    missing.join(", ")
                                                );
                                                tone.set("error");
                                                notice.set(message.clone());
                                                form_error.set(message);
                                                return;
                                            }
                                            form_error.set(String::new());
                                            let body = json!({
                                                "first_name": first_name(),
                                                "middle_name": middle_name(),
                                                "last_name": last_name(),
                                                "email": edit_email(),
                                                "phone": phone(),
                                                "team": team_edit(),
                                                "reason": reason_edit(),
                                                "role_id": role_id(),
                                                "department_id": department_id(),
                                                "branch_id": branch_id(),
                                            });
                                            let path = format!("/api/admin/access-requests/{approve_id}/approve");
                                            busy.set(true);
                                            spawn(async move {
                                                let token = token_or_empty();
                                                match admin_api::send(reqwest::Method::POST, &token, &path, Some(body)).await {
                                                    Ok(value) => {
                                                        let sent = b(&value, "email_sent");
                                                        tone.set(if sent { "ok" } else { "error" });
                                                        notice.set(s(&value, "message"));
                                                        form_error.set(if sent { String::new() } else { s(&value, "message") });
                                                        // Keep the approved request open so the link can be emailed again.
                                                        if s(&value, "status") == "approved" {
                                                            filter.set("Approved".to_owned());
                                                        }
                                                        reload.set(reload() + 1);
                                                    }
                                                    Err(message) => {
                                                        tone.set("error");
                                                        notice.set(message.clone());
                                                        form_error.set(message);
                                                    }
                                                }
                                                busy.set(false);
                                            });
                                        },
                                        "Approve and email password link"
                                    }
                                    SecondaryButton {
                                        disabled: busy(),
                                        onclick: move |_| {
                                            let path = format!("/api/admin/access-requests/{reject_id}/reject");
                                            busy.set(true);
                                            spawn(async move {
                                                let token = token_or_empty();
                                                match admin_api::send(reqwest::Method::POST, &token, &path, Some(json!({}))).await {
                                                    Ok(value) => {
                                                        tone.set("ok");
                                                        notice.set(s(&value, "message"));
                                                        reload.set(reload() + 1);
                                                    }
                                                    Err(message) => {
                                                        tone.set("error");
                                                        notice.set(message);
                                                    }
                                                }
                                                busy.set(false);
                                            });
                                        },
                                        "Reject"
                                    }
                                    SecondaryButton {
                                        onclick: move |_| selected.set(String::new()),
                                        "Close"
                                    }
                                }
                            } else if status == "approved" {
                                if !form_error().is_empty() {
                                    Notice { tone: "error", text: form_error() }
                                }
                                div { class: "portal-inline",
                                    PrimaryButton {
                                        disabled: busy(),
                                        onclick: move |_| {
                                            let path = format!("/api/admin/access-requests/{resend_id}/resend");
                                            busy.set(true);
                                            spawn(async move {
                                                let token = token_or_empty();
                                                match admin_api::send(reqwest::Method::POST, &token, &path, Some(json!({}))).await {
                                                    Ok(value) => {
                                                        let sent = b(&value, "email_sent");
                                                        tone.set(if sent { "ok" } else { "error" });
                                                        notice.set(s(&value, "message"));
                                                        form_error.set(if sent { String::new() } else { s(&value, "message") });
                                                    }
                                                    Err(message) => {
                                                        tone.set("error");
                                                        notice.set(message.clone());
                                                        form_error.set(message);
                                                    }
                                                }
                                                busy.set(false);
                                            });
                                        },
                                        "Email password link again"
                                    }
                                    SecondaryButton {
                                        onclick: move |_| selected.set(String::new()),
                                        "Close"
                                    }
                                }
                            } else {
                                div { class: "portal-inline",
                                    SecondaryButton {
                                        onclick: move |_| selected.set(String::new()),
                                        "Close"
                                    }
                                }
                            }
                        }
                    }
                }
            } else {
                div { class: "admin-panel admin-access-placeholder",
                    h2 { class: "admin-panel-title", "Request details" }
                    p { class: "page-sub", "Select a request to review and edit the staff details before approving." }
                }
            }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Role page: one role, its permissions, and the users allowed to use it
// ---------------------------------------------------------------------------

fn role_module_label(module: &str) -> String {
    let mut chars = module.replace('_', " ").chars().collect::<Vec<char>>();
    if let Some(first) = chars.first_mut() {
        *first = first.to_ascii_uppercase();
    }
    chars.into_iter().collect()
}

#[component]
pub fn AdminRoleLive(id: String) -> Element {
    let mut detail = use_signal(|| Value::Null);
    let mut load_error = use_signal(String::new);
    let mut loaded = use_signal(|| false);
    let mut reload = use_signal(|| 0u32);

    let mut name = use_signal(String::new);
    let mut description = use_signal(String::new);
    let mut granted = use_signal(Vec::<String>::new);
    let mut filled_for = use_signal(String::new);

    let mut staff_id = use_signal(String::new);
    let mut department_id = use_signal(String::new);
    let mut branch_id = use_signal(String::new);

    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");

    let role_id = id.clone();
    use_effect(move || {
        let _ = reload();
        let role_id = role_id.clone();
        spawn(async move {
            match admin_api::get(&token_or_empty(), &format!("/api/admin/roles/{role_id}")).await {
                Ok(value) => {
                    load_error.set(String::new());
                    let role = value.get("role").cloned().unwrap_or(Value::Null);
                    if filled_for() != role_id {
                        name.set(s(&role, "name"));
                        description.set(s(&role, "description"));
                        filled_for.set(role_id.clone());
                    }
                    granted.set(
                        list(&value, "permissions")
                            .iter()
                            .filter(|p| b(p, "granted"))
                            .map(|p| s(p, "id"))
                            .collect(),
                    );
                    detail.set(value);
                }
                Err(message) => load_error.set(message),
            }
            loaded.set(true);
        });
    });

    let data = detail();
    let role = data.get("role").cloned().unwrap_or(Value::Null);
    let permissions = list(&data, "permissions");
    let users = list(&data, "users");
    let staff = list(&data, "staff");
    let departments = list(&data, "departments");
    let branches = list(&data, "branches");
    let mut modules: Vec<String> = Vec::new();
    for p in permissions.iter() {
        let m = s(p, "module");
        if !modules.contains(&m) {
            modules.push(m);
        }
    }
    let granted_count = granted().len();
    let role_name = s(&role, "name");
    let save_id = id.clone();
    let perm_id = id.clone();
    let add_id = id.clone();

    rsx! {
        section { class: "portal-stack admin-page admin-screen admin-role-page",
            div { class: "admin-role-back",
                Link { class: "admin-role-back-link", to: crate::routes::Route::AdminUsers { tab: Some("Roles".to_owned()) }, "‹ Back to roles" }
            }
            PageHead {
                title: if role_name.is_empty() { "Role".to_owned() } else { role_name.clone() },
                subtitle: "Edit the role details, choose its permissions, and manage the users allowed to use this role.".to_owned(),
            }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            if !load_error().is_empty() {
                Notice { tone: "error", text: load_error() }
            } else if !loaded() {
                p { class: "page-sub", "Loading role…" }
            } else {
                div { class: "admin-split",
                    div { class: "admin-panel admin-split-side",
                        h2 { class: "admin-panel-title", "Role details" }
                        div { class: "admin-role-meta",
                            span { class: "page-sub", "Code" }
                            code { {s(&role, "code")} }
                            span { class: "badge badge-info", if b(&role, "is_system") { "built-in" } else { "custom" } }
                        }
                        div { class: "portal-form",
                            TextField { label: "Role name".to_owned(), value: name(), on_input: move |v| name.set(v) }
                            AreaField { label: "Description".to_owned(), value: description(), on_input: move |v| description.set(v) }
                        }
                        PrimaryButton {
                            onclick: move |_| {
                                let id = save_id.clone();
                                let body = json!({ "name": name(), "description": description() });
                                spawn(async move {
                                    match admin_api::send(reqwest::Method::PATCH, &token_or_empty(), &format!("/api/admin/roles/{id}"), Some(body)).await {
                                        Ok(_) => {
                                            tone.set("ok");
                                            notice.set("Role details saved.".into());
                                            filled_for.set(String::new());
                                            reload.set(reload() + 1);
                                        }
                                        Err(message) => {
                                            tone.set("error");
                                            notice.set(message);
                                        }
                                    }
                                });
                            },
                            "Save details"
                        }
                    }
                    div { class: "admin-split-detail",
                        div { class: "admin-panel",
                            div { class: "admin-role-head",
                                h2 { class: "admin-panel-title", "Permissions" }
                                span { class: "page-sub", "{granted_count} of {permissions.len()} granted" }
                            }
                            if permissions.is_empty() {
                                p { class: "page-sub", "No permissions are stored in the database yet." }
                            }
                            div { class: "admin-perm-groups",
                                for module in modules.iter() {
                                    div { class: "admin-perm-group", key: "{module}",
                                        h3 { class: "admin-panel-subtitle", "{role_module_label(module)}" }
                                        div { class: "admin-perm-list",
                                            for p in permissions.iter().filter(|p| s(p, "module") == *module) {
                                                {
                                                    let pid = s(p, "id");
                                                    let checked = granted().contains(&pid);
                                                    let label = {
                                                        let d = s(p, "description");
                                                        if d.is_empty() { s(p, "code") } else { d }
                                                    };
                                                    rsx! {
                                                        label { class: "admin-perm-item", key: "{pid}",
                                                            input {
                                                                r#type: "checkbox",
                                                                checked,
                                                                onchange: {
                                                                    let pid = pid.clone();
                                                                    move |e: FormEvent| {
                                                                        let mut next = granted();
                                                                        if e.checked() {
                                                                            if !next.contains(&pid) { next.push(pid.clone()); }
                                                                        } else {
                                                                            next.retain(|x| x != &pid);
                                                                        }
                                                                        granted.set(next);
                                                                    }
                                                                },
                                                            }
                                                            span { class: "admin-perm-text",
                                                                span { "{label}" }
                                                                span { class: "admin-perm-code", {s(p, "code")} }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            if !permissions.is_empty() {
                                PrimaryButton {
                                    onclick: move |_| {
                                        let id = perm_id.clone();
                                        let body = json!({ "permission_ids": granted() });
                                        spawn(async move {
                                            match admin_api::send(reqwest::Method::PUT, &token_or_empty(), &format!("/api/admin/roles/{id}/permissions"), Some(body)).await {
                                                Ok(_) => {
                                                    tone.set("ok");
                                                    notice.set("Permissions saved.".into());
                                                    reload.set(reload() + 1);
                                                }
                                                Err(message) => {
                                                    tone.set("error");
                                                    notice.set(message);
                                                }
                                            }
                                        });
                                    },
                                    "Save permissions"
                                }
                            }
                        }
                        div { class: "admin-panel",
                            div { class: "admin-role-head",
                                h2 { class: "admin-panel-title", "Users allowed to use this role" }
                                span { class: "page-sub", "{users.len()} assignments" }
                            }
                            div { class: "data-table-wrap",
                                table { class: "data-table",
                                    thead {
                                        tr {
                                            th { scope: "col", "User" }
                                            th { scope: "col", "Email" }
                                            th { scope: "col", "Department" }
                                            th { scope: "col", "Branch" }
                                            th { scope: "col", "Status" }
                                            th { scope: "col", "" }
                                        }
                                    }
                                    tbody {
                                        if users.is_empty() {
                                            tr { td { colspan: "6", class: "data-table-empty", "No user has this role yet." } }
                                        }
                                        for u in users.iter() {
                                            {
                                                let assignment_id = s(u, "assignment_id");
                                                let remove_role = id.clone();
                                                let user_name = s(u, "name");
                                                rsx! {
                                                    tr { key: "{assignment_id}",
                                                        td { "{user_name}" }
                                                        td { {s(u, "email")} }
                                                        td { {s(u, "department")} }
                                                        td { {s(u, "branch")} }
                                                        td { span { class: crate::components::record_table::badge_class(&s(u, "status")), {s(u, "status")} } }
                                                        td { class: "admin-role-actions",
                                                            SecondaryButton {
                                                                onclick: move |_| {
                                                                    let role = remove_role.clone();
                                                                    let assignment = assignment_id.clone();
                                                                    spawn(async move {
                                                                        match admin_api::send(reqwest::Method::DELETE, &token_or_empty(), &format!("/api/admin/roles/{role}/users/{assignment}"), None).await {
                                                                            Ok(value) => {
                                                                                tone.set("ok");
                                                                                notice.set("User removed from this role.".into());
                                                                                detail.set(value);
                                                                            }
                                                                            Err(message) => {
                                                                                tone.set("error");
                                                                                notice.set(message);
                                                                            }
                                                                        }
                                                                    });
                                                                },
                                                                "Remove"
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            h3 { class: "admin-panel-subtitle", "Add a user to this role" }
                            div { class: "portal-form admin-role-add",
                                SelectField {
                                    label: "User".to_owned(),
                                    value: staff_id(),
                                    options: options_with_blank(&staff, "id", "name", "Choose a user"),
                                    on_input: move |v| staff_id.set(v),
                                }
                                SelectField {
                                    label: "Department".to_owned(),
                                    value: department_id(),
                                    options: options_with_blank(&departments, "id", "name", "Choose a department"),
                                    on_input: move |v| department_id.set(v),
                                }
                                SelectField {
                                    label: "Branch".to_owned(),
                                    value: branch_id(),
                                    options: options_with_blank(&branches, "id", "name", "Choose a branch"),
                                    on_input: move |v| branch_id.set(v),
                                }
                            }
                            PrimaryButton {
                                onclick: move |_| {
                                    if staff_id().is_empty() || department_id().is_empty() || branch_id().is_empty() {
                                        tone.set("error");
                                        notice.set("Choose a user, a department and a branch before adding.".into());
                                        return;
                                    }
                                    let id = add_id.clone();
                                    let body = json!({ "staff_id": staff_id(), "department_id": department_id(), "branch_id": branch_id() });
                                    spawn(async move {
                                        match admin_api::send(reqwest::Method::POST, &token_or_empty(), &format!("/api/admin/roles/{id}/users"), Some(body)).await {
                                            Ok(value) => {
                                                tone.set("ok");
                                                notice.set("User added to this role.".into());
                                                detail.set(value);
                                                staff_id.set(String::new());
                                            }
                                            Err(message) => {
                                                tone.set("error");
                                                notice.set(message);
                                            }
                                        }
                                    });
                                },
                                "Add user"
                            }
                        }
                    }
                }
            }
        }
    }
}
