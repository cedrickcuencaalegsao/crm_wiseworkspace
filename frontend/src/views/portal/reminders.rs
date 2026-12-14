use dioxus::prelude::*;

use crate::components::record_table::{Cell, RecordTable, TableRow};
use crate::state::{use_workspace, PORTAL_CLIENT_ID};

use super::locale::{format_portal_date, use_portal_locale};

#[component]
pub fn ClientReminders() -> Element {
    let locale = use_portal_locale();
    let text = locale.text();
    let lang = locale.lang();
    let store = use_workspace();
    let ws = store.snapshot();
    let documents: Vec<TableRow> = ws
        .documents
        .iter()
        .filter(|document| document.client_id == PORTAL_CLIENT_ID && !document.expires.is_empty())
        .map(|document| TableRow {
            id: document.id.clone(),
            cells: vec![
                Cell::text(document.name.clone()),
                Cell::text(document.kind.clone()),
                Cell::text(format_portal_date(&document.expires, lang)),
                Cell::badge(document.status.clone()),
            ],
        })
        .collect();
    let appointments: Vec<TableRow> = ws
        .calendar
        .iter()
        .filter(|item| item.client_id == PORTAL_CLIENT_ID)
        .map(|item| TableRow {
            id: item.id.clone(),
            cells: vec![
                Cell::text(item.title.clone()),
                Cell::text(format_portal_date(&item.date, lang)),
                Cell::text(format!("{}–{}", item.start, item.end)),
                Cell::text(ws.staff_name(&item.officer)),
            ],
        })
        .collect();

    rsx! {
        section { class: "portal-stack",
            header { class: "page-header",
                h1 { class: "page-title", "{text.reminders}" }
                p { class: "page-sub", "{text.reminders_sub}" }
            }
            h3 { class: "card-title", "{text.documents}" }
            RecordTable {
                columns: vec!["Name".into(), "Type".into(), "Expires".into(), "Status".into()],
                rows: documents,
                on_open: |_| {},
            }
            h3 { class: "card-title", "{text.appointments}" }
            RecordTable {
                columns: vec!["Title".into(), "Date".into(), "Time".into(), "Officer".into()],
                rows: appointments,
                on_open: |_| {},
            }
        }
    }
}
