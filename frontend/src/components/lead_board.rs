//! Shared lead kanban used by Marketing and Sales.

use dioxus::prelude::*;

use crate::components::avatar::Avatar;
use crate::components::record_table::badge_class;
use crate::hooks::use_auth::use_auth;
use crate::leads_api::{self, BoardLead};
use crate::state::LEAD_STAGES;

fn officer_tint(id: &str) -> usize {
    id.bytes().fold(0usize, |sum, byte| sum.wrapping_add(byte as usize))
}

fn move_lead_stage(
    token: String,
    counts: leads_api::NewLeadRefresh,
    id: String,
    stage: String,
    on_error: EventHandler<String>,
) {
    spawn(async move {
        match leads_api::patch_lead(&token, &id, serde_json::json!({ "stage": stage })).await {
            Ok(_) => counts.bump(),
            Err(error) => on_error.call(error.message),
        }
    });
}

/// Drag-and-drop lead columns. A drop or the stage menu patches the lead.
#[component]
pub fn LeadBoard(
    leads: Vec<BoardLead>,
    on_open: EventHandler<String>,
    on_error: EventHandler<String>,
) -> Element {
    let auth = use_auth();
    let counts = leads_api::use_new_lead_refresh();
    let stages: Vec<String> = LEAD_STAGES.iter().map(|stage| (*stage).to_owned()).collect();
    let mut dragging = use_signal(String::new);
    let mut over_stage = use_signal(String::new);

    rsx! {
        div { class: "kanban lead-kanban",
            for stage in stages.iter() {
                {
                    let stage_name = stage.clone();
                    let cards: Vec<_> = leads
                        .iter()
                        .filter(|lead| lead.stage == stage_name)
                        .cloned()
                        .collect();
                    let count = cards.len();
                    let drop_here = over_stage() == stage_name;
                    let stage_slug = stage_name.to_ascii_lowercase();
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
                                move |event: DragEvent| {
                                    event.prevent_default();
                                    let id = dragging().clone();
                                    let next = stage_name.clone();
                                    over_stage.set(String::new());
                                    dragging.set(String::new());
                                    if id.is_empty() {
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
                                strong { "{stage_name}" }
                                span { class: "kanban-col-count", "{count}" }
                            }
                            if cards.is_empty() {
                                p { class: "kanban-empty", "No leads" }
                            }
                            for lead in cards {
                                {
                                    let lead_id = lead.id.clone();
                                    let officer_name = if lead.assignee_name.is_empty() {
                                        "Unassigned".to_owned()
                                    } else {
                                        lead.assignee_name.clone()
                                    };
                                    let tint = officer_tint(&lead.assigned_to);
                                    rsx! {
                                        LeadCard {
                                            key: "{lead_id}",
                                            lead: lead.clone(),
                                            officer: officer_name,
                                            tint,
                                            stages: stages.clone(),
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
                    }
                }
            }
        }
    }
}

#[component]
fn LeadCard(
    lead: BoardLead,
    officer: String,
    tint: usize,
    stages: Vec<String>,
    on_open: EventHandler<String>,
    on_drag_start: EventHandler<String>,
    on_drag_end: EventHandler<()>,
    on_stage: EventHandler<String>,
) -> Element {
    let mut dragged = use_signal(|| false);
    let id = lead.id.clone();
    let name = lead.name();
    let stage_class = badge_class(&lead.stage);
    let interest = if lead.source.is_empty() {
        "No source".to_owned()
    } else {
        lead.source.clone()
    };

    rsx! {
        article {
            class: "kanban-card lead-card",
            draggable: "true",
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
                    dragged.set(true);
                    let transfer = event.data_transfer();
                    let _ = transfer.set_data("text/plain", &id);
                    transfer.set_effect_allowed("move");
                    on_drag_start.call(id.clone());
                }
            },
            ondragend: move |_: DragEvent| on_drag_end.call(()),
            div { class: "lead-card-top",
                strong { class: "lead-card-name", "{name}" }
                span { class: "{stage_class}", "{lead.stage}" }
            }
            p { class: "lead-card-interest", "{interest}" }
            p { class: "lead-card-meta", "Score {lead.score}" }
            div { class: "lead-card-foot",
                span { class: "lead-card-officer",
                    Avatar { name: officer.clone(), index: tint }
                    span { "{officer}" }
                }
            }
            select {
                class: "lead-card-stage",
                aria_label: "Move {name}",
                value: "{lead.stage}",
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
