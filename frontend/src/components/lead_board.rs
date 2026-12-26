//! Shared lead kanban used by Marketing and Sales.

use dioxus::prelude::*;

use crate::access::use_access;
use crate::hooks::use_auth::use_auth;
use crate::leads_api::{self, BoardLead};
use crate::state::LEAD_STAGES;

/// Interest level label for a 0-100 lead rating (same thresholds as the lead profile).
fn interest_level(score: i32) -> &'static str {
    match score {
        i32::MIN..=0 => "Not rated",
        1..=39 => "Cold",
        40..=69 => "Warm",
        _ => "Hot",
    }
}

/// Tone suffix for the interest level badge.
fn interest_tone(score: i32) -> &'static str {
    match score {
        i32::MIN..=0 => "none",
        1..=39 => "cold",
        40..=69 => "warm",
        _ => "hot",
    }
}

fn move_lead_stage(
    token: String,
    counts: leads_api::NewLeadRefresh,
    id: String,
    stage: String,
    on_error: EventHandler<String>,
) {
    if stage.eq_ignore_ascii_case("converted") {
        on_error.call(leads_api::CONVERT_ON_LEAD.to_owned());
        return;
    }
    spawn(async move {
        match leads_api::patch_lead(&token, &id, serde_json::json!({ "stage": stage })).await {
            Ok(_) => counts.bump(),
            Err(error) => on_error.call(error.message),
        }
    });
}

fn average_score(cards: &[BoardLead]) -> Option<i32> {
    if cards.is_empty() {
        return None;
    }
    let sum: i32 = cards.iter().map(|lead| lead.score).sum();
    Some(sum / cards.len() as i32)
}

fn short_date(value: &str) -> String {
    let value = value.trim();
    if value.len() >= 10 && value.as_bytes().get(4) == Some(&b'-') {
        value[..10].to_owned()
    } else if value.is_empty() {
        "No date".to_owned()
    } else {
        value.to_owned()
    }
}

fn initials(name: &str) -> String {
    let mut out = String::new();
    for word in name.split_whitespace().take(2) {
        if let Some(ch) = word.chars().next() {
            out.extend(ch.to_uppercase());
        }
    }
    if out.is_empty() {
        "?".to_owned()
    } else {
        out
    }
}

