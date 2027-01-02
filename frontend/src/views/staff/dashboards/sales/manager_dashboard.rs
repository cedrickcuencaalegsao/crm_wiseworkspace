//! Sales manager dashboard: every schedule the case officers opened, the
//! leads placed in those slots, and the manager's team tools.

use dioxus::prelude::*;

use crate::access::use_access;
use crate::components::icons::{self, Icon};
use crate::hooks::use_auth::{use_auth, AuthStatus};
use crate::leads_api::{self, TeamSchedule};
use crate::routes::Route;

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
        Some((y, m, d)) => {
            let wd = WEEKDAYS[weekday(y, m, d) as usize];
            format!("{wd}, {} {d}, {y}", MONTHS[(m - 1) as usize])
        }
        None => date.to_owned(),
    }
}

fn is_before_lunch(start: &str) -> bool {
    start < "12:00"
}

/// A booked lead's name. It links to the lead page the viewer is allowed to
/// open: the sales lead page, otherwise the marketing lead page, otherwise
/// plain text.
#[component]
fn SlotLead(id: String, name: String, sales: bool, marketing: bool) -> Element {
    if sales {
        rsx! {
            Link { class: "mgr-slot-lead", to: Route::SalesLead { id }, "{name}" }
        }
    } else if marketing {
        rsx! {
            Link { class: "mgr-slot-lead", to: Route::MarketingLead { id }, "{name}" }
        }
    } else {
        rsx! {
            span { class: "mgr-slot-lead", "{name}" }
        }
    }
}

fn end_of(start: &str) -> String {
    let mut parts = start.split(':');
    let h: u32 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    let m: u32 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    let total = h * 60 + m + 60;
    format!("{:02}:{:02}", total / 60, total % 60)
}

