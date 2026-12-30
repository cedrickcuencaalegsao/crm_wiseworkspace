use dioxus::prelude::*;

use crate::components::buttons::{PrimaryButton, SecondaryButton};
use crate::components::icons::{self, Icon};
use crate::state::{use_workspace, PAGE_SIZE};

#[derive(Clone, PartialEq)]
pub struct Cell {
    pub text: String,
    pub badge: Option<String>,
}

impl Cell {
    pub fn text(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            badge: None,
        }
    }

    pub fn badge(text: impl Into<String>) -> Self {
        let text = text.into();
        let badge = Some(badge_class(&text).to_owned());
        Self { text, badge }
    }
}

pub fn badge_class(status: &str) -> &'static str {
    match status.to_ascii_lowercase().as_str() {
        "paid" | "confirmed" | "approved" | "stored" | "active" | "qualified" | "completed"
        | "converted" | "enabled" | "verified" | "success" => "badge badge-success",
        "pending" | "partial" | "contacted" | "sent" | "viewed" | "encrypting" | "compressing"
        | "draft" | "open" | "new" | "intake" | "expiring" => "badge badge-warning",
        "lost" | "rejected" | "failed" | "refunded" | "expired" | "error" | "disabled" => {
            "badge badge-danger"
        }
        _ => "badge badge-info",
    }
}

#[derive(Clone, PartialEq)]
pub struct TableRow {
    pub id: String,
    pub cells: Vec<Cell>,
}

#[component]
pub fn FilterBar(options: Vec<String>, current: String, on_pick: EventHandler<String>) -> Element {
    rsx! {
        div { class: "log-filters",
            for opt in options.iter() {
                button {
                    key: "{opt}",
                    r#type: "button",
                    class: if opt == &current { "log-filter is-active" } else { "log-filter" },
                    "aria-pressed": if opt == &current { "true" } else { "false" },
                    onclick: {
                        let value = opt.clone();
                        let on_pick = on_pick.clone();
                        move |_: MouseEvent| on_pick.call(value.clone())
                    },
                    "{opt}"
                }
            }
        }
    }
}

