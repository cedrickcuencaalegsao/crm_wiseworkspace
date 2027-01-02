//! Case officer schedule calendar on the sales dashboard.
//! The officer opens the slots automatic lead distribution may use.

use dioxus::prelude::*;

use crate::components::icons::{self, Icon};
use crate::hooks::use_auth::use_auth;
use crate::leads_api::{self, ScheduleSlots};

const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August",
    "September", "October", "November", "December",
];

fn parse_day(value: &str) -> Option<(i32, u32, u32)> {
    let mut parts = value.split('-');
    let y = parts.next()?.parse().ok()?;
    let m = parts.next()?.parse().ok()?;
    let d = parts.next()?.parse().ok()?;
    Some((y, m, d))
}

fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ => {
            if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 {
                29
            } else {
                28
            }
        }
    }
}

/// 0 = Sunday.
fn weekday(y: i32, m: u32, d: u32) -> u32 {
    let t = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y = if m < 3 { y - 1 } else { y };
    ((y + y / 4 - y / 100 + y / 400 + t[(m - 1) as usize] + d as i32).rem_euclid(7)) as u32
}

fn key(y: i32, m: u32, d: u32) -> String {
    format!("{y:04}-{m:02}-{d:02}")
}

fn month_bounds(y: i32, m: u32) -> (String, String) {
    (key(y, m, 1), key(y, m, days_in_month(y, m)))
}

fn shift_month(y: i32, m: u32, dir: i32) -> (i32, u32) {
    let total = y * 12 + m as i32 - 1 + dir;
    (total.div_euclid(12), (total.rem_euclid(12) + 1) as u32)
}

fn day_label(date: &str) -> String {
    match parse_day(date) {
        Some((y, m, d)) => format!("{} {d}, {y}", MONTHS[(m - 1) as usize]),
        None => date.to_owned(),
    }
}