/// Drag-and-drop lead columns. A drop or the stage menu patches the lead.
/// `on_add`, when set, shows an add button at the bottom of every column.
/// `add_label` overrides the default "+ Add lead" text.
#[component]
pub fn LeadBoard(
    leads: Vec<BoardLead>,
    on_open: EventHandler<String>,
    on_error: EventHandler<String>,
    #[props(default)] on_add: Option<EventHandler<()>>,
    #[props(default)] add_label: String,
    #[props(default)] totals: Vec<leads_api::StageTotal>,
    #[props(default)] loading: bool,
) -> Element {
    let auth = use_auth();
    let access = use_access();
    let can_edit_converted = access.manages_leads();
    let counts = leads_api::use_new_lead_refresh();
    let stages: Vec<String> = LEAD_STAGES
        .iter()
        .map(|stage| (*stage).to_owned())
        .collect();
    let add_text = if add_label.trim().is_empty() {
        "+ Add lead".to_owned()
    } else {
        add_label
    };
    let mut dragging = use_signal(String::new);
    let mut over_stage = use_signal(String::new);
    let converted_ids: Vec<String> = leads
        .iter()
        .filter(|lead| lead.stage.eq_ignore_ascii_case("converted"))
        .map(|lead| lead.id.clone())
        .collect();
    let locked_ids: Vec<String> = if can_edit_converted {
        Vec::new()
    } else {
        leads
            .iter()
            .filter(|lead| lead.stage == "Converted")
            .map(|lead| lead.id.clone())
            .collect()
    };

    rsx! {
        div {
            class: "kanban lead-kanban",
            "aria-busy": if loading { "true" } else { "false" },
            "aria-label": if loading { "Loading leads" } else { "Leads board" },
            for stage in stages.iter() {
                {
                    let stage_name = stage.clone();
                    let cards: Vec<_> = leads
                        .iter()
                        .filter(|lead| lead.stage == stage_name)
                        .cloned()
                        .collect();
                    let stage_total = totals
                        .iter()
                        .find(|total| total.stage == stage_name);
                    let count = match stage_total {
                        Some(total) => total.total as usize,
                        None => cards.len(),
                    };
                    let avg_number = match stage_total {
                        Some(total) if total.total > 0 => Some(total.average_score),
                        Some(_) => None,
                        None => average_score(&cards),
                    };
                    let avg_label = match avg_number {
                        Some(score) => format!("avg {score}"),
                        None => "avg —".to_owned(),
                    };
                    let avg_value = match avg_number {
                        Some(score) => score.to_string(),
                        None => "—".to_owned(),
                    };
                    let drop_here = over_stage() == stage_name;
                    let stage_slug = stage_name.to_ascii_lowercase();
                    let show_summary = stage_slug == "converted";
                    let add_text = add_text.clone();
                    rsx! {
                        div {
                            key: "{stage_name}",
                            class: if drop_here { "kanban-col is-over" } else { "kanban-col" },
                            "data-stage": "{stage_slug}",
                            ondragover: {
                                let stage_name = stage_name.clone();
                                move |event: DragEvent| {
                                    event.prevent_default();
                                    event.data_transfer().set_drop_effect("move");
                                    if over_stage() != stage_name {
                                        over_stage.set(stage_name.clone());
                                    }
                                }
                            },
                            ondrop: {
                                let stage_name = stage_name.clone();
                                let locked_ids = locked_ids.clone();
                                let converted_ids = converted_ids.clone();
                                move |event: DragEvent| {
                                    event.prevent_default();
                                    let id = dragging().clone();
                                    let next = stage_name.clone();
                                    over_stage.set(String::new());
                                    dragging.set(String::new());
                                    if id.is_empty() {
                                        return;
                                    }
                                    if next.eq_ignore_ascii_case("converted") {
                                        if !converted_ids.iter().any(|row| row == &id) {
                                            on_error.call(leads_api::CONVERT_ON_LEAD.to_owned());
                                        }
                                        return;
                                    }
                                    if locked_ids.iter().any(|row| row == &id) {
                                        on_error.call("Converted leads are read-only.".to_owned());
                                        return;
                                    }
                                    let Some(token) = auth.session().map(|session| session.access_token) else {
                                        on_error.call("Sign in to continue.".to_owned());
                                        return;
                                    };
                                    move_lead_stage(token, counts, id, next, on_error);
                                }
                            },
                            div { class: "kanban-col-head",
                                div { class: "kanban-col-title",
                                    span { class: "kanban-col-dot", "aria-hidden": "true" }
                                    strong { "{stage_name}" }
                                    if loading {
                                        span {
                                            class: "kanban-skeleton kanban-skeleton-count",
                                            "aria-hidden": "true",
                                        }
                                    }
                                    if show_summary {
                                        span { class: "kanban-col-count", "{count}" }
                                    }
                                }
                                if loading {
                                    span {
                                        class: "kanban-skeleton kanban-skeleton-meta",
                                        "aria-hidden": "true",
                                    }
                                } else {
                                    span { class: "kanban-col-meta", "{avg_label}" }
                                }
                            }
                            if show_summary {
                                div { class: "lead-col-summary",
                                    p { class: "lead-col-summary-kicker", "In this stage" }
                                    if loading {
                                        span {
                                            class: "kanban-skeleton kanban-skeleton-summary",
                                            "aria-hidden": "true",
                                        }
                                    } else {
                                        p { class: "lead-col-summary-value", "{count}" }
                                    }
                                    div { class: "lead-col-summary-row",
                                        span { "Avg score" }
                                        if loading {
                                            span {
                                                class: "kanban-skeleton kanban-skeleton-meta",
                                                "aria-hidden": "true",
                                            }
                                        }
                                        if cards.is_empty() {
                                            strong { "{avg_value}" }
                                        }
                                    }
                                }
                            }
                            if loading {
                                KanbanSkeletonCards { cards: 3, detailed: true }
                            } else {
                                if cards.is_empty() {
                                    p { class: "kanban-empty", "No leads" }
                                }
                                for lead in cards {
                                    {
                                        let lead_id = lead.id.clone();
                                        let card_locked = locked_ids.iter().any(|row| row == &lead_id);
                                        let card_stages: Vec<String> = stages
                                            .iter()
                                            .filter(|stage| { **stage != "Converted" || lead.stage == "Converted" })
                                            .cloned()
                                            .collect();
                                        rsx! {
                                            LeadCard {
                                                key: "{lead_id}",
                                                lead: lead.clone(),
                                                locked: card_locked,
                                                stages: card_stages,
                                                on_open: move |id: String| on_open.call(id),
                                                on_drag_start: move |id: String| dragging.set(id),
                                                on_drag_end: move |_| {
                                                    dragging.set(String::new());
                                                    over_stage.set(String::new());
                                                },
                                                on_stage: {
                                                    let lead_id = lead_id.clone();
                                                    let current = lead.stage.clone();
                                                    move |next: String| {
                                                        if next == current {
                                                            return;
                                                        }
                                                        if next.eq_ignore_ascii_case("converted") {
                                                            on_error.call(leads_api::CONVERT_ON_LEAD.to_owned());
                                                            return;
                                                        }
                                                        let Some(token) = auth.session().map(|session| session.access_token) else {
                                                            on_error.call("Sign in to continue.".to_owned());
                                                            return;
                                                        };
                                                        move_lead_stage(token, counts, lead_id.clone(), next, on_error);
                                                    }
                                                },
                                            }
                                        }
                                    }
                                }
                            }
                            if let Some(handler) = on_add {
                                button {
                                    class: "kanban-add",
                                    r#type: "button",
                                    onclick: move |event: MouseEvent| {
                                        event.stop_propagation();
                                        handler.call(());
                                    },
                                    "{add_text}"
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
fn LeadCard(
    lead: BoardLead,
    locked: bool,
    stages: Vec<String>,
    on_open: EventHandler<String>,
    on_drag_start: EventHandler<String>,
    on_drag_end: EventHandler<()>,
    on_stage: EventHandler<String>,
) -> Element {
    let mut dragged = use_signal(|| false);
    let id = lead.id.clone();
    let name = lead.name();
    let mark = initials(&name);
    let interest = if lead.source.is_empty() {
        "No source".to_owned()
    } else {
        lead.source.clone()
    };
    let when = short_date(&lead.created_on);
    let rating_score = lead.score.clamp(0, 100);
    let rating_label = interest_level(rating_score);
    let rating_class = format!(
        "lead-chip lead-card-rating lead-card-rating-{}",
        interest_tone(rating_score)
    );
    let rating_title = if rating_score > 0 {
        format!("Interest rating: {rating_score}%")
    } else {
        "Interest rating: not rated yet".to_owned()
    };
    let fsw = lead.is_fsw;
    let captured = if lead.created_by_name.trim().is_empty() {
        "—".to_owned()
    } else {
        lead.created_by_name.clone()
    };
    let assigned = if lead.assignee_name.trim().is_empty() {
        "Unassigned".to_owned()
    } else {
        lead.assignee_name.clone()
    };

    rsx! {
        article {
            class: "kanban-card lead-card",
            draggable: if locked { "false" } else { "true" },
            tabindex: "0",
            aria_label: "{name}, {lead.stage}",
            onpointerdown: move |_: PointerEvent| dragged.set(false),
            onclick: {
                let id = id.clone();
                move |_| {
                    if *dragged.peek() {
                        dragged.set(false);
                        return;
                    }
                    on_open.call(id.clone());
                }
            },
            onkeydown: {
                let id = id.clone();
                move |event: KeyboardEvent| {
                    let key = event.key();
                    let is_space = matches!(&key, Key::Character(value) if value == " ");
                    if key == Key::Enter || is_space {
                        event.prevent_default();
                        on_open.call(id.clone());
                    }
                }
            },
            ondragstart: {
                let id = id.clone();
                move |event: DragEvent| {
                    if locked {
                        event.prevent_default();
                        return;
                    }
                    dragged.set(true);
                    let transfer = event.data_transfer();
                    let _ = transfer.set_data("text/plain", &id);
                    transfer.set_effect_allowed("move");
                    on_drag_start.call(id.clone());
                }
            },
            ondragend: move |_: DragEvent| on_drag_end.call(()),
            div { class: "lead-card-top",
                span { class: "lead-card-avatar", "aria-hidden": "true", "{mark}" }
                div { class: "lead-card-id",
                    strong { class: "lead-card-name", "{name}" }
                    p { class: "lead-card-interest", "{interest}" }
                }
            }
            div { class: "lead-card-chips",
                span { class: "{rating_class}", title: "{rating_title}", "{rating_label}" }
                span { class: "lead-chip", "{when}" }
            }
            p { class: "lead-card-meta", "Captured by: {captured}" }
            p { class: "lead-card-meta", "Assigned to: {assigned}" }
            if fsw {
                p { class: "lead-card-note", "FSW" }
            }
            select {
                class: "lead-card-stage",
                aria_label: "Move {name}",
                value: "{lead.stage}",
                disabled: locked,
                onclick: move |event: MouseEvent| event.stop_propagation(),
                onkeydown: move |event: KeyboardEvent| event.stop_propagation(),
                onchange: move |event: FormEvent| on_stage.call(event.value()),
                for option in stages {
                    option {
                        key: "{id}-{option}",
                        value: "{option}",
                        selected: option == lead.stage,
                        "{option}"
                    }
                }
            }
        }
    }
}

/// Placeholder cards shown inside a kanban column while its leads are loading.
/// `detailed` matches the taller lead cards used by Marketing and Sales Leads.
#[component]
pub fn KanbanSkeletonCards(#[props(default = 3)] cards: usize, #[props(default)] detailed: bool) -> Element {
    rsx! {
        for index in 0..cards {
            div {
                key: "skeleton-{index}",
                class: if detailed { "kanban-card lead-card kanban-skeleton-card" } else { "kanban-card kanban-skeleton-card" },
                "aria-hidden": "true",
                if detailed {
                    div { class: "lead-card-top",
                        span { class: "kanban-skeleton kanban-skeleton-avatar" }
                        div { class: "lead-card-id",
                            span { class: "kanban-skeleton kanban-skeleton-line is-title" }
                            span { class: "kanban-skeleton kanban-skeleton-line is-short" }
                        }
                    }
                    div { class: "lead-card-chips",
                        span { class: "kanban-skeleton kanban-skeleton-chip" }
                        span { class: "kanban-skeleton kanban-skeleton-chip" }
                    }
                    span { class: "kanban-skeleton kanban-skeleton-line" }
                    span { class: "kanban-skeleton kanban-skeleton-line is-short" }
                } else {
                    span { class: "kanban-skeleton kanban-skeleton-line is-title" }
                }
                span { class: "kanban-skeleton kanban-skeleton-select" }
            }
        }
    }
}