/// With calendar_only, only the case officer schedule calendar is drawn, so
/// another manager dashboard (the marketing manager's) can show the same calendar.
#[component]
pub fn ManagerDashboard(#[props(default)] calendar_only: bool) -> Element {
    let auth = use_auth();
    let access = use_access();
    let can_open_sales_lead = access.sales;
    let can_open_marketing_lead = access.marketing;
    let today = leads_api::manila_today();
    let (ty, tm, _) = parse_day(&today).unwrap_or((2026, 12, 1));
    let mut month = use_signal(move || (ty, tm));
    let mut selected = use_signal(|| today.clone());
    let mut data = use_signal(TeamSchedule::default);
    let mut loaded = use_signal(|| false);
    let mut error = use_signal(String::new);
    let mut officer_filter = use_signal(String::new);

    use_effect(move || {
        let (y, m) = month();
        let (from, to) = month_bounds(y, m);
        // An expired access token is still stored while the refresh is in
        // flight (Restoring). Wait for the refreshed token instead of sending
        // the expired one.
        if auth.status() != AuthStatus::SignedIn {
            return;
        }
        let Some(token) = auth.session().map(|session| session.access_token) else {
            error.set("Sign in to continue.".to_owned());
            loaded.set(true);
            return;
        };
        spawn(async move {
            match leads_api::fetch_team_schedule(&token, &from, &to).await {
                Ok(body) => {
                    data.set(body);
                    error.set(String::new());
                }
                Err(message) => error.set(message),
            }
            loaded.set(true);
        });
    });

    let book = data();
    let (y, m) = month();
    let first_weekday = weekday(y, m, 1);
    let count = days_in_month(y, m);
    let selected_now = selected();
    let today_now = if book.today.is_empty() { today.clone() } else { book.today.clone() };
    let filter = officer_filter();
    let target = if book.daily_target == 0 { 10 } else { book.daily_target };

    let visible_officers: Vec<_> = book
        .officers
        .iter()
        .filter(|officer| filter.is_empty() || officer.id == filter)
        .cloned()
        .collect();
    let visible_ids: Vec<String> = visible_officers.iter().map(|o| o.id.clone()).collect();

    // Selected day, per officer.
    struct DayRow {
        id: String,
        name: String,
        branch: String,
        absent: bool,
        before: Vec<leads_api::TeamSlot>,
        after: Vec<leads_api::TeamSlot>,
        open_leads: i64,
        overdue_leads: i64,
    }
    let rows: Vec<DayRow> = visible_officers
        .iter()
        .map(|officer| {
            let mut before = Vec::new();
            let mut after = Vec::new();
            for slot in book.slots.iter().filter(|s| s.staff_id == officer.id && s.date == selected_now) {
                if is_before_lunch(&slot.start) {
                    before.push(slot.clone());
                } else {
                    after.push(slot.clone());
                }
            }
            DayRow {
                id: officer.id.clone(),
                name: officer.name.clone(),
                branch: officer.branch.clone(),
                absent: book.absences.iter().any(|a| a.staff_id == officer.id && a.date == selected_now),
                before,
                after,
                open_leads: officer.open_leads,
                overdue_leads: officer.overdue_leads,
            }
        })
        .collect();

    let day_opened: usize = rows.iter().map(|r| r.before.len() + r.after.len()).sum();
    let day_booked: usize = rows
        .iter()
        .map(|r| r.before.iter().chain(r.after.iter()).filter(|s| s.booked).count())
        .sum();
    let day_short = rows
        .iter()
        .filter(|r| !r.absent && r.before.len() + r.after.len() < target as usize)
        .count();
    let day_none = rows
        .iter()
        .filter(|r| !r.absent && r.before.is_empty() && r.after.is_empty())
        .count();

    let overdue_visible: Vec<_> = book
        .overdue
        .iter()
        .filter(|lead| filter.is_empty() || lead.staff_id == filter)
        .cloned()
        .collect();
    let overdue_total: i64 = visible_officers.iter().map(|o| o.overdue_leads).sum::<i64>()
        + if filter.is_empty() {
            book.overdue.iter().filter(|l| l.staff_id.is_empty()).count() as i64
        } else {
            0
        };
    let open_total: i64 = visible_officers.iter().map(|o| o.open_leads).sum();
    // Engagements and follow-ups follow the case officer filter. With no
    // filter they cover every lead in the manager's branches, including
    // leads that are not assigned to a listed case officer.
    let engagements_total: i64 = if filter.is_empty() {
        book.engagements
    } else {
        visible_officers.iter().map(|o| o.engagements).sum()
    };
    let follow_ups_total: i64 = if filter.is_empty() {
        book.follow_ups
    } else {
        visible_officers.iter().map(|o| o.follow_ups).sum()
    };

    let scope = if book.all_branches { "all branches" } else { "your branch" };

    rsx! {
        section { class: if calendar_only { "mgr-page mgr-calendar-embed" } else { "page page--sales sales-page mgr-page" },
            if calendar_only {
                // Marketing manager dashboard: the same lead counts as the
                // sales manager dashboard, above the shared calendar.
                div { class: "mgr-stats mgr-stats-embed",
                    div { class: "mgr-stat",
                        span { class: "mgr-stat-label", "Engagements" }
                        span { class: "mgr-stat-value", "{engagements_total}" }
                        span { class: "mgr-stat-note", "Recorded on leads" }
                    }
                    div { class: if overdue_total > 0 { "mgr-stat is-alert" } else { "mgr-stat" },
                        span { class: "mgr-stat-label", "Overdue leads" }
                        span { class: "mgr-stat-value", "{overdue_total}" }
                        span { class: "mgr-stat-note", "Past the 3-day deadline" }
                    }
                    div { class: "mgr-stat",
                        span { class: "mgr-stat-label", "Follow-ups" }
                        span { class: "mgr-stat-value", "{follow_ups_total}" }
                        span { class: "mgr-stat-note", "Open leads to follow up" }
                    }
                }
                div { class: "mgr-embed-filter",
                    div { class: "mgr-filter",
                        label { r#for: "mgr-officer-embed", "Case officer" }
                        select {
                            id: "mgr-officer-embed",
                            value: "{filter}",
                            onchange: move |evt| officer_filter.set(evt.value()),
                            option { value: "", "All case officers" }
                            for officer in book.officers.iter() {
                                option { key: "{officer.id}", value: "{officer.id}", "{officer.name}" }
                            }
                        }
                    }
                }
            }
            if !calendar_only {
            div { class: "page-header mgr-head",
                div {
                    h1 { class: "page-title", "Sales manager" }
                    p { class: "page-sub",
                        "Schedules set by the case officers ({scope}), the leads placed in them, and team follow-up."
                    }
                }
                div { class: "mgr-filter",
                    label { r#for: "mgr-officer", "Case officer" }
                    select {
                        id: "mgr-officer",
                        value: "{filter}",
                        onchange: move |evt| officer_filter.set(evt.value()),
                        option { value: "", "All case officers" }
                        for officer in book.officers.iter() {
                            option { key: "{officer.id}", value: "{officer.id}", "{officer.name}" }
                        }
                    }
                }
            }

            }

            if !error().is_empty() {
                p { class: "co-schedule-note is-error", "{error}" }
            }

            if !calendar_only {
            div { class: "mgr-stats",
                div { class: "mgr-stat",
                    span { class: "mgr-stat-label", "Case officers" }
                    span { class: "mgr-stat-value", "{visible_officers.len()}" }
                }
                div { class: "mgr-stat",
                    span { class: "mgr-stat-label", "Slots open on {day_label(&selected_now)}" }
                    span { class: "mgr-stat-value", "{day_opened}" }
                }
                div { class: "mgr-stat",
                    span { class: "mgr-stat-label", "Leads placed in slots" }
                    span { class: "mgr-stat-value", "{day_booked}" }
                }
                div { class: if day_short > 0 { "mgr-stat is-warn" } else { "mgr-stat" },
                    span { class: "mgr-stat-label", "Officers short of {target} slots" }
                    span { class: "mgr-stat-value", "{day_short}" }
                    span { class: "mgr-stat-note", "{day_none} opened none" }
                }
                div { class: "mgr-stat",
                    span { class: "mgr-stat-label", "Open leads" }
                    span { class: "mgr-stat-value", "{open_total}" }
                }
                div { class: if overdue_total > 0 { "mgr-stat is-alert" } else { "mgr-stat" },
                    span { class: "mgr-stat-label", "Overdue leads" }
                    span { class: "mgr-stat-value", "{overdue_total}" }
                }
                div { class: "mgr-stat",
                    span { class: "mgr-stat-label", "Unassigned leads" }
                    span { class: "mgr-stat-value", "{book.unassigned_leads}" }
                }
                div { class: "mgr-stat",
                    span { class: "mgr-stat-label", "Proposals awaiting approval" }
                    span { class: "mgr-stat-value", "{book.pending_approvals}" }
                }
                div { class: "mgr-stat",
                    span { class: "mgr-stat-label", "Engagements" }
                    span { class: "mgr-stat-value", "{engagements_total}" }
                    span { class: "mgr-stat-note", "Recorded on leads" }
                }
                div { class: "mgr-stat",
                    span { class: "mgr-stat-label", "Follow-ups" }
                    span { class: "mgr-stat-value", "{follow_ups_total}" }
                    span { class: "mgr-stat-note", "Open leads to follow up" }
                }
            }

            }

            section { class: "co-schedule mgr-schedule",
                header { class: "co-schedule-head",
                    div {
                        h2 { class: "co-schedule-title",
                            Icon { svg: icons::CALENDAR, size: 18 }
                            "Case officer schedules"
                        }
                        p { class: "co-schedule-sub",
                            "Each case officer opens 10 schedules a day: 5 before lunch (12:00 to 1:00) and 5 after. Pick a day to see every officer's slots and the leads placed in them."
                        }
                    }
                    div { class: "co-schedule-nav",
                        button {
                            class: "co-schedule-nav-btn",
                            r#type: "button",
                            aria_label: "Previous month",
                            onclick: move |_| {
                                let (y, m) = month();
                                let (ny, nm) = shift_month(y, m, -1);
                                month.set((ny, nm));
                                selected.set(key(ny, nm, 1));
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
                                let (ny, nm) = shift_month(y, m, 1);
                                month.set((ny, nm));
                                selected.set(key(ny, nm, 1));
                            },
                            Icon { svg: icons::CHEVRON_RIGHT, size: 16 }
                        }
                        button {
                            class: "mgr-today-btn",
                            r#type: "button",
                            onclick: {
                                let today_now = today_now.clone();
                                move |_| {
                                    if let Some((ty, tm, _)) = parse_day(&today_now) {
                                        month.set((ty, tm));
                                    }
                                    selected.set(today_now.clone());
                                }
                            },
                            "Today"
                        }
                    }
                }
                div { class: "mgr-schedule-body",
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
                                let opened = book.slots.iter().filter(|s| s.date == date && visible_ids.contains(&s.staff_id)).count();
                                let booked = book.slots.iter().filter(|s| s.date == date && s.booked && visible_ids.contains(&s.staff_id)).count();
                                let officers_open = visible_ids.iter().filter(|id| book.slots.iter().any(|s| s.date == date && s.staff_id == **id)).count();
                                let mut class = String::from("co-schedule-day mgr-day");
                                if date == selected_now {
                                    class.push_str(" is-selected");
                                }
                                if date == today_now {
                                    class.push_str(" is-today");
                                }
                                if date < today_now {
                                    class.push_str(" is-past");
                                } else if !visible_ids.is_empty() {
                                    let full = visible_ids.iter().all(|id| {
                                        book.absences.iter().any(|a| a.staff_id == *id && a.date == date)
                                            || book.slots.iter().filter(|s| s.date == date && s.staff_id == *id).count() >= target as usize
                                    });
                                    class.push_str(if full { " is-complete" } else if opened > 0 { " is-partial" } else { "" });
                                }
                                let pick = date.clone();
                                rsx! {
                                    button {
                                        key: "day-{date}",
                                        class: "{class}",
                                        r#type: "button",
                                        title: "{officers_open} officers opened slots, {booked} leads placed",
                                        onclick: move |_| selected.set(pick.clone()),
                                        span { class: "co-schedule-day-num", "{d}" }
                                        span { class: "co-schedule-day-count",
                                            if opened > 0 { "{opened} open" } else { "" }
                                        }
                                        span { class: "mgr-day-booked",
                                            if booked > 0 { "{booked} placed" } else { "" }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    div { class: "mgr-day-panel",
                        div { class: "co-schedule-panel-head",
                            h3 { class: "co-schedule-panel-title", "{day_label(&selected_now)}" }
                            span { class: "co-schedule-split",
                                "{day_opened} slots open, {day_booked} with a lead"
                            }
                        }
                        if loaded() && rows.is_empty() {
                            p { class: "co-schedule-note",
                                if book.officers.is_empty() {
                                    "No active case officers in {scope}."
                                } else {
                                    "No case officer matches this filter."
                                }
                            }
                        }
                        div { class: "mgr-officers",
                            for row in rows {
                                {
                                    let opened = row.before.len() + row.after.len();
                                    let before_n = row.before.len();
                                    let after_n = row.after.len();
                                    let state = if row.absent {
                                        "Absent"
                                    } else if opened == 0 {
                                        "No slots opened"
                                    } else if opened < target as usize {
                                        "Short of 10"
                                    } else {
                                        "Complete"
                                    };
                                    let state_class = if row.absent {
                                        "mgr-state is-absent"
                                    } else if opened >= target as usize {
                                        "mgr-state is-complete"
                                    } else {
                                        "mgr-state is-short"
                                    };
                                    rsx! {
                                        article { key: "officer-{row.id}", class: "mgr-officer",
                                            header { class: "mgr-officer-head",
                                                div {
                                                    h4 { class: "mgr-officer-name", "{row.name}" }
                                                    span { class: "mgr-officer-meta",
                                                        "{row.branch} · {row.open_leads} open leads"
                                                        if row.overdue_leads > 0 {
                                                            span { class: "lead-deadline-flag", " {row.overdue_leads} overdue" }
                                                        }
                                                    }
                                                }
                                                div { class: "mgr-officer-counts",
                                                    span { class: "{state_class}", "{state}" }
                                                    span { class: "mgr-officer-split",
                                                        "{opened} of {target} · {before_n} before, {after_n} after lunch"
                                                    }
                                                }
                                            }
                                            div { class: "mgr-slot-groups",
                                                div { class: "mgr-slot-group",
                                                    p { class: "co-schedule-group-title", "Before lunch" }
                                                    if row.before.is_empty() {
                                                        p { class: "mgr-slot-empty", "None opened" }
                                                    }
                                                    ul { class: "mgr-slot-list",
                                                        for slot in row.before.iter() {
                                                            li {
                                                                key: "{row.id}-b-{slot.start}",
                                                                class: if slot.booked { "mgr-slot is-booked" } else { "mgr-slot" },
                                                                span { class: "mgr-slot-time", "{slot.start} to {end_of(&slot.start)}" }
                                                                if slot.booked {
                                                                    SlotLead {
                                                                        id: slot.lead_id.clone(),
                                                                        name: slot.lead_name.clone(),
                                                                        sales: can_open_sales_lead,
                                                                        marketing: can_open_marketing_lead,
                                                                    }
                                                                    if slot.deadline_flagged {
                                                                        span { class: "lead-deadline-flag", "Overdue" }
                                                                    }
                                                                } else {
                                                                    span { class: "mgr-slot-free", "Open" }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                                div { class: "mgr-slot-group",
                                                    p { class: "co-schedule-group-title", "After lunch" }
                                                    if row.after.is_empty() {
                                                        p { class: "mgr-slot-empty", "None opened" }
                                                    }
                                                    ul { class: "mgr-slot-list",
                                                        for slot in row.after.iter() {
                                                            li {
                                                                key: "{row.id}-a-{slot.start}",
                                                                class: if slot.booked { "mgr-slot is-booked" } else { "mgr-slot" },
                                                                span { class: "mgr-slot-time", "{slot.start} to {end_of(&slot.start)}" }
                                                                if slot.booked {
                                                                    SlotLead {
                                                                        id: slot.lead_id.clone(),
                                                                        name: slot.lead_name.clone(),
                                                                        sales: can_open_sales_lead,
                                                                        marketing: can_open_marketing_lead,
                                                                    }
                                                                    if slot.deadline_flagged {
                                                                        span { class: "lead-deadline-flag", "Overdue" }
                                                                    }
                                                                } else {
                                                                    span { class: "mgr-slot-free", "Open" }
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
                    }
                }
            }

            if !calendar_only {
            div { class: "mgr-lower",
                section { class: "mgr-block",
                    div { class: "co-schedule-panel-head",
                        h2 { class: "co-schedule-title", "Team caseload and results" }
                        Link { class: "mgr-link", to: Route::LeadManagementCoAssignmentCount {}, "Assignment counts" }
                    }
                    div { class: "mgr-table-wrap",
                        table { class: "mgr-table",
                            thead {
                                tr {
                                    th { "Case officer" }
                                    th { "Branch" }
                                    th { "Open leads" }
                                    th { "Overdue" }
                                    th { "Converted" }
                                    th { "Clients" }
                                    th { "Slots open today" }
                                }
                            }
                            tbody {
                                for officer in visible_officers.iter() {
                                    {
                                        let today_open = book.slots.iter().filter(|s| s.staff_id == officer.id && s.date == today_now).count();
                                        let absent_today = book.absences.iter().any(|a| a.staff_id == officer.id && a.date == today_now);
                                        rsx! {
                                            tr { key: "team-{officer.id}",
                                                td { "{officer.name}" }
                                                td { "{officer.branch}" }
                                                td { "{officer.open_leads}" }
                                                td {
                                                    if officer.overdue_leads > 0 {
                                                        span { class: "lead-deadline-flag", "{officer.overdue_leads}" }
                                                    } else {
                                                        "0"
                                                    }
                                                }
                                                td { "{officer.converted_leads}" }
                                                td { "{officer.clients}" }
                                                td {
                                                    if absent_today { "Absent" } else { "{today_open} of {target}" }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        if loaded() && visible_officers.is_empty() {
                            p { class: "co-schedule-note", "No case officers to show." }
                        }
                    }
                }

                section { class: "mgr-block",
                    div { class: "co-schedule-panel-head",
                        h2 { class: "co-schedule-title", "Overdue leads" }
                        Link { class: "mgr-link", to: Route::LeadManagementReassignment {}, "Reassign a lead" }
                    }
                    p { class: "co-schedule-sub",
                        "Leads still open more than 3 days after they were assigned or created."
                    }
                    if loaded() && overdue_visible.is_empty() {
                        p { class: "co-schedule-note", "No overdue leads." }
                    }
                    ul { class: "mgr-overdue",
                        for lead in overdue_visible.iter() {
                            li { key: "overdue-{lead.id}", class: "mgr-overdue-row",
                                div {
                                    Link { class: "mgr-slot-lead", to: Route::SalesLead { id: lead.id.clone() }, "{lead.name}" }
                                    span { class: "mgr-officer-meta", " {lead.lead_no} · {lead.officer_name}" }
                                }
                                span { class: "mgr-overdue-due", "Due {lead.deadline_at}" }
                            }
                        }
                    }
                }
            }

            section { class: "mgr-block mgr-tools",
                h2 { class: "co-schedule-title", "Manager tools" }
                div { class: "mgr-tool-list",
                    Link { class: "mgr-tool", to: Route::SalesApprovals {},
                        span { class: "mgr-tool-name", "Approvals" }
                        span { class: "mgr-tool-sub", "{book.pending_approvals} proposals awaiting approval" }
                    }
                    Link { class: "mgr-tool", to: Route::SalesRankings {},
                        span { class: "mgr-tool-name", "Team rankings" }
                        span { class: "mgr-tool-sub", "Case officers by converted leads and clients" }
                    }
                    Link { class: "mgr-tool", to: Route::LeadManagementReassignment {},
                        span { class: "mgr-tool-name", "Lead reassignment" }
                        span { class: "mgr-tool-sub", "Move a lead to another case officer" }
                    }
                    Link { class: "mgr-tool", to: Route::LeadManagementUnassigned {},
                        span { class: "mgr-tool-name", "Unassigned leads" }
                        span { class: "mgr-tool-sub", "{book.unassigned_leads} leads without a case officer" }
                    }
                    Link { class: "mgr-tool", to: Route::LeadManagementCoAssignmentCount {},
                        span { class: "mgr-tool-name", "CO assignment count" }
                        span { class: "mgr-tool-sub", "Leads assigned per case officer" }
                    }
                    Link { class: "mgr-tool", to: Route::LeadManagementCoEngagementCount {},
                        span { class: "mgr-tool-name", "CO engagement count" }
                        span { class: "mgr-tool-sub", "Engagements recorded per case officer" }
                    }
                    Link { class: "mgr-tool", to: Route::SalesAppointments {},
                        span { class: "mgr-tool-name", "Appointments" }
                        span { class: "mgr-tool-sub", "Lead appointments on the calendar" }
                    }
                    Link { class: "mgr-tool", to: Route::SalesLeads {},
                        span { class: "mgr-tool-name", "Leads" }
                        span { class: "mgr-tool-sub", "All leads and their deadlines" }
                    }
                }
            }
            }
        }
    }
}
