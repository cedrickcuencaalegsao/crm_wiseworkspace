//! Admin page for one staff account: /admin/users/:id.
//! Loads the account from GET /api/admin/users/{id} and lets an administrator
//! update the name, email, phone, status, login lock, MFA, password, and every
//! role, department and branch assignment.

use dioxus::prelude::*;
use serde_json::{json, Value};

use super::live::{options_with_blank, token_or_empty, PageHead};
use crate::admin_api::{self, b, list, s};
use crate::components::buttons::{PrimaryButton, SecondaryButton};
use crate::components::portal_form::{CheckField, Notice, SelectField, TextField};

#[derive(Clone, PartialEq, Default)]
struct AssignmentDraft {
    role_id: String,
    department_id: String,
    branch_id: String,
}

fn last_login_text(user: &Value) -> String {
    let at = s(user, "last_login_at");
    if at.is_empty() {
        "Never signed in".to_owned()
    } else {
        format!("Last sign-in {at}")
    }
}

fn drafts_from(user: &Value) -> Vec<AssignmentDraft> {
    let mut next: Vec<AssignmentDraft> = list(user, "assignments")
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
    next
}

#[component]
pub fn AdminUserLive(id: String) -> Element {
    let nav = navigator();
    let mut user = use_signal(|| Value::Null);
    let mut lookups = use_signal(|| Value::Null);
    let mut load_error = use_signal(String::new);
    let mut loaded = use_signal(|| false);
    let mut reload = use_signal(|| 0u32);
    let mut filled_for = use_signal(String::new);

    let mut first = use_signal(String::new);
    let mut middle = use_signal(String::new);
    let mut last = use_signal(String::new);
    let mut email = use_signal(String::new);
    let mut phone = use_signal(String::new);
    let mut status = use_signal(|| "active".to_owned());
    let mut mfa = use_signal(|| false);
    let mut unlock = use_signal(|| false);
    let mut drafts = use_signal(|| vec![AssignmentDraft::default()]);
    let mut new_password = use_signal(String::new);

    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let mut saving = use_signal(|| false);

    let load_id = id.clone();
    use_effect(move || {
        let _ = reload();
        let load_id = load_id.clone();
        spawn(async move {
            let token = token_or_empty();
            match admin_api::get(&token, &format!("/api/admin/users/{load_id}")).await {
                Ok(value) => {
                    load_error.set(String::new());
                    if filled_for() != load_id || reload() > 0 {
                        first.set(s(&value, "first_name"));
                        middle.set(s(&value, "middle_name"));
                        last.set(s(&value, "last_name"));
                        email.set(s(&value, "email"));
                        phone.set(s(&value, "phone"));
                        let current = s(&value, "status");
                        status.set(if current.is_empty() { "active".to_owned() } else { current });
                        mfa.set(b(&value, "mfa_enabled"));
                        unlock.set(false);
                        drafts.set(drafts_from(&value));
                        filled_for.set(load_id.clone());
                    }
                    user.set(value);
                }
                Err(message) => load_error.set(message),
            }
            if let Ok(value) = admin_api::get(&token, "/api/admin/lookups").await {
                lookups.set(value);
            }
            loaded.set(true);
        });
    });

    let roles = list(&lookups(), "roles");
    let departments = list(&lookups(), "departments");
    let branches = list(&lookups(), "branches");
    let data = user();
    let full_name = s(&data, "name");
    let locked_until = s(&data, "locked_until");
    let save_id = id.clone();
    let password_id = id.clone();

    rsx! {
        section { class: "portal-stack admin-page admin-screen admin-user-page",
            div { class: "admin-role-back",
                Link { class: "admin-role-back-link", to: crate::routes::Route::AdminUsers { tab: None }, "‹ Back to users" }
            }
            PageHead {
                title: if full_name.is_empty() { "Edit staff account".to_owned() } else { format!("Edit {full_name}") },
                subtitle: "Update the account details, status, MFA, password, and every role, department and branch of this staff account.".to_owned(),
            }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            if !load_error().is_empty() {
                Notice { tone: "error", text: load_error() }
            } else if !loaded() {
                p { class: "page-sub", "Loading account…" }
            } else {
                div { class: "admin-split",
                    div { class: "admin-panel admin-split-side",
                        h2 { class: "admin-panel-title", "Account details" }
                        div { class: "admin-role-meta",
                            span { class: "page-sub", "Status" }
                            span { class: "badge badge-info", "{s(&data, \"status\")}" }
                            span { class: "page-sub", "Created {s(&data, \"created_at\")}" }
                            span { class: "page-sub",
                                {last_login_text(&data)}
                            }
                        }
                        div { class: "portal-form",
                            TextField { label: "First name".to_owned(), value: first(), on_input: move |v| first.set(v) }
                            TextField { label: "Middle name".to_owned(), value: middle(), on_input: move |v| middle.set(v) }
                            TextField { label: "Last name".to_owned(), value: last(), on_input: move |v| last.set(v) }
                            TextField { label: "Email".to_owned(), value: email(), input_type: "email".to_owned(), on_input: move |v| email.set(v) }
                            TextField { label: "Phone".to_owned(), value: phone(), input_type: "tel".to_owned(), on_input: move |v| phone.set(v) }
                            SelectField {
                                label: "Status".to_owned(),
                                value: status(),
                                options: vec![("active".into(), "Active".into()), ("suspended".into(), "Suspended".into()), ("invited".into(), "Invited".into())],
                                on_input: move |v| status.set(v),
                            }
                            CheckField { label: "MFA required for this account".to_owned(), checked: mfa(), on_change: move |v| mfa.set(v) }
                            if !locked_until.is_empty() {
                                p { class: "page-sub", "This account is locked until {locked_until} after failed sign-ins." }
                                CheckField { label: "Unlock this account".to_owned(), checked: unlock(), on_change: move |v| unlock.set(v) }
                            }
                        }
                        h3 { class: "card-title", "Roles, departments and branches" }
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
                            PrimaryButton {
                                onclick: move |_| {
                                    if saving() {
                                        return;
                                    }
                                    if drafts().iter().any(|d| d.role_id.is_empty() || d.department_id.is_empty() || d.branch_id.is_empty()) {
                                        tone.set("error");
                                        notice.set("Choose a role, department and branch on every row.".into());
                                        return;
                                    }
                                    let assignments: Vec<Value> = drafts()
                                        .iter()
                                        .map(|d| json!({ "role_id": d.role_id, "department_id": d.department_id, "branch_id": d.branch_id }))
                                        .collect();
                                    let body = json!({
                                        "first_name": first(),
                                        "middle_name": middle(),
                                        "last_name": last(),
                                        "email": email(),
                                        "phone": phone(),
                                        "status": status(),
                                        "assignments": assignments,
                                        "unlock": unlock(),
                                    });
                                    let want_mfa = mfa();
                                    let had_mfa = b(&user(), "mfa_enabled");
                                    let id = save_id.clone();
                                    saving.set(true);
                                    spawn(async move {
                                        let token = token_or_empty();
                                        let saved = admin_api::send(reqwest::Method::PATCH, &token, &format!("/api/admin/users/{id}"), Some(body)).await;
                                        let result = match saved {
                                            Ok(_) if want_mfa != had_mfa => {
                                                admin_api::send(reqwest::Method::PUT, &token, &format!("/api/admin/users/{id}/mfa"), Some(json!({ "enabled": want_mfa }))).await.map(|_| ())
                                            }
                                            Ok(_) => Ok(()),
                                            Err(message) => Err(message),
                                        };
                                        match result {
                                            Ok(()) => {
                                                tone.set("ok");
                                                notice.set("Account updated.".into());
                                                reload.set(reload() + 1);
                                            }
                                            Err(message) => {
                                                tone.set("error");
                                                notice.set(message);
                                            }
                                        }
                                        saving.set(false);
                                    });
                                },
                                if saving() { "Saving…" } else { "Save changes" }
                            }
                            SecondaryButton {
                                onclick: move |_| {
                                    nav.push(crate::routes::Route::AdminUsers { tab: None });
                                },
                                "Cancel"
                            }
                        }
                    }
                    div { class: "admin-panel admin-split-main",
                        h2 { class: "admin-panel-title", "Password" }
                        p { class: "page-sub", "Set a new password for this account. It must be at least 8 characters. Resetting the password also clears a login lock." }
                        div { class: "portal-form",
                            TextField { label: "New password".to_owned(), value: new_password(), input_type: "password".to_owned(), on_input: move |v| new_password.set(v) }
                            SecondaryButton {
                                onclick: move |_| {
                                    let id = password_id.clone();
                                    let body = json!({ "password": new_password() });
                                    spawn(async move {
                                        let token = token_or_empty();
                                        match admin_api::send(reqwest::Method::POST, &token, &format!("/api/admin/users/{id}/password"), Some(body)).await {
                                            Ok(_) => {
                                                tone.set("ok");
                                                notice.set("Password reset.".into());
                                                new_password.set(String::new());
                                                reload.set(reload() + 1);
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
            }
        }
    }
}