/// Search, 50-row pages, and a row click. The parent passes the filtered set.
#[component]
pub fn RecordTable(
    columns: Vec<String>,
    rows: Vec<TableRow>,
    on_open: EventHandler<String>,
    #[props(default = "No records match.".to_owned())] empty: String,
    /// Set when the parent already filters and pages on the server: the table then
    /// shows every row it is given and hides its own search box and pager.
    #[props(default = false)]
    server_paged: bool,
    /// Set when the parent sends the search to the server: the table keeps its
    /// search box and pager but shows every row it is given without filtering
    /// them again, and reports each change of the search text to the parent.
    #[props(default = false)]
    server_search: bool,
    #[props(default)]
    on_search: Option<EventHandler<String>>,
    /// Show a "Rows per page" choice (10, 25, 50, 100) in the pager.
    #[props(default = false)]
    page_size_choice: bool,
) -> Element {
    let mut query = use_signal(String::new);
    let mut page = use_signal(|| 0usize);
    let mut chosen_size = use_signal(|| PAGE_SIZE);
    let needle = if server_paged || server_search {
        String::new()
    } else {
        query().to_ascii_lowercase()
    };
    let filtered: Vec<TableRow> = if needle.is_empty() {
        rows.clone()
    } else {
        rows.iter()
            .filter(|row| {
                row.cells
                    .iter()
                    .any(|cell| cell.text.to_ascii_lowercase().contains(&needle))
            })
            .cloned()
            .collect()
    };
    let page_size = if server_paged {
        filtered.len().max(1)
    } else if page_size_choice {
        chosen_size().max(1)
    } else {
        PAGE_SIZE
    };
    let page_count = filtered.len().div_ceil(page_size).max(1);
    let page_index = page().min(page_count - 1);
    let start = page_index * page_size;
    let end = (start + page_size).min(filtered.len());
    let visible = if filtered.is_empty() {
        Vec::new()
    } else {
        filtered[start..end].to_vec()
    };
    let showing = if filtered.is_empty() {
        "0 rows".to_owned()
    } else {
        format!("{}–{} of {}", start + 1, end, filtered.len())
    };

    rsx! {
        div { class: if server_paged { "portal-table is-server-paged" } else { "portal-table" },
            if !server_paged {
            label { class: "portal-field portal-search",
                span { "Search this table" }
                input {
                    r#type: "search",
                    value: "{query}",
                    placeholder: "Search",
                    oninput: move |e: FormEvent| {
                        query.set(e.value());
                        page.set(0);
                        if server_search {
                            if let Some(handler) = on_search {
                                handler.call(e.value());
                            }
                        }
                    },
                }
            }
            }
            div { class: "data-table-wrap",
                table { class: "data-table",
                    thead {
                        tr {
                            for col in columns.iter() {
                                th { key: "{col}", scope: "col", "{col}" }
                            }
                        }
                    }
                    tbody {
                        if visible.is_empty() {
                            tr {
                                td { colspan: "{columns.len()}", class: "data-table-empty", "{empty}" }
                            }
                        }
                        for row in visible.iter() {
                            tr {
                                key: "{row.id}",
                                class: "is-clickable",
                                tabindex: "0",
                                onclick: {
                                    let id = row.id.clone();
                                    move |_: MouseEvent| on_open.call(id.clone())
                                },
                                onkeydown: {
                                    let id = row.id.clone();
                                    move |event: KeyboardEvent| {
                                        let key = event.key();
                                        let is_space = matches!(&key, Key::Character(value) if value == " ");
                                        if key == Key::Enter || is_space {
                                            event.prevent_default();
                                            on_open.call(id.clone());
                                        }
                                    }
                                },
                                for (index, cell) in row.cells.iter().enumerate() {
                                    td { key: "{row.id}-{index}",
                                        if let Some(class) = &cell.badge {
                                            span { class: "{class}", "{cell.text}" }
                                        } else {
                                            "{cell.text}"
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if !server_paged {
            div { class: "portal-pager",
                if page_size_choice {
                    span { "{showing}" }
                    label { class: "portal-page-size",
                        span { "Rows per page" }
                        select {
                            value: "{page_size}",
                            onchange: move |e: FormEvent| {
                                if let Ok(size) = e.value().parse::<usize>() {
                                    chosen_size.set(size);
                                    page.set(0);
                                }
                            },
                            for size in [10usize, 25, 50, 100] {
                                option { key: "{size}", value: "{size}", selected: size == page_size, "{size}" }
                            }
                        }
                    }
                } else {
                    span { "{showing} · {PAGE_SIZE} per page" }
                }
                SecondaryButton {
                    disabled: page_index == 0,
                    onclick: move |_| page.set(page_index.saturating_sub(1)),
                    "Previous"
                }
                SecondaryButton {
                    disabled: page_index + 1 >= page_count,
                    onclick: move |_| page.set(page_index + 1),
                    "Next"
                }
            }
            }
        }
    }
}

/// Spreadsheet, Excel, and PDF downloads for the current table.
#[component]
pub fn ExportButtons(
    export_name: String,
    export_headers: Vec<String>,
    export_rows: Vec<Vec<String>>,
    title: String,
    #[props(default = false)] show_icons: bool,
) -> Element {
    let store = use_workspace();
    let headers = export_headers.clone();
    let rows = export_rows.clone();
    let name = export_name.clone();

    rsx! {
        SecondaryButton {
            onclick: {
                let headers = headers.clone();
                let rows = rows.clone();
                let name = name.clone();
                move |_| {
                    download_csv(&format!("{name}.csv"), &headers, &rows);
                    let name = name.clone();
                    store.update(move |ws| ws.audit("exported", &format!("{name} spreadsheet")));
                }
            },
            if show_icons {
                Icon { svg: icons::SHEET, size: 16 }
            }
            "Spreadsheet"
        }
        SecondaryButton {
            onclick: {
                let headers = headers.clone();
                let rows = rows.clone();
                let name = name.clone();
                move |_| {
                    download_csv(&format!("{name}-excel.csv"), &headers, &rows);
                    let name = name.clone();
                    store.update(move |ws| ws.audit("exported", &format!("{name} excel")));
                }
            },
            if show_icons {
                Icon { svg: icons::FILE_SPREADSHEET, size: 16 }
            }
            "Excel"
        }
        SecondaryButton {
            onclick: {
                let headers = headers.clone();
                let rows = rows.clone();
                let name = name.clone();
                let title = title.clone();
                move |_| {
                    open_print(&title, &headers, &rows);
                    let name = name.clone();
                    store.update(move |ws| ws.audit("exported", &format!("{name} pdf")));
                }
            },
            if show_icons {
                Icon { svg: icons::FILE_TEXT, size: 16 }
            }
            "PDF"
        }
    }
}

const ACTION_PAD: i32 = 6;
const ACTION_SLOT: i32 = 44;

fn aim_lens(mut slot: Signal<usize>, mut forward: Signal<bool>, next: usize) {
    let current = slot();
    if next != current {
        forward.set(next > current);
        slot.set(next);
    }
}

/// Fixed icon capsule for add, an optional upload, and, when `show_exports` is set, spreadsheet, Excel, and PDF.
#[component]
pub fn LeadActionBar(
    on_add: EventHandler<()>,
    export_name: String,
    export_headers: Vec<String>,
    export_rows: Vec<Vec<String>>,
    title: String,
    #[props(default = true)] show_exports: bool,
    #[props(default)] on_upload: Option<EventHandler<()>>,
) -> Element {
    let store = use_workspace();
    let slot = use_signal(|| 0usize);
    let forward = use_signal(|| true);
    let has_upload = on_upload.is_some();
    let export_at = if has_upload { 2usize } else { 1 };
    let index = slot() as i32;
    let last = if show_exports {
        export_at as i32 + 2
    } else if has_upload {
        1
    } else {
        0
    };
    let left = ACTION_PAD + index * ACTION_SLOT;
    let right = ACTION_PAD + (last - index) * ACTION_SLOT;
    let headers = export_headers.clone();
    let rows = export_rows.clone();
    let name = export_name.clone();

    rsx! {
        div {
            class: if forward() { "lead-action-bar is-fwd" } else { "lead-action-bar is-back" },
            style: "--l: {left}px; --r: {right}px;",
            span { class: "lead-action-lens", "aria-hidden": "true" }
            button {
                class: if slot() == 0 { "lead-action-btn is-lit" } else { "lead-action-btn" },
                r#type: "button",
                aria_label: "Add lead",
                title: "Add lead",
                onpointerenter: move |_| aim_lens(slot, forward, 0),
                onfocus: move |_| aim_lens(slot, forward, 0),
                onclick: move |_| on_add.call(()),
                Icon { svg: icons::PLUS, size: 18 }
            }
            if let Some(handler) = on_upload {
                button {
                    class: if slot() == 1 { "lead-action-btn is-lit" } else { "lead-action-btn" },
                    r#type: "button",
                    aria_label: "Upload leads",
                    title: "Upload leads",
                    onpointerenter: move |_| aim_lens(slot, forward, 1),
                    onfocus: move |_| aim_lens(slot, forward, 1),
                    onclick: move |_| handler.call(()),
                    Icon { svg: icons::UPLOAD, size: 18 }
                }
            }
            if show_exports {
            button {
                class: if slot() == export_at { "lead-action-btn is-lit" } else { "lead-action-btn" },
                r#type: "button",
                aria_label: "Spreadsheet",
                title: "Spreadsheet",
                onpointerenter: move |_| aim_lens(slot, forward, export_at),
                onfocus: move |_| aim_lens(slot, forward, export_at),
                onclick: {
                    let headers = headers.clone();
                    let rows = rows.clone();
                    let name = name.clone();
                    move |_| {
                        download_csv(&format!("{name}.csv"), &headers, &rows);
                        let name = name.clone();
                        store.update(move |ws| ws.audit("exported", &format!("{name} spreadsheet")));
                    }
                },
                Icon { svg: icons::SHEET, size: 18 }
            }
            button {
                class: if slot() == export_at + 1 { "lead-action-btn is-lit" } else { "lead-action-btn" },
                r#type: "button",
                aria_label: "Excel",
                title: "Excel",
                onpointerenter: move |_| aim_lens(slot, forward, export_at + 1),
                onfocus: move |_| aim_lens(slot, forward, export_at + 1),
                onclick: {
                    let headers = headers.clone();
                    let rows = rows.clone();
                    let name = name.clone();
                    move |_| {
                        download_csv(&format!("{name}-excel.csv"), &headers, &rows);
                        let name = name.clone();
                        store.update(move |ws| ws.audit("exported", &format!("{name} excel")));
                    }
                },
                Icon { svg: icons::FILE_SPREADSHEET, size: 18 }
            }
            button {
                class: if slot() == export_at + 2 { "lead-action-btn is-lit" } else { "lead-action-btn" },
                r#type: "button",
                aria_label: "PDF",
                title: "PDF",
                onpointerenter: move |_| aim_lens(slot, forward, export_at + 2),
                onfocus: move |_| aim_lens(slot, forward, export_at + 2),
                onclick: {
                    let headers = headers.clone();
                    let rows = rows.clone();
                    let name = name.clone();
                    let title = title.clone();
                    move |_| {
                        open_print(&title, &headers, &rows);
                        let name = name.clone();
                        store.update(move |ws| ws.audit("exported", &format!("{name} pdf")));
                    }
                },
                Icon { svg: icons::FILE_TEXT, size: 18 }
            }
            }
        }
    }
}

#[component]
pub fn PageToolbar(
    title: String,
    subtitle: String,
    export_name: String,
    export_headers: Vec<String>,
    export_rows: Vec<Vec<String>>,
    #[props(default = false)] show_export_icons: bool,
    #[props(default)] action_label: String,
    #[props(default)] on_action: Option<EventHandler<()>>,
    #[props(default = true)] show_exports: bool,
) -> Element {
    let show_actions = show_exports || !action_label.is_empty();

    rsx! {
        div { class: "portal-toolbar",
            div { class: "page-header",
                h1 { class: "page-title", "{title}" }
                p { class: "page-sub", "{subtitle}" }
            }
            if show_actions {
                div { class: "portal-actions",
                    if !action_label.is_empty() {
                        PrimaryButton {
                            onclick: move |_| {
                                if let Some(handler) = &on_action {
                                    handler.call(());
                                }
                            },
                            "{action_label}"
                        }
                    }
                    if show_exports {
                        ExportButtons {
                            export_name,
                            export_headers,
                            export_rows,
                            title: title.clone(),
                            show_icons: show_export_icons,
                        }
                    }
                }
            }
        }
    }
}

fn csv_cell(value: &str) -> String {
    if value.contains([',', '"', '\n']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_owned()
    }
}

fn download_csv(filename: &str, headers: &[String], rows: &[Vec<String>]) {
    let mut lines = Vec::new();
    lines.push(
        headers
            .iter()
            .map(|h| csv_cell(h))
            .collect::<Vec<_>>()
            .join(","),
    );
    for row in rows {
        lines.push(
            row.iter()
                .map(|c| csv_cell(c))
                .collect::<Vec<_>>()
                .join(","),
        );
    }
    let body = lines.join("\n");
    let encoded = js_sys::encode_uri_component(&body);
    let href = format!(
        "data:text/csv;charset=utf-8,{}",
        encoded.as_string().unwrap_or_default()
    );
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(document) = window.document() else {
        return;
    };
    let Ok(el) = document.create_element("a") else {
        return;
    };
    use wasm_bindgen::JsCast;
    let Ok(anchor) = el.dyn_into::<web_sys::HtmlAnchorElement>() else {
        return;
    };
    anchor.set_href(&href);
    anchor.set_download(filename);
    anchor.click();
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn open_print(title: &str, headers: &[String], rows: &[Vec<String>]) {
    let mut table = String::from(
        "<table border='1' cellpadding='6' style='border-collapse:collapse;font-family:sans-serif'>",
    );
    table.push_str("<tr>");
    for header in headers {
        table.push_str(&format!("<th>{}</th>", escape_html(header)));
    }
    table.push_str("</tr>");
    for row in rows {
        table.push_str("<tr>");
        for cell in row {
            table.push_str(&format!("<td>{}</td>", escape_html(cell)));
        }
        table.push_str("</tr>");
    }
    table.push_str("</table>");
    let html = format!(
        "<!doctype html><title>{}</title><h1>{}</h1>{table}<script>print()</script>",
        escape_html(title),
        escape_html(title)
    );
    let encoded = js_sys::encode_uri_component(&html);
    let url = format!(
        "data:text/html;charset=utf-8,{}",
        encoded.as_string().unwrap_or_default()
    );
    if let Some(window) = web_sys::window() {
        let _ = window.open_with_url_and_target(&url, "_blank");
    }
}
