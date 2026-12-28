use dioxus::prelude::*;

use crate::access::use_access;
use crate::components::buttons::{PrimaryButton, SecondaryButton};
use crate::components::icons::{self, Icon};
use crate::components::lead_board::LeadBoard;
use crate::components::page_toolbar::PageToolbar;
use crate::components::partner_field::PartnerField;
use crate::components::portal_form::{AreaField, CheckField, Notice, SelectField, TextField};
use crate::components::record_table::{Cell, LeadActionBar, RecordTable, TableRow};
use crate::routes::Route;
use crate::state::{use_audit_view, use_workspace, Lead, SCHEDULES};

fn schedules() -> Vec<(String, String)> {
    let mut rows = vec![("".to_owned(), "No schedule".to_owned())];
    rows.extend(SCHEDULES.iter().map(|s| (s.to_string(), s.to_string())));
    rows
}

const LEAD_HEADERS: &[&str] = &[
    "Name", "Email", "Phone", "Source", "Interest", "Officer", "Schedule", "Stage", "FSW",
];

#[component]
pub fn MarketingLeads() -> Element {
    let nav = navigator();
    let auth = crate::hooks::use_auth::use_auth();
    let counts = crate::leads_api::use_new_lead_refresh();
    let mut board = use_signal(crate::leads_api::KanbanPage::default);
    let mut board_loading = use_signal(|| true);
    let mut reload = use_signal(|| 0u32);
    let mut saving = use_signal(|| false);
    let mut open = use_signal(|| false);
    let mut first = use_signal(String::new);
    let mut last = use_signal(String::new);
    let mut email = use_signal(String::new);
    let mut phone = use_signal(String::new);
    let mut source = use_signal(|| "Website".to_owned());
    let mut interest = use_signal(|| "Student Visa".to_owned());
    let mut schedule_on = use_signal(crate::leads_api::manila_today);
    let mut starts_at = use_signal(|| "09:00".to_owned());
    let mut fsw = use_signal(|| false);
    let mut upload_open = use_signal(|| false);
    let mut upload_name = use_signal(String::new);
    let mut upload_bytes = use_signal(Vec::<u8>::new);
    let mut importing = use_signal(|| false);
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let mut force = use_signal(|| false);
    let mut partner_id = use_signal(String::new);
    let mut partner_label = use_signal(String::new);

    use_effect(move || {
        let _tick = reload();
        let _live = counts.generation();
        let Some(token) = auth.session().map(|session| session.access_token) else {
            board_loading.set(false);
            return;
        };
        spawn(async move {
            match crate::leads_api::fetch_kanban(&token, &crate::leads_api::KanbanFilter::default())
                .await
            {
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
    let access = use_access();
    let can_add = access.marketing;
    let headers: Vec<String> = LEAD_HEADERS.iter().map(|h| h.to_string()).collect();
    let export_rows: Vec<Vec<String>> = loaded
        .iter()
        .map(|lead| {
            vec![
                lead.name(),
                lead.email.clone(),
                lead.phone.clone(),
                lead.source.clone(),
                String::new(),
                if lead.assignee_name.is_empty() {
                    "Unassigned".to_owned()
                } else {
                    lead.assignee_name.clone()
                },
                String::new(),
                lead.stage.clone(),
                if lead.is_fsw {
                    "FSW".to_owned()
                } else {
                    "—".to_owned()
                },
            ]
        })
        .collect();
    let sources = crate::leads_api::source_options();
    let interests: Vec<(String, String)> = [
        "Student Visa",
        "Tourist Visa",
        "Work Permit",
        "Study Program",
        "Permanent Residence",
    ]
    .into_iter()
    .map(|s| (s.to_owned(), s.to_owned()))
    .collect();

    rsx! {
        section { class: "portal-stack lead-page mkt-page",
            PageToolbar {
                title: "Leads".to_owned(),
                subtitle: "Add, update, assign, and import leads. Tables show 50 rows at a time.".to_owned(),
                export_name: "marketing-leads".to_owned(),
                export_headers: headers.clone(),
                export_rows: export_rows.clone(),
                show_exports: false,
            }
            if !open() && !upload_open() && !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            LeadBoard {
                leads: loaded.clone(),
                totals: page.totals.clone(),
                loading: board_loading(),
                add_label: "New lead".to_owned(),
                on_add: can_add
                    .then(|| {
                        EventHandler::new(move |_| {
                            notice.set(String::new());
                            force.set(false);
                            open.set(true);
                        })
                    }),
                on_open: move |id: String| {
                    nav.push(Route::MarketingLead { id });
                },
                on_error: move |message: String| {
                    tone.set("error");
                    notice.set(message);
                },
            }
            if can_add {
                LeadActionBar {
                    title: "Leads".to_owned(),
                    export_name: "marketing-leads".to_owned(),
                    export_headers: headers,
                    export_rows,
                    show_exports: access.admin,
                    on_add: move |_| {
                        notice.set(String::new());
                        force.set(false);
                        upload_open.set(false);
                        open.set(true);
                    },
                    on_upload: move |_| {
                        notice.set(String::new());
                        open.set(false);
                        upload_open.set(true);
                    },
                }
            }
            if can_add && open() {
                div {
                    class: "lead-modal-scrim",
                    onclick: move |_| {
                        open.set(false);
                        force.set(false);
                        if tone() != "ok" {
                            notice.set(String::new());
                        }
                    },
                    onkeydown: move |event: KeyboardEvent| {
                        if event.key() == Key::Escape {
                            event.prevent_default();
                            open.set(false);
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
                                on_input: move |v| first.set(v),
                            }
                            TextField {
                                label: "Last name".to_owned(),
                                value: last(),
                                on_input: move |v| last.set(v),
                            }
                            TextField {
                                label: "Email".to_owned(),
                                value: email(),
                                input_type: "email".to_owned(),
                                placeholder: "name@company.com".to_owned(),
                                on_input: move |v| {
                                    force.set(false);
                                    email.set(v);
                                },
                            }
                            TextField {
                                label: "Phone".to_owned(),
                                value: phone(),
                                on_input: move |v| {
                                    force.set(false);
                                    phone.set(v);
                                },
                            }
                            SelectField {
                                label: "Source".to_owned(),
                                value: source(),
                                options: sources.clone(),
                                on_input: move |v| source.set(v),
                            }
                            SelectField {
                                label: "Interest".to_owned(),
                                value: interest(),
                                options: interests.clone(),
                                on_input: move |v| interest.set(v),
                            }
                            PartnerField {
                                partner_id: partner_id(),
                                partner_label: partner_label(),
                                on_select: move |(id, label)| {
                                    partner_id.set(id);
                                    partner_label.set(label);
                                },
                            }
                            TextField {
                                label: "Date".to_owned(),
                                value: schedule_on(),
                                input_type: "date".to_owned(),
                                on_input: move |v| schedule_on.set(v),
                            }
                            TextField {
                                label: "Start".to_owned(),
                                value: starts_at(),
                                input_type: "time".to_owned(),
                                on_input: move |v| starts_at.set(v),
                            }
                            CheckField {
                                label: "FSW lead".to_owned(),
                                checked: fsw(),
                                on_change: move |v| fsw.set(v),
                            }
                        }
                        div { class: "portal-inline lead-modal-actions",
                            PrimaryButton {
                                disabled: saving(),
                                onclick: move |_| {
                                    if saving() {
                                        return;
                                    }
                                    let email_now = email().trim().to_ascii_lowercase();
                                    let phone_now = phone().trim().to_owned();
                                    let dupes: Vec<String> = board()
                                        .leads
                                        .iter()
                                        .filter(|lead| {
                                            (!email_now.is_empty() && lead.email.to_ascii_lowercase() == email_now)
                                                || (!phone_now.is_empty() && lead.phone == phone_now)
                                        })
                                        .map(|lead| lead.lead_no.clone())
                                        .collect();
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
                                    if first().trim().is_empty() || last().trim().is_empty()
                                        || email().trim().is_empty()
                                    {
                                        tone.set("error");
                                        notice.set("First name, last name, and email are required.".to_owned());
                                        return;
                                    }
                                    let Some(token) = auth.session().map(|session| session.access_token) else {
                                        tone.set("error");
                                        notice.set("Sign in to continue.".to_owned());
                                        return;
                                    };
                                    let body = with_partner(
                                        serde_json::json!(
                                            { "first_name" : first().trim(), "last_name" : last().trim(), "email" :
                                            email().trim(), "phone" : phone().trim(), "source" : source(), "interest"
                                            : interest(), "is_fsw" : fsw(), "schedule_on" : schedule_on(),
                                            "starts_at" : starts_at(), "confirm_duplicate" : force(), }
                                        ),
                                        &partner_id(),
                                    );
                                    saving.set(true);
                                    spawn(async move {
                                        match crate::leads_api::create_lead(&token, body).await {
                                            Ok(saved) => {
                                                open.set(false);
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
                                                partner_id.set(String::new());
                                                partner_label.set(String::new());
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
                                    open.set(false);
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
            if can_add && upload_open() {
                div {
                    class: "lead-modal-scrim",
                    onclick: move |_| {
                        if importing() {
                            return;
                        }
                        upload_open.set(false);
                        if tone() != "ok" {
                            notice.set(String::new());
                        }
                    },
                    onkeydown: move |event: KeyboardEvent| {
                        if event.key() == Key::Escape {
                            event.prevent_default();
                            if importing() {
                                return;
                            }
                            upload_open.set(false);
                            if tone() != "ok" {
                                notice.set(String::new());
                            }
                        }
                    },
                    div {
                        class: "lead-modal",
                        role: "dialog",
                        aria_modal: "true",
                        aria_labelledby: "lead-upload-title",
                        tabindex: "-1",
                        autofocus: true,
                        onclick: move |event: MouseEvent| event.stop_propagation(),
                        div { class: "lead-modal-head",
                            h2 { id: "lead-upload-title", "Upload leads" }
                        }
                        p { class: "card-desc",
                            "CSV or Excel columns: first, last, email, phone, source, interest. A header row is fine. Each saved row becomes a card in New."
                        }
                        if !notice().is_empty() {
                            Notice { tone: tone(), text: notice() }
                        }
                        div { class: "portal-form",
                            label { class: "portal-field portal-span-2",
                                span { "File" }
                                input {
                                    r#type: "file",
                                    accept: ".csv,.xlsx,text/csv,application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
                                    disabled: importing(),
                                    onchange: move |event: FormEvent| {
                                        let Some(file) = event.files().into_iter().next() else {
                                            return;
                                        };
                                        spawn(async move {
                                            let name = file.name();
                                            let Ok(bytes) = file.read_bytes().await else {
                                                tone.set("error");
                                                notice.set("That file could not be read.".to_owned());
                                                return;
                                            };
                                            upload_name.set(name);
                                            upload_bytes.set(bytes.to_vec());
                                            if tone() != "ok" {
                                                notice.set(String::new());
                                            }
                                        });
                                    },
                                }
                            }
                        }
                        if !upload_name().is_empty() {
                            p { class: "card-desc", "{upload_name()}" }
                        }
                        div { class: "portal-inline lead-modal-actions",
                            PrimaryButton {
                                disabled: importing(),
                                onclick: move |_| {
                                    if importing() {
                                        return;
                                    }
                                    let name = upload_name();
                                    let bytes = upload_bytes();
                                    if name.is_empty() || bytes.is_empty() {
                                        tone.set("error");
                                        notice.set("Choose a CSV or Excel file.".to_owned());
                                        return;
                                    }
                                    let rows = match spreadsheet_rows(&name, &bytes) {
                                        Ok(rows) => rows,
                                        Err(message) => {
                                            tone.set("error");
                                            notice.set(message);
                                            return;
                                        }
                                    };
                                    let known: std::collections::HashSet<String> = board()
                                        .leads
                                        .iter()
                                        .map(|lead| lead.email.trim().to_ascii_lowercase())
                                        .filter(|email| !email.is_empty())
                                        .collect();
                                    let (leads, skipped_now) = imported_leads(rows, &known);
                                    if leads.is_empty() && skipped_now == 0 {
                                        tone.set("error");
                                        notice.set("No leads were found in that file.".to_owned());
                                        return;
                                    }
                                    let Some(token) = auth.session().map(|session| session.access_token) else {
                                        tone.set("error");
                                        notice.set("Sign in to continue.".to_owned());
                                        return;
                                    };
                                    importing.set(true);
                                    spawn(async move {
                                        let mut added = 0usize;
                                        let mut skipped = skipped_now;
                                        let mut failed = None::<String>;
                                        for lead in leads {
                                            let body = serde_json::json!(
                                                { "first_name" : lead.first, "last_name" : lead.last, "email" : lead
                                                .email, "phone" : lead.phone, "source" : lead.source, "interest" :
                                                lead.interest, "is_fsw" : false, "confirm_duplicate" : false, }
                                            );
                                            match crate::leads_api::create_lead(&token, body).await {
                                                Ok(_) => added += 1,
                                                Err(error) if error.status == 409 => skipped += 1,
                                                Err(error) => {
                                                    failed = Some(error.message);
                                                    break;
                                                }
                                            }
                                        }
                                        if let Some(message) = failed {
                                            tone.set("error");
                                            notice.set(format!("{message} Saved {added}. Skipped {skipped}."));
                                        } else {
                                            upload_open.set(false);
                                            upload_name.set(String::new());
                                            upload_bytes.set(Vec::new());
                                            tone.set("ok");
                                            notice.set(format!("Imported {added} leads. Skipped {skipped}."));
                                            if added > 0 {
                                                reload.with_mut(|tick| *tick += 1);
                                                counts.bump();
                                            }
                                        }
                                        importing.set(false);
                                    });
                                },
                                "Import"
                            }
                            SecondaryButton {
                                disabled: importing(),
                                onclick: move |_| {
                                    if importing() {
                                        return;
                                    }
                                    upload_open.set(false);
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

fn headers_owned() -> Vec<String> {
    LEAD_HEADERS.iter().map(|h| h.to_string()).collect()
}

struct ImportedLead {
    first: String,
    last: String,
    email: String,
    phone: String,
    source: String,
    interest: String,
}

fn spreadsheet_rows(name: &str, bytes: &[u8]) -> Result<Vec<Vec<String>>, String> {
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".csv") {
        let text = String::from_utf8(bytes.to_vec())
            .map_err(|_| "The CSV file must be UTF-8 text.".to_owned())?;
        return Ok(csv_rows(&text));
    }
    if lower.ends_with(".xlsx") {
        return xlsx_rows(bytes);
    }
    Err("Choose a .csv or .xlsx file.".to_owned())
}

fn csv_rows(text: &str) -> Vec<Vec<String>> {
    text.lines()
        .map(|line| line.trim_end_matches('\r'))
        .filter(|line| !line.trim().is_empty())
        .map(split_csv_line)
        .collect()
}

fn split_csv_line(line: &str) -> Vec<String> {
    let mut cells = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '"' if quoted && chars.peek() == Some(&'"') => {
                cell.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            ',' if !quoted => {
                cells.push(cell.trim().to_owned());
                cell.clear();
            }
            _ => cell.push(ch),
        }
    }
    cells.push(cell.trim().to_owned());
    cells
}

fn xlsx_rows(bytes: &[u8]) -> Result<Vec<Vec<String>>, String> {
    use calamine::{open_workbook_from_rs, Reader, Xlsx};

    let mut workbook: Xlsx<_> = open_workbook_from_rs(std::io::Cursor::new(bytes.to_vec()))
        .map_err(|_| "That spreadsheet could not be read.".to_owned())?;
    let name = workbook
        .sheet_names()
        .first()
        .cloned()
        .ok_or_else(|| "The spreadsheet has no sheets.".to_owned())?;
    let range = workbook
        .worksheet_range(&name)
        .map_err(|_| "That spreadsheet could not be read.".to_owned())?;
    Ok(range
        .rows()
        .map(|row| row.iter().map(excel_cell).collect())
        .filter(|row: &Vec<String>| row.iter().any(|cell| !cell.is_empty()))
        .collect())
}

fn excel_cell(cell: &calamine::Data) -> String {
    match cell {
        calamine::Data::Float(value) if value.fract() == 0.0 => format!("{value:.0}"),
        calamine::Data::Int(value) => value.to_string(),
        calamine::Data::Empty => String::new(),
        other => other.to_string(),
    }
}

fn imported_leads(
    mut rows: Vec<Vec<String>>,
    known: &std::collections::HashSet<String>,
) -> (Vec<ImportedLead>, usize) {
    if rows.first().is_some_and(|row| {
        row.iter()
            .any(|cell| cell.to_ascii_lowercase().contains("email"))
    }) {
        rows.remove(0);
    }
    let mut seen = std::collections::HashSet::new();
    let mut leads = Vec::new();
    let mut skipped = 0usize;
    for row in rows {
        let cell = |index: usize| {
            row.get(index)
                .map(|value| value.trim().to_owned())
                .unwrap_or_default()
        };
        let first = cell(0);
        let last = cell(1);
        let email = cell(2);
        let phone = cell(3);
        let source = cell(4);
        let interest = cell(5);
        let key = email.to_ascii_lowercase();
        if first.is_empty()
            || last.is_empty()
            || email.is_empty()
            || known.contains(&key)
            || !seen.insert(key)
        {
            skipped += 1;
            continue;
        }
        leads.push(ImportedLead {
            first,
            last,
            email,
            phone,
            source: if source.is_empty() {
                "Import".to_owned()
            } else {
                source
            },
            interest: if interest.is_empty() {
                "Student Visa".to_owned()
            } else {
                interest
            },
        });
    }
    (leads, skipped)
}

#[component]
pub fn MarketingLead(id: String) -> Element {
    let store = use_workspace();
    let nav = navigator();
    let auth = crate::hooks::use_auth::use_auth();
    let counts = crate::leads_api::use_new_lead_refresh();
    let mut ready = use_signal(|| false);
    let mut missing = use_signal(|| false);
    let mut saving = use_signal(|| false);
    let mut first = use_signal(String::new);
    let mut last = use_signal(String::new);
    let mut email = use_signal(String::new);
    let mut phone = use_signal(String::new);
    let mut source = use_signal(String::new);
    let mut interest = use_signal(String::new);
    let mut stage = use_signal(String::new);
    let mut officer = use_signal(String::new);
    let mut assignee_name = use_signal(String::new);
    let mut captured_by = use_signal(String::new);
    let mut partner_name = use_signal(String::new);
    let mut partner_kind = use_signal(String::new);
    let mut officer_rows = use_signal(Vec::<(String, String)>::new);
    let mut schedule = use_signal(String::new);
    let mut fsw = use_signal(|| false);
    let mut comments = use_signal(Vec::<crate::leads_api::LeadComment>::new);
    let mut assignments = use_signal(Vec::<crate::leads_api::LeadAssignment>::new);
    let mut comment = use_signal(String::new);
    let mut reason = use_signal(String::new);
    let mut next_officer = use_signal(String::new);
    let mut notice = use_signal(String::new);
    let mut confirm_delete = use_signal(|| false);
    let mut tone = use_signal(|| "ok");
    let mut force = use_signal(|| false);
    let record_id = use_signal(|| id.clone());

    use_effect(use_reactive!(|id| {
        let ws = store.peek_clone();
        if let Some(lead) = ws.leads.iter().find(|lead| lead.id == id) {
            interest.set(lead.interest.clone());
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
                    first.set(row.first_name);
                    last.set(row.last_name);
                    email.set(row.email);
                    phone.set(row.phone);
                    source.set(row.source);
                    interest.set(row.interest);
                    stage.set(row.stage);
                    comments.set(row.comments);
                    assignments.set(row.assignments);
                    let assigned = row.assigned_to.unwrap_or_default();
                    officer.set(assigned.clone());
                    next_officer.set(assigned);
                    assignee_name.set(row.assignee_name);
                    captured_by.set(row.created_by_name);
                    partner_name.set(row.partner_name);
                    partner_kind.set(row.partner_kind);
                    fsw.set(row.is_fsw);
                    ready.set(true);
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
    if !ready() {
        if missing() {
            return rsx! {
                section { class: "portal-stack",
                    h1 { class: "page-title", "Lead not found" }
                    button {
                        class: "card-link",
                        r#type: "button",
                        onclick: move |_| {
                            nav.push(Route::MarketingLeads {});
                        },
                        "Back to leads"
                    }
                }
            };
        }
        return rsx! {
            p { class: "page-sub", "Loading lead." }
        };
    }
    let lead = ws
        .leads
        .iter()
        .find(|lead| lead.id == id)
        .cloned()
        .unwrap_or_else(|| Lead {
            id: id.clone(),
            first_name: first(),
            last_name: last(),
            email: email(),
            phone: phone(),
            source: source(),
            interest: interest(),
            stage: stage(),
            fsw: fsw(),
            form_id: None,
            assigned_to: officer(),
            schedule: schedule(),
            score: 0,
            client_id: None,
            comments: Vec::new(),
            history: Vec::new(),
            engagements: Vec::new(),
            created_on: String::new(),
        });
    let officers = crate::leads_api::with_current_assignee(
        crate::leads_api::officer_choices(officer_rows()),
        &officer(),
        &assignee_name(),
    );
    let stages: Vec<(String, String)> = crate::state::LEAD_STAGES
        .iter()
        .filter(|s| **s != "Converted" || stage().eq_ignore_ascii_case("converted"))
        .map(|s| (s.to_string(), s.to_string()))
        .collect();
    let sources = crate::leads_api::source_options();
    let access = use_access();
    let locked = stage().eq_ignore_ascii_case("converted") && !access.manages_leads();
    let captured_label = if captured_by().trim().is_empty() {
        "—".to_owned()
    } else {
        captured_by()
    };
    let assigned_label = if assignee_name().trim().is_empty() {
        "Unassigned".to_owned()
    } else {
        assignee_name()
    };

    rsx! {
        section { class: "portal-stack lead-detail mkt-page",
            header { class: "lead-detail-head mkt-detail-hero",
                div { class: "lead-detail-id",
                    button {
                        class: "mkt-back-btn",
                        r#type: "button",
                        onclick: move |_: MouseEvent| {
                            nav.push(Route::MarketingLeads {});
                        },
                        Icon { svg: icons::CHEVRON_LEFT, size: 16 }
                        span { "Back to Leads" }
                    }
                    h1 { class: "page-title", "{lead.name()}" }
                    div { class: "lead-card-chips",
                        span { class: "lead-chip", "{stage()}" }
                        if !source().is_empty() {
                            span { class: "lead-chip", "{source()}" }
                        }
                        if fsw() {
                            span { class: "lead-chip", "FSW" }
                        }
                    }
                    p { class: "lead-card-meta", "Captured by: {captured_label}" }
                    p { class: "lead-card-meta", "Assigned to: {assigned_label}" }
                    if !partner_name().trim().is_empty() {
                        p { class: "lead-card-meta",
                            "Partner: {partner_name()} ({partner_kind_label(&partner_kind())})"
                        }
                    }
                }
                if confirm_delete() {
                    span { class: "page-sub", role: "alert", "Delete this lead? This cannot be undone." }
                    SecondaryButton {
                        disabled: saving(),
                        onclick: move |_: MouseEvent| confirm_delete.set(false),
                        "Keep lead"
                    }
                    SecondaryButton {
                        disabled: saving() || locked,
                        onclick: move |_: MouseEvent| {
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
                                        nav.push(Route::MarketingLeads {});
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
                } else {
                    SecondaryButton {
                        disabled: saving() || locked,
                        onclick: move |_: MouseEvent| confirm_delete.set(true),
                        "Delete lead"
                    }
                }

            }
            if locked {
                p { class: "page-sub", "This converted lead is read-only." }
            }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            div { class: "card",
                h3 { class: "card-title", "Details" }
                fieldset { class: "portal-form", disabled: locked,
                    TextField {
                        label: "First name".to_owned(),
                        value: first(),
                        on_input: move |v| first.set(v),
                    }
                    TextField {
                        label: "Last name".to_owned(),
                        value: last(),
                        on_input: move |v| last.set(v),
                    }
                    TextField {
                        label: "Email".to_owned(),
                        value: email(),
                        on_input: move |v| {
                            force.set(false);
                            email.set(v);
                        },
                    }
                    TextField {
                        label: "Phone".to_owned(),
                        value: phone(),
                        on_input: move |v| {
                            force.set(false);
                            phone.set(v);
                        },
                    }
                    SelectField {
                        label: "Source".to_owned(),
                        value: source(),
                        options: sources,
                        on_input: move |v| source.set(v),
                    }
                    TextField {
                        label: "Interest".to_owned(),
                        value: interest(),
                        on_input: move |v| interest.set(v),
                    }
                    SelectField {
                        label: "Stage".to_owned(),
                        value: stage(),
                        options: stages,
                        on_input: move |v| stage.set(v),
                    }
                    SelectField {
                        label: "Case officer schedule".to_owned(),
                        value: schedule(),
                        options: schedules(),
                        on_input: move |v| schedule.set(v),
                    }
                    CheckField {
                        label: "FSW lead".to_owned(),
                        checked: fsw(),
                        on_change: move |v| fsw.set(v),
                    }
                }
                PrimaryButton {
                    disabled: saving() || locked,
                    onclick: move |_| {
                        if saving() || locked {
                            return;
                        }
                        if first().trim().is_empty() || last().trim().is_empty()
                            || email().trim().is_empty()
                        {
                            tone.set("error");
                            notice.set("First name, last name, and email are required.".to_owned());
                            return;
                        }
                        let Some(token) = auth.session().map(|session| session.access_token) else {
                            tone.set("error");
                            notice.set("Sign in to continue.".to_owned());
                            return;
                        };
                        let id = record_id();
                        let slot = schedule();
                        let body = serde_json::json!(
                            { "first_name" : first().trim(), "last_name" : last().trim(), "email" :
                            email().trim(), "phone" : phone().trim(), "source" : source(), "interest" :
                            interest().trim(), "stage" : stage(), "is_fsw" : fsw(), "confirm_duplicate" :
                            force(), }
                        );
                        saving.set(true);
                        spawn(async move {
                            match crate::leads_api::patch_lead(&token, &id, body).await {
                                Ok(saved) => {
                                    let saved = if slot.trim().is_empty() {
                                        saved
                                    } else {
                                        match crate::leads_api::schedule_lead(&token, &id, slot.trim())
                                            .await
                                        {
                                            Ok(saved) => saved,
                                            Err(error) => {
                                                tone.set("error");
                                                notice.set(error.message);
                                                saving.set(false);
                                                return;
                                            }
                                        }
                                    };
                                    comments.set(saved.comments);
                                    assignments.set(saved.assignments);
                                    interest.set(saved.interest);
                                    counts.bump();
                                    force.set(false);
                                    tone.set("ok");
                                    notice.set("Lead updated.".to_owned());
                                }
                                Err(error) => {
                                    tone.set("error");
                                    notice.set(error.message);
                                }
                            }
                            saving.set(false);
                        });
                    },
                    "Save"
                }
            }
            div { class: "lead-detail-split",
                div { class: "card",
                    h3 { class: "card-title", "Assign" }
                    fieldset { class: "portal-form", disabled: locked,
                        SelectField {
                            label: "Assignee".to_owned(),
                            value: officer(),
                            options: officers.clone(),
                            on_input: move |v| officer.set(v),
                        }
                    }
                    SecondaryButton {
                        disabled: saving() || locked,
                        onclick: move |_| {
                            if saving() || locked {
                                return;
                            }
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
                            let id = record_id();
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
                                    Ok(_) => {
                                        tone.set("ok");
                                        notice.set("Assignment saved.".to_owned());
                                    }
                                    Err(error) => {
                                        tone.set("error");
                                        notice.set(error.message);
                                    }
                                }
                                saving.set(false);
                            });
                        },
                        "Save assignment"
                    }
                }
                div { class: "card",
                    h3 { class: "card-title", "Reassign" }
                    fieldset { class: "portal-form", disabled: locked,
                        SelectField {
                            label: "New officer".to_owned(),
                            value: next_officer(),
                            options: officers,
                            on_input: move |v| next_officer.set(v),
                        }
                        TextField {
                            label: "Reason".to_owned(),
                            value: reason(),
                            on_input: move |v| reason.set(v),
                        }
                    }
                    SecondaryButton {
                        disabled: locked,
                        onclick: move |_| {
                            if locked {
                                return;
                            }
                            if reason().trim().is_empty() {
                                tone.set("error");
                                notice.set("Add a reason for the reassignment.".to_owned());
                                return;
                            }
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
                            let why = reason().trim().to_owned();
                            saving.set(true);
                            spawn(async move {
                                match crate::leads_api::reassign_lead(&token, &id, &chosen, &why).await {
                                    Ok(saved) => {
                                        let assigned = saved.assigned_to.clone().unwrap_or_default();
                                        officer.set(assigned.clone());
                                        next_officer.set(assigned);
                                        assignee_name.set(saved.assignee_name);
                                        assignments.set(saved.assignments);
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
            div { class: "card",
                h3 { class: "card-title", "Comments" }
                if !assignments().is_empty() {
                    ul { class: "lead-detail-list",
                        for item in assignments().iter() {
                            li { key: "{item.assigned_at}-{item.to_name}",
                                "{item.assigned_at}: {item.from_name} → {item.to_name}. {item.reason}"
                            }
                        }
                    }
                }
                ul { class: "lead-detail-list",
                    for note in comments().iter() {
                        li { key: "{note.created_at}-{note.author}",
                            "{note.created_at} · {note.author}: {note.body}"
                        }
                    }
                }
                fieldset { class: "portal-form", disabled: locked,
                    AreaField {
                        label: "New comment".to_owned(),
                        value: comment(),
                        on_input: move |v| comment.set(v),
                    }
                }
                SecondaryButton {
                    disabled: locked,
                    onclick: move |_| {
                        if locked || comment().trim().is_empty() {
                            return;
                        }
                        let Some(token) = auth.session().map(|session| session.access_token) else {
                            tone.set("error");
                            notice.set("Sign in to continue.".to_owned());
                            return;
                        };
                        let id = record_id();
                        let note = comment().trim().to_owned();
                        saving.set(true);
                        spawn(async move {
                            match crate::leads_api::comment_lead(&token, &id, &note).await {
                                Ok(saved) => {
                                    comments.set(saved.comments);
                                    comment.set(String::new());
                                    tone.set("ok");
                                    notice.set("Comment saved.".to_owned());
                                }
                                Err(error) => {
                                    tone.set("error");
                                    notice.set(error.message);
                                }
                            }
                            saving.set(false);
                        });
                    },
                    "Add comment"
                }
            }
        }
    }
}

/// True when the value is a real YYYY-MM-DD calendar day.
fn valid_event_day(value: &str) -> bool {
    let value = value.trim();
    let parts: Vec<&str> = value.split('-').collect();
    if parts.len() != 3 || parts[0].len() != 4 || parts[1].len() != 2 || parts[2].len() != 2 {
        return false;
    }
    let (Ok(y), Ok(m), Ok(d)) = (
        parts[0].parse::<i32>(),
        parts[1].parse::<u32>(),
        parts[2].parse::<u32>(),
    ) else {
        return false;
    };
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let max = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    d >= 1 && d <= max
}

#[component]
pub fn MarketingEvents() -> Element {
    let nav = navigator();
    let auth = crate::hooks::use_auth::use_auth();
    let can_export = use_access().admin;
    let mut events = use_signal(Vec::<crate::leads_api::MarketingEventRow>::new);
    let mut reload = use_signal(|| 0u32);
    let mut saving = use_signal(|| false);
    let mut name = use_signal(String::new);
    let mut when = use_signal(crate::leads_api::manila_today);
    let mut place = use_signal(|| "Manila".to_owned());
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let mut composer_open = use_signal(|| false);
    let mut form_notice = use_signal(String::new);
    // Bumped after a save so the shared calendar reopens on the new event's date.
    let mut anchor = use_signal(String::new);
    let mut anchor_tick = use_signal(|| 0u32);

    use_effect(move || {
        let _tick = reload();
        let Some(token) = auth.session().map(|session| session.access_token) else {
            return;
        };
        spawn(async move {
            match crate::leads_api::fetch_marketing_events(&token).await {
                Ok(rows) => events.set(rows),
                Err(error) => {
                    tone.set("error");
                    notice.set(error.message);
                }
            }
        });
    });

    let loaded = events();
    let export_rows: Vec<Vec<String>> = loaded
        .iter()
        .map(|event| {
            vec![
                event.name.clone(),
                event.starts_on.clone(),
                event.venue.clone(),
                event.registrations.to_string(),
            ]
        })
        .collect();

    let event_count = loaded.len();
    let total_registrations: i64 = loaded.iter().map(|event| event.registrations).sum();
    let venue_count = {
        let mut venues: Vec<&str> = loaded
            .iter()
            .map(|event| event.venue.trim())
            .filter(|v| !v.is_empty())
            .collect();
        venues.sort_unstable();
        venues.dedup();
        venues.len()
    };

    // Marketing events are all-day dates; show them in the 9:00 AM slot the backend stores.
    let cal_events: Vec<crate::components::calendar::CalEvent> = loaded
        .iter()
        .map(|event| {
            let venue = event.venue.trim();
            let registered = if event.registrations == 1 {
                "1 registered".to_owned()
            } else {
                format!("{} registered", event.registrations)
            };
            let detail = if venue.is_empty() {
                registered
            } else {
                format!("{venue} · {registered}")
            };
            crate::components::calendar::CalEvent {
                id: event.id.clone(),
                title: event.name.clone(),
                date: event.starts_on.trim().chars().take(10).collect(),
                start: "09:00".to_owned(),
                end: "10:00".to_owned(),
                detail,
                officer: String::new(),
                tone: "blue".to_owned(),
                // Carries the marketing event id so a click opens the event page.
                lead_id: event.id.clone(),
                locked: false,
            }
        })
        .collect();

    let calendar_key = format!("mkt-events-{}", anchor_tick());
    let initial_date = if anchor().is_empty() {
        crate::leads_api::manila_today()
    } else {
        anchor()
    };

    rsx! {
        section { class: "portal-stack mkt-page mkt-events-page",
            PageToolbar {
                title: "Events".to_owned(),
                subtitle: "Marketing events and the leads registered for them.".to_owned(),
                export_name: "marketing-events".to_owned(),
                export_headers: vec!["Name".into(), "When".into(), "Place".into(), "Registrations".into()],
                export_rows,
                show_exports: can_export,
            }
            div { class: "mkt-kpi-strip", "aria-label": "Event summary",
                div { class: "mkt-kpi-card",
                    span { class: "mkt-kpi-icon", "aria-hidden": "true", Icon { svg: icons::CALENDAR, size: 18 } }
                    div { class: "mkt-kpi-body",
                        span { class: "mkt-kpi-label", "Total Events" }
                        strong { class: "mkt-kpi-value mkt-tabular", "{event_count}" }
                    }
                }
                div { class: "mkt-kpi-card",
                    span { class: "mkt-kpi-icon", "aria-hidden": "true", Icon { svg: icons::USERS, size: 18 } }
                    div { class: "mkt-kpi-body",
                        span { class: "mkt-kpi-label", "Registrations" }
                        strong { class: "mkt-kpi-value mkt-tabular", "{total_registrations}" }
                    }
                }
                div { class: "mkt-kpi-card",
                    span { class: "mkt-kpi-icon", "aria-hidden": "true", Icon { svg: icons::MAP_PIN, size: 18 } }
                    div { class: "mkt-kpi-body",
                        span { class: "mkt-kpi-label", "Venues" }
                        strong { class: "mkt-kpi-value mkt-tabular", "{venue_count}" }
                    }
                }
            }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            div { class: "mkt-events-actions",
                p { class: "mkt-card-sub", "Click an event to register leads and see attendees. Use + or New Event to schedule one; in Day or Week view, click an empty hour to add an event on that day." }
                button {
                    class: "mkt-action-btn is-primary",
                    r#type: "button",
                    onclick: move |_| {
                        name.set(String::new());
                        when.set(crate::leads_api::manila_today());
                        place.set("Manila".to_owned());
                        form_notice.set(String::new());
                        composer_open.set(true);
                    },
                    Icon { svg: icons::PLUS, size: 16 }
                    span { "New Event" }
                }
            }
            div { class: "mkt-events-calendar",
                crate::components::calendar::CalendarView {
                    key: "{calendar_key}",
                    events: cal_events,
                    composer_open,
                    roster: Vec::new(),
                    notices: Vec::new(),
                    officers: Vec::new(),
                    initial_mode: "month".to_owned(),
                    initial_date,
                    on_mark_absent: move |_: (String, String)| {},
                    on_clear_absent: move |_: (String, String)| {},
                    on_focus: move |_: String| {},
                    on_open_lead: move |id: String| {
                        if !id.is_empty() {
                            nav.push(Route::MarketingEvent { id });
                        }
                    },
                    on_open: move |slot: Option<(String, String)>| {
                        form_notice.set(String::new());
                        name.set(String::new());
                        place.set("Manila".to_owned());
                        match slot {
                            Some((date, _start)) => when.set(date),
                            None => when.set(crate::leads_api::manila_today()),
                        }
                    },
                    div { class: "cal-form",
                        if !form_notice().is_empty() {
                            Notice { tone: "error", text: form_notice() }
                        }
                        p { class: "mkt-card-sub", "Schedule an event so staff can register leads directly into the funnel." }
                        div { class: "portal-form",
                            TextField {
                                label: "Name".to_owned(),
                                value: name(),
                                on_input: move |v: String| name.set(v),
                            }
                            TextField {
                                label: "Date (YYYY-MM-DD)".to_owned(),
                                value: when(),
                                on_input: move |v: String| when.set(v),
                            }
                            TextField {
                                label: "Place".to_owned(),
                                value: place(),
                                on_input: move |v: String| place.set(v),
                            }
                        }
                        div { class: "portal-inline mkt-events-form-actions",
                            SecondaryButton {
                                disabled: saving(),
                                onclick: move |_| composer_open.set(false),
                                "Cancel"
                            }
                            PrimaryButton {
                                disabled: saving(),
                                onclick: move |_| {
                                    if saving() {
                                        return;
                                    }
                                    if name().trim().is_empty() {
                                        form_notice.set("Name the event.".to_owned());
                                        return;
                                    }
                                    let date = when().trim().to_owned();
                                    if !valid_event_day(&date) {
                                        form_notice.set("Date must be YYYY-MM-DD.".to_owned());
                                        return;
                                    }
                                    let Some(token) = auth.session().map(|session| session.access_token) else {
                                        form_notice.set("Sign in to continue.".to_owned());
                                        return;
                                    };
                                    let body = serde_json::json!(
                                        { "name" : name().trim(), "date" : date.clone(), "place" : place().trim(), }
                                    );
                                    form_notice.set(String::new());
                                    saving.set(true);
                                    spawn(async move {
                                        match crate::leads_api::create_marketing_event(&token, body).await {
                                            Ok(saved) => {
                                                tone.set("ok");
                                                notice.set(format!("{} saved.", saved.name));
                                                name.set(String::new());
                                                let saved_day: String = if saved.starts_on.trim().is_empty() {
                                                    date.clone()
                                                } else {
                                                    saved.starts_on.trim().chars().take(10).collect()
                                                };
                                                anchor.set(saved_day);
                                                anchor_tick.with_mut(|tick| *tick += 1);
                                                composer_open.set(false);
                                                reload.with_mut(|tick| *tick += 1);
                                            }
                                            Err(error) => {
                                                form_notice.set(error.message);
                                            }
                                        }
                                        saving.set(false);
                                    });
                                },
                                if saving() {
                                    "Saving..."
                                } else {
                                    "Create event"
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
pub fn MarketingEvent(id: String) -> Element {
    let nav = navigator();
    let auth = crate::hooks::use_auth::use_auth();
    let counts = crate::leads_api::use_new_lead_refresh();
    use_audit_view(format!("event {id}"));
    let mut detail = use_signal(|| None::<crate::leads_api::MarketingEventDetail>);
    let mut missing = use_signal(|| false);
    let mut reload = use_signal(|| 0u32);
    let mut board = use_signal(Vec::<crate::leads_api::BoardLead>::new);
    let mut saving = use_signal(|| false);
    let mut first = use_signal(String::new);
    let mut last = use_signal(String::new);
    let mut email = use_signal(String::new);
    let mut phone = use_signal(String::new);
    let mut interest = use_signal(String::new);
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let mut force = use_signal(|| false);
    let mut partner_id = use_signal(String::new);
    let mut partner_label = use_signal(String::new);

    let route_id = id.clone();
    use_effect({
        let route_id = route_id.clone();
        move || {
            let _tick = reload();
            let Some(token) = auth.session().map(|session| session.access_token) else {
                return;
            };
            let event_id = route_id.clone();
            spawn(async move {
                match crate::leads_api::fetch_marketing_event(&token, &event_id).await {
                    Ok(event) => {
                        if interest().trim().is_empty() {
                            interest.set(event.name.clone());
                        }
                        missing.set(false);
                        detail.set(Some(event));
                    }
                    Err(error) => {
                        if error.status == 404 {
                            missing.set(true);
                        } else {
                            tone.set("error");
                            notice.set(error.message);
                        }
                    }
                }
                if let Ok(rows) = crate::leads_api::fetch_board(&token).await {
                    board.set(rows);
                }
            });
        }
    });

    if missing() {
        return rsx! {
            section { class: "portal-stack mkt-page",
                div { class: "card mkt-empty-card",
                    h2 { class: "card-title", "Event not found" }
                    p { class: "page-sub", "This event may have been removed or the link is no longer valid." }
                    SecondaryButton {
                        onclick: move |_: MouseEvent| {
                            nav.push(Route::MarketingEvents {});
                        },
                        "Back to Events"
                    }
                }
            }
        };
    }
    let Some(event) = detail() else {
        return rsx! {
            section { class: "portal-stack mkt-page",
                div { class: "card mkt-loading-card", role: "status",
                    p { class: "page-sub", "Loading event details..." }
                }
            }
        };
    };
    let place = if event.venue.is_empty() {
        "—".to_owned()
    } else {
        event.venue.clone()
    };
    let registrants = event.registrants.clone();
    let registrant_count = registrants.len();

    rsx! {
        section { class: "portal-stack mkt-page",
            header { class: "mkt-detail-hero",
                button {
                    class: "mkt-back-btn",
                    r#type: "button",
                    onclick: move |_: MouseEvent| {
                        nav.push(Route::MarketingEvents {});
                    },
                    Icon { svg: icons::CHEVRON_LEFT, size: 16 }
                    span { "Back to Events" }
                }
                div { class: "mkt-detail-hero-row",
                    div { class: "mkt-detail-hero-text",
                        h1 { class: "page-title mkt-large-title", "{event.name}" }
                        div { class: "mkt-meta-pills",
                            span { class: "mkt-meta-pill",
                                Icon { svg: icons::CALENDAR, size: 14 }
                                span { "{event.starts_on}" }
                            }
                            span { class: "mkt-meta-pill",
                                Icon { svg: icons::MAP_PIN, size: 14 }
                                span { "{place}" }
                            }
                            span { class: "mkt-meta-pill is-accent",
                                Icon { svg: icons::USERS, size: 14 }
                                span { class: "mkt-tabular", "{registrant_count} registered" }
                            }
                        }
                    }
                }
            }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            div { class: "mkt-event-grid",
                div { class: "card mkt-form-card",
                    div { class: "mkt-card-head",
                        h2 { class: "card-title", "Register Attendee" }
                        p { class: "mkt-card-sub", "New registrations are checked for duplicates and added directly to leads." }
                    }
                    div { class: "portal-form",
                TextField {
                    label: "First name".to_owned(),
                    value: first(),
                    on_input: move |v| first.set(v),
                }
                TextField {
                    label: "Last name".to_owned(),
                    value: last(),
                    on_input: move |v| last.set(v),
                }
                TextField {
                    label: "Email".to_owned(),
                    value: email(),
                    on_input: move |v| {
                        force.set(false);
                        email.set(v);
                    },
                }
                TextField {
                    label: "Phone".to_owned(),
                    value: phone(),
                    on_input: move |v| {
                        force.set(false);
                        phone.set(v);
                    },
                }
                TextField {
                    label: "Interest".to_owned(),
                    value: interest(),
                    on_input: move |v| interest.set(v),
                }
                PartnerField {
                    partner_id: partner_id(),
                    partner_label: partner_label(),
                    on_select: move |(id, label)| {
                        partner_id.set(id);
                        partner_label.set(label);
                    },
                }
            }
            PrimaryButton {
                disabled: saving(),
                onclick: move |_| {
                    if saving() {
                        return;
                    }
                    let email_now = email().trim().to_ascii_lowercase();
                    let phone_now = phone().trim().to_owned();
                    let dupes: Vec<String> = board()
                        .iter()
                        .filter(|lead| {
                            (!email_now.is_empty() && lead.email.to_ascii_lowercase() == email_now)
                                || (!phone_now.is_empty() && lead.phone == phone_now)
                        })
                        .map(|lead| lead.lead_no.clone())
                        .collect();
                    if !dupes.is_empty() && !force() {
                        force.set(true);
                        tone.set("warn");
                        notice
                            .set(
                                format!(
                                    "Possible duplicate: {}. Press Register again to save it anyway.",
                                    dupes.join(", "),
                                ),
                            );
                        return;
                    }
                    if first().trim().is_empty() || last().trim().is_empty()
                        || email().trim().is_empty()
                    {
                        tone.set("error");
                        notice.set("First name, last name, and email are required.".to_owned());
                        return;
                    }
                    let Some(token) = auth.session().map(|session| session.access_token) else {
                        tone.set("error");
                        notice.set("Sign in to continue.".to_owned());
                        return;
                    };
                    let event_id = route_id.clone();
                    let body = with_partner(
                        serde_json::json!(
                            { "first_name" : first().trim(), "last_name" : last().trim(), "email" :
                            email().trim(), "phone" : phone().trim(), "interest" : interest().trim(),
                            "confirm_duplicate" : force(), }
                        ),
                        &partner_id(),
                    );
                    saving.set(true);
                    spawn(async move {
                        match crate::leads_api::register_for_event(&token, &event_id, body).await {
                            Ok(saved) => {
                                tone.set("ok");
                                notice
                                    .set(
                                        if saved.assignment_note.is_empty() {
                                            "Registered.".to_owned()
                                        } else {
                                            saved.assignment_note
                                        },
                                    );
                                first.set(String::new());
                                last.set(String::new());
                                email.set(String::new());
                                phone.set(String::new());
                                force.set(false);
                                partner_id.set(String::new());
                                partner_label.set(String::new());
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
                    if saving() {
                        "Saving..."
                    } else {
                        "Register Attendee"
                    }
                }
                }
                div { class: "card mkt-registrants-card",
                    div { class: "mkt-card-head",
                        h2 { class: "card-title", "Registered Attendees" }
                        p { class: "mkt-card-sub mkt-tabular", "{registrant_count} total" }
                    }
                    if registrants.is_empty() {
                        div { class: "mkt-empty-inline",
                            Icon { svg: icons::USERS, size: 20 }
                            p { class: "page-sub", "No one is registered yet. Use the form beside this list to add the first attendee." }
                        }
                    } else {
                        ul { class: "mkt-registrant-list",
                            for person in registrants.iter() {
                                li { key: "{person.id}", class: "mkt-registrant-item",
                                    button {
                                        class: "mkt-registrant-row",
                                        r#type: "button",
                                        onclick: {
                                            let lead_id = person.id.clone();
                                            move |_: MouseEvent| {
                                                nav.push(Route::MarketingLead {
                                                    id: lead_id.clone(),
                                                });
                                            }
                                        },
                                        div { class: "mkt-registrant-info",
                                            span { class: "mkt-registrant-name", "{person.name}" }
                                            span { class: "mkt-registrant-email", "{person.email}" }
                                        }
                                        Icon { svg: icons::CHEVRON_RIGHT, size: 16 }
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
pub fn MarketingFsw() -> Element {
    let nav = navigator();
    let auth = crate::hooks::use_auth::use_auth();
    let can_export = use_access().admin;
    let mut leads = use_signal(Vec::<crate::leads_api::BoardLead>::new);
    let mut notice = use_signal(String::new);

    use_effect(move || {
        let Some(token) = auth.session().map(|session| session.access_token) else {
            return;
        };
        spawn(async move {
            match crate::leads_api::fetch_board(&token).await {
                Ok(rows) => leads.set(rows.into_iter().filter(|lead| lead.is_fsw).collect()),
                Err(message) => notice.set(message),
            }
        });
    });

    let loaded = leads();
    let rows: Vec<TableRow> = loaded
        .iter()
        .map(|lead| TableRow {
            id: lead.id.clone(),
            cells: vec![
                Cell::text(lead.name()),
                Cell::text(lead.email.clone()),
                Cell::text(lead.phone.clone()),
                Cell::text(lead.source.clone()),
                Cell::text("—".to_owned()),
                Cell::text(if lead.assignee_name.is_empty() {
                    "Unassigned".to_owned()
                } else {
                    lead.assignee_name.clone()
                }),
                Cell::text("—".to_owned()),
                Cell::badge(lead.stage.clone()),
                Cell::text("FSW"),
            ],
        })
        .collect();
    let export_rows: Vec<Vec<String>> = loaded
        .iter()
        .map(|lead| {
            vec![
                lead.name(),
                lead.email.clone(),
                lead.phone.clone(),
                lead.source.clone(),
                lead.stage.clone(),
            ]
        })
        .collect();
    let fsw_total = loaded.len();
    let fsw_assigned = loaded.iter().filter(|lead| !lead.assignee_name.is_empty()).count();
    let fsw_unassigned = fsw_total.saturating_sub(fsw_assigned);

    rsx! {
        section { class: "portal-stack mkt-page",
            PageToolbar {
                title: "FSW leads".to_owned(),
                subtitle: "Federal Skilled Worker leads. Open a row to update the FSW flag.".to_owned(),
                export_name: "fsw-leads".to_owned(),
                export_headers: headers_owned(),
                export_rows,
                show_exports: can_export,
            }
            div { class: "mkt-kpi-strip", "aria-label": "FSW lead summary",
                div { class: "mkt-kpi-card",
                    span { class: "mkt-kpi-icon", "aria-hidden": "true", Icon { svg: icons::MEGAPHONE, size: 18 } }
                    div { class: "mkt-kpi-body",
                        span { class: "mkt-kpi-label", "FSW Leads" }
                        strong { class: "mkt-kpi-value mkt-tabular", "{fsw_total}" }
                    }
                }
                div { class: "mkt-kpi-card",
                    span { class: "mkt-kpi-icon", "aria-hidden": "true", Icon { svg: icons::BADGE_CHECK, size: 18 } }
                    div { class: "mkt-kpi-body",
                        span { class: "mkt-kpi-label", "Assigned" }
                        strong { class: "mkt-kpi-value mkt-tabular", "{fsw_assigned}" }
                    }
                }
                div { class: "mkt-kpi-card",
                    span { class: "mkt-kpi-icon", "aria-hidden": "true", Icon { svg: icons::CLOCK, size: 18 } }
                    div { class: "mkt-kpi-body",
                        span { class: "mkt-kpi-label", "Unassigned" }
                        strong { class: "mkt-kpi-value mkt-tabular", "{fsw_unassigned}" }
                    }
                }
            }
            if !notice().is_empty() {
                Notice { tone: "error", text: notice() }
            }
            RecordTable {
                columns: headers_owned(),
                rows,
                empty: "No FSW leads yet. Flag a lead as FSW from its detail view to track it here.".to_owned(),
                on_open: move |id: String| {
                    nav.push(Route::MarketingLead { id });
                },
            }
        }
    }
}

#[component]
pub fn MarketingForms() -> Element {
    let counts = crate::leads_api::use_new_lead_refresh();
    let notice = use_signal(String::new);
    let tone = use_signal(|| "ok");

    rsx! {
        section { class: "portal-stack mkt-page mkt-forms-page",
            PageToolbar {
                title: "Web forms".to_owned(),
                subtitle: "Capture a lead from a form. It lands in the same lead list.".to_owned(),
                export_name: "web-forms".to_owned(),
                export_headers: Vec::new(),
                export_rows: Vec::new(),
                show_exports: false,
            }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            WebFormCapture {
                notice,
                tone,
                on_saved: move |()| {
                    counts.bump();
                },
            }
        }
    }
}

/// Short labels for the wizard stepper. The full step name stays as the heading above the fields.
const WIZARD_STEP_SHORT: [&str; 5] = [
    "Personal info",
    "Contact & social",
    "Home address",
    "Inquiry type",
    "Referral source",
];

/// One-line guidance shown under each step heading.
const WIZARD_STEP_HELP: [&str; 5] = [
    "Enter the lead's name as it appears on their ID. Birthday helps us check age requirements.",
    "Add an email and a phone number with its country code so sales can follow up. Social profiles are optional.",
    "Optional. Add the lead's home address if they shared it.",
    "Choose what the lead is asking about, then pick the destination country.",
    "Tick every place where the lead heard about us. Website is ticked by default.",
];

/// Label text with a red required asterisk or a quiet "Optional" tag.
#[component]
fn WizardLabel(
    label: String,
    #[props(default)] required: bool,
    #[props(default)] optional: bool,
) -> Element {
    rsx! {
        span { class: "wizard-label",
            span { "{label}" }
            if required {
                span { class: "wizard-req", "aria-hidden": "true", "*" }
                span { class: "visually-hidden", " (required)" }
            }
            if optional {
                span { class: "wizard-optional", "Optional" }
            }
        }
    }
}

/// Text input for the web form wizard: required/optional marker, hint line and invalid state.
#[component]
fn WizardField(
    label: String,
    value: String,
    on_input: EventHandler<String>,
    #[props(default)] placeholder: String,
    #[props(default = "text".to_owned())] input_type: String,
    #[props(default)] autocomplete: String,
    #[props(default)] required: bool,
    #[props(default)] optional: bool,
    #[props(default)] hint: String,
    #[props(default)] invalid: bool,
) -> Element {
    rsx! {
        label { class: if invalid { "portal-field wizard-field is-invalid" } else { "portal-field wizard-field" },
            WizardLabel { label, required, optional }
            input {
                r#type: "{input_type}",
                value: "{value}",
                placeholder: "{placeholder}",
                autocomplete: if autocomplete.is_empty() { "off" } else { "{autocomplete}" },
                "aria-required": if required { "true" } else { "false" },
                "aria-invalid": if invalid { "true" } else { "false" },
                oninput: move |e: FormEvent| on_input.call(e.value()),
            }
            if !hint.is_empty() {
                span { class: "wizard-hint", "{hint}" }
            }
        }
    }
}

/// Dropdown for the web form wizard, with the same label markers as WizardField.
#[component]
fn WizardSelect(
    label: String,
    value: String,
    options: Vec<(String, String)>,
    on_input: EventHandler<String>,
    #[props(default)] required: bool,
    #[props(default)] optional: bool,
    #[props(default)] invalid: bool,
) -> Element {
    rsx! {
        label { class: if invalid { "portal-field wizard-field is-invalid" } else { "portal-field wizard-field" },
            WizardLabel { label, required, optional }
            select {
                value: "{value}",
                "aria-required": if required { "true" } else { "false" },
                "aria-invalid": if invalid { "true" } else { "false" },
                onchange: move |e: FormEvent| on_input.call(e.value()),
                for (val , text) in options.iter() {
                    option { key: "{val}", value: "{val}", "{text}" }
                }
            }
        }
    }
}

/// Whole years between a YYYY-MM-DD birthday and today (local browser date).
/// None when the value is not a real date or lies in the future.
fn age_from_birthday(raw: &str) -> Option<u32> {
    let mut parts = raw.trim().split('-');
    let year: u32 = parts.next()?.parse().ok()?;
    let month: u32 = parts.next()?.parse().ok()?;
    let day: u32 = parts.next()?.parse().ok()?;
    if parts.next().is_some()
        || year < 1900
        || !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
    {
        return None;
    }
    let today = js_sys::Date::new_0();
    let (ty, tm, td) = (
        today.get_full_year(),
        today.get_month() + 1,
        today.get_date(),
    );
    if (year, month, day) > (ty, tm, td) {
        return None;
    }
    let mut age = ty - year;
    if (tm, td) < (month, day) {
        age -= 1;
    }
    (age <= 130).then_some(age)
}

/// Hint under the birthday input: format example, or the calculated age.
fn birthday_hint_text(raw: &str) -> String {
    if raw.trim().is_empty() {
        return "Use the calendar or type the date.".to_owned();
    }
    match age_from_birthday(raw) {
        Some(1) => "Age: 1 year".to_owned(),
        Some(age) => format!("Age: {age} years"),
        None => "Enter a valid birthday that is not in the future.".to_owned(),
    }
}

/// Steps of the web form capture wizard, in order.
const WIZARD_STEPS: [&str; 5] = [
    "Personal info",
    "Contact and social media",
    "Home address",
    "Inquiry type",
    "Where did you hear about us?",
];

/// "Where did you hear about us?" choices: the stored `lead_sources` name and the label shown.
const WEBFORM_SOURCES: [(&str, &str); 8] = [
    ("Social media", "Social media"),
    ("Facebook", "Facebook"),
    ("Instagram", "Instagram"),
    ("TikTok", "TikTok"),
    ("Walk-in", "Walk-in"),
    ("Referral", "From a friend"),
    ("Campaign", "Campaign"),
    ("Website", "Website"),
];

/// "Capture" card on Marketing > Web forms: a 5-step sliding wizard.
///
/// The text fields are owned by this component, so a keystroke only re-renders
/// this card instead of the parent table.
#[component]
fn WebFormCapture(
    mut notice: Signal<String>,
    mut tone: Signal<&'static str>,
    on_saved: EventHandler<()>,
) -> Element {
    let auth = crate::hooks::use_auth::use_auth();
    let toasts = crate::live::use_toasts();
    let toast_seq = use_signal(|| 0u64);
    let mut saving = use_signal(|| false);
    let mut checking = use_signal(|| false);
    let mut sources = use_signal(|| vec!["Website".to_owned()]);
    let mut step = use_signal(|| 0usize);
    let mut step_error = use_signal(String::new);
    let mut first = use_signal(String::new);
    let mut middle = use_signal(String::new);
    let mut last = use_signal(String::new);
    let mut birthday = use_signal(String::new);
    let mut email = use_signal(String::new);
    let mut phone = use_signal(String::new);
    let mut facebook = use_signal(String::new);
    let mut instagram = use_signal(String::new);
    let mut tiktok = use_signal(String::new);
    let mut linkedin = use_signal(String::new);
    let mut street = use_signal(String::new);
    let mut barangay = use_signal(String::new);
    let mut city = use_signal(String::new);
    let mut province = use_signal(String::new);
    let mut postal_code = use_signal(String::new);
    let mut address_country = use_signal(String::new);
    let mut inquiry = use_signal(String::new);
    let mut inquiry_other = use_signal(String::new);
    let mut work_field = use_signal(String::new);
    let mut destination = use_signal(String::new);
    let mut countries = use_signal(Vec::<crate::leads_api::CountryOption>::new);
    let mut schools = use_signal(Vec::<crate::leads_api::PartnerOption>::new);
    let mut companies = use_signal(Vec::<crate::leads_api::PartnerOption>::new);
    let mut force = use_signal(|| false);
    let mut partner_id = use_signal(String::new);

    // Countries, dial codes, and partner schools/companies come from the database masterlist.
    use_effect(move || {
        let Some(token) = auth.session().map(|session| session.access_token) else {
            return;
        };
        spawn(async move {
            match crate::leads_api::fetch_countries(&token).await {
                Ok(rows) => countries.set(rows),
                Err(failure) => {
                    tone.set("error");
                    notice.set(failure.message.clone());
                    push_wizard_toast(
                        toasts,
                        toast_seq,
                        "Could not load countries",
                        failure.message,
                        String::new(),
                    );
                }
            }
            if let Ok(rows) = crate::leads_api::fetch_partners(&token, "school", "").await {
                schools.set(rows);
            }
            if let Ok(rows) = crate::leads_api::fetch_partners(&token, "company", "").await {
                companies.set(rows);
            }
        });
    });

    let current = step();
    let last_step = WIZARD_STEPS.len() - 1;
    let inquiry_now = inquiry();
    let destination_now = destination();
    let student = inquiry_now == "student";
    let mut destination_options = vec![(String::new(), "Select destination country".to_owned())];
    destination_options.extend(
        countries
            .read()
            .iter()
            .filter(|country| country.is_destination && (!student || country.student_available))
            .map(|country| (country.id.clone(), country.name.clone())),
    );
    let school_options = partner_select_options(
        &schools.read(),
        &destination_now,
        "Select partner school (optional)",
    );
    let company_options = partner_select_options(
        &companies.read(),
        &destination_now,
        "Select partner employer (optional)",
    );
    let sources_now = sources();
    let inquiry_choices = [
        ("student", "Student"),
        ("tourist", "Tourist"),
        ("owp", "OWP"),
        ("eeprofile", "EE Profile"),
        ("other", "Others, please specify"),
    ];

    // Checks the fields of one step. Returns the message to show when something is wrong.
    let step_problem = move |index: usize| -> Option<String> {
        let phone_now = normalize_phone(&phone());
        match index {
            0 if first().trim().is_empty() || last().trim().is_empty() => {
                Some("First name and last name are required.".to_owned())
            }
            1 if !email_looks_valid(email().trim()) => {
                Some("Enter a valid email address.".to_owned())
            }
            1 if !phone_has_country_code(&phone_now, &wizard_dial_codes(&countries)) => Some(
                "Phone must start with a valid country code, for example +63 for the Philippines."
                    .to_owned(),
            ),
            2 if format_home_address(
                &street(),
                &barangay(),
                &city(),
                &province(),
                &postal_code(),
                &address_country(),
            )
            .chars()
            .count()
                > 200 =>
            {
                Some("Home address is too long (200 characters max).".to_owned())
            }
            3 if inquiry().is_empty() => Some("Inquiry type is required.".to_owned()),
            3 if inquiry() == "other" && inquiry_other().trim().is_empty() => {
                Some("Please specify the inquiry type.".to_owned())
            }
            3 if destination().is_empty() => Some("Destination country is required.".to_owned()),
            4 if sources().is_empty() => {
                Some("Please tell us where you heard about us.".to_owned())
            }
            _ => None,
        }
    };

    let mut go_next = move || {
        if checking() {
            return;
        }
        let index = step();
        if let Some(problem) = step_problem(index) {
            step_error.set(problem.clone());
            push_wizard_toast(
                toasts,
                toast_seq,
                "Check form input",
                problem,
                String::new(),
            );
            return;
        }
        if index == 1 {
            let Some(token) = auth.session().map(|session| session.access_token) else {
                let message = "Sign in to continue.".to_owned();
                step_error.set(message.clone());
                push_wizard_toast(
                    toasts,
                    toast_seq,
                    "Check form input",
                    message,
                    String::new(),
                );
                return;
            };
            let email_now = email().trim().to_owned();
            let phone_now = normalize_phone(&phone());
            checking.set(true);
            spawn(async move {
                match crate::leads_api::check_lead_unique(&token, &email_now, &phone_now, None)
                    .await
                {
                    Ok(result) if result.email_taken || result.phone_taken => {
                        let problem = match (result.email_taken, result.phone_taken) {
                            (true, true) => "This email address and phone number are already used by another lead.",
                            (true, false) => "This email address is already used by another lead.",
                            (false, true) => "This phone number is already used by another lead.",
                            (false, false) => unreachable!(),
                        }
                        .to_owned();
                        step_error.set(problem.clone());
                        push_wizard_toast(
                            toasts,
                            toast_seq,
                            "Already registered",
                            problem,
                            String::new(),
                        );
                    }
                    Ok(_) => {
                        step_error.set(String::new());
                        step.set(2);
                    }
                    Err(error) => {
                        step_error.set(error.message.clone());
                        push_wizard_toast(
                            toasts,
                            toast_seq,
                            "Could not verify contact",
                            error.message,
                            String::new(),
                        );
                    }
                }
                checking.set(false);
            });
            return;
        }
        step_error.set(String::new());
        if index < last_step {
            step.set(index + 1);
        }
    };
    let mut go_back = move || {
        let index = step();
        step_error.set(String::new());
        if index > 0 {
            step.set(index - 1);
        }
    };

    let mut submit = move || {
        if saving() {
            return;
        }
        // Re-check every step in case a value was changed after going back.
        if let Some((index, problem)) = (0..=last_step)
            .find_map(|index: usize| step_problem(index).map(|problem: String| (index, problem)))
        {
            step.set(index);
            step_error.set(problem.clone());
            push_wizard_toast(
                toasts,
                toast_seq,
                "Check form input",
                problem,
                String::new(),
            );
            return;
        }
        let phone_now = normalize_phone(&phone());
        let Some(token) = auth.session().map(|session| session.access_token) else {
            let message = "Sign in to continue.".to_owned();
            tone.set("error");
            notice.set(message.clone());
            push_wizard_toast(toasts, toast_seq, "Not signed in", message, String::new());
            return;
        };
        let work_now = work_field().trim().to_owned();
        let inquiry_label = match inquiry().as_str() {
            "student" => "Student".to_owned(),
            "tourist" => "Tourist".to_owned(),
            "owp" if !work_now.is_empty() => format!("OWP - {work_now}"),
            "owp" => "OWP".to_owned(),
            "eeprofile" if !work_now.is_empty() => format!("EE Profile - {work_now}"),
            "eeprofile" => "EE Profile".to_owned(),
            _ => format!("Other: {}", inquiry_other().trim()),
        };
        let selected_sources = sources();
        let primary_source = selected_sources
            .first()
            .cloned()
            .unwrap_or_else(|| "Website".to_owned());
        let payload = serde_json::json!({
            "first_name": first().trim(),
            "middle_name": middle().trim(),
            "last_name": last().trim(),
            "date_of_birth": birthday().trim(),
            "email": email().trim(),
            "phone": phone_now,
            "social_media": {
                "facebook": facebook().trim(),
                "instagram": instagram().trim(),
                "tiktok": tiktok().trim(),
                "linkedin": linkedin().trim(),
            },
            "source": primary_source,
            "sources": selected_sources,
            "interest": inquiry_label,
            "inquiry_type": inquiry(),
            "inquiry_other": inquiry_other().trim(),
            "destination_country_id": destination(),
            "home_address": format_home_address(
                &street(),
                &barangay(),
                &city(),
                &province(),
                &postal_code(),
                &address_country(),
            ),
            "webform": true,
            "confirm_duplicate": false,
        });
        let body = with_partner(payload, &partner_id());
        saving.set(true);
        spawn(async move {
            match crate::leads_api::create_lead(&token, body).await {
                Ok(saved) => {
                    let full_name = format!("{} {}", saved.first_name, saved.last_name);
                    let detail = if saved.assignment_note.is_empty() {
                        format!("{full_name} ({}) captured and saved.", saved.lead_no)
                    } else {
                        format!(
                            "{full_name} ({}) — {}",
                            saved.lead_no, saved.assignment_note
                        )
                    };
                    tone.set("ok");
                    notice.set(detail.clone());
                    push_wizard_toast(
                        toasts,
                        toast_seq,
                        "Lead captured",
                        detail,
                        "/marketing/leads".to_owned(),
                    );
                    first.set(String::new());
                    middle.set(String::new());
                    last.set(String::new());
                    birthday.set(String::new());
                    email.set(String::new());
                    phone.set(String::new());
                    facebook.set(String::new());
                    instagram.set(String::new());
                    tiktok.set(String::new());
                    linkedin.set(String::new());
                    street.set(String::new());
                    barangay.set(String::new());
                    city.set(String::new());
                    province.set(String::new());
                    postal_code.set(String::new());
                    address_country.set(String::new());
                    inquiry.set(String::new());
                    inquiry_other.set(String::new());
                    work_field.set(String::new());
                    destination.set(String::new());
                    force.set(false);
                    partner_id.set(String::new());
                    sources.set(vec!["Website".to_owned()]);
                    step_error.set(String::new());
                    step.set(0);
                    on_saved.call(());
                }
                Err(error) => {
                    tone.set("error");
                    if error.status == 409 {
                        step.set(1);
                        step_error.set(error.message.clone());
                    }
                    let title = "Could not capture lead";
                    notice.set(error.message.clone());
                    push_wizard_toast(toasts, toast_seq, title, error.message, String::new());
                }
            }
            saving.set(false);
        });
    };

    let track_style = format!("--wizard-step: {current}");

    // Presentation-only state for the redesigned layout (no effect on validation or saving).
    let err = !step_error().is_empty();
    let birthday_hint = birthday_hint_text(&birthday());
    let birthday_age = age_from_birthday(&birthday()).map(|age: u32| age.to_string());
    let summary_name = [first(), middle(), last()]
        .iter()
        .map(|part: &String| part.trim().to_owned())
        .filter(|part: &String| !part.is_empty())
        .collect::<Vec<String>>()
        .join(" ");
    let summary_social = [
        ("Facebook", facebook()),
        ("Instagram", instagram()),
        ("TikTok", tiktok()),
        ("LinkedIn", linkedin()),
    ]
    .iter()
    .filter(|(_, value): &&(&str, String)| !value.trim().is_empty())
    .map(|(name, _): &(&str, String)| *name)
    .collect::<Vec<&str>>()
    .join(", ");
    let summary_address = format_home_address(
        &street(),
        &barangay(),
        &city(),
        &province(),
        &postal_code(),
        &address_country(),
    );
    let work_summary = work_field().trim().to_owned();
    let summary_inquiry = match inquiry_now.as_str() {
        "student" => "Student".to_owned(),
        "tourist" => "Tourist".to_owned(),
        "owp" if !work_summary.is_empty() => format!("OWP - {work_summary}"),
        "owp" => "OWP".to_owned(),
        "eeprofile" if !work_summary.is_empty() => format!("EE Profile - {work_summary}"),
        "eeprofile" => "EE Profile".to_owned(),
        "other" if !inquiry_other().trim().is_empty() => {
            format!("Other: {}", inquiry_other().trim())
        }
        "other" => "Others".to_owned(),
        _ => String::new(),
    };
    let summary_destination = countries
        .read()
        .iter()
        .find(|country: &&crate::leads_api::CountryOption| {
            !destination_now.is_empty() && country.id == destination_now
        })
        .map(|country: &crate::leads_api::CountryOption| country.name.clone())
        .unwrap_or_default();
    let partner_now = partner_id();
    let summary_partner = if partner_now.is_empty() {
        String::new()
    } else {
        schools
            .read()
            .iter()
            .chain(companies.read().iter())
            .find(|partner: &&crate::leads_api::PartnerOption| partner.id == partner_now)
            .map(|partner: &crate::leads_api::PartnerOption| partner.name.clone())
            .unwrap_or_default()
    };
    let summary_sources = sources_now
        .iter()
        .map(|value: &String| {
            WEBFORM_SOURCES
                .iter()
                .find(|(stored, _): &&(&str, &str)| stored == value)
                .map(|(_, label): &(&str, &str)| (*label).to_owned())
                .unwrap_or_else(|| value.clone())
        })
        .collect::<Vec<String>>()
        .join(", ");

    rsx! {
        div { class: "webform-layout",
            div { class: "card wizard-card",
                ol { class: "wizard-steps", "aria-label": "Capture steps",
                    for (index , label) in WIZARD_STEP_SHORT.iter().enumerate() {
                        li {
                            key: "{index}",
                            class: if index == current { "wizard-step is-current" } else if index < current { "wizard-step is-done" } else { "wizard-step" },
                            button {
                                r#type: "button",
                                class: "wizard-step-btn",
                                disabled: index >= current,
                                "aria-current": if index == current { "step" } else { "false" },
                                title: if index < current { "Go back to {label}" } else { "{label}" },
                                onclick: move |_| {
                                    if index < step() {
                                        step_error.set(String::new());
                                        step.set(index);
                                    }
                                },
                                span {
                                    class: "wizard-step-dot",
                                    "aria-hidden": "true",
                                    if index < current {
                                        crate::components::icons::Icon {
                                            svg: crate::components::icons::CHECK,
                                            size: 14,
                                        }
                                    } else {
                                        "{index + 1}"
                                    }
                                }
                                span { class: "wizard-step-label", "{label}" }
                                span { class: "visually-hidden",
                                    if index < current {
                                        ", completed"
                                    } else if index > current {
                                        ", not reached yet"
                                    }
                                }
                            }
                        }
                    }
                }
                div { class: "wizard-head",
                    div { class: "wizard-head-text",
                        p { class: "wizard-eyebrow", "Step {current + 1} of {WIZARD_STEPS.len()}" }
                        h3 { class: "card-title wizard-title", "{WIZARD_STEPS[current]}" }
                        p { class: "wizard-desc", "{WIZARD_STEP_HELP[current]}" }
                    }
                    p { class: "wizard-legend",
                        span { class: "wizard-req", "aria-hidden": "true", "*" }
                        " Required"
                    }
                }

                form {
                    class: "wizard-form",
                    novalidate: true,
                    onsubmit: move |event: FormEvent| {
                        event.prevent_default();
                        if step() < last_step {
                            go_next();
                        } else {
                            submit();
                        }
                    },
                    div { class: "wizard-viewport",
                        div { class: "wizard-track", style: "{track_style}",
                            section {
                                class: if current == 0 { "wizard-panel is-active" } else { "wizard-panel" },
                                style: "--wizard-index: 0",
                                "aria-hidden": if current == 0 { "false" } else { "true" },
                                inert: if current != 0 { Some(true) } else { None },
                                div { class: "wizard-grid",
                                    WizardField {
                                        label: "First name".to_owned(),
                                        required: true,
                                        autocomplete: "given-name".to_owned(),
                                        placeholder: "Maria".to_owned(),
                                        invalid: err && first().trim().is_empty(),
                                        value: first(),
                                        on_input: move |v: String| {
                                            step_error.set(String::new());
                                            first.set(v);
                                        },
                                    }
                                    WizardField {
                                        label: "Middle name".to_owned(),
                                        optional: true,
                                        autocomplete: "additional-name".to_owned(),
                                        placeholder: "Santos".to_owned(),
                                        value: middle(),
                                        on_input: move |v: String| middle.set(v),
                                    }
                                    WizardField {
                                        label: "Last name".to_owned(),
                                        required: true,
                                        autocomplete: "family-name".to_owned(),
                                        placeholder: "Dela Cruz".to_owned(),
                                        invalid: err && last().trim().is_empty(),
                                        value: last(),
                                        on_input: move |v: String| {
                                            step_error.set(String::new());
                                            last.set(v);
                                        },
                                    }
                                    WizardField {
                                        label: "Birthday".to_owned(),
                                        optional: true,
                                        autocomplete: "bday".to_owned(),
                                        hint: birthday_hint.clone(),
                                        value: birthday(),
                                        input_type: "date".to_owned(),
                                        on_input: move |v: String| birthday.set(v),
                                    }
                                }
                            }
                            section {
                                class: if current == 1 { "wizard-panel is-active" } else { "wizard-panel" },
                                style: "--wizard-index: 1",
                                "aria-hidden": if current == 1 { "false" } else { "true" },
                                inert: if current != 1 { Some(true) } else { None },
                                div { class: "wizard-grid",
                                    WizardField {
                                        label: "Email".to_owned(),
                                        required: true,
                                        autocomplete: "email".to_owned(),
                                        invalid: err && !email_looks_valid(email().trim()),
                                        value: email(),
                                        input_type: "email".to_owned(),
                                        placeholder: "maria.delacruz@example.com".to_owned(),
                                        on_input: move |v: String| {
                                            force.set(false);
                                            step_error.set(String::new());
                                            email.set(v);
                                        },
                                    }
                                    WizardField {
                                        label: "Phone (with country code)".to_owned(),
                                        required: true,
                                        autocomplete: "tel".to_owned(),
                                        invalid: err
                                            && !phone_has_country_code(
                                                &normalize_phone(&phone()),
                                                &wizard_dial_codes(&countries),
                                            ),
                                        value: phone(),
                                        input_type: "tel".to_owned(),
                                        placeholder: "+63 917 123 4567".to_owned(),
                                        on_input: move |v: String| {
                                            force.set(false);
                                            step_error.set(String::new());
                                            phone.set(v);
                                        },
                                    }
                                }
                                p { class: "wizard-group-label",
                                    "Social media"
                                    span { class: "wizard-optional", "Optional" }
                                }
                                div { class: "wizard-grid",
                                    WizardField {
                                        label: "Facebook".to_owned(),
                                        optional: true,
                                        value: facebook(),
                                        placeholder: "Profile link or name".to_owned(),
                                        on_input: move |v: String| facebook.set(v),
                                    }
                                    WizardField {
                                        label: "Instagram".to_owned(),
                                        optional: true,
                                        value: instagram(),
                                        placeholder: "@handle or link".to_owned(),
                                        on_input: move |v: String| instagram.set(v),
                                    }
                                    WizardField {
                                        label: "TikTok".to_owned(),
                                        optional: true,
                                        value: tiktok(),
                                        placeholder: "@handle or link".to_owned(),
                                        on_input: move |v: String| tiktok.set(v),
                                    }
                                    WizardField {
                                        label: "LinkedIn".to_owned(),
                                        optional: true,
                                        value: linkedin(),
                                        placeholder: "Profile link or name".to_owned(),
                                        on_input: move |v: String| linkedin.set(v),
                                    }
                                }
                            }
                            section {
                                class: if current == 2 { "wizard-panel is-active" } else { "wizard-panel" },
                                style: "--wizard-index: 2",
                                "aria-hidden": if current == 2 { "false" } else { "true" },
                                inert: if current != 2 { Some(true) } else { None },
                                div { class: "wizard-grid",
                                    div { class: "portal-span-2",
                                        WizardField {
                                            label: "Street address".to_owned(),
                                            optional: true,
                                            autocomplete: "address-line1".to_owned(),
                                            value: street(),
                                            placeholder: "House no., street name".to_owned(),
                                            on_input: move |v: String| {
                                                step_error.set(String::new());
                                                street.set(v);
                                            },
                                        }
                                    }
                                    WizardField {
                                        label: "Barangay / Apt, unit".to_owned(),
                                        optional: true,
                                        autocomplete: "address-line2".to_owned(),
                                        value: barangay(),
                                        placeholder: "Barangay, building, unit".to_owned(),
                                        on_input: move |v: String| {
                                            step_error.set(String::new());
                                            barangay.set(v);
                                        },
                                    }
                                    WizardField {
                                        label: "City / Municipality".to_owned(),
                                        optional: true,
                                        autocomplete: "address-level2".to_owned(),
                                        value: city(),
                                        placeholder: "e.g. Cebu City".to_owned(),
                                        on_input: move |v: String| {
                                            step_error.set(String::new());
                                            city.set(v);
                                        },
                                    }
                                    WizardField {
                                        label: "Province / State / Region".to_owned(),
                                        optional: true,
                                        autocomplete: "address-level1".to_owned(),
                                        value: province(),
                                        placeholder: "e.g. Cebu".to_owned(),
                                        on_input: move |v: String| {
                                            step_error.set(String::new());
                                            province.set(v);
                                        },
                                    }
                                    WizardField {
                                        label: "ZIP / Postal code".to_owned(),
                                        optional: true,
                                        autocomplete: "postal-code".to_owned(),
                                        value: postal_code(),
                                        placeholder: "e.g. 6000".to_owned(),
                                        on_input: move |v: String| {
                                            step_error.set(String::new());
                                            postal_code.set(v);
                                        },
                                    }
                                    div { class: "portal-span-2",
                                        WizardField {
                                            label: "Country".to_owned(),
                                            optional: true,
                                            autocomplete: "country-name".to_owned(),
                                            value: address_country(),
                                            placeholder: "e.g. Philippines".to_owned(),
                                            on_input: move |v: String| {
                                                step_error.set(String::new());
                                                address_country.set(v);
                                            },
                                        }
                                    }
                                }
                            }
                            section {
                                class: if current == 3 { "wizard-panel is-active" } else { "wizard-panel" },
                                style: "--wizard-index: 3",
                                "aria-hidden": if current == 3 { "false" } else { "true" },
                                inert: if current != 3 { Some(true) } else { None },
                                fieldset { class: "wizard-choices",
                                    legend { class: "wizard-group-label",
                                        "What are you inquiring about?"
                                        span {
                                            class: "wizard-req",
                                            "aria-hidden": "true",
                                            " *"
                                        }
                                    }
                                    for (value , label) in inquiry_choices {
                                        label {
                                            key: "{value}",
                                            class: if inquiry_now == value { "wizard-choice is-selected" } else { "wizard-choice" },
                                            input {
                                                r#type: "radio",
                                                name: "wizard-inquiry",
                                                value: "{value}",
                                                checked: inquiry_now == value,
                                                onchange: move |_| {
                                                    let v = value.to_owned();
                                                    step_error.set(String::new());
                                                    inquiry.set(v.clone());
                                                    partner_id.set(String::new());
                                                    if v != "other" {
                                                        inquiry_other.set(String::new());
                                                    }
                                                    if v != "owp" && v != "eeprofile" {
                                                        work_field.set(String::new());
                                                    }
                                                    // Drop a destination that is not offered for the new inquiry type.
                                                    let chosen = destination.peek().clone();
                                                    let allowed = countries
                                                        .peek()
                                                        .iter()
                                                        .any(|country: &crate::leads_api::CountryOption| {
                                                            country.id == chosen
                                                                && country.is_destination
                                                                && (v != "student" || country.student_available)
                                                        });
                                                    if !allowed {
                                                        destination.set(String::new());
                                                    }
                                                },
                                            }
                                            span { "{label}" }
                                        }
                                    }
                                }
                                if !inquiry_now.is_empty() {
                                    div { class: "wizard-grid",
                                        WizardSelect {
                                            label: "Destination country".to_owned(),
                                            required: true,
                                            invalid: err && destination().is_empty(),
                                            value: destination_now.clone(),
                                            options: destination_options,
                                            on_input: move |v: String| {
                                                step_error.set(String::new());
                                                destination.set(v.clone());
                                                // Drop a selected partner that belongs to a different country.
                                                let selected_partner = partner_id.peek().clone();
                                                if !selected_partner.is_empty() && !v.is_empty() {
                                                    let matches_country = if inquiry.peek().as_str() == "student" {
                                                        schools
                                                            .peek()
                                                            .iter()
                                                            .any(|p: &crate::leads_api::PartnerOption| {
                                                                p.id == selected_partner && p.country_id == v
                                                            })
                                                    } else {
                                                        companies
                                                            .peek()
                                                            .iter()
                                                            .any(|p: &crate::leads_api::PartnerOption| {
                                                                p.id == selected_partner && p.country_id == v
                                                            })
                                                    };
                                                    if !matches_country {
                                                        partner_id.set(String::new());
                                                    }
                                                }
                                            },
                                        }
                                        if inquiry_now == "student" {
                                            WizardSelect {
                                                label: "Partner school".to_owned(),
                                                optional: true,
                                                value: partner_id(),
                                                options: school_options,
                                                on_input: move |v: String| {
                                                    step_error.set(String::new());
                                                    partner_id.set(v);
                                                },
                                            }
                                        } else if inquiry_now == "owp" {
                                            WizardSelect {
                                                label: "Partner employer / work".to_owned(),
                                                optional: true,
                                                value: partner_id(),
                                                options: company_options,
                                                on_input: move |v: String| {
                                                    step_error.set(String::new());
                                                    partner_id.set(v);
                                                },
                                            }
                                            div { class: "portal-span-2",
                                                WizardField {
                                                    label: "Work / occupation".to_owned(),
                                                    optional: true,
                                                    value: work_field(),
                                                    placeholder: "e.g. Nurse, Welder, IT Specialist".to_owned(),
                                                    on_input: move |v: String| {
                                                        step_error.set(String::new());
                                                        work_field.set(v);
                                                    },
                                                }
                                            }
                                        } else if inquiry_now == "eeprofile" {
                                            WizardField {
                                                label: "Occupation / skill field".to_owned(),
                                                optional: true,
                                                value: work_field(),
                                                placeholder: "e.g. Software Engineer, Nurse, Cook".to_owned(),
                                                on_input: move |v: String| {
                                                    step_error.set(String::new());
                                                    work_field.set(v);
                                                },
                                            }
                                        } else if inquiry_now == "other" {
                                            WizardField {
                                                label: "Please specify".to_owned(),
                                                required: true,
                                                invalid: err && inquiry_other().trim().is_empty(),
                                                value: inquiry_other(),
                                                placeholder: "Describe the inquiry".to_owned(),
                                                on_input: move |v: String| {
                                                    step_error.set(String::new());
                                                    inquiry_other.set(v);
                                                },
                                            }
                                        }
                                    }
                                }
                                if student {
                                    p { class: "page-sub",
                                        "Student inquiries only list countries with partner schools."
                                    }
                                }
                            }
                            section {
                                class: if current == 4 { "wizard-panel is-active" } else { "wizard-panel" },
                                style: "--wizard-index: 4",
                                "aria-hidden": if current == 4 { "false" } else { "true" },
                                inert: if current != 4 { Some(true) } else { None },
                                fieldset { class: "wizard-choices",
                                    legend { class: "wizard-group-label",
                                        "Select all that apply"
                                        span {
                                            class: "wizard-req",
                                            "aria-hidden": "true",
                                            " *"
                                        }
                                    }
                                    for (value , label) in WEBFORM_SOURCES {
                                        {
                                            let is_checked = sources_now.iter().any(|item: &String| item == value);
                                            rsx! {
                                                label {
                                                    key: "{value}",
                                                    class: if is_checked { "wizard-choice is-selected" } else { "wizard-choice" },
                                                    input {
                                                        r#type: "checkbox",
                                                        name: "wizard-source",
                                                        value: "{value}",
                                                        checked: is_checked,
                                                        onchange: move |_| {
                                                            step_error.set(String::new());
                                                            let mut next = sources.peek().clone();
                                                            if let Some(pos) = next.iter().position(|item: &String| item == value) {
                                                                next.remove(pos);
                                                            } else {
                                                                next.push(value.to_owned());
                                                            }
                                                            sources.set(next);
                                                        },
                                                    }
                                                    span { "{label}" }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    if !step_error().is_empty() {
                        div {
                            class: "portal-notice portal-notice-error wizard-error",
                            role: "alert",
                            crate::components::icons::Icon {
                                svg: crate::components::icons::CIRCLE_ALERT,
                                size: 16,
                            }
                            span { "{step_error}" }
                        }
                    }

                    div { class: "wizard-footer",
                        div { class: "wizard-footer-meta",
                            span { class: "wizard-count", "Step {current + 1} of {WIZARD_STEPS.len()}" }
                            span { class: "wizard-kbd-hint",
                                if current < last_step {
                                    "Press Enter to continue"
                                } else {
                                    "Press Enter to save the lead"
                                }
                            }
                        }
                        div { class: "wizard-actions",
                            if current > 0 {
                                SecondaryButton {
                                    disabled: checking(),
                                    onclick: move |_| go_back(),
                                    crate::components::icons::Icon {
                                        svg: crate::components::icons::CHEVRON_LEFT,
                                        size: 16,
                                    }
                                    "Back"
                                }
                            }
                            if current < last_step {
                                PrimaryButton {
                                    kind: "submit",
                                    disabled: checking() || saving(),
                                    if checking() {
                                        "Checking..."
                                    } else {
                                        "Next"
                                    }
                                    if !checking() {
                                        crate::components::icons::Icon {
                                            svg: crate::components::icons::CHEVRON_RIGHT,
                                            size: 16,
                                        }
                                    }
                                }
                            } else {
                                PrimaryButton { kind: "submit", disabled: saving(),
                                    if saving() {
                                        "Saving..."
                                    } else {
                                        "Capture lead"
                                    }
                                }
                            }
                        }
                    }
                }
            }
            aside { class: "card webform-side", "aria-label": "Lead summary",
                div { class: "webform-side-head",
                    h3 { class: "card-title", "Lead summary" }
                    p { class: "wizard-desc", "Updates as you fill in the form." }
                }
                ol { class: "webform-checklist",
                    for (index , label) in WIZARD_STEPS.iter().enumerate() {
                        li {
                            key: "{index}",
                            class: if index == current { "webform-check is-current" } else if index < current && step_problem(index).is_none() { "webform-check is-done" } else { "webform-check" },
                            span {
                                class: "webform-check-mark",
                                "aria-hidden": "true",
                                if index < current && step_problem(index).is_none() {
                                    crate::components::icons::Icon {
                                        svg: crate::components::icons::CHECK,
                                        size: 12,
                                    }
                                } else {
                                    "{index + 1}"
                                }
                            }
                            span { class: "webform-check-label", "{label}" }
                        }
                    }
                }
                dl { class: "webform-summary",
                    div { class: "webform-summary-row",
                        dt { "Name" }
                        dd { class: if summary_name.is_empty() { "is-empty" } else { "" },
                            if summary_name.is_empty() {
                                "Not entered yet"
                            } else {
                                "{summary_name}"
                            }
                        }
                    }
                    if let Some(age) = birthday_age.clone() {
                        div { class: "webform-summary-row",
                            dt { "Age" }
                            dd { "{age}" }
                        }
                    }
                    div { class: "webform-summary-row",
                        dt { "Email" }
                        dd { class: if email().trim().is_empty() { "is-empty" } else { "" },
                            if email().trim().is_empty() {
                                "Not entered yet"
                            } else {
                                "{email}"
                            }
                        }
                    }
                    div { class: "webform-summary-row",
                        dt { "Phone" }
                        dd { class: if phone().trim().is_empty() { "is-empty" } else { "" },
                            if phone().trim().is_empty() {
                                "Not entered yet"
                            } else {
                                "{phone}"
                            }
                        }
                    }
                    if !summary_social.is_empty() {
                        div { class: "webform-summary-row",
                            dt { "Social media" }
                            dd { "{summary_social}" }
                        }
                    }
                    div { class: "webform-summary-row",
                        dt { "Home address" }
                        dd { class: if summary_address.is_empty() { "is-empty" } else { "" },
                            if summary_address.is_empty() {
                                "Not entered"
                            } else {
                                "{summary_address}"
                            }
                        }
                    }
                    div { class: "webform-summary-row",
                        dt { "Inquiry" }
                        dd { class: if summary_inquiry.is_empty() { "is-empty" } else { "" },
                            if summary_inquiry.is_empty() {
                                "Not selected yet"
                            } else {
                                "{summary_inquiry}"
                            }
                        }
                    }
                    if !summary_destination.is_empty() {
                        div { class: "webform-summary-row",
                            dt { "Destination" }
                            dd { "{summary_destination}" }
                        }
                    }
                    if !summary_partner.is_empty() {
                        div { class: "webform-summary-row",
                            dt { "Partner" }
                            dd { "{summary_partner}" }
                        }
                    }
                    div { class: "webform-summary-row",
                        dt { "Heard about us" }
                        dd { class: if summary_sources.is_empty() { "is-empty" } else { "" },
                            if summary_sources.is_empty() {
                                "Not selected yet"
                            } else {
                                "{summary_sources}"
                            }
                        }
                    }
                }
                p { class: "webform-side-note",
                    crate::components::icons::Icon { svg: crate::components::icons::INBOX, size: 16 }
                    span {
                        "When you capture the lead, it lands in the same lead list as every other source."
                    }
                }
            }
        }
    }
}

/// Pushes a temporary floating notification toast and clears it after 6 seconds.
fn push_wizard_toast(
    mut toasts: Signal<Vec<crate::live::LiveToast>>,
    mut seq: Signal<u64>,
    title: &str,
    body: String,
    link: String,
) {
    let next_id = seq.peek().wrapping_add(1);
    seq.set(next_id);
    let toast_id = format!("webform-toast-{next_id}");
    let toast = crate::live::LiveToast {
        id: toast_id.clone(),
        title: title.to_owned(),
        body,
        link,
    };
    toasts.with_mut(|rows: &mut Vec<crate::live::LiveToast>| {
        rows.insert(0, toast);
    });
    spawn(async move {
        gloo_timers::future::TimeoutFuture::new(6_000).await;
        toasts.with_mut(|rows: &mut Vec<crate::live::LiveToast>| {
            rows.retain(|row: &crate::live::LiveToast| row.id != toast_id);
        });
    });
}

/// Joins non-empty billing-style address parts into one `home_address` string.
fn format_home_address(
    street: &str,
    barangay: &str,
    city: &str,
    province: &str,
    postal_code: &str,
    country: &str,
) -> String {
    [street, barangay, city, province, postal_code, country]
        .into_iter()
        .map(str::trim)
        .filter(|part: &&str| !part.is_empty())
        .collect::<Vec<&str>>()
        .join(", ")
}

/// Builds `(id, label)` dropdown options for partner schools or companies,
/// narrowed to the selected destination country when one is picked.
fn partner_select_options(
    partners: &[crate::leads_api::PartnerOption],
    destination_country_id: &str,
    placeholder: &str,
) -> Vec<(String, String)> {
    let mut options = vec![(String::new(), placeholder.to_owned())];
    options.extend(
        partners
            .iter()
            .filter(|partner: &&crate::leads_api::PartnerOption| {
                destination_country_id.is_empty() || partner.country_id == destination_country_id
            })
            .map(|partner: &crate::leads_api::PartnerOption| {
                let label = if partner.city.is_empty() {
                    partner.name.clone()
                } else {
                    format!("{} ({})", partner.name, partner.city)
                };
                (partner.id.clone(), label)
            }),
    );
    options
}

/// Dial codes from the loaded countries masterlist.
fn wizard_dial_codes(countries: &Signal<Vec<crate::leads_api::CountryOption>>) -> Vec<String> {
    countries
        .read()
        .iter()
        .map(|country| country.dial_code.clone())
        .filter(|code| !code.is_empty())
        .collect()
}

/// Keeps a leading `+` and the digits, dropping spaces, dashes and brackets.
fn normalize_phone(raw: &str) -> String {
    raw.trim()
        .chars()
        .filter(|c| !matches!(c, ' ' | '-' | '(' | ')' | '.'))
        .collect()
}

/// `+` followed by a dial code from the countries masterlist and more digits.
fn phone_has_country_code(phone: &str, dial_codes: &[String]) -> bool {
    let Some(digits) = phone.strip_prefix('+') else {
        return false;
    };
    if !(8..=15).contains(&digits.len()) || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    // When the country list could not be loaded, only the format is checked here;
    // the backend still checks the country code.
    dial_codes.is_empty()
        || dial_codes
            .iter()
            .any(|code| phone.starts_with(code.as_str()) && phone.len() > code.len())
}

/// One `@`, something before it, and a dotted domain after it.
fn email_looks_valid(email: &str) -> bool {
    let Some((local, domain)) = email.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && !domain.contains('@')
        && !email.chars().any(char::is_whitespace)
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !domain.contains("..")
}

#[component]
pub fn MarketingWalkIn() -> Element {
    let nav = navigator();
    let auth = crate::hooks::use_auth::use_auth();
    let can_export = use_access().admin;
    let counts = crate::leads_api::use_new_lead_refresh();
    let mut board = use_signal(Vec::<crate::leads_api::LeadListItem>::new);
    let mut reload = use_signal(|| 0u32);
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");

    use_effect(move || {
        let _tick = reload();
        let _live = counts.generation();
        let wanted = "Walk-in".to_owned();
        let Some(token) = auth.session().map(|session| session.access_token) else {
            return;
        };
        spawn(async move {
            let filter = crate::leads_api::LeadListFilter {
                source: wanted.clone(),
                page: 1,
                limit: 100,
                ..Default::default()
            };
            match crate::leads_api::fetch_lead_list(&token, &filter).await {
                Ok(page) => {
                    board.set(page.items);
                }
                Err(failure) => {
                    tone.set("error");
                    notice.set(failure.message);
                }
            }
        });
    });

    let loaded = board.read();
    let shown: Vec<&crate::leads_api::LeadListItem> = loaded.iter().collect();
    let rows: Vec<TableRow> = shown
        .iter()
        .map(|lead| TableRow {
            id: lead.id.clone(),
            cells: vec![
                Cell::text(lead.name()),
                Cell::text(lead.email.clone()),
                Cell::text(lead.phone.clone()),
                Cell::text(lead.stage.clone()),
            ],
        })
        .collect();
    let export_rows: Vec<Vec<String>> = shown
        .iter()
        .map(|lead| {
            vec![
                lead.name(),
                lead.email.clone(),
                lead.phone.clone(),
                lead.stage.clone(),
            ]
        })
        .collect();

    let walkin_total = shown.len();
    let walkin_new = shown.iter().filter(|lead| lead.stage.eq_ignore_ascii_case("new")).count();

    rsx! {
        section { class: "portal-stack mkt-page",
            PageToolbar {
                title: "Walk-in".to_owned(),
                subtitle: "Register a walk-in. It lands in the same lead list.".to_owned(),
                export_name: "walk-in".to_owned(),
                export_headers: vec!["Name".into(), "Email".into(), "Phone".into(), "Stage".into()],
                export_rows,
                show_exports: can_export,
            }
            div { class: "mkt-kpi-strip", "aria-label": "Walk-in summary",
                div { class: "mkt-kpi-card",
                    span { class: "mkt-kpi-icon", "aria-hidden": "true", Icon { svg: icons::PERSON_WALKING, size: 18 } }
                    div { class: "mkt-kpi-body",
                        span { class: "mkt-kpi-label", "Walk-In Leads" }
                        strong { class: "mkt-kpi-value mkt-tabular", "{walkin_total}" }
                    }
                }
                div { class: "mkt-kpi-card",
                    span { class: "mkt-kpi-icon", "aria-hidden": "true", Icon { svg: icons::USERS, size: 18 } }
                    div { class: "mkt-kpi-body",
                        span { class: "mkt-kpi-label", "New Stage" }
                        strong { class: "mkt-kpi-value mkt-tabular", "{walkin_new}" }
                    }
                }
            }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            RecordTable {
                columns: vec!["Name".into(), "Email".into(), "Phone".into(), "Stage".into()],
                rows,
                on_open: move |id: String| {
                    nav.push(Route::MarketingLead { id });
                },
            }
            WalkInRegister {
                board,
                notice,
                tone,
                on_saved: move |()| {
                    reload.with_mut(|tick| *tick += 1);
                    counts.bump();
                },
            }
        }
    }
}

/// "Register" card on Marketing > Walk-in. Owns its own field signals so typing
/// does not re-render the walk-in table on every keystroke.
#[component]
fn WalkInRegister(
    board: Signal<Vec<crate::leads_api::LeadListItem>>,
    mut notice: Signal<String>,
    mut tone: Signal<&'static str>,
    on_saved: EventHandler<()>,
) -> Element {
    let auth = crate::hooks::use_auth::use_auth();
    let mut saving = use_signal(|| false);
    let mut first = use_signal(String::new);
    let mut last = use_signal(String::new);
    let mut email = use_signal(String::new);
    let mut phone = use_signal(String::new);
    let mut interest = use_signal(|| "Student Visa".to_owned());
    let mut force = use_signal(|| false);
    let mut partner_id = use_signal(String::new);
    let mut partner_label = use_signal(String::new);

    rsx! {
        div { class: "card mkt-form-card",
            div { class: "mkt-card-head",
                h3 { class: "card-title", "Register Walk-In" }
                p { class: "mkt-card-sub", "Capture a front-desk visitor directly into the shared lead pipeline." }
            }
            div { class: "portal-form",
                TextField {
                    label: "First name".to_owned(),
                    value: first(),
                    on_input: move |v: String| first.set(v),
                }
                TextField {
                    label: "Last name".to_owned(),
                    value: last(),
                    on_input: move |v: String| last.set(v),
                }
                TextField {
                    label: "Email".to_owned(),
                    value: email(),
                    on_input: move |v: String| {
                        force.set(false);
                        email.set(v);
                    },
                }
                TextField {
                    label: "Phone".to_owned(),
                    value: phone(),
                    on_input: move |v: String| {
                        force.set(false);
                        phone.set(v);
                    },
                }
                TextField {
                    label: "Interest".to_owned(),
                    value: interest(),
                    on_input: move |v: String| interest.set(v),
                }
                PartnerField {
                    partner_id: partner_id(),
                    partner_label: partner_label(),
                    on_select: move |(id, label): (String, String)| {
                        partner_id.set(id);
                        partner_label.set(label);
                    },
                }
            }
            PrimaryButton {
                disabled: saving(),
                onclick: move |_| {
                    if saving() {
                        return;
                    }
                    let email_now = email().trim().to_ascii_lowercase();
                    let phone_now = phone().trim().to_owned();
                    let dupes: Vec<String> = board
                        .read()
                        .iter()
                        .filter(|lead| {
                            (!email_now.is_empty() && lead.email.to_ascii_lowercase() == email_now)
                                || (!phone_now.is_empty() && lead.phone == phone_now)
                        })
                        .map(|lead| lead.lead_no.clone())
                        .collect();
                    if !dupes.is_empty() && !force() {
                        force.set(true);
                        tone.set("warn");
                        notice
                            .set(
                                format!(
                                    "Possible duplicate: {}. Press Register again to save it anyway.",
                                    dupes.join(", "),
                                ),
                            );
                        return;
                    }
                    if first().trim().is_empty() || last().trim().is_empty()
                        || email().trim().is_empty()
                    {
                        tone.set("error");
                        notice.set("First name, last name, and email are required.".to_owned());
                        return;
                    }
                    let Some(token) = auth.session().map(|session| session.access_token) else {
                        tone.set("error");
                        notice.set("Sign in to continue.".to_owned());
                        return;
                    };
                    let body = with_partner(
                        serde_json::json!(
                            { "first_name" : first().trim(), "last_name" : last().trim(), "email" :
                            email().trim(), "phone" : phone().trim(), "source" : "Walk-in",
                            "interest" : interest().trim(), "confirm_duplicate" : force(), }
                        ),
                        &partner_id(),
                    );
                    saving.set(true);
                    spawn(async move {
                        match crate::leads_api::create_lead(&token, body).await {
                            Ok(saved) => {
                                tone.set("ok");
                                notice
                                    .set(
                                        if saved.assignment_note.is_empty() {
                                            "Walk-in registered.".to_owned()
                                        } else {
                                            saved.assignment_note
                                        },
                                    );
                                first.set(String::new());
                                last.set(String::new());
                                email.set(String::new());
                                phone.set(String::new());
                                force.set(false);
                                partner_id.set(String::new());
                                partner_label.set(String::new());
                                on_saved.call(());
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
                if saving() {
                    "Saving..."
                } else {
                    "Register"
                }
            }
        }
    }
}

fn partner_kind_label(kind: &str) -> &'static str {
    match kind.trim() {
        "company" => "Company",
        _ => "School",
    }
}

fn with_partner(mut body: serde_json::Value, partner_id: &str) -> serde_json::Value {
    let partner_id = partner_id.trim();
    if !partner_id.is_empty() {
        body["partner_institution_id"] = serde_json::json!(partner_id);
    }
    body
}

#[cfg(test)]
mod import_tests {
    use std::collections::HashSet;

    use super::{imported_leads, spreadsheet_rows};

    #[test]
    fn csv_and_xlsx_become_lead_rows() {
        let csv = b"first,last,email,phone,source,interest\nAda,Lovelace,ada@example.com,555,Fair,Student Visa\n,,missing@example.com,,,\n";
        let rows = spreadsheet_rows("leads.csv", csv).unwrap();
        let (leads, skipped) = imported_leads(rows, &HashSet::from(["ada@example.com".into()]));
        assert!(leads.is_empty());
        assert_eq!(skipped, 2);

        let book = include_bytes!("../../../../tests/leads.xlsx");
        let rows = spreadsheet_rows("leads.xlsx", book).unwrap();
        let (leads, skipped) = imported_leads(rows, &HashSet::new());
        assert_eq!(leads.len(), 1);
        assert_eq!(leads[0].email, "ada@example.com");
        assert_eq!(leads[0].source, "Fair");
        assert_eq!(leads[0].interest, "Student Visa");
        assert_eq!(skipped, 1);
    }
}