#[component]
pub fn CaseOfficerScheduleCalendar() -> Element {
    let auth = use_auth();
    let today = leads_api::manila_today();
    let (ty, tm, _) = parse_day(&today).unwrap_or((2026, 12, 1));
    let mut month = use_signal(move || (ty, tm));
    let mut selected = use_signal(|| today.clone());
    let mut data = use_signal(ScheduleSlots::default);
    let mut draft = use_signal(Vec::<String>::new);
    let mut loaded = use_signal(|| false);
    let mut saving = use_signal(|| false);
    let mut notice = use_signal(String::new);
    let mut notice_error = use_signal(|| false);
    let mut reload = use_signal(|| 0u32);

    use_effect(move || {
        let _tick = reload();
        let (y, m) = month();
        let (from, to) = month_bounds(y, m);
        let Some(token) = auth.session().map(|session| session.access_token) else {
            return;
        };
        spawn(async move {
            match leads_api::fetch_schedule_slots(&token, &from, &to).await {
                Ok(body) => {
                    data.set(body);
                    loaded.set(true);
                }
                Err(message) => {
                    notice_error.set(true);
                    notice.set(message);
                    loaded.set(true);
                }
            }
        });
    });

    // Draft follows the saved slots of the selected day.
    let book = data();
    use_effect(move || {
        let selected = selected();
        let book = data();
        let starts: Vec<String> = book
            .slots
            .iter()
            .filter(|slot| slot.date == selected)
            .map(|slot| slot.start.clone())
            .collect();
        draft.set(starts);
    });

    let (y, m) = month();
    let first_weekday = weekday(y, m, 1);
    let count = days_in_month(y, m);
    let selected_now = selected();
    let today_now = if book.today.is_empty() { leads_api::manila_today() } else { book.today.clone() };
    let past = selected_now < today_now;

    let opened_on = |date: &str| -> usize { book.slots.iter().filter(|slot| slot.date == date).count() };
    let draft_now = draft();
    let before: Vec<_> = book.choices.iter().filter(|c| c.period == "before").cloned().collect();
    let after: Vec<_> = book.choices.iter().filter(|c| c.period == "after").cloned().collect();
    let before_open = before.iter().filter(|c| draft_now.contains(&c.start)).count();
    let after_open = after.iter().filter(|c| draft_now.contains(&c.start)).count();
    let total_open = draft_now.len();
    let booked: Vec<String> = book
        .slots
        .iter()
        .filter(|slot| slot.date == selected_now && slot.booked)
        .map(|slot| slot.start.clone())
        .collect();
    let saved: Vec<String> = book
        .slots
        .iter()
        .filter(|slot| slot.date == selected_now)
        .map(|slot| slot.start.clone())
        .collect();
    let mut sorted_draft = draft_now.clone();
    sorted_draft.sort();
    let mut sorted_saved = saved.clone();
    sorted_saved.sort();
    let dirty = sorted_draft != sorted_saved;

    let summary = if total_open >= 10 {
        format!("{total_open} of 10 schedules open")
    } else {
        format!("{total_open} of 10 schedules open. Open {} more.", 10 - total_open)
    };

    rsx! {
        section { class: "co-schedule",
            header { class: "co-schedule-head",
                div {
                    h2 { class: "co-schedule-title",
                        Icon { svg: icons::CALENDAR, size: 18 }
                        "My schedule slots"
                    }
                    p { class: "co-schedule-sub",
                        "Open 10 schedules: 5 before lunch (12:00 to 1:00) and 5 after. What you save becomes your schedule for that day and every day after it. New leads are placed only in slots you open."
                    }
                }
                div { class: "co-schedule-nav",
                    button {
                        class: "co-schedule-nav-btn",
                        r#type: "button",
                        aria_label: "Previous month",
                        onclick: move |_| {
                            let (y, m) = month();
                            month.set(shift_month(y, m, -1));
                        },
                        Icon { svg: icons::CHEVRON_LEFT, size: 16 }
                    }
                    span { class: "co-schedule-month", "{MONTHS[(m - 1) as usize]} {y}" }
                    button {
                        class: "co-schedule-nav-btn",
                        r#type: "button",
                        aria_label: "Next month",
                        onclick: move |_| {
                            let (y, m) = month();
                            month.set(shift_month(y, m, 1));
                        },
                        Icon { svg: icons::CHEVRON_RIGHT, size: 16 }
                    }
                }
            }
            div { class: "co-schedule-body",
                div { class: "co-schedule-month-grid", role: "grid",
                    for name in WEEKDAYS {
                        span { key: "wd-{name}", class: "co-schedule-wd", "{name}" }
                    }
                    for blank in 0..first_weekday {
                        span { key: "blank-{blank}", class: "co-schedule-blank" }
                    }
                    for d in 1..=count {
                        {
                            let date = key(y, m, d);
                            let opened = opened_on(&date);
                            let mut class = String::from("co-schedule-day");
                            if date == selected_now {
                                class.push_str(" is-selected");
                            }
                            if date == today_now {
                                class.push_str(" is-today");
                            }
                            if date < today_now {
                                class.push_str(" is-past");
                            }
                            if opened >= 10 {
                                class.push_str(" is-complete");
                            } else if opened > 0 {
                                class.push_str(" is-partial");
                            }
                            let label = if opened == 0 { String::new() } else { format!("{opened}/10") };
                            rsx! {
                                button {
                                    key: "{date}",
                                    class: "{class}",
                                    r#type: "button",
                                    onclick: {
                                        let date = date.clone();
                                        move |_| {
                                            selected.set(date.clone());
                                            notice.set(String::new());
                                        }
                                    },
                                    span { class: "co-schedule-day-num", "{d}" }
                                    span { class: "co-schedule-day-count", "{label}" }
                                }
                            }
                        }
                    }
                }
                div { class: "co-schedule-panel",
                    div { class: "co-schedule-panel-head",
                        h3 { class: "co-schedule-panel-title", "{day_label(&selected_now)}" }
                        span {
                            class: if total_open >= 10 { "co-schedule-progress is-complete" } else { "co-schedule-progress" },
                            "{summary}"
                        }
                    }
                    p { class: "co-schedule-split",
                        "Before lunch: {before_open} of 5 · After lunch: {after_open} of 5"
                    }
                    if !loaded() {
                        p { class: "co-schedule-note", "Loading schedule." }
                    }
                    for (title, group) in [("Before lunch", before.clone()), ("After lunch", after.clone())] {
                        div { key: "{title}", class: "co-schedule-group",
                            p { class: "co-schedule-group-title", "{title}" }
                            div { class: "co-schedule-slots",
                                for choice in group {
                                    {
                                        let open = draft_now.contains(&choice.start);
                                        let taken = booked.contains(&choice.start);
                                        let mut class = String::from("co-schedule-slot");
                                        if open { class.push_str(" is-open"); }
                                        if taken { class.push_str(" is-booked"); }
                                        let state = if taken { "Lead booked" } else if open { "Open" } else { "Closed" };
                                        let start = choice.start.clone();
                                        rsx! {
                                            button {
                                                key: "{choice.start}",
                                                class: "{class}",
                                                r#type: "button",
                                                disabled: past || taken,
                                                aria_pressed: open,
                                                onclick: move |_| {
                                                    let start = start.clone();
                                                    draft.with_mut(|list| {
                                                        if let Some(index) = list.iter().position(|s| s == &start) {
                                                            list.remove(index);
                                                        } else {
                                                            list.push(start);
                                                        }
                                                    });
                                                    notice.set(String::new());
                                                },
                                                span { class: "co-schedule-slot-time", "{choice.start} – {choice.end}" }
                                                span { class: "co-schedule-slot-state", "{state}" }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if past {
                        p { class: "co-schedule-note", "Past days cannot be changed." }
                    }
                    if !notice().is_empty() {
                        p {
                            class: if notice_error() { "co-schedule-note is-error" } else { "co-schedule-note is-ok" },
                            role: "status",
                            "{notice}"
                        }
                    }
                    div { class: "co-schedule-actions",
                        button {
                            class: "btn btn-secondary",
                            r#type: "button",
                            disabled: past || saving(),
                            onclick: {
                                let before = before.clone();
                                let after = after.clone();
                                let booked = booked.clone();
                                move |_| {
                                    // Preferred day: all 5 before lunch, and the first 5 after lunch.
                                    let mut next: Vec<String> = before.iter().map(|c| c.start.clone()).collect();
                                    next.extend(after.iter().take(5).map(|c| c.start.clone()));
                                    for slot in &booked {
                                        if !next.contains(slot) {
                                            next.push(slot.clone());
                                        }
                                    }
                                    draft.set(next);
                                    notice.set(String::new());
                                }
                            },
                            "Open 5 before and 5 after lunch"
                        }
                        button {
                            class: "btn btn-primary",
                            r#type: "button",
                            disabled: past || saving() || !dirty,
                            onclick: {
                                let date = selected_now.clone();
                                move |_| {
                                    let Some(token) = auth.session().map(|session| session.access_token) else {
                                        notice_error.set(true);
                                        notice.set("Sign in to continue.".into());
                                        return;
                                    };
                                    let date = date.clone();
                                    let starts = draft();
                                    saving.set(true);
                                    spawn(async move {
                                        match leads_api::save_schedule_slots(&token, &date, &starts).await {
                                            Ok(_) => {
                                                notice_error.set(false);
                                                let n = starts.len();
                                                notice.set(if n >= 10 {
                                                    format!("Saved {n} open schedules for this day and every day after it.")
                                                } else {
                                                    format!("Saved {n} open schedules for this day and every day after it. This is short of 10, and only these slots can receive leads.")
                                                });
                                                reload.with_mut(|tick| *tick += 1);
                                            }
                                            Err(message) => {
                                                notice_error.set(true);
                                                notice.set(message);
                                            }
                                        }
                                        saving.set(false);
                                    });
                                }
                            },
                            if saving() { "Saving…" } else { "Save slots" }
                        }
                    }
                }
            }
        }
    }
}
