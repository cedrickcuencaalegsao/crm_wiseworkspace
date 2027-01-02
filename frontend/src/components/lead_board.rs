//! Shared lead kanban used by Marketing and Sales.

use dioxus::prelude::*;

use crate::access::use_access;
use crate::components::icons::{self, Icon};
use crate::hooks::use_auth::use_auth;
use crate::leads_api::{self, BoardLead};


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
    spawn(async move {
        let result = if stage.eq_ignore_ascii_case("converted") {
            leads_api::convert_lead(&token, &id).await.map(|_| ())
        } else {
            leads_api::patch_lead(&token, &id, serde_json::json!({ "stage": stage }))
                .await
                .map(|_| ())
        };
        match result {
            Ok(_) => counts.bump(),
            Err(error) => on_error.call(error.message),
        }
    });
}

fn stage_icon(stage: &str) -> &'static str {
    match stage.to_ascii_lowercase().as_str() {
        "new" => icons::PENCIL,
        "contacted" => icons::PHONE,
        "under internal review" | "qualified" => icons::FILE_TEXT,
        "converted" => icons::USER,
        "lost" => icons::UNLINK,
        _ => icons::FILE_TEXT,
    }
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
    if value.is_empty() {
        return "No date".to_owned();
    }
    let date_part = value.get(..10).unwrap_or(value);
    let mut parts = date_part.split('-');
    if let (Some(year), Some(month), Some(day), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    {
        let month_name = match month {
            "01" => Some("Jan"),
            "02" => Some("Feb"),
            "03" => Some("Mar"),
            "04" => Some("Apr"),
            "05" => Some("May"),
            "06" => Some("Jun"),
            "07" => Some("Jul"),
            "08" => Some("Aug"),
            "09" => Some("Sep"),
            "10" => Some("Oct"),
            "11" => Some("Nov"),
            "12" => Some("Dec"),
            _ => None,
        };
        if let (Some(m), Ok(d)) = (month_name, day.parse::<u32>()) {
            return format!("{m} {d}, {year}");
        }
    }
    value.to_owned()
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

/// Drag-and-drop lead columns. A drop or the stage buttons patch the lead.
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
    let lookups = crate::lookups::use_lookups();
    let access = use_access();
    let can_edit_converted = access.manages_leads();
    let counts = leads_api::use_new_lead_refresh();
    let stages: Vec<String> = lookups.read().lead_stage_names();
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
                                    if !show_summary && !loading {
                                        span {
                                            class: "kanban-col-count sales-kanban-extra",
                                            title: "{count} leads in this stage",
                                            "aria-label": "{count} leads in this stage",
                                            "{count}"
                                        }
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
                                        let card_stages: Vec<String> = stages.clone();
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
    let rating_tone = interest_tone(rating_score);
    let rating_label = interest_level(rating_score);
    let rating_class = format!("lead-chip lead-card-rating lead-card-rating-{rating_tone}");
    let rating_title = if rating_score > 0 {
        format!("Interest rating: {rating_score}%")
    } else {
        "Interest rating: not rated yet".to_owned()
    };
    let fsw = lead.is_fsw;
    let owner_name = lead.created_by_name.trim().to_owned();
    let officer_name = lead.assignee_name.trim().to_owned();
    let officer_mark = if officer_name.is_empty() {
        "?".to_owned()
    } else {
        initials(&officer_name)
    };
    let officer_tip = if officer_name.is_empty() {
        "Case officer: Unassigned".to_owned()
    } else {
        format!("Case officer: {officer_name}")
    };
    let owner_mark = initials(&owner_name);
    let owner_tip = format!("Owner: {owner_name}");

    rsx! {
        article {
            class: "kanban-card lead-card",
            draggable: if locked { "false" } else { "true" },
            tabindex: "0",
            aria_label: "{name}, {lead.stage}",
            onpointerdown: move |_: PointerEvent| dragged.set(false),
            onclick: {
                let id = id.clone();
                move |_: MouseEvent| {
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
            div { class: "lead-card-head",
                div { class: "lead-card-chips",
                    if fsw {
                        span { class: "lead-chip lead-card-fsw", "FSW" }
                    }
                    if lead.deadline_flagged {
                        span { class: "lead-chip lead-deadline-flag", title: "Past its 3-day deadline", "Overdue" }
                    }
                }
                time { class: "lead-card-date", "{when}" }
            }
            div { class: "lead-card-top",
                span { class: "lead-card-avatar", "aria-hidden": "true", "{mark}" }
                div { class: "lead-card-id",
                    strong { class: "lead-card-name", "{name}" }
                    p { class: "lead-card-interest", "{interest}" }
                }
            }
            div { class: "lead-card-status-row",
                div { class: "lead-card-profiles",
                    if !owner_name.is_empty() {
                        span {
                            class: "lead-card-profile avatar avatar-purple",
                            title: "{owner_tip}",
                            "data-tooltip": "{owner_tip}",
                            aria_label: "{owner_tip}",
                            "{owner_mark}"
                        }
                    }
                    span {
                        class: "lead-card-profile avatar avatar-blue",
                        title: "{officer_tip}",
                        "data-tooltip": "{officer_tip}",
                        aria_label: "{officer_tip}",
                        "{officer_mark}"
                    }
                }
                span { class: "{rating_class}", title: "{rating_title}", "{rating_label}" }
            }
            if !locked {
                div { class: "lead-card-actions",
                    div { class: "lead-card-move-group",
                        for stage in stages.iter().filter(|stage| !stage.eq_ignore_ascii_case("lost")) {
                            {
                                let target = stage.clone();
                                let is_current = target.eq_ignore_ascii_case(&lead.stage);
                                let btn_class = if is_current {
                                    "lead-card-icon-btn is-active"
                                } else {
                                    "lead-card-icon-btn"
                                };
                                let tooltip = if is_current {
                                    format!("Current stage: {target}")
                                } else {
                                    format!("Move to {target}")
                                };
                                let icon_svg = stage_icon(&target);
                                rsx! {
                                    button {
                                        key: "{target}",
                                        r#type: "button",
                                        class: "{btn_class}",
                                        disabled: is_current,
                                        title: "{tooltip}",
                                        aria_label: "Move {name} to {target}",
                                        "aria-pressed": if is_current { "true" } else { "false" },
                                        onclick: move |event: MouseEvent| {
                                            event.stop_propagation();
                                            if !is_current {
                                                on_stage.call(target.clone());
                                            }
                                        },
                                        onkeydown: move |event: KeyboardEvent| event.stop_propagation(),
                                        Icon { svg: icon_svg, size: 14 }
                                    }
                                }
                            }
                        }
                    }
                    if let Some(lost_target) = stages
                        .iter()
                        .find(|stage| stage.eq_ignore_ascii_case("lost"))
                        .cloned()
                    {
                        {
                            let is_lost = lost_target.eq_ignore_ascii_case(&lead.stage);
                            let lost_class = if is_lost {
                                "lead-card-icon-btn is-danger is-active"
                            } else {
                                "lead-card-icon-btn is-danger"
                            };
                            rsx! {
                                button {
                                    r#type: "button",
                                    class: "{lost_class}",
                                    disabled: is_lost,
                                    title: if is_lost { "Current stage: Lost" } else { "Mark as Lost" },
                                    aria_label: "Mark {name} as Lost",
                                    "aria-pressed": if is_lost { "true" } else { "false" },
                                    onclick: move |event: MouseEvent| {
                                        event.stop_propagation();
                                        if !is_lost {
                                            on_stage.call(lost_target.clone());
                                        }
                                    },
                                    onkeydown: move |event: KeyboardEvent| event.stop_propagation(),
                                    Icon { svg: icons::UNLINK, size: 14 }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Placeholder cards shown inside a kanban column while its leads are loading.
/// `detailed` matches the taller lead cards used by Marketing and Sales Leads.
#[component]
pub fn KanbanSkeletonCards(
    #[props(default = 3)] cards: usize,
    #[props(default)] detailed: bool,
) -> Element {
    rsx! {
        for index in 0..cards {
            div {
                key: "skeleton-{index}",
                class: if detailed { "kanban-card lead-card kanban-skeleton-card" } else { "kanban-card kanban-skeleton-card" },
                "aria-hidden": "true",
                if detailed {
                    div { class: "lead-card-head",
                        span { class: "kanban-skeleton kanban-skeleton-chip" }
                        span { class: "kanban-skeleton kanban-skeleton-line is-short" }
                    }
                    div { class: "lead-card-top",
                        span { class: "kanban-skeleton kanban-skeleton-avatar" }
                        div { class: "lead-card-id",
                            span { class: "kanban-skeleton kanban-skeleton-line is-title" }
                            span { class: "kanban-skeleton kanban-skeleton-line is-short" }
                        }
                    }
                    span { class: "kanban-skeleton kanban-skeleton-line" }
                    span { class: "kanban-skeleton kanban-skeleton-line is-short" }
                } else {
                    span { class: "kanban-skeleton kanban-skeleton-line is-title" }
                }
            }
        }
    }
}
