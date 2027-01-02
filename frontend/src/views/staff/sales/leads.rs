use dioxus::prelude::*;

use crate::access::use_access;
use crate::components::avatar::Avatar;
use crate::components::bar_chart::BarChart;
use crate::components::buttons::{PrimaryButton, SecondaryButton};
use crate::components::calendar::{hour_later, CalEvent, CalendarView};
use crate::components::funnel_chart::{FunnelChart, FunnelStage};
use crate::components::icons;
use crate::components::lead_board::LeadBoard;
use crate::components::line_chart::{format_compact_number, ChartSeries};
use crate::components::page_toolbar::PageToolbar;
use crate::components::portal_form::{AreaField, CheckField, Notice, SelectField, TextField};
use crate::components::record_table::{Cell, FilterBar, LeadActionBar, RecordTable, TableRow};
use crate::components::stat_card::{StatAccent, StatCard};
use crate::components::topbar::use_shell_search;
use crate::hooks::use_auth::use_auth;
use crate::routes::Route;
use crate::state::{restore_order, use_workspace, CalendarItem, Lead};

fn officers(ws: &crate::state::Workspace) -> Vec<(String, String)> {
    let mut people = vec![("".into(), "Unassigned".into())];
    people.extend(ws.people("case_officer"));
    people
}

fn looks_like_email(value: &str) -> bool {
    let value = value.trim();
    if value.contains(' ') {
        return false;
    }
    let Some((local, domain)) = value.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && !domain.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
}

/// How many officer faces show before the rest collapse into +N.
const OFFICER_FACES: usize = 4;

struct ActiveOfficer {
    id: String,
    name: String,
}

/// Case officers who still have an open lead on the board.
fn active_officers(leads: &[crate::leads_api::BoardLead]) -> Vec<ActiveOfficer> {
    let mut seen = Vec::new();
    let mut officers = Vec::new();
    for lead in leads {
        if lead.assigned_to.is_empty() || lead.stage == "Converted" || lead.stage == "Lost" {
            continue;
        }
        if seen.iter().any(|id: &String| id == &lead.assigned_to) {
            continue;
        }
        seen.push(lead.assigned_to.clone());
        let name = if lead.assignee_name.is_empty() {
            "Case officer".to_owned()
        } else {
            lead.assignee_name.clone()
        };
        officers.push(ActiveOfficer {
            id: lead.assigned_to.clone(),
            name,
        });
    }
    officers
}

fn local_duplicates(
    leads: &[crate::leads_api::BoardLead],
    email: &str,
    phone: &str,
) -> Vec<String> {
    let email = email.trim().to_ascii_lowercase();
    let phone = phone.trim().to_owned();
    leads
        .iter()
        .filter(|lead| {
            (!email.is_empty() && lead.email.to_ascii_lowercase() == email)
                || (!phone.is_empty() && lead.phone == phone)
        })
        .map(|lead| lead.lead_no.clone())
        .collect()
}


fn lead_matches(lead: &crate::leads_api::BoardLead, query: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    let needle = query.to_ascii_lowercase();
    lead.name().to_ascii_lowercase().contains(&needle)
        || lead.source.to_ascii_lowercase().contains(&needle)
}

const LEAD_STAT_IDS: &[&str] = &["open-leads", "average-score", "unassigned", "converted"];
const LEAD_STAT_ORDER_KEY: &str = "wise.leads.statOrder";

fn lead_stat_storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

fn read_lead_stat_order() -> Option<String> {
    lead_stat_storage()?.get_item(LEAD_STAT_ORDER_KEY).ok()?
}

fn save_lead_stat_order(order: &[&str]) {
    if let Some(storage) = lead_stat_storage() {
        let _ = storage.set_item(LEAD_STAT_ORDER_KEY, &order.join(","));
    }
}

fn move_lead_stat(order: &mut Vec<&'static str>, from: &str, to: &str) {
    let from_index = order.iter().position(|id| *id == from);
    let to_index = order.iter().position(|id| *id == to);
    if let (Some(from_index), Some(to_index)) = (from_index, to_index) {
        if from_index != to_index {
            let moved = order.remove(from_index);
            order.insert(to_index, moved);
        }
    }
}

fn shift_lead_stat(order: &mut Vec<&'static str>, id: &str, step: i32) {
    if let Some(index) = order.iter().position(|current| *current == id) {
        let target = index as i64 + step as i64;
        if target >= 0 && (target as usize) < order.len() {
            order.swap(index, target as usize);
        }
    }
}

struct LeadStat {
    id: &'static str,
    title: &'static str,
    value: String,
    icon: &'static str,
    accent: StatAccent,
}

// ---------------------------------------------------------------------------
// Lead profile: interest rating, editable lead information, and proposal
// ---------------------------------------------------------------------------

/// Pushes a temporary floating toast and clears it after 6 seconds.
fn push_profile_toast(
    mut toasts: Signal<Vec<crate::live::LiveToast>>,
    mut seq: Signal<u64>,
    title: &str,
    body: String,
) {
    let next_id = seq.peek().wrapping_add(1);
    seq.set(next_id);
    let toast_id = format!("lead-profile-toast-{next_id}");
    toasts.with_mut(|rows: &mut Vec<crate::live::LiveToast>| {
        rows.insert(
            0,
            crate::live::LiveToast {
                id: toast_id.clone(),
                title: title.to_owned(),
                body,
                link: String::new(),
            },
        );
    });
    spawn(async move {
        gloo_timers::future::TimeoutFuture::new(6_000).await;
        toasts.with_mut(|rows: &mut Vec<crate::live::LiveToast>| {
            rows.retain(|row: &crate::live::LiveToast| row.id != toast_id);
        });
    });
}

/// Interest level label for a 0-100 lead rating.
fn interest_level(score: i32) -> &'static str {
    match score {
        i32::MIN..=0 => "Not rated",
        1..=39 => "Cold",
        40..=69 => "Warm",
        _ => "Hot",
    }
}
fn interest_tone(score: i32) -> &'static str {
    match score {
        i32::MIN..=0 => "none",
        1..=39 => "cold",
        40..=69 => "warm",
        _ => "hot",
    }
}
const INTEREST_PRESETS: [(i32, &str); 3] = [(25, "Cold"), (55, "Warm"), (90, "Hot")];

/// 0-100% lead rating based on the lead's interest.
#[component]
fn LeadRatingCard(
    lead_id: Signal<String>,
    score: i32,
    locked: bool,
    on_saved: EventHandler<crate::leads_api::LeadRecord>,
) -> Element {
    let auth = use_auth();
    let toasts = crate::live::use_toasts();
    let toast_seq = use_signal(|| 0u64);
    let mut draft = use_signal(|| score.clamp(0, 100));
    let mut saving = use_signal(|| false);
    let mut loaded = use_signal(|| score);

    // Follow the stored score when the lead loads or changes elsewhere.
    use_effect(use_reactive!(|score| {
        if loaded() != score {
            loaded.set(score);
            draft.set(score.clamp(0, 100));
        }
    }));

    let value = draft();
    let dirty = value != score.clamp(0, 100);
    let save = move |_| {
        if saving() || locked {
            return;
        }
        let Some(token) = auth.session().map(|session| session.access_token) else {
            push_profile_toast(
                toasts,
                toast_seq,
                "Not signed in",
                "Sign in to continue.".to_owned(),
            );
            return;
        };
        let id = lead_id();
        let rating = draft().clamp(0, 100);
        saving.set(true);
        spawn(async move {
            match crate::leads_api::patch_lead(&token, &id, serde_json::json!({ "score": rating }))
                .await
            {
                Ok(saved) => {
                    push_profile_toast(
                        toasts,
                        toast_seq,
                        "Lead rating saved",
                        format!("{}% · {}", saved.score, interest_level(saved.score)),
                    );
                    on_saved.call(saved);
                }
                Err(error) => {
                    push_profile_toast(toasts, toast_seq, "Rating not saved", error.message);
                }
            }
            saving.set(false);
        });
    };

    rsx! {
        div { class: "card lw-card lw-rating-card",
            div { class: "lw-card-head",
                div { class: "lw-card-title",
                    span { class: "lw-card-icon",
                        icons::Icon { svg: icons::GAUGE, size: 16 }
                    }
                    div { class: "lw-card-copy",
                        h3 { class: "lw-card-name", "Lead rating" }
                        p { class: "lw-card-sub", "Based on how interested this lead is." }
                    }
                }
                span { class: "lw-pill lw-rating-{interest_tone(value)}",
                    if value > 0 {
                        "{interest_level(value)} · {value}%"
                    } else {
                        "Not rated"
                    }
                }
            }
            div { class: "lw-rating-body",
                div { class: "lw-rating-track",
                    input {
                        class: "lead-rating-slider lw-rating-slider lw-rating-slider-{interest_tone(value)}",
                        r#type: "range",
                        min: "0",
                        max: "100",
                        step: "1",
                        value: "{value}",
                        disabled: locked || saving(),
                        "aria-label": "Lead rating from 0 to 100 percent",
                        style: "--lead-rating-fill: {value}%;",
                        oninput: move |e: FormEvent| {
                            if let Ok(next) = e.value().parse::<i32>() {
                                draft.set(next.clamp(0, 100));
                            }
                        },
                    }
                    div { class: "lw-rating-scale", "aria-hidden": "true",
                        span { "0%" }
                        span { "50%" }
                        span { "100%" }
                    }
                }
                label { class: "lw-rating-number",
                    input {
                        r#type: "number",
                        min: "0",
                        max: "100",
                        value: "{value}",
                        disabled: locked || saving(),
                        "aria-label": "Lead rating percent",
                        oninput: move |e: FormEvent| {
                            if let Ok(next) = e.value().parse::<i32>() {
                                draft.set(next.clamp(0, 100));
                            }
                        },
                    }
                    span { "%" }
                }
            }
            div { class: "lw-rating-foot",
                div {
                    class: "lw-seg",
                    role: "group",
                    "aria-label": "Interest level",
                    for (preset , label) in INTEREST_PRESETS.iter() {
                        button {
                            key: "{preset}",
                            class: if interest_tone(value) == interest_tone(*preset) && value > 0 { "lw-seg-btn lw-seg-{interest_tone(*preset)} is-active" } else { "lw-seg-btn lw-seg-{interest_tone(*preset)}" },
                            r#type: "button",
                            disabled: locked || saving(),
                            "aria-pressed": if interest_tone(value) == interest_tone(*preset) && value > 0 { "true" } else { "false" },
                            onclick: {
                                let preset = *preset;
                                move |_| draft.set(preset)
                            },
                            span { class: "lw-seg-dot", "aria-hidden": "true" }
                            "{label}"
                            span { class: "lw-seg-pct", "{preset}%" }
                        }
                    }
                }
                div { class: "lw-rating-save",
                    if dirty {
                        span { class: "lw-unsaved", "Unsaved change" }
                    }
                    PrimaryButton {
                        class: "lw-btn".to_owned(),
                        disabled: locked || saving() || !dirty,
                        onclick: save,
                        if saving() {
                            "Saving..."
                        } else {
                            "Save rating"
                        }
                    }
                }
            }
        }
    }
}

#[derive(Clone, PartialEq, Default)]
struct LeadEditDraft {
    first_name: String,
    middle_name: String,
    last_name: String,
    email: String,
    phone: String,
    source: String,
    interest: String,
    partner_institution_id: String,
    nationality_country_id: String,
    residence_country_id: String,
    preferred_language: String,
    timezone: String,
    home_address: String,
}

impl LeadEditDraft {
    fn from_record(row: &crate::leads_api::LeadRecord) -> Self {
        Self {
            first_name: row.first_name.clone(),
            middle_name: row.middle_name.clone(),
            last_name: row.last_name.clone(),
            email: row.email.clone(),
            phone: row.phone.clone(),
            source: row.source.clone(),
            interest: row.interest.clone(),
            partner_institution_id: row.partner_institution_id.clone(),
            nationality_country_id: row.nationality_country_id.clone(),
            residence_country_id: row.residence_country_id.clone(),
            preferred_language: row.preferred_language.clone(),
            timezone: row.timezone.clone(),
            home_address: row.home_address.clone(),
        }
    }
}


fn choices_with_current(list: &[&str], current: &str, empty: &str) -> Vec<(String, String)> {
    let mut out = vec![(String::new(), empty.to_owned())];
    for item in list {
        out.push(((*item).to_owned(), (*item).to_owned()));
    }
    let current = current.trim();
    if !current.is_empty() && !list.contains(&current) {
        out.push((current.to_owned(), current.to_owned()));
    }
    out
}

/// "Edit information" tab: case officer edits of the lead information, grouped
/// into contact, interest, and location sections.
#[component]
fn LeadInfoEditor(
    lead_id: Signal<String>,
    record: crate::leads_api::LeadRecord,
    locked: bool,
    on_saved: EventHandler<crate::leads_api::LeadRecord>,
    on_done: EventHandler<()>,
) -> Element {
    let auth = use_auth();
    let lookups = crate::lookups::use_lookups();
    let toasts = crate::live::use_toasts();
    let toast_seq = use_signal(|| 0u64);
    let mut saving = use_signal(|| false);
    let mut draft = use_signal(|| LeadEditDraft::from_record(&record));
    let mut baseline = use_signal(|| LeadEditDraft::from_record(&record));
    let mut countries = use_signal(Vec::<crate::leads_api::CountryOption>::new);
    let mut partners = use_signal(Vec::<crate::leads_api::PartnerOption>::new);
    let mut loaded_for = use_signal(String::new);

    let record_key = format!("{}|{}", record.id, record.updated_at);
    let snapshot = record.clone();
    // Follow the stored lead when it changes elsewhere, unless this form has
    // unsaved edits (for example while the rating is saved on another tab).
    use_effect(use_reactive!(|record_key| {
        if loaded_for() != record_key {
            loaded_for.set(record_key.clone());
            let next = LeadEditDraft::from_record(&snapshot);
            if *draft.peek() == *baseline.peek() {
                draft.set(next.clone());
            }
            baseline.set(next);
        }
    }));

    use_effect(move || {
        let Some(token) = auth.session().map(|session| session.access_token) else {
            return;
        };
        spawn(async move {
            if let Ok(rows) = crate::leads_api::fetch_countries(&token).await {
                countries.set(rows);
            }
            let mut all = Vec::new();
            for kind in ["school", "company"] {
                if let Ok(rows) = crate::leads_api::fetch_partners(&token, kind, "").await {
                    all.extend(rows);
                }
            }
            partners.set(all);
        });
    });

    let current = draft();
    let dirty = current != baseline();
    let mut country_options = vec![(String::new(), "Not set".to_owned())];
    for country in countries() {
        country_options.push((country.id.clone(), country.name.clone()));
    }
    let mut partner_options = vec![(String::new(), "No partner".to_owned())];
    for partner in partners() {
        let kind = match partner.kind.as_str() {
            "school" => "School",
            "company" => "Company",
            other => other,
        };
        partner_options.push((partner.id.clone(), format!("{} ({kind})", partner.name)));
    }
    if !current.partner_institution_id.is_empty()
        && !partner_options
            .iter()
            .any(|(id, _)| id == &current.partner_institution_id)
    {
        partner_options.push((
            current.partner_institution_id.clone(),
            shown_partner(&record.partner_name, &record.partner_kind),
        ));
    }
    let mut source_options = lookups.read().lead_source_options();
    if !current.source.is_empty() && !source_options.iter().any(|(id, _)| id == &current.source) {
        source_options.push((current.source.clone(), current.source.clone()));
    }
    let language_choices: Vec<String> = lookups
        .read()
        .choices("language")
        .into_iter()
        .map(|(code, _)| code)
        .collect();
    let timezone_choices: Vec<String> = lookups
        .read()
        .choices("timezone")
        .into_iter()
        .map(|(code, _)| code)
        .collect();
    let language_options = choices_with_current(
        &language_choices.iter().map(String::as_str).collect::<Vec<_>>(),
        &current.preferred_language,
        "Not set",
    );
    let timezone_options = choices_with_current(
        &timezone_choices.iter().map(String::as_str).collect::<Vec<_>>(),
        &current.timezone,
        "Not set",
    );

    let save = move |_| {
        if saving() || locked {
            return;
        }
        let next = draft();
        if next.first_name.trim().is_empty() || next.last_name.trim().is_empty() {
            push_profile_toast(
                toasts,
                toast_seq,
                "Check the lead",
                "First name and last name are required.".to_owned(),
            );
            return;
        }
        if !next.email.contains('@') {
            push_profile_toast(
                toasts,
                toast_seq,
                "Check the lead",
                "Enter a valid email.".to_owned(),
            );
            return;
        }
        let Some(token) = auth.session().map(|session| session.access_token) else {
            push_profile_toast(
                toasts,
                toast_seq,
                "Not signed in",
                "Sign in to continue.".to_owned(),
            );
            return;
        };
        let id = lead_id();
        let body = serde_json::json!({
            "first_name": next.first_name.trim(),
            "middle_name": next.middle_name.trim(),
            "last_name": next.last_name.trim(),
            "email": next.email.trim(),
            "phone": next.phone.trim(),
            "source": next.source,
            "interest": next.interest.trim(),
            "partner_institution_id": next.partner_institution_id,
            "nationality_country_id": next.nationality_country_id,
            "residence_country_id": next.residence_country_id,
            "preferred_language": next.preferred_language,
            "timezone": next.timezone,
            "home_address": next.home_address.trim(),
        });
        saving.set(true);
        spawn(async move {
            match crate::leads_api::patch_lead(&token, &id, body).await {
                Ok(saved) => {
                    let stored = LeadEditDraft::from_record(&saved);
                    draft.set(stored.clone());
                    baseline.set(stored);
                    push_profile_toast(
                        toasts,
                        toast_seq,
                        "Lead information saved",
                        format!("{} was updated.", saved.name()),
                    );
                    on_saved.call(saved);
                    on_done.call(());
                }
                Err(error) => {
                    push_profile_toast(toasts, toast_seq, "Lead not saved", error.message);
                }
            }
            saving.set(false);
        });
    };

    rsx! {
        div { class: "card lw-card lw-edit-card",
            div { class: "lw-card-head",
                div { class: "lw-card-title",
                    span { class: "lw-card-icon",
                        icons::Icon { svg: icons::SLIDERS_HORIZONTAL, size: 16 }
                    }
                    div { class: "lw-card-copy",
                        h3 { class: "lw-card-name", "Edit information" }
                        p { class: "lw-card-sub",
                            if locked {
                                "This converted lead is read-only."
                            } else {
                                "Update the lead's contact, interest, and location details."
                            }
                        }
                    }
                }
                if dirty {
                    span { class: "lw-unsaved", "Unsaved changes" }
                }
            }
            fieldset { class: "lw-edit-groups", disabled: locked || saving(),
                div { class: "lw-group",
                    p { class: "lw-group-title", "Contact & identity" }
                    div { class: "portal-form lw-grid-3",
                        TextField {
                            label: "First name".to_owned(),
                            value: current.first_name.clone(),
                            on_input: move |v: String| draft.with_mut(|d: &mut LeadEditDraft| d.first_name = v),
                        }
                        TextField {
                            label: "Middle name".to_owned(),
                            value: current.middle_name.clone(),
                            on_input: move |v: String| draft.with_mut(|d: &mut LeadEditDraft| d.middle_name = v),
                        }
                        TextField {
                            label: "Last name".to_owned(),
                            value: current.last_name.clone(),
                            on_input: move |v: String| draft.with_mut(|d: &mut LeadEditDraft| d.last_name = v),
                        }
                    }
                    div { class: "portal-form lw-grid-2",
                        TextField {
                            label: "Email".to_owned(),
                            value: current.email.clone(),
                            input_type: "email".to_owned(),
                            on_input: move |v: String| draft.with_mut(|d: &mut LeadEditDraft| d.email = v),
                        }
                        TextField {
                            label: "Phone".to_owned(),
                            value: current.phone.clone(),
                            input_type: "tel".to_owned(),
                            on_input: move |v: String| draft.with_mut(|d: &mut LeadEditDraft| d.phone = v),
                        }
                    }
                }
                div { class: "lw-group",
                    p { class: "lw-group-title", "Interest & partner" }
                    div { class: "portal-form lw-grid-3",
                        SelectField {
                            label: "Source".to_owned(),
                            value: current.source.clone(),
                            options: source_options,
                            on_input: move |v: String| draft.with_mut(|d: &mut LeadEditDraft| d.source = v),
                        }
                        TextField {
                            label: "Interest / program".to_owned(),
                            value: current.interest.clone(),
                            on_input: move |v: String| draft.with_mut(|d: &mut LeadEditDraft| d.interest = v),
                        }
                        SelectField {
                            label: "Partner".to_owned(),
                            value: current.partner_institution_id.clone(),
                            options: partner_options,
                            on_input: move |v: String| {
                                draft.with_mut(|d: &mut LeadEditDraft| d.partner_institution_id = v)
                            },
                        }
                    }
                }
                div { class: "lw-group",
                    p { class: "lw-group-title", "Location & preferences" }
                    div { class: "portal-form lw-grid-2",
                        SelectField {
                            label: "Nationality".to_owned(),
                            value: current.nationality_country_id.clone(),
                            options: country_options.clone(),
                            on_input: move |v: String| {
                                draft.with_mut(|d: &mut LeadEditDraft| d.nationality_country_id = v)
                            },
                        }
                        SelectField {
                            label: "Residence".to_owned(),
                            value: current.residence_country_id.clone(),
                            options: country_options,
                            on_input: move |v: String| draft.with_mut(|d: &mut LeadEditDraft| d.residence_country_id = v),
                        }
                        SelectField {
                            label: "Language".to_owned(),
                            value: current.preferred_language.clone(),
                            options: language_options,
                            on_input: move |v: String| draft.with_mut(|d: &mut LeadEditDraft| d.preferred_language = v),
                        }
                        SelectField {
                            label: "Timezone".to_owned(),
                            value: current.timezone.clone(),
                            options: timezone_options,
                            on_input: move |v: String| draft.with_mut(|d: &mut LeadEditDraft| d.timezone = v),
                        }
                        div { class: "lw-span-all",
                            AreaField {
                                label: "Home address".to_owned(),
                                value: current.home_address.clone(),
                                on_input: move |v: String| draft.with_mut(|d: &mut LeadEditDraft| d.home_address = v),
                            }
                        }
                    }
                }
            }
            div { class: "lw-card-foot",
                SecondaryButton {
                    class: "lw-btn".to_owned(),
                    disabled: saving(),
                    onclick: move |_| {
                        draft.set(baseline());
                        on_done.call(());
                    },
                    "Cancel"
                }
                PrimaryButton {
                    class: "lw-btn".to_owned(),
                    disabled: saving() || locked || !dirty,
                    onclick: save,
                    if saving() {
                        "Saving..."
                    } else {
                        "Save information"
                    }
                }
            }
        }
    }
}

#[derive(Clone, PartialEq)]
struct ProposalDraft {
    title: String,
    template: String,
    currency: String,
    amount: String,
    discount: String,
    summary: String,
}

impl Default for ProposalDraft {
    fn default() -> Self {
        Self {
            title: String::new(),
            template: String::new(),
            currency: "PHP".to_owned(),
            amount: String::new(),
            discount: "0".to_owned(),
            summary: String::new(),
        }
    }
}

impl ProposalDraft {
    fn from_proposal(proposal: &crate::proposals_api::LeadProposal) -> Self {
        Self {
            title: proposal.title.clone(),
            template: proposal.template.clone(),
            currency: proposal.currency.clone(),
            amount: format!("{:.2}", proposal.price as f64 / 100.0),
            discount: proposal.discount_pct.to_string(),
            summary: proposal.summary.clone(),
        }
    }

    /// Amount in minor units, or none when it is not a valid non-negative number.
    fn price_minor(&self) -> Option<i64> {
        let raw = self.amount.trim().replace(',', "");
        if raw.is_empty() {
            return Some(0);
        }
        let value = raw.parse::<f64>().ok()?;
        if !value.is_finite() || value < 0.0 {
            return None;
        }
        Some((value * 100.0).round() as i64)
    }
}

fn proposal_status_label(status: &str) -> &'static str {
    match status {
        "draft" => "Draft",
        "pending" => "Pending internal approval",
        "approved" => "Approved",
        "sent" => "Sent to client",
        "viewed" => "Viewed by client",
        "revision" => "Revision requested",
        "confirmed" => "Accepted by client",
        "rejected" => "Rejected",
        "expired" => "Expired",
        _ => "Unknown",
    }
}

fn proposal_locked(status: &str) -> bool {
    matches!(status, "approved" | "sent" | "viewed" | "confirmed")
}


/// Capitalizes a stored status or stage such as "lost" for display.
fn shown_capitalized(value: &str) -> String {
    let text = shown(value);
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => text,
    }
}

/// Groups a whole number with thousands separators: 45000 -> "45,000".
fn group_thousands(value: u64) -> String {
    let digits = value.to_string();
    let mut out = String::new();
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// Formats minor units as "45,000.00".
fn format_minor(minor: i64) -> String {
    let minor = minor.max(0);
    format!(
        "{}.{:02}",
        group_thousands((minor / 100) as u64),
        minor % 100
    )
}

/// Normalize stage/status text to a pipeline key so "Qualified" matches "Under Internal Review".
fn stage_key(value: &str) -> &'static str {
    match value.trim().to_ascii_lowercase().as_str() {
        "new" => "new",
        "contacted" => "contacted",
        "qualified" | "under internal review" => "review",
        "converted" => "converted",
        "lost" => "lost",
        _ => "new",
    }
}

/// Pipeline step state: "done", "current", or "disabled" (never reached).
fn stage_step_state(current_stage: &str, current_status: &str, step: &str) -> &'static str {
    let current = if current_stage.trim().is_empty() {
        stage_key(current_status)
    } else {
        stage_key(current_stage)
    };
    let target = stage_key(step);
    if current == target {
        return "current";
    }
    let rank = |key: &str| match key {
        "new" => Some(0u8),
        "contacted" => Some(1u8),
        "review" => Some(2u8),
        "converted" => Some(3u8),
        _ => None,
    };
    if current == "lost" {
        return if target == "new" { "done" } else { "disabled" };
    }
    match (rank(current), rank(target)) {
        (Some(cur), Some(tgt)) if tgt < cur => "done",
        _ => "disabled",
    }
}

/// Horizontal stage tracker; stages the lead has not reached stay gray and disabled.
#[component]
fn LeadStageStepper(stage: String, status: String) -> Element {
    let lookups = crate::lookups::use_lookups();
    let stage_names = lookups.read().lead_stage_names();
    let current_key = if stage.trim().is_empty() {
        stage_key(&status)
    } else {
        stage_key(&stage)
    };
    rsx! {
        div { class: "card lw-card lw-stages-card",
            div { class: "lw-card-head",
                div { class: "lw-card-title",
                    span { class: "lw-card-icon",
                        icons::Icon { svg: icons::ACTIVITY, size: 16 }
                    }
                    div { class: "lw-card-copy",
                        h3 { class: "lw-card-name", "Stages" }
                        p { class: "lw-card-sub",
                            "Stages this lead has reached. Unreached stages stay gray and disabled."
                        }
                    }
                }
            }
            ol { class: "lw-stages", "aria-label": "Lead stages",
                for (index , label) in stage_names.iter().enumerate() {
                    {
                        let state = stage_step_state(&stage, &status, label);
                        let tone = stage_key(label);
                        let item_class = format!("lw-stage is-{state} tone-{tone}");
                        let sublabel = match state {
                            "done" => "Completed",
                            "current" => "Current",
                            _ => "Not reached",
                        };
                        let is_disabled = state == "disabled";
                        let is_current = current_key == tone;
                        let step_num = index + 1;
                        rsx! {
                            li {
                                key: "{label}",
                                class: "{item_class}",
                                "aria-disabled": if is_disabled { "true" } else { "false" },
                                "aria-current": if is_current { "step" } else { "false" },
                                span { class: "lw-stage-dot",
                                    if state == "done" {
                                        icons::Icon { svg: icons::CHECK, size: 14 }
                                    } else if state == "current" && tone == "lost" {
                                        icons::Icon { svg: icons::X, size: 14 }
                                    } else {
                                        "{step_num}"
                                    }
                                }
                                div { class: "lw-stage-copy",
                                    span { class: "lw-stage-label", "{label}" }
                                    span { class: "lw-stage-sub", "{sublabel}" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Proposal for this lead, with save draft and submit for internal approval.
#[component]
fn LeadProposalCard(
    lead_id: Signal<String>,
    lead_name: String,
    interest: String,
    locked: bool,
    on_submitted: EventHandler<crate::leads_api::LeadRecord>,
    on_changed: EventHandler<()>,
) -> Element {
    let auth = use_auth();
    let lookups = crate::lookups::use_lookups();
    let toasts = crate::live::use_toasts();
    let toast_seq = use_signal(|| 0u64);
    let mut proposal = use_signal(|| None::<crate::proposals_api::LeadProposal>);
    let mut loaded = use_signal(|| false);
    let mut draft = use_signal(ProposalDraft::default);
    let mut saving = use_signal(|| false);
    let mut confirm_approve = use_signal(|| false);
    let default_title = if interest.trim().is_empty() {
        format!("Proposal for {lead_name}")
    } else {
        format!("{} proposal for {lead_name}", interest.trim())
    };

    use_effect(move || {
        let Some(token) = auth.session().map(|session| session.access_token) else {
            loaded.set(true);
            return;
        };
        let id = lead_id();
        let fallback = default_title.clone();
        spawn(async move {
            match crate::proposals_api::get_lead_proposal(&token, &id).await {
                Ok(Some(found)) => {
                    draft.set(ProposalDraft::from_proposal(&found));
                    proposal.set(Some(found));
                }
                Ok(None) => {
                    let mut next = ProposalDraft::default();
                    next.title = fallback;
                    draft.set(next);
                    proposal.set(None);
                }
                Err(error) => {
                    push_profile_toast(toasts, toast_seq, "Proposal not loaded", error.message);
                }
            }
            loaded.set(true);
        });
    });

    let status = proposal()
        .as_ref()
        .map(|row| row.status.clone())
        .unwrap_or_else(|| "none".to_owned());
    let access = use_access();
    let reviewer = access.admin || access.sales_manager || access.marketing_manager;
    let under_review = status == "pending";
    let frozen = locked || proposal_locked(&status);
    let manager_review = reviewer && under_review && !frozen;
    let current = draft();
    let proposal_services = lookups.read().proposal_template_names();
    let proposal_currencies: Vec<String> = lookups
        .read()
        .choices("currency")
        .into_iter()
        .map(|(code, _)| code)
        .collect();
    let mut service_options = vec![(String::new(), "Not set".to_owned())];
    for service in &proposal_services {
        service_options.push((service.clone(), service.clone()));
    }
    if !current.template.is_empty() && !proposal_services.contains(&current.template) {
        service_options.push((current.template.clone(), current.template.clone()));
    }
    let mut currency_options: Vec<(String, String)> = proposal_currencies
        .iter()
        .map(|code| (code.clone(), code.clone()))
        .collect();
    if !current.currency.is_empty() && !proposal_currencies.contains(&current.currency) {
        currency_options.push((current.currency.clone(), current.currency.clone()));
    }

    let save_notes = move |_: MouseEvent| {
        if saving() || frozen || !under_review {
            return;
        }
        let summary = draft().summary.trim().to_owned();
        if summary.chars().count() > 4000 {
            push_profile_toast(
                toasts,
                toast_seq,
                "Check the proposal",
                "Summary must be 4000 characters or fewer.".to_owned(),
            );
            return;
        }
        let Some(session) = auth.session() else {
            push_profile_toast(
                toasts,
                toast_seq,
                "Not signed in",
                "Sign in to continue.".to_owned(),
            );
            return;
        };
        let token = session.access_token;
        let id = lead_id();
        let body = serde_json::json!({
            "summary": summary,
            "notes_only": true,
        });
        saving.set(true);
        spawn(async move {
            match crate::proposals_api::save_lead_proposal(&token, &id, body).await {
                Ok(saved) => {
                    draft.set(ProposalDraft::from_proposal(&saved));
                    push_profile_toast(
                        toasts,
                        toast_seq,
                        "Notes saved",
                        format!(
                            "Summary / notes for {} saved. The proposal is still waiting for internal approval.",
                            saved.proposal_no
                        ),
                    );
                    proposal.set(Some(saved));
                    on_changed.call(());
                }
                Err(error) => {
                    push_profile_toast(toasts, toast_seq, "Notes not saved", error.message);
                }
            }
            saving.set(false);
        });
    };

    let mut persist = move |submit: bool| {
        if saving() || frozen || (under_review && !manager_review) {
            return;
        }
        let next = draft();
        if next.title.trim().is_empty() {
            push_profile_toast(
                toasts,
                toast_seq,
                "Check the proposal",
                "Enter a proposal title.".to_owned(),
            );
            return;
        }
        let Some(price) = next.price_minor() else {
            push_profile_toast(
                toasts,
                toast_seq,
                "Check the proposal",
                "Enter a valid amount.".to_owned(),
            );
            return;
        };
        if submit && price <= 0 {
            push_profile_toast(
                toasts,
                toast_seq,
                "Check the proposal",
                "Enter the proposal amount before submitting for approval.".to_owned(),
            );
            return;
        }
        let discount = next.discount.trim().parse::<u32>().unwrap_or(0);
        if discount > 100 {
            push_profile_toast(
                toasts,
                toast_seq,
                "Check the proposal",
                "Discount must be between 0 and 100.".to_owned(),
            );
            return;
        }
        let Some(token) = auth.session().map(|session| session.access_token) else {
            push_profile_toast(
                toasts,
                toast_seq,
                "Not signed in",
                "Sign in to continue.".to_owned(),
            );
            return;
        };
        let id = lead_id();
        let notes_only = !submit
            && proposal().as_ref().is_some_and(|saved: &crate::proposals_api::LeadProposal| {
                let before = ProposalDraft::from_proposal(saved);
                before.summary != next.summary.trim()
                    && before.title.trim() == next.title.trim()
                    && before.template == next.template
                    && before.currency == next.currency
                    && before.price_minor() == Some(price)
                    && before.discount.parse::<u32>().unwrap_or(0) == discount
            });
        let body = serde_json::json!({
            "title": next.title.trim(),
            "template": next.template,
            "currency": next.currency,
            "price": price,
            "discount_pct": discount,
            "summary": next.summary.trim(),
            "submit": submit,
        });
        saving.set(true);
        spawn(async move {
            match crate::proposals_api::save_lead_proposal(&token, &id, body).await {
                Ok(saved) => {
                    draft.set(ProposalDraft::from_proposal(&saved));
                    if submit {
                        if let Ok(updated_lead) = crate::leads_api::get_lead(&token, &id).await {
                            on_submitted.call(updated_lead);
                        }
                        push_profile_toast(
                            toasts,
                            toast_seq,
                            "Submitted for internal approval",
                            format!("{} moved to Under Internal Review.", saved.proposal_no),
                        );
                    } else if notes_only {
                        push_profile_toast(
                            toasts,
                            toast_seq,
                            "Notes saved",
                            format!("Summary / notes for {} saved.", saved.proposal_no),
                        );
                    } else {
                        push_profile_toast(
                            toasts,
                            toast_seq,
                            "Proposal saved",
                            format!("{} saved as draft.", saved.proposal_no),
                        );
                    }
                    proposal.set(Some(saved));
                    on_changed.call(());
                }
                Err(error) => {
                    push_profile_toast(toasts, toast_seq, "Proposal not saved", error.message);
                }
            }
            saving.set(false);
        });
    };

    let discount = current
        .discount
        .trim()
        .parse::<u32>()
        .ok()
        .filter(|pct| *pct <= 100);
    let gross = current.price_minor();
    let net = match (gross, discount) {
        (Some(price), Some(pct)) => Some(price * (100 - pct as i64) / 100),
        _ => None,
    };
    let currency_code = if current.currency.trim().is_empty() {
        "PHP".to_owned()
    } else {
        current.currency.trim().to_owned()
    };

    rsx! {
        div { class: "card lw-card lw-proposal-card",
            div { class: "lw-card-head",
                div { class: "lw-card-title",
                    span { class: "lw-card-icon",
                        icons::Icon { svg: icons::FILE_TEXT, size: 16 }
                    }
                    div { class: "lw-card-copy",
                        h3 { class: "lw-card-name", "Proposal" }
                        if let Some(row) = proposal() {
                            p { class: "lw-card-sub",
                                "{row.proposal_no} · Approvals {row.approvals_done} of {row.approvals_needed} · Updated {shown_time(&row.updated_at)}"
                            }
                        } else if loaded() {
                            p { class: "lw-card-sub",
                                "Write the proposal for this lead, then submit it for internal approval."
                            }
                        } else {
                            p { class: "lw-card-sub", "Loading proposal..." }
                        }
                    }
                }
                span { class: "lw-pill lead-proposal-status lead-proposal-{status}",
                    if status == "none" {
                        "No proposal yet"
                    } else {
                        "{proposal_status_label(&status)}"
                    }
                }
            }
            if status == "pending" {
                p { class: "lw-note lw-note-warn",
                    "Waiting for internal approval by the sales manager and the marketing manager."
                }
            } else if status == "rejected" || status == "revision" {
                p { class: "lw-note lw-note-error",
                    "This proposal was sent back. Update it and submit again."
                }
            } else if proposal_locked(&status) {
                p { class: "lw-note lw-note-ok",
                    "This proposal is approved and can no longer be edited here."
                }
            }
            fieldset {
                class: "lw-proposal-form",
                disabled: frozen || (under_review && !manager_review) || saving() || !loaded(),
                div { class: "portal-form lw-grid-1",
                    TextField {
                        label: "Title".to_owned(),
                        value: current.title.clone(),
                        on_input: move |v: String| draft.with_mut(|d: &mut ProposalDraft| d.title = v),
                    }
                }
                div { class: "portal-form lw-grid-2",
                    SelectField {
                        label: "Service".to_owned(),
                        value: current.template.clone(),
                        options: service_options,
                        on_input: move |v: String| draft.with_mut(|d: &mut ProposalDraft| d.template = v),
                    }
                    SelectField {
                        label: "Currency".to_owned(),
                        value: current.currency.clone(),
                        options: currency_options,
                        on_input: move |v: String| draft.with_mut(|d: &mut ProposalDraft| d.currency = v),
                    }
                    TextField {
                        label: "Amount".to_owned(),
                        value: current.amount.clone(),
                        input_type: "number".to_owned(),
                        placeholder: "0.00".to_owned(),
                        on_input: move |v: String| draft.with_mut(|d: &mut ProposalDraft| d.amount = v),
                    }
                    TextField {
                        label: "Discount %".to_owned(),
                        value: current.discount.clone(),
                        input_type: "number".to_owned(),
                        on_input: move |v: String| draft.with_mut(|d: &mut ProposalDraft| d.discount = v),
                    }
                }
                div { class: "lw-net",
                    div { class: "lw-net-main",
                        span { class: "lw-net-label", "Net total" }
                        if let (Some(total), Some(price)) = (net, gross) {
                            span { class: "lw-net-value", "{currency_code} {format_minor(total)}" }
                            if discount.unwrap_or(0) > 0 {
                                span { class: "lw-net-save",
                                    "Saves {currency_code} {format_minor(price - total)} ({discount.unwrap_or(0)}% off {format_minor(price)})"
                                }
                            }
                        } else {
                            span { class: "lw-net-value lw-net-invalid", "Check the amount and discount" }
                        }
                    }
                    span { class: "lw-net-hint", "Amount after discount" }
                }
            }
            // Notes stay editable while the proposal waits for internal approval.
            fieldset {
                class: "lw-proposal-form",
                disabled: frozen || saving() || !loaded(),
                div { class: "portal-form lw-grid-1",
                    AreaField {
                        label: "Summary / notes".to_owned(),
                        value: current.summary.clone(),
                        on_input: move |v: String| draft.with_mut(|d: &mut ProposalDraft| d.summary = v),
                    }
                }
            }
            if !frozen {
                div { class: "lw-card-foot",
                    if under_review && !manager_review {
                        SecondaryButton {
                            class: "lw-btn".to_owned(),
                            disabled: saving() || !loaded(),
                            onclick: save_notes,
                            "Save notes"
                        }
                    } else {
                        SecondaryButton {
                            class: "lw-btn".to_owned(),
                            disabled: saving() || !loaded(),
                            onclick: move |_: MouseEvent| persist(false),
                            "Save draft"
                        }
                    }
                    PrimaryButton {
                        class: "lw-btn".to_owned(),
                        disabled: saving() || !loaded() || (under_review && !manager_review),
                        onclick: move |_| persist(if manager_review { false } else { true }),
                        icons::Icon { svg: icons::CHECK, size: 16 }
                        if saving() {
                            "Saving..."
                        } else if under_review && manager_review {
                            "Update proposal"
                        } else if under_review {
                            "Under review"
                        } else {
                            "Submit for internal approval"
                        }
                    }
                    if manager_review {
                        PrimaryButton {
                            class: "lw-btn".to_owned(),
                            disabled: saving() || !loaded(),
                            onclick: move |_| {
                                if !saving() {
                                    confirm_approve.set(true);
                                }
                            },
                            "Approve"
                        }
                        SecondaryButton {
                            class: "lw-btn".to_owned(),
                            disabled: saving() || !loaded(),
                            onclick: move |_| {
                                if saving() {
                                    return;
                                }
                                let Some(current) = proposal() else {
                                    return;
                                };
                                let Some(token) = auth.session().map(|session| session.access_token) else {
                                    push_profile_toast(
                                        toasts,
                                        toast_seq,
                                        "Not signed in",
                                        "Sign in to continue.".to_owned(),
                                    );
                                    return;
                                };
                                let proposal_id = current.id.clone();
                                let lead = lead_id();
                                saving.set(true);
                                spawn(async move {
                                    match crate::proposals_api::patch_proposal(
                                        &token,
                                        &proposal_id,
                                        serde_json::json!({ "decision": "reject" }),
                                    )
                                    .await
                                    {
                                        Ok(_) => {
                                            match crate::proposals_api::get_lead_proposal(&token, &lead).await {
                                                Ok(Some(saved)) => {
                                                    draft.set(ProposalDraft::from_proposal(&saved));
                                                    proposal.set(Some(saved));
                                                }
                                                Ok(None) => proposal.set(None),
                                                Err(error) => push_profile_toast(
                                                    toasts,
                                                    toast_seq,
                                                    "Proposal not reloaded",
                                                    error.message,
                                                ),
                                            }
                                            on_changed.call(());
                                            push_profile_toast(
                                                toasts,
                                                toast_seq,
                                                "Proposal rejected",
                                                "The proposal was rejected.".to_owned(),
                                            );
                                        }
                                        Err(error) => push_profile_toast(
                                            toasts,
                                            toast_seq,
                                            "Proposal not rejected",
                                            error.message,
                                        ),
                                    }
                                    saving.set(false);
                                });
                            },
                            "Reject"
                        }
                    }
                }
            }
            if confirm_approve() {
                div {
                    class: "lead-modal-scrim",
                    onclick: move |_| confirm_approve.set(false),
                    div {
                        class: "lead-modal",
                        role: "dialog",
                        aria_modal: "true",
                        aria_labelledby: "proposal-approve-title",
                        onclick: move |event: MouseEvent| event.stop_propagation(),
                        div { class: "lead-modal-head",
                            h2 { id: "proposal-approve-title", "Approve this proposal?" }
                        }
                        p { class: "page-sub", "One approval is enough. Confirm to approve this proposal." }
                        div { class: "portal-inline lead-modal-actions",
                            SecondaryButton {
                                disabled: saving(),
                                onclick: move |_| confirm_approve.set(false),
                                "Cancel"
                            }
                            PrimaryButton {
                                disabled: saving(),
                                onclick: move |_| {
                                    if saving() {
                                        return;
                                    }
                                    let Some(current) = proposal() else {
                                        confirm_approve.set(false);
                                        return;
                                    };
                                    let Some(token) = auth.session().map(|session| session.access_token) else {
                                        push_profile_toast(
                                            toasts,
                                            toast_seq,
                                            "Not signed in",
                                            "Sign in to continue.".to_owned(),
                                        );
                                        return;
                                    };
                                    let proposal_id = current.id.clone();
                                    let lead = lead_id();
                                    saving.set(true);
                                    spawn(async move {
                                        match crate::proposals_api::patch_proposal(
                                            &token,
                                            &proposal_id,
                                            serde_json::json!({ "decision": "approve" }),
                                        )
                                        .await
                                        {
                                            Ok(_) => {
                                                confirm_approve.set(false);
                                                match crate::proposals_api::get_lead_proposal(&token, &lead).await {
                                                    Ok(Some(saved)) => {
                                                        draft.set(ProposalDraft::from_proposal(&saved));
                                                        proposal.set(Some(saved));
                                                    }
                                                    Ok(None) => proposal.set(None),
                                                    Err(error) => push_profile_toast(
                                                        toasts,
                                                        toast_seq,
                                                        "Proposal not reloaded",
                                                        error.message,
                                                    ),
                                                }
                                                on_changed.call(());
                                                push_profile_toast(
                                                    toasts,
                                                    toast_seq,
                                                    "Proposal approved",
                                                    "The proposal was approved.".to_owned(),
                                                );
                                            }
                                            Err(error) => push_profile_toast(
                                                toasts,
                                                toast_seq,
                                                "Proposal not approved",
                                                error.message,
                                            ),
                                        }
                                        saving.set(false);
                                    });
                                },
                                "Confirm approval"
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub fn SalesLead(id: String) -> Element {
    rsx! {
        LeadDetailWorkspace { id, marketing: false }
    }
}

/// Shared lead detail workspace used by /sales/leads/:id and, with
/// marketing: true, by /marketing/leads/:id so both pages share the same
/// look, layout, and structure. Marketing keeps its own back route and its
/// stage, FSW, comment, and reassign actions.
#[component]
pub(crate) fn LeadDetailWorkspace(id: String, marketing: bool) -> Element {
    let store = use_workspace();
    let nav = navigator();
    let access = use_access();
    let auth = use_auth();
    let lookups = crate::lookups::use_lookups();
    let counts = crate::leads_api::use_new_lead_refresh();
    let mut remote = use_signal(|| None::<crate::leads_api::LeadRecord>);
    let mut missing = use_signal(|| false);
    let mut saving = use_signal(|| false);
    let mut confirm_delete = use_signal(|| false);
    let mut schedule = use_signal(String::new);
    let mut officer = use_signal(String::new);
    let mut next_officer = use_signal(String::new);
    let mut officer_rows = use_signal(Vec::<(String, String)>::new);
    let mut reason = use_signal(String::new);
    let mut kind = use_signal(|| "call".to_owned());
    let mut note = use_signal(String::new);
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let toasts = crate::live::use_toasts();
    let toast_seq = use_signal(|| 0u64);
    let record_id = use_signal(|| id.clone());
    let mut tab = use_signal(|| "proposal");
    // Proposal status of this lead (UI names), used to gate Convert to client.
    // None until checked; Some("") when the lead has no proposal.
    let mut proposal_status = use_signal(|| None::<String>);
    let proposal_refresh = use_signal(|| 0u32);
    // Marketing-only controls (stage, FSW flag, new comment).
    let mut mkt_stage = use_signal(String::new);
    let mut mkt_fsw = use_signal(|| false);
    let mut mkt_comment = use_signal(String::new);

    use_effect(use_reactive!(|id| {
        let ws = store.peek_clone();
        if let Some(lead) = ws.leads.iter().find(|lead| lead.id == id) {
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
                    let assigned = row.assigned_to.clone().unwrap_or_default();
                    officer.set(assigned.clone());
                    next_officer.set(assigned);
                    mkt_stage.set(row.stage.clone());
                    mkt_fsw.set(row.is_fsw);
                    remote.set(Some(row));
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

    let proposal_refresh_now = proposal_refresh();
    use_effect(use_reactive!(|(id, proposal_refresh_now)| {
        let _ = proposal_refresh_now;
        let Some(token) = auth.session().map(|session| session.access_token) else {
            return;
        };
        spawn(async move {
            match crate::proposals_api::get_lead_proposal(&token, &id).await {
                Ok(Some(found)) => proposal_status.set(Some(found.status)),
                Ok(None) => proposal_status.set(Some(String::new())),
                Err(_) => proposal_status.set(None),
            }
        });
    }));

    let back_route = if marketing {
        Route::MarketingLeads {}
    } else {
        Route::SalesLeads {}
    };
    let ws = store.snapshot();
    let remote_lead = remote();
    let local = ws.leads.iter().find(|lead| lead.id == record_id()).cloned();
    if remote_lead.is_none() && local.is_none() {
        if missing() {
            return rsx! {
                p { class: "page-sub", "Lead not found." }
            };
        }
        return rsx! {
            p { class: "page-sub", "Loading lead." }
        };
    }
    let lead = local.clone().unwrap_or_else(|| Lead {
        id: record_id(),
        first_name: remote_lead
            .as_ref()
            .map(|row| row.first_name.clone())
            .unwrap_or_default(),
        last_name: remote_lead
            .as_ref()
            .map(|row| row.last_name.clone())
            .unwrap_or_default(),
        email: remote_lead
            .as_ref()
            .map(|row| row.email.clone())
            .unwrap_or_default(),
        phone: remote_lead
            .as_ref()
            .map(|row| row.phone.clone())
            .unwrap_or_default(),
        source: remote_lead
            .as_ref()
            .map(|row| row.source.clone())
            .unwrap_or_default(),
        interest: String::new(),
        stage: remote_lead
            .as_ref()
            .map(|row| row.stage.clone())
            .unwrap_or_else(|| "New".to_owned()),
        fsw: remote_lead.as_ref().is_some_and(|row| row.is_fsw),
        form_id: None,
        assigned_to: remote_lead
            .as_ref()
            .and_then(|row| row.assigned_to.clone())
            .unwrap_or_default(),
        schedule: schedule(),
        score: remote_lead
            .as_ref()
            .map(|row| row.score.max(0) as u32)
            .unwrap_or(0),
        client_id: None,
        comments: Vec::new(),
        history: Vec::new(),
        engagements: Vec::new(),
        created_on: remote_lead
            .as_ref()
            .map(|row| row.created_at.clone())
            .unwrap_or_default(),
    });
    let title = remote_lead
        .as_ref()
        .map(|row| row.name())
        .unwrap_or_else(|| lead.name());
    let lead_no = remote_lead
        .as_ref()
        .map(|row| row.lead_no.clone())
        .unwrap_or_default();
    let profile = remote_lead.clone();
    let stage_label = remote_lead
        .as_ref()
        .map(|row| row.stage.clone())
        .unwrap_or_else(|| lead.stage.clone());
    let converted = remote_lead
        .as_ref()
        .is_some_and(|row| row.status == "converted" || row.stage == "Converted");
    let locked = converted && !access.manages_leads();
    // Ready = approved, sent, viewed, or accepted ("confirmed" in the UI names).
    let proposal_ready = proposal_status()
        .as_deref()
        .is_some_and(|status: &str| matches!(status, "approved" | "sent" | "viewed" | "confirmed"));
    let score_label = remote_lead
        .as_ref()
        .map(|row| row.score)
        .unwrap_or(lead.score as i32);
    let people = crate::leads_api::with_current_assignee(
        crate::leads_api::officer_choices(officer_rows()),
        &lead.assigned_to,
        remote_lead
            .as_ref()
            .map(|row| row.assignee_name.as_str())
            .unwrap_or(""),
    );
    let kinds = lookups.read().choices("lead_engagement_kind");
    let slots: Vec<(String, String)> = lookups.read().choices("lead_schedule");

    let manage_cards = rsx! {
        div { class: "lw-manage-split",
            div { class: "card",
                h3 { class: "lw-card-name", "Schedule & officer" }
                if let Some(client_id) = lead.client_id.clone() {
                    p { class: "page-sub", "Client folio {client_id}" }
                }
                fieldset { class: "portal-form", disabled: locked,
                    SelectField {
                        label: "Schedule".to_owned(),
                        value: schedule(),
                        options: slots,
                        on_input: move |slot: String| {
                            schedule.set(slot.clone());
                            if saving() || locked || slot.trim().is_empty() {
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
                                match crate::leads_api::schedule_lead(&token, &id, slot.trim()).await {
                                    Ok(saved) => {
                                        remote.set(Some(saved));
                                        tone.set("ok");
                                        notice.set("Schedule saved.".to_owned());
                                    }
                                    Err(error) => {
                                        tone.set("error");
                                        notice.set(error.message);
                                    }
                                }
                                saving.set(false);
                            });
                        },
                    }
                    SelectField {
                        label: "Officer".to_owned(),
                        value: officer(),
                        options: people.clone(),
                        on_input: move |v| officer.set(v),
                    }
                }
                SecondaryButton {
                    disabled: saving() || locked,
                    onclick: move |_| {
                        if saving() || locked {
                            return;
                        }
                        let id = record_id();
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
                                Ok(saved) => {
                                    remote.set(Some(saved));
                                    tone.set("ok");
                                    notice.set("Officer saved.".to_owned());
                                }
                                Err(error) => {
                                    tone.set("error");
                                    notice.set(error.message);
                                }
                            }
                            saving.set(false);
                        });
                    },
                    "Save officer"
                }
            }
            if access.sales_manager || (marketing && access.marketing) {
                div { class: "card",
                    h3 { class: "lw-card-name", "Reassign" }
                    div { class: "portal-form",
                        SelectField {
                            label: "New officer".to_owned(),
                            value: next_officer(),
                            options: people,
                            on_input: move |v| next_officer.set(v),
                        }
                        TextField {
                            label: "Reason".to_owned(),
                            value: reason(),
                            on_input: move |v| reason.set(v),
                        }
                    }
                    SecondaryButton {
                        disabled: saving() || locked,
                        onclick: move |_| {
                            if saving() || locked {
                                return;
                            }
                            if marketing && reason().trim().is_empty() {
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
                            let why = reason();
                            saving.set(true);
                            spawn(async move {
                                match crate::leads_api::reassign_lead(&token, &id, &chosen, why.trim()).await
                                {
                                    Ok(saved) => {
                                        let assigned = saved.assigned_to.clone().unwrap_or_default();
                                        officer.set(assigned.clone());
                                        next_officer.set(assigned);
                                        remote.set(Some(saved));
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
        }
        div { class: "card",
            h3 { class: "lw-card-name", "Engagements" }
            ul { class: "lead-detail-list",
                for item in remote_lead.as_ref().map(|row| row.engagements.clone()).unwrap_or_default().iter() {
                    li { key: "{item.id}",
                        "{item.occurred_at} · {item.kind} · {item.staff}: {item.summary}"
                    }
                }
            }
            fieldset { class: "portal-form", disabled: locked,
                SelectField {
                    label: "Kind".to_owned(),
                    value: kind(),
                    options: kinds,
                    on_input: move |v| kind.set(v),
                }
                AreaField {
                    label: "Note".to_owned(),
                    value: note(),
                    on_input: move |v| note.set(v),
                }
            }
            SecondaryButton {
                disabled: locked,
                onclick: move |_| {
                    if locked {
                        return;
                    }
                    if note().trim().is_empty() {
                        tone.set("error");
                        notice.set("Add a note for the engagement.".to_owned());
                        return;
                    }
                    let Some(token) = auth.session().map(|session| session.access_token) else {
                        tone.set("error");
                        notice.set("Sign in to continue.".to_owned());
                        return;
                    };
                    let id = record_id();
                    let kind = kind();
                    let summary = note().trim().to_owned();
                    saving.set(true);
                    spawn(async move {
                        match crate::leads_api::engage_lead(&token, &id, &kind, &summary).await {
                            Ok(saved) => {
                                remote.set(Some(saved));
                                note.set(String::new());
                                tone.set("ok");
                                notice.set("Engagement added.".to_owned());
                            }
                            Err(error) => {
                                tone.set("error");
                                notice.set(error.message);
                            }
                        }
                        saving.set(false);
                    });
                },
                "Add engagement"
            }
        }
    };


    let mkt_stages: Vec<(String, String)> = lookups
        .read()
        .lead_stage_names()
        .iter()
        .filter(|s| s.as_str() != "Converted" || stage_label.eq_ignore_ascii_case("converted"))
        .map(|s| (s.to_string(), s.to_string()))
        .collect();
    let marketing_cards = rsx! {
        if marketing {
            div { class: "card lw-card",
                div { class: "lw-card-head",
                    div { class: "lw-card-title",
                        span { class: "lw-card-icon",
                            icons::Icon { svg: icons::SLIDERS_HORIZONTAL, size: 16 }
                        }
                        div { class: "lw-card-copy",
                            h3 { class: "lw-card-name", "Stage & FSW" }
                            p { class: "lw-card-sub", "Move the lead to another stage or mark it as an FSW lead." }
                        }
                    }
                }
                fieldset { class: "portal-form", disabled: locked,
                    SelectField {
                        label: "Stage".to_owned(),
                        value: mkt_stage(),
                        options: mkt_stages,
                        on_input: move |v: String| mkt_stage.set(v),
                    }
                    CheckField {
                        label: "FSW lead".to_owned(),
                        checked: mkt_fsw(),
                        on_change: move |v: bool| mkt_fsw.set(v),
                    }
                }
                SecondaryButton {
                    class: "lw-btn".to_owned(),
                    disabled: saving() || locked,
                    onclick: move |_| {
                        if saving() || locked {
                            return;
                        }
                        let Some(token) = auth.session().map(|session: crate::hooks::use_auth::Session| session.access_token) else {
                            tone.set("error");
                            notice.set("Sign in to continue.".to_owned());
                            return;
                        };
                        let id = record_id();
                        let body = serde_json::json!({ "stage": mkt_stage(), "is_fsw": mkt_fsw() });
                        saving.set(true);
                        spawn(async move {
                            match crate::leads_api::patch_lead(&token, &id, body).await {
                                Ok(saved) => {
                                    mkt_stage.set(saved.stage.clone());
                                    mkt_fsw.set(saved.is_fsw);
                                    remote.set(Some(saved));
                                    counts.bump();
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
                    "Save stage"
                }
            }
            div { class: "card lw-card",
                div { class: "lw-card-head",
                    div { class: "lw-card-title",
                        span { class: "lw-card-icon",
                            icons::Icon { svg: icons::FILE_TEXT, size: 16 }
                        }
                        div { class: "lw-card-copy",
                            h3 { class: "lw-card-name", "Comments" }
                            p { class: "lw-card-sub", "Add a comment to this lead. Saved comments appear in Activity." }
                        }
                    }
                }
                fieldset { class: "portal-form", disabled: locked,
                    AreaField {
                        label: "New comment".to_owned(),
                        value: mkt_comment(),
                        on_input: move |v: String| mkt_comment.set(v),
                    }
                }
                SecondaryButton {
                    class: "lw-btn".to_owned(),
                    disabled: saving() || locked,
                    onclick: move |_| {
                        if locked || saving() || mkt_comment().trim().is_empty() {
                            return;
                        }
                        let Some(token) = auth.session().map(|session: crate::hooks::use_auth::Session| session.access_token) else {
                            tone.set("error");
                            notice.set("Sign in to continue.".to_owned());
                            return;
                        };
                        let id = record_id();
                        let note = mkt_comment().trim().to_owned();
                        saving.set(true);
                        spawn(async move {
                            match crate::leads_api::comment_lead(&token, &id, &note).await {
                                Ok(saved) => {
                                    remote.set(Some(saved));
                                    mkt_comment.set(String::new());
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
    };

    let stored_score = score_label.clamp(0, 100);
    let rating_text = if stored_score > 0 {
        format!("{} · {}%", interest_level(stored_score), stored_score)
    } else {
        "Not rated".to_owned()
    };
    let rating_class = format!("lw-pill lw-rating-{}", interest_tone(stored_score));
    let back_route_top = back_route.clone();
    let tab_now = tab();
    let activity_count = profile.as_ref().map(|row| activity(row).len()).unwrap_or(0);

    rsx! {
        section { class: if marketing { "portal-stack lead-detail lw" } else { "portal-stack lead-detail lw sales-page" },
            header { class: "lw-topbar",
                div { class: "lw-topbar-main",
                    button {
                        class: "lw-back",
                        r#type: "button",
                        onclick: move |_| {
                            nav.push(back_route_top.clone());
                        },
                        icons::Icon { svg: icons::CHEVRON_LEFT, size: 16 }
                        "Back to leads"
                    }
                    div { class: "lw-topbar-title",
                        h1 { class: "page-title", "{title}" }
                        if !lead_no.is_empty() {
                            span { class: "lw-topbar-no", "{lead_no}" }
                        }
                        span { class: "lw-pill lw-stage-pill", "{shown(&stage_label)}" }
                        span { class: "{rating_class}", "{rating_text}" }
                        if converted {
                            span { class: "lw-pill lw-converted-pill", "Converted" }
                        }
                        if profile.as_ref().is_some_and(|row| row.deadline_flagged) {
                            span { class: "lw-pill lead-deadline-flag", title: "Past its 3-day deadline", "Overdue" }
                        }
                    }
                }
                div { class: "lw-topbar-actions",
                    if confirm_delete() {
                        span { class: "lw-card-sub", role: "alert", "Delete this lead? This cannot be undone." }
                        SecondaryButton {
                            class: "lw-btn".to_owned(),
                            disabled: saving(),
                            onclick: move |_: MouseEvent| confirm_delete.set(false),
                            "Keep lead"
                        }
                        SecondaryButton {
                            class: "lw-btn lw-btn-danger".to_owned(),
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
                                let back_route = back_route.clone();
                                spawn(async move {
                                    match crate::leads_api::delete_lead(&token, &id).await {
                                        Ok(()) => {
                                            counts.bump();
                                            nav.push(back_route);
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
                            class: "lw-btn lw-btn-danger".to_owned(),
                            disabled: saving() || locked,
                            onclick: move |_: MouseEvent| confirm_delete.set(true),
                            "Delete lead"
                        }
                    }
                    if !converted && !locked && stage_label.eq_ignore_ascii_case("new") {
                        SecondaryButton {
                            class: "lw-btn".to_owned(),
                            disabled: saving() || locked,
                            onclick: move |_| {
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
                                    match crate::leads_api::patch_lead(
                                            &token,
                                            &id,
                                            serde_json::json!({ "stage" : "Contacted" }),
                                        )
                                        .await
                                    {
                                        Ok(saved) => {
                                            remote.set(Some(saved));
                                            counts.bump();
                                            tone.set("ok");
                                            notice.set("Lead moved to Contacted.".to_owned());
                                        }
                                        Err(error) => {
                                            tone.set("error");
                                            notice.set(error.message);
                                        }
                                    }
                                    saving.set(false);
                                });
                            },
                            icons::Icon { svg: icons::CHECK, size: 16 }
                            "Mark as contacted"
                        }
                    }
                    // Marketing pages hide Convert to client, except for a
                    // marketing manager or admin, who may convert the lead.
                    if !converted && (!marketing || access.admin || access.marketing_manager) {
                        PrimaryButton {
                            class: "lw-btn".to_owned(),
                            disabled: saving() || locked || !proposal_ready,
                            onclick: move |_| {
                                if locked || !proposal_ready {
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
                                    match crate::leads_api::convert_lead(&token, &id).await {
                                        Ok(client) => {
                                            let converted_text = format!("Converted to client {}.", client.client_no);
                                            match client.welcome_email_status.as_deref() {
                                                Some("queued") => {
                                                    tone.set("ok");
                                                    notice.set(format!("{converted_text} Welcome email queued for the client."));
                                                    push_profile_toast(
                                                        toasts,
                                                        toast_seq,
                                                        "Lead converted",
                                                        format!("{converted_text} Welcome email queued for the client."),
                                                    );
                                                }
                                                Some("skipped_no_email") => {
                                                    tone.set("warn");
                                                    notice.set(format!(
                                                        "{converted_text} No welcome email was sent because this lead has no email address."
                                                    ));
                                                    push_profile_toast(
                                                        toasts,
                                                        toast_seq,
                                                        "Warning: lead converted without email",
                                                        format!(
                                                            "{converted_text} No welcome email was sent because this lead has no email address."
                                                        ),
                                                    );
                                                }
                                                _ => {
                                                    tone.set("ok");
                                                    notice.set(converted_text);
                                                }
                                            }
                                            if marketing && !access.sales {
                                                nav.push(Route::ClientManagementAllClients {});
                                            } else {
                                                nav.push(Route::SalesClient {
                                                    id: client.id,
                                                });
                                            }
                                        }
                                        Err(error) => {
                                            tone.set("error");
                                            notice.set(error.message);
                                            saving.set(false);
                                        }
                                    }
                                });
                            },
                            icons::Icon { svg: icons::BADGE_CHECK, size: 16 }
                            "Convert to client"
                        }
                    }
                }
            }
            if locked {
                p { class: "lw-note lw-note-warn", "This converted lead is read-only." }
            }
            if !converted && !proposal_ready && (!marketing || access.admin || access.marketing_manager) {
                p { class: "lw-note lw-note-warn",
                    match proposal_status().as_deref() {
                        Some("") => "A ready proposal is required to convert this lead to a client. This lead has no proposal yet.",
                        Some("draft") => "A ready proposal is required to convert this lead to a client. The proposal is still a draft.",
                        Some("pending") => "A ready proposal is required to convert this lead to a client. The proposal is waiting for internal approval.",
                        Some("revision") => "A ready proposal is required to convert this lead to a client. The proposal was sent back for revision.",
                        Some("rejected") => "A ready proposal is required to convert this lead to a client. The proposal was rejected.",
                        Some("expired") => "A ready proposal is required to convert this lead to a client. The proposal has expired.",
                        _ => "A ready proposal is required to convert this lead to a client.",
                    }
                }
            }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            if let Some(row) = profile.clone() {
                div { class: "lw-layout",
                    aside { class: "card lw-side",
                        div { class: "lw-side-head",
                            img {
                                class: "lw-avatar",
                                src: crate::assets::OWLY,
                                alt: "Owly, a placeholder portrait",
                            }
                            div { class: "lw-side-id",
                                h2 { class: "lw-side-name", "{row.full_name()}" }
                                if !row.lead_no.is_empty() {
                                    p { class: "lw-side-no", "{row.lead_no}" }
                                }
                            }
                        }
                        div { class: "lw-side-chips",
                            span { class: "lw-pill lw-stage-pill", "{shown(&row.stage)}" }
                            span { class: "{rating_class}", "{rating_text}" }
                        }
                        if !locked {
                            button {
                                class: "lw-edit-btn",
                                r#type: "button",
                                onclick: move |_| tab.set("edit"),
                                icons::Icon { svg: icons::SLIDERS_HORIZONTAL, size: 14 }
                                "Edit info"
                            }
                        }
                        dl { class: "lw-facts",
                            div { class: "lw-fact",
                                dt { "Email" }
                                dd {
                                    if row.email.trim().is_empty() {
                                        "—"
                                    } else {
                                        a {
                                            class: "lw-fact-link",
                                            href: "mailto:{row.email}",
                                            "{row.email}"
                                        }
                                    }
                                }
                            }
                            div { class: "lw-fact",
                                dt { "Phone" }
                                dd {
                                    if row.phone.trim().is_empty() {
                                        "—"
                                    } else {
                                        a {
                                            class: "lw-fact-link",
                                            href: "tel:{row.phone}",
                                            "{row.phone}"
                                        }
                                    }
                                }
                            }
                            div { class: "lw-fact",
                                dt { "Source" }
                                dd { "{shown(&row.source)}" }
                            }
                            div { class: "lw-fact",
                                dt { "Interest / program" }
                                dd { "{shown(&row.interest)}" }
                            }
                            div { class: "lw-fact",
                                dt { "Partner" }
                                dd { "{shown_partner(&row.partner_name, &row.partner_kind)}" }
                            }
                            div { class: "lw-fact",
                                dt { "Nationality" }
                                dd { "{shown(&row.nationality)}" }
                            }
                            div { class: "lw-fact",
                                dt { "Residence" }
                                dd { "{shown(&row.residence)}" }
                            }
                            div { class: "lw-fact",
                                dt { "Language" }
                                dd { "{shown(&row.preferred_language)}" }
                            }
                            div { class: "lw-fact",
                                dt { "Timezone" }
                                dd { "{shown(&row.timezone)}" }
                            }
                            div { class: "lw-fact",
                                dt { "Home address" }
                                dd { "{shown(&row.home_address)}" }
                            }
                        }
                        div { class: "lw-side-meta",
                            div { class: "lw-fact",
                                span { class: "lw-fact-label", "Assigned to" }
                                span { "{shown(&row.assignee_name)}" }
                            }
                            div { class: "lw-fact",
                                span { class: "lw-fact-label", "Created" }
                                span { "{shown_time(&row.created_at)}" }
                            }
                        }
                    }
                    div { class: "lw-main",
                        div {
                            class: "lw-tabs",
                            role: "tablist",
                            "aria-label": "Lead workspace",
                            button {
                                class: if tab_now == "proposal" { "lw-tab is-active" } else { "lw-tab" },
                                r#type: "button",
                                role: "tab",
                                "aria-selected": if tab_now == "proposal" { "true" } else { "false" },
                                onclick: move |_| tab.set("proposal"),
                                icons::Icon { svg: icons::FILE_TEXT, size: 15 }
                                "Proposal & Rating"
                            }
                            button {
                                class: if tab_now == "edit" { "lw-tab is-active" } else { "lw-tab" },
                                r#type: "button",
                                role: "tab",
                                "aria-selected": if tab_now == "edit" { "true" } else { "false" },
                                onclick: move |_| tab.set("edit"),
                                icons::Icon { svg: icons::SLIDERS_HORIZONTAL, size: 15 }
                                "Edit Information"
                            }
                            button {
                                class: if tab_now == "activity" { "lw-tab is-active" } else { "lw-tab" },
                                r#type: "button",
                                role: "tab",
                                "aria-selected": if tab_now == "activity" { "true" } else { "false" },
                                onclick: move |_| tab.set("activity"),
                                icons::Icon { svg: icons::ACTIVITY, size: 15 }
                                "Activity & History"
                                if activity_count > 0 {
                                    span { class: "lw-tab-count", "{activity_count}" }
                                }
                            }
                        }
                        div {
                            class: "lw-pane",
                            role: "tabpanel",
                            hidden: tab_now != "proposal",
                            LeadRatingCard {
                                lead_id: record_id,
                                score: row.score,
                                locked,
                                on_saved: move |saved: crate::leads_api::LeadRecord| remote.set(Some(saved)),
                            }
                            LeadProposalCard {
                                lead_id: record_id,
                                lead_name: row.full_name(),
                                interest: row.interest.clone(),
                                locked,
                                on_submitted: move |saved: crate::leads_api::LeadRecord| {
                                    remote.set(Some(saved));
                                    counts.bump();
                                },
                                on_changed: move |_: ()| {
                                    let mut proposal_refresh = proposal_refresh;
                                    let next = proposal_refresh() + 1;
                                    proposal_refresh.set(next);
                                },
                            }
                        }
                        div {
                            class: "lw-pane",
                            role: "tabpanel",
                            hidden: tab_now != "edit",
                            LeadInfoEditor {
                                lead_id: record_id,
                                record: row.clone(),
                                locked,
                                on_saved: move |saved: crate::leads_api::LeadRecord| remote.set(Some(saved)),
                                on_done: move |_| tab.set("proposal"),
                            }
                        }
                        div {
                            class: "lw-pane",
                            role: "tabpanel",
                            hidden: tab_now != "activity",
                            div { class: "lw-metrics",
                                div { class: "card lw-metric",
                                    p { class: "lw-metric-label", "Stage" }
                                    p { class: "lw-metric-value", "{shown(&row.stage)}" }
                                }
                                div { class: "card lw-metric",
                                    p { class: "lw-metric-label", "Interest rating" }
                                    p { class: "lw-metric-value lw-metric-{interest_tone(stored_score)}",
                                        "{rating_text}"
                                    }
                                }
                                div { class: "card lw-metric",
                                    p { class: "lw-metric-label", "Status" }
                                    p { class: "lw-metric-value", "{shown_capitalized(&row.status)}" }
                                }
                            }
                            LeadStageStepper {
                                stage: row.stage.clone(),
                                status: row.status.clone(),
                            }
                            div { class: "card lw-card lw-activity-card",
                                div { class: "lw-card-head",
                                    div { class: "lw-card-title",
                                        span { class: "lw-card-icon",
                                            icons::Icon {
                                                svg: icons::ACTIVITY,
                                                size: 16,
                                            }
                                        }
                                        div { class: "lw-card-copy",
                                            h3 { class: "lw-card-name", "Activity" }
                                            p { class: "lw-card-sub",
                                                "Comments, assignments, schedules, engagements, and events."
                                            }
                                        }
                                    }
                                }
                                ProfileList {
                                    empty: "No activity yet.".to_owned(),
                                    items: activity(&row),
                                }
                            }
                            {manage_cards}
                            {marketing_cards}
                            div { class: "card lw-card",
                                div { class: "lw-card-head",
                                    div { class: "lw-card-title",
                                        span { class: "lw-card-icon",
                                            icons::Icon { svg: icons::USER, size: 16 }
                                        }
                                        div { class: "lw-card-copy",
                                            h3 { class: "lw-card-name", "Record details" }
                                            p { class: "lw-card-sub",
                                                "How this lead was captured and where it stands."
                                            }
                                        }
                                    }
                                }
                                div { class: "lw-record-grid",
                                    div { class: "lw-fact",
                                        span { class: "lw-fact-label", "FSW" }
                                        span {
                                            if row.is_fsw {
                                                "Yes"
                                            } else {
                                                "No"
                                            }
                                        }
                                    }
                                    div { class: "lw-fact",
                                        span { class: "lw-fact-label", "Captured by" }
                                        span { "{shown(&row.created_by_name)}" }
                                    }
                                    div { class: "lw-fact",
                                        span { class: "lw-fact-label", "Assigned to" }
                                        span { "{shown(&row.assignee_name)}" }
                                    }
                                    div { class: "lw-fact",
                                        span { class: "lw-fact-label", "Created" }
                                        span { "{shown_time(&row.created_at)}" }
                                    }
                                    div { class: "lw-fact",
                                        span { class: "lw-fact-label", "Updated" }
                                        span { "{shown_time(&row.updated_at)}" }
                                    }
                                    div { class: "lw-fact",
                                        span { class: "lw-fact-label", "Client folio" }
                                        span { "{shown(&row.client_no)}" }
                                    }
                                }
                            }
                        }
                    }
                }
            } else {
                div { class: "lw-pane",
                    {manage_cards}
                    {marketing_cards}
                }
            }
        }
    }
}

fn shown(value: &str) -> String {
    let value = value.trim();
    if value.is_empty() {
        "—".to_owned()
    } else {
        value.replace('_', " ")
    }
}

fn shown_partner(name: &str, kind: &str) -> String {
    let name = name.trim();
    if name.is_empty() {
        return "—".to_owned();
    }
    let kind = match kind.trim() {
        "school" => "School",
        "company" => "Company",
        other if other.is_empty() => return name.to_owned(),
        other => other,
    };
    format!("{name} ({kind})")
}

fn shown_time(value: &str) -> String {
    let value = value.trim();
    if value.is_empty() {
        "—".to_owned()
    } else {
        value.trim_end_matches('Z').replace('T', " ")
    }
}

#[derive(Clone, PartialEq)]
struct ProfileItem {
    sort: String,
    time: String,
    title: String,
    detail: String,
}

fn schedule_title(starts_at: &str, ends_at: &str) -> String {
    let start = shown_time(starts_at);
    let end = shown_time(ends_at);
    match (start.split_once(' '), end.split_once(' ')) {
        (Some((start_date, start_clock)), Some((end_date, end_clock)))
            if start_date == end_date =>
        {
            format!("{start_clock} – {end_clock}")
        }
        _ => format!("{start} – {end}"),
    }
}

fn activity(row: &crate::leads_api::LeadRecord) -> Vec<ProfileItem> {
    let mut items = Vec::new();
    for item in &row.comments {
        let time = shown_time(&item.created_at);
        items.push(ProfileItem {
            sort: time.clone(),
            time,
            title: item.body.clone(),
            detail: shown(&item.author),
        });
    }
    for item in &row.assignments {
        let from = if item.from_name.trim().is_empty() {
            "Unassigned".to_owned()
        } else {
            item.from_name.clone()
        };
        let time = shown_time(&item.assigned_at);
        items.push(ProfileItem {
            sort: time.clone(),
            time,
            title: format!("{from} → {}", shown(&item.to_name)),
            detail: format!("{} · by {}", shown(&item.reason), shown(&item.assigned_by)),
        });
    }
    for item in &row.schedules {
        let time = shown_time(&item.starts_at);
        items.push(ProfileItem {
            sort: time.clone(),
            time,
            title: schedule_title(&item.starts_at, &item.ends_at),
            detail: format!(
                "{} · {} · {} · {}",
                shown(&item.officer),
                shown(&item.status),
                shown(&item.location),
                shown(&item.notes),
            ),
        });
    }
    for item in &row.engagements {
        let time = shown_time(&item.occurred_at);
        items.push(ProfileItem {
            sort: time.clone(),
            time,
            title: item.summary.clone(),
            detail: format!("{} · {}", shown(&item.kind), shown(&item.staff)),
        });
    }
    for item in &row.stage_changes {
        let time = shown_time(&item.changed_at);
        let detail = if item.reason.trim().is_empty() {
            format!("Stage changed · by {}", shown(&item.changed_by))
        } else {
            format!("{} · by {}", item.reason.trim(), shown(&item.changed_by))
        };
        items.push(ProfileItem {
            sort: time.clone(),
            time,
            title: format!("{} → {}", shown(&item.from_stage), shown(&item.to_stage)),
            detail,
        });
    }
    for item in &row.events {
        let time = shown_time(&item.registered_at);
        items.push(ProfileItem {
            sort: time.clone(),
            time,
            title: item.name.clone(),
            detail: if item.attended {
                "Attended".to_owned()
            } else {
                "Registered".to_owned()
            },
        });
    }
    items.sort_by(|left, right| right.sort.cmp(&left.sort));
    items
}

#[component]
fn ProfileFacts(rows: Vec<(String, String)>) -> Element {
    rsx! {
        div { class: "lead-profile-fields",
            for (index , row) in rows.iter().enumerate() {
                div { key: "{index}", class: "lead-profile-row",
                    span { class: "lead-profile-label", "{row.0}" }
                    span { class: "lead-profile-value", "{row.1}" }
                }
            }
        }
    }
}

#[component]
fn ProfileList(empty: String, items: Vec<ProfileItem>) -> Element {
    rsx! {
        if items.is_empty() {
            p { class: "page-sub", "{empty}" }
        } else {
            ul { class: "lead-profile-timeline",
                for (index , item) in items.iter().enumerate() {
                    li { key: "{index}", class: "lead-profile-item",
                        div { class: "lead-profile-item-copy",
                            p { class: "lead-profile-title", "{item.title}" }
                            if !item.detail.is_empty() {
                                p { class: "lead-profile-detail", "{item.detail}" }
                            }
                        }
                        p { class: "lead-profile-time", "{item.time}" }
                    }
                }
            }
        }
    }
}

#[component]
pub fn SalesLeads(
    /// Shows the stage graphs under the summary cards (Lead management -> Leads only).
    #[props(default)]
    show_graphs: bool,
) -> Element {
    let nav = navigator();
    let access = use_access();
    let auth = use_auth();
    let lookups = crate::lookups::use_lookups();
    let counts = crate::leads_api::use_new_lead_refresh();
    let mut board = use_signal(crate::leads_api::KanbanPage::default);
    let mut board_loading = use_signal(|| true);
    let mut reload = use_signal(|| 0u32);
    let mut saving = use_signal(|| false);
    let mut view = use_signal(|| "Board".to_owned());
    let mut entry_open = use_signal(|| false);
    let mut first = use_signal(String::new);
    let mut last = use_signal(String::new);
    let mut birthday = use_signal(String::new);
    let mut email = use_signal(String::new);
    let mut phone = use_signal(String::new);
    let mut source = use_signal(|| "Website".to_owned());
    let mut interest = use_signal(|| "Student Visa".to_owned());
    let mut schedule_on = use_signal(crate::leads_api::manila_today);
    let mut starts_at = use_signal(|| "09:00".to_owned());
    let mut fsw = use_signal(|| false);
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let mut force = use_signal(|| false);
    let mut mode = use_signal(|| "All".to_owned());
    let mut officer_filter = use_signal(String::new);
    let mut board_chip = use_signal(String::new);
    let mut faces_open = use_signal(|| false);
    let mut stat_order =
        use_signal(|| restore_order(read_lead_stat_order().as_deref(), LEAD_STAT_IDS));
    let mut dragging_stat = use_signal(|| None::<&'static str>);
    let mut drop_stat = use_signal(|| None::<&'static str>);
    // Sales layout only on /sales/leads; Lead management -> Leads reuses this page.
    let sales_page = matches!(use_route::<Route>(), Route::SalesLeads {});

    let _needle = use_shell_search().get();
    use_effect(move || {
        let _tick = reload();
        let _live = counts.generation();
        let filter = crate::leads_api::KanbanFilter {
            search: use_shell_search().get(),
            officer: officer_filter(),
            chip: board_chip(),
        };
        let Some(token) = auth.session().map(|session| session.access_token) else {
            board_loading.set(false);
            return;
        };
        spawn(async move {
            match crate::leads_api::fetch_kanban(&token, &filter).await {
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
    let officers = active_officers(&loaded);
    let face_limit = if faces_open() {
        officers.len()
    } else {
        OFFICER_FACES.min(officers.len())
    };
    let hidden_officers = officers.len().saturating_sub(face_limit);
    let needle = use_shell_search().get();
    let selected_officer = officer_filter();
    let chip = board_chip();
    let open_leads: usize = page
        .totals
        .iter()
        .filter(|total| total.stage != "Converted" && total.stage != "Lost")
        .map(|total| total.total as usize)
        .sum();
    let all_leads: i64 = page.totals.iter().map(|total| i64::from(total.total)).sum();
    let board_avg = if all_leads == 0 {
        0
    } else {
        (page
            .totals
            .iter()
            .map(|total| i64::from(total.average_score) * i64::from(total.total))
            .sum::<i64>()
            / all_leads) as i32
    };
    let unassigned_count: usize = page
        .totals
        .iter()
        .map(|total| total.unassigned as usize)
        .sum();
    let converted_count: usize = page
        .totals
        .iter()
        .filter(|total| total.stage == "Converted")
        .map(|total| total.total as usize)
        .sum();

    let mut list_leads = loaded.clone();
    if mode() == "Top 50" {
        list_leads.sort_by(|a, b| b.score.cmp(&a.score));
        list_leads.truncate(50);
    } else if mode() == "Assignments" {
        list_leads.retain(|lead| !lead.assigned_to.is_empty());
    } else if mode() == "Engagements" {
        list_leads.clear();
    }
    let rows: Vec<TableRow> = list_leads
        .iter()
        .map(|lead| TableRow {
            id: lead.id.clone(),
            cells: vec![
                Cell::text(lead.name()),
                Cell::text(lead.score.to_string()),
                Cell::text(if lead.created_by_name.trim().is_empty() {
                    "—".to_owned()
                } else {
                    lead.created_by_name.clone()
                }),
                Cell::text(if lead.assignee_name.is_empty() {
                    "Unassigned".to_owned()
                } else {
                    lead.assignee_name.clone()
                }),
                Cell::text(String::new()),
                Cell::text("0".to_owned()),
                Cell::badge(lead.stage.clone()),
                if lead.deadline_flagged {
                    Cell::badge("Overdue".to_owned())
                } else {
                    Cell::text(String::new())
                },
            ],
        })
        .collect();
    let export_source: Vec<_> = if view() == "Board" {
        loaded.clone()
    } else {
        list_leads.clone()
    };
    let export_rows: Vec<Vec<String>> = export_source
        .iter()
        .map(|lead| {
            vec![
                lead.name(),
                lead.score.to_string(),
                if lead.created_by_name.trim().is_empty() {
                    "—".to_owned()
                } else {
                    lead.created_by_name.clone()
                },
                if lead.assignee_name.is_empty() {
                    "Unassigned".to_owned()
                } else {
                    lead.assignee_name.clone()
                },
                String::new(),
                "0".to_owned(),
                lead.stage.clone(),
            ]
        })
        .collect();
    // Marketing users can add leads on Marketing Leads, so they keep that action
    // on Lead management -> Leads. /sales/leads keeps its original rule.
    let can_add = access.admin || access.sales_manager || (show_graphs && access.marketing);
    let sources = lookups.read().lead_source_options();
    let interests = lookups.read().choices("interest");
    let lead_stats: Vec<LeadStat> = stat_order()
        .iter()
        .filter_map(|id| {
            let (title, value, icon, accent) = match *id {
                "open-leads" => (
                    "Open leads",
                    open_leads.to_string(),
                    icons::USERS,
                    StatAccent::Blue,
                ),
                "average-score" => (
                    "Average score",
                    board_avg.to_string(),
                    icons::CHART_COLUMN,
                    StatAccent::Purple,
                ),
                "unassigned" => (
                    "Unassigned",
                    unassigned_count.to_string(),
                    icons::USER,
                    StatAccent::Orange,
                ),
                "converted" => (
                    "Converted",
                    converted_count.to_string(),
                    icons::BADGE_CHECK,
                    StatAccent::Teal,
                ),
                _ => return None,
            };
            Some(LeadStat {
                id,
                title,
                value,
                icon,
                accent,
            })
        })
        .collect();
    let stage_total = |name: &str| -> (f64, f64) {
        page.totals
            .iter()
            .find(|t: &&crate::leads_api::StageTotal| t.stage.eq_ignore_ascii_case(name))
            .map(|t: &crate::leads_api::StageTotal| (f64::from(t.total), f64::from(t.unassigned)))
            .unwrap_or((0.0, 0.0))
    };
    let chart_stages = lookups.read().lead_stage_names();
    let chart_labels: Vec<String> = chart_stages.clone();
    let stage_total_values: Vec<f64> = chart_stages
        .iter()
        .map(|s| stage_total(s).0)
        .collect();
    let stage_unassigned_values: Vec<f64> = chart_stages
        .iter()
        .map(|s| stage_total(s).1)
        .collect();
    let stage_bar_series: Vec<ChartSeries> = vec![
        ChartSeries {
            name: "Total leads".to_owned(),
            color: "var(--chart-blue)".to_owned(),
            data: stage_total_values,
        },
        ChartSeries {
            name: "Unassigned".to_owned(),
            color: "var(--chart-orange)".to_owned(),
            data: stage_unassigned_values,
        },
    ];
    let lost_count = stage_total("Lost").0 as i64;
    let funnel_stages: Vec<FunnelStage> = vec![
        FunnelStage::new("New", "new", stage_total("New").0, "var(--chart-blue)"),
        FunnelStage::new(
            "Contacted",
            "contacted",
            stage_total("Contacted").0,
            "var(--chart-purple)",
        ),
        FunnelStage::new(
            "Under Internal Review",
            "under-internal-review",
            stage_total("Under Internal Review").0,
            "var(--chart-orange)",
        ),
        FunnelStage::new(
            "Converted",
            "converted",
            stage_total("Converted").0,
            "var(--chart-teal)",
        ),
    ];
    let bar_footer = format!(
        "{} leads across {} stages",
        format_compact_number(all_leads as f64),
        chart_stages.len()
    );
    let bar_footer_note = format!("Average score: {board_avg} · Unassigned: {unassigned_count}");
    let funnel_footer = if all_leads > 0 {
        let pct = (converted_count as f64 / all_leads as f64) * 100.0;
        format!("{pct:.1}% of leads converted ({converted_count})")
    } else {
        "No leads in the current view".to_owned()
    };
    let funnel_footer_note = format!("Lost: {lost_count} · Open: {open_leads}");
    let view_switch = rsx! {
        div { class: "lead-view-switch",
            FilterBar {
                options: vec!["Board".into(), "List".into()],
                current: view(),
                on_pick: move |value| view.set(value),
            }
        }
    };

    rsx! {
        section { class: if sales_page { "portal-stack lead-page sales-page" } else { "portal-stack lead-page" },
            if view() != "Board" {
                {view_switch.clone()}
            }

            if view() == "Board" {
                div { class: "lead-metrics",
                    for stat in lead_stats {
                        StatCard {
                            key: "{stat.id}",
                            id: stat.id,
                            title: stat.title.to_owned(),
                            value: stat.value.clone(),
                            loading: board_loading(),
                            icon: stat.icon,
                            accent: stat.accent,
                            dragging: dragging_stat() == Some(stat.id),
                            drop_target: drop_stat() == Some(stat.id)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            && dragging_stat().is_some()
                                && dragging_stat() != Some(stat.id),
                            on_activate: move |_| {},
                            on_drag_start: move |id: &'static str| {
                                dragging_stat.set(Some(id));
                                drop_stat.set(None);
                            },
                            on_drag_over: move |id: &'static str| {
                                if dragging_stat.peek().is_some() && *drop_stat.peek() != Some(id) {
                                    drop_stat.set(Some(id));
                                }
                            },
                            on_drop: move |id: &'static str| {
                                if let Some(from) = *dragging_stat.peek() {
                                    move_lead_stat(&mut stat_order.write(), from, id);
                                    save_lead_stat_order(&stat_order.read());
                                }
                                dragging_stat.set(None);
                                drop_stat.set(None);
                            },
                            on_drag_end: move |_| {
                                dragging_stat.set(None);
                                drop_stat.set(None);
                            },
                            on_move: move |(id, step): (&'static str, i32)| {
                                shift_lead_stat(&mut stat_order.write(), id, step);
                                save_lead_stat_order(&stat_order.read());
                            },
                        }
                    }
                }
                if show_graphs {
                    if board_loading() {
                        div {
                            class: "chart-grid lead-mgmt-charts",
                            "aria-busy": "true",
                            "aria-label": "Loading lead charts",
                            figure { class: "line-chart bar-chart chart-skeleton-card",
                                figcaption { class: "line-chart-head",
                                    div { class: "line-chart-head-text",
                                        span { class: "kanban-skeleton chart-skeleton-title" }
                                        span { class: "kanban-skeleton chart-skeleton-desc" }
                                    }
                                }
                                div {
                                    class: "chart-skeleton-bars",
                                    "aria-hidden": "true",
                                    for (idx , pct) in [68, 42, 86, 54, 74, 36, 62, 48].iter().enumerate() {
                                        div {
                                            key: "{idx}",
                                            class: "chart-skeleton-bar-col",
                                            span {
                                                class: "kanban-skeleton chart-skeleton-bar",
                                                style: "height: {pct}%",
                                            }
                                            span { class: "kanban-skeleton chart-skeleton-tick" }
                                        }
                                    }
                                }
                                div { class: "line-chart-footer",
                                    span { class: "kanban-skeleton chart-skeleton-foot-main" }
                                    span { class: "kanban-skeleton chart-skeleton-foot-note" }
                                }
                            }
                            figure { class: "line-chart funnel-chart chart-skeleton-card",
                                figcaption { class: "line-chart-head",
                                    div { class: "line-chart-head-text",
                                        span { class: "kanban-skeleton chart-skeleton-title" }
                                        span { class: "kanban-skeleton chart-skeleton-desc" }
                                    }
                                }
                                div {
                                    class: "chart-skeleton-funnel",
                                    "aria-hidden": "true",
                                    for (idx , pct) in [96, 74, 52, 32].iter().enumerate() {
                                        div {
                                            key: "{idx}",
                                            class: "chart-skeleton-funnel-row",
                                            span { class: "kanban-skeleton chart-skeleton-funnel-label" }
                                            span { class: "chart-skeleton-funnel-track",
                                                span {
                                                    class: "kanban-skeleton chart-skeleton-funnel-bar",
                                                    style: "width: {pct}%",
                                                }
                                            }
                                            span { class: "kanban-skeleton chart-skeleton-funnel-val" }
                                        }
                                    }
                                }
                                div { class: "line-chart-footer",
                                    span { class: "kanban-skeleton chart-skeleton-foot-main" }
                                    span { class: "kanban-skeleton chart-skeleton-foot-note" }
                                }
                            }
                        }
                    } else if !page.totals.is_empty() {
                        div { class: "chart-grid lead-mgmt-charts",
                            BarChart {
                                title: "Leads by stage".to_owned(),
                                description: "Live per-stage totals and unassigned count".to_owned(),
                                labels: chart_labels.clone(),
                                full_labels: chart_labels,
                                series: stage_bar_series,
                                footer: bar_footer,
                                footer_note: bar_footer_note,
                                footer_icon: icons::CHART_COLUMN,
                            }
                            FunnelChart {
                                title: "Pipeline funnel".to_owned(),
                                description: "Active progression from New through Converted".to_owned(),
                                stages: funnel_stages,
                                footer: funnel_footer,
                                footer_note: funnel_footer_note,
                                footer_icon: icons::TRENDING_UP,
                            }
                        }
                    }
                }
                div { class: "lead-board-tools",
                    if !officers.is_empty() {
                        div {
                            class: "officer-stack",
                            aria_label: "Case officers working open leads",
                            for (index , officer) in officers.iter().take(face_limit).enumerate() {
                                button {
                                    key: "{officer.id}",
                                    r#type: "button",
                                    class: if selected_officer == officer.id { "officer-stack-btn is-active" } else { "officer-stack-btn" },
                                    title: "{officer.name}",
                                    aria_label: "Show leads for {officer.name}",
                                    aria_pressed: selected_officer == officer.id,
                                    onclick: {
                                        let id = officer.id.clone();
                                        move |_| {
                                            if officer_filter() == id {
                                                officer_filter.set(String::new());
                                            } else {
                                                officer_filter.set(id.clone());
                                            }
                                        }
                                    },
                                    Avatar { name: officer.name.clone(), index }
                                }
                            }
                            if hidden_officers > 0 {
                                button {
                                    r#type: "button",
                                    class: "officer-stack-more",
                                    title: "Show every case officer",
                                    aria_label: "{hidden_officers} more case officers",
                                    onclick: move |_| faces_open.set(true),
                                    "+{hidden_officers}"
                                }
                            }
                        }
                    }
                }
                div {
                    class: "lead-chip-row",
                    role: "group",
                    aria_label: "Filter the board",
                    button {
                        r#type: "button",
                        class: if chip.is_empty() { "lead-filter-chip is-active" } else { "lead-filter-chip" },
                        aria_pressed: chip.is_empty(),
                        onclick: move |_| board_chip.set(String::new()),
                        "All"
                    }
                    button {
                        r#type: "button",
                        class: if chip == "unassigned" { "lead-filter-chip is-active" } else { "lead-filter-chip" },
                        aria_pressed: chip == "unassigned",
                        onclick: move |_| {
                            if board_chip() == "unassigned" {
                                board_chip.set(String::new());
                            } else {
                                board_chip.set("unassigned".into());
                            }
                        },
                        "Unassigned"
                    }
                    button {
                        r#type: "button",
                        class: if chip == "fsw" { "lead-filter-chip is-active" } else { "lead-filter-chip" },
                        aria_pressed: chip == "fsw",
                        onclick: move |_| {
                            if board_chip() == "fsw" {
                                board_chip.set(String::new());
                            } else {
                                board_chip.set("fsw".into());
                            }
                        },
                        "FSW"
                    }
                    button {
                        r#type: "button",
                        class: if chip == "score" { "lead-filter-chip is-active" } else { "lead-filter-chip" },
                        aria_pressed: chip == "score",
                        onclick: move |_| {
                            if board_chip() == "score" {
                                board_chip.set(String::new());
                            } else {
                                board_chip.set("score".into());
                            }
                        },
                        "Score 70+"
                    }
                }
                {
                    view_switch.clone()
                }
                {
                    let shown: Vec<_> = loaded
                        .iter()
                        .filter(|lead| {
                            selected_officer.is_empty() || lead.assigned_to == selected_officer
                        })
                        .filter(|lead| lead_matches(lead, &needle))
                        .filter(|lead| match chip.as_str() {
                            "unassigned" => lead.assigned_to.is_empty(),
                            "fsw" => lead.is_fsw,
                            "score" => lead.score >= 70,
                            _ => true,
                        })
                        .cloned()
                        .collect();
                    rsx! {
                        LeadBoard {
                            leads: shown,
                            totals: page.totals.clone(),
                            loading: board_loading(),
                            on_open: {
                                let access = access.clone();
                                move |id: String| {
                                    nav.push(
                                        crate::views::staff::lead_management::lead_detail_route(&access, id),
                                    );
                                }
                            },
                            on_error: move |message: String| {
                                tone.set("error");
                                notice.set(message);
                            },
                        }
                    }
                }
            } else {
                PageToolbar {
                    title: "Sales leads".to_owned(),
                    subtitle: "Listings, assignments, engagements, and the top 50 by score.".to_owned(),
                    export_name: "sales-leads".to_owned(),
                    export_headers: vec![
                        "Name".into(),
                        "Score".into(),
                        "Captured by".into(),
                        "Assigned to".into(),
                        "Schedule".into(),
                        "Engagements".into(),
                        "Stage".into(),
                    ],
                    export_rows: export_rows.clone(),
                    show_exports: false,
                }
                FilterBar {
                    options: vec!["All".into(), "Assignments".into(), "Engagements".into(), "Top 50".into()],
                    current: mode(),
                    on_pick: move |value| mode.set(value),
                }
                RecordTable {
                    columns: vec![
                        "Name".into(),
                        "Score".into(),
                        "Captured by".into(),
                        "Assigned to".into(),
                        "Schedule".into(),
                        "Engagements".into(),
                        "Stage".into(),
                        "Deadline".into(),
                    ],
                    rows,
                    on_open: {
                        let access = access.clone();
                        move |id: String| {
                            nav.push(
                                crate::views::staff::lead_management::lead_detail_route(&access, id),
                            );
                        }
                    },
                }
            }
            if can_add && !entry_open() && !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            if can_add {
                LeadActionBar {
                    title: "Leads".to_owned(),
                    export_name: "sales-leads".to_owned(),
                    export_headers: vec![
                        "Name".into(),
                        "Score".into(),
                        "Captured by".into(),
                        "Assigned to".into(),
                        "Schedule".into(),
                        "Engagements".into(),
                        "Stage".into(),
                    ],
                    export_rows,
                    on_add: move |_| {
                        // Lead management -> Leads: the + opens Web forms instead of the add-lead popup.
                        if show_graphs && access.allows(&Route::MarketingForms {}) {
                            nav.push(Route::MarketingForms {});
                            return;
                        }
                        notice.set(String::new());
                        force.set(false);
                        entry_open.set(true);
                    },
                }
            }
            if can_add && entry_open() && !(show_graphs && access.allows(&Route::MarketingForms {})) {
                div {
                    class: "lead-modal-scrim",
                    onclick: move |_| {
                        entry_open.set(false);
                        force.set(false);
                        if tone() != "ok" {
                            notice.set(String::new());
                        }
                    },
                    onkeydown: move |event: KeyboardEvent| {
                        if event.key() == Key::Escape {
                            event.prevent_default();
                            entry_open.set(false);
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
                                on_input: move |value| first.set(value),
                            }
                            TextField {
                                label: "Last name".to_owned(),
                                value: last(),
                                on_input: move |value| last.set(value),
                            }
                            TextField {
                                label: "Birthday".to_owned(),
                                value: birthday(),
                                input_type: "date".to_owned(),
                                on_input: move |value| birthday.set(value),
                            }
                            TextField {
                                label: "Email".to_owned(),
                                value: email(),
                                input_type: "email".to_owned(),
                                placeholder: "name@company.com".to_owned(),
                                on_input: move |value| {
                                    force.set(false);
                                    email.set(value);
                                },
                            }
                            TextField {
                                label: "Phone".to_owned(),
                                value: phone(),
                                on_input: move |value| {
                                    force.set(false);
                                    phone.set(value);
                                },
                            }
                            SelectField {
                                label: "Source".to_owned(),
                                value: source(),
                                options: sources.clone(),
                                on_input: move |value| source.set(value),
                            }
                            SelectField {
                                label: "Interest".to_owned(),
                                value: interest(),
                                options: interests.clone(),
                                on_input: move |value| interest.set(value),
                            }
                            TextField {
                                label: "Date".to_owned(),
                                value: schedule_on(),
                                input_type: "date".to_owned(),
                                on_input: move |value| schedule_on.set(value),
                            }
                            TextField {
                                label: "Start".to_owned(),
                                value: starts_at(),
                                input_type: "time".to_owned(),
                                on_input: move |value| starts_at.set(value),
                            }
                            CheckField {
                                label: "FSW lead".to_owned(),
                                checked: fsw(),
                                on_change: move |value| fsw.set(value),
                            }
                        }
                        div { class: "portal-inline lead-modal-actions",
                            PrimaryButton {
                                disabled: saving(),
                                onclick: move |_| {
                                    if saving() {
                                        return;
                                    }
                                    let dupes = local_duplicates(&board().leads, &email(), &phone());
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
                                    if first().trim().is_empty() || last().trim().is_empty() {
                                        tone.set("error");
                                        notice.set("First name and last name are required.".to_owned());
                                        return;
                                    }
                                    if !looks_like_email(&email()) {
                                        tone.set("error");
                                        notice.set("A valid email is required.".to_owned());
                                        return;
                                    }
                                    let Some(token) = auth.session().map(|session| session.access_token) else {
                                        tone.set("error");
                                        notice.set("Sign in to continue.".to_owned());
                                        return;
                                    };
                                    let body = serde_json::json!(
                                        { "first_name" : first().trim(), "last_name" : last().trim(), "date_of_birth" : birthday().trim(), "email" :
                                        email().trim(), "phone" : phone().trim(), "source" : source(), "interest" :
                                        interest(), "is_fsw" : fsw(), "schedule_on" : schedule_on(), "starts_at" :
                                        starts_at(), "confirm_duplicate" : force(), }
                                    );
                                    saving.set(true);
                                    spawn(async move {
                                        match crate::leads_api::create_lead(&token, body).await {
                                            Ok(saved) => {
                                                entry_open.set(false);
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
                                                birthday.set(String::new());
                                                email.set(String::new());
                                                phone.set(String::new());
                                                source.set("Website".to_owned());
                                                interest.set("Student Visa".to_owned());
                                                schedule_on.set(crate::leads_api::manila_today());
                                                starts_at.set("09:00".to_owned());
                                                fsw.set(false);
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
                                    entry_open.set(false);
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
        }
    }
}

#[component]
pub fn SalesPipeline() -> Element {
    let store = use_workspace();
    let auth = use_auth();
    let lookups = crate::lookups::use_lookups();
    let mut board = use_signal(|| "Leads".to_owned());
    let mut leads = use_signal(Vec::<crate::leads_api::BoardLead>::new);
    let mut leads_loading = use_signal(|| true);
    let mut reload = use_signal(|| 0u32);
    let mut notice = use_signal(String::new);
    let ws = store.snapshot();
    let lead_stages: Vec<String> = lookups.read().lead_stage_names();

    use_effect(move || {
        let _tick = reload();
        let Some(token) = auth.session().map(|session| session.access_token) else {
            leads_loading.set(false);
            return;
        };
        spawn(async move {
            match crate::leads_api::fetch_kanban(&token, &crate::leads_api::KanbanFilter::default())
                .await
            {
                Ok(page) => leads.set(page.leads),
                Err(message) => notice.set(message),
            }
            leads_loading.set(false);
        });
    });

    let client_stages: Vec<String> = lookups.read().client_stage_names();

    rsx! {
        section { class: "portal-stack sales-page lead-page",
            div { class: "page-header",
                h1 { class: "page-title", "Pipeline" }
                p { class: "page-sub", "Move a card to update its stage." }
            }
            if !notice().is_empty() {
                Notice { tone: "error", text: notice() }
            }
            FilterBar {
                options: vec!["Leads".into(), "Clients".into()],
                current: board(),
                on_pick: move |v| board.set(v),
            }
            if board() == "Leads" {
                div {
                    class: "kanban lead-kanban",
                    "aria-busy": if leads_loading() { "true" } else { "false" },
                    "aria-label": if leads_loading() { "Loading leads" } else { "Lead pipeline" },
                    for stage in lead_stages.iter() {
                        div { key: "{stage}", class: "kanban-col", "data-stage": "{stage.to_ascii_lowercase()}",
                            div { class: "kanban-col-head",
                                div { class: "kanban-col-title",
                                    span { class: "kanban-col-dot", "aria-hidden": "true" }
                                    strong { "{stage}" }
                                    span { class: "kanban-col-count", "{leads().iter().filter(|l| l.stage == *stage).count()}" }
                                }
                            }
                            if leads_loading() {
                                crate::components::lead_board::KanbanSkeletonCards { cards: 3 }
                            }
                            for lead in leads().iter().filter(|l| l.stage == *stage) {
                                div { key: "{lead.id}", class: "kanban-card lead-card",
                                    span { "{lead.name()}" }
                                    select {
                                        value: "{lead.stage}",
                                        onchange: {
                                            let id = lead.id.clone();
                                            let current = lead.stage.clone();
                                            move |e: FormEvent| {
                                                let stage = e.value();
                                                if stage.eq_ignore_ascii_case("converted")
                                                    && !current.eq_ignore_ascii_case("converted")
                                                {
                                                    notice.set(crate::leads_api::CONVERT_ON_LEAD.to_owned());
                                                    return;
                                                }
                                                let id = id.clone();
                                                let Some(token) = auth.session().map(|session| session.access_token) else {
                                                    notice.set("Sign in to continue.".to_owned());
                                                    return;
                                                };
                                                spawn(async move {
                                                    match crate::leads_api::patch_lead(
                                                            &token,
                                                            &id,
                                                            serde_json::json!({ "stage" : stage }),
                                                        )
                                                        .await
                                                    {
                                                        Ok(_) => reload.with_mut(|tick| *tick += 1),
                                                        Err(error) => notice.set(error.message),
                                                    }
                                                });
                                            }
                                        },
                                        for option in lead_stages
                                            .iter()
                                            .filter(|option| { **option != "Converted" || lead.stage == "Converted" })
                                        {
                                            option {
                                                key: "{lead.id}-{option}",
                                                value: "{option}",
                                                "{option}"
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            } else {
                div { class: "kanban lead-kanban",
                    for stage in client_stages.iter() {
                        div { key: "{stage}", class: "kanban-col", "data-stage": "{stage.to_ascii_lowercase()}",
                            div { class: "kanban-col-head",
                                div { class: "kanban-col-title",
                                    span { class: "kanban-col-dot", "aria-hidden": "true" }
                                    strong { "{stage}" }
                                    span { class: "kanban-col-count", "{ws.clients.iter().filter(|c| c.stage == *stage).count()}" }
                                }
                            }
                            for client in ws.clients.iter().filter(|c| c.stage == *stage) {
                                div { key: "{client.id}", class: "kanban-card lead-card",
                                    span { "{client.name}" }
                                    select {
                                        value: "{client.stage}",
                                        onchange: {
                                            let id = client.id.clone();
                                            move |e: FormEvent| {
                                                let stage = e.value();
                                                let id = id.clone();
                                                store
                                                    .update(move |ws| {
                                                        if let Some(row) = ws.clients.iter_mut().find(|c| c.id == id) {
                                                            row.stage = stage;
                                                        }
                                                        ws.audit("changed", &format!("moved client {id}"));
                                                    });
                                            }
                                        },
                                        for option in client_stages.iter() {
                                            option {
                                                key: "{client.id}-{option}",
                                                value: "{option}",
                                                "{option}"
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

#[component]
pub fn SalesAppointments() -> Element {
    let nav = navigator();
    let store = use_workspace();
    let ws = store.snapshot();
    let access = use_access();
    let auth = use_auth();
    let staff_id = auth
        .session()
        .map(|session| session.staff.id)
        .unwrap_or_default();
    let manages = access.manages_leads();
    let mut title = use_signal(|| "Consultation".to_owned());
    let mut date = use_signal(|| "2026-12-16".to_owned());
    let mut start = use_signal(|| "09:30".to_owned());
    let mut end = use_signal(|| "10:30".to_owned());
    let mut officer = use_signal(|| "ST-0003".to_owned());
    let mut client_id = use_signal(|| ws.clients.first().map(|c| c.id.clone()).unwrap_or_default());
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let mut composer_open = use_signal(|| false);
    let mut loaded = use_signal(|| None::<crate::leads_api::CalendarPayload>);
    let mut load_error = use_signal(String::new);
    let people = officers(&ws);
    let clients: Vec<(String, String)> = ws
        .clients
        .iter()
        .map(|c| (c.id.clone(), c.name.clone()))
        .collect();

    // Lead schedules live in the backend calendar (calendar_events), the same
    // source the staff /calendar page reads. For a case officer the API already
    // returns only their own blocks.
    use_effect(move || {
        let Some(token) = auth.session().map(|session| session.access_token) else {
            return;
        };
        spawn(async move {
            match crate::leads_api::fetch_calendar(&token).await {
                Ok(body) => {
                    load_error.set(String::new());
                    loaded.set(Some(body));
                }
                Err(message) => load_error.set(message),
            }
        });
    });

    let book = loaded();
    // Only this officer's lead schedules, even when a manager's account gets
    // every officer's blocks back from the API.
    let mut events: Vec<CalEvent> = book
        .as_ref()
        .map(|body| {
            body.events
                .iter()
                .filter(|row| row.officer == staff_id)
                .map(|row| {
                    let detail = if row.officer_name.is_empty() {
                        row.stage.clone()
                    } else {
                        format!("{} · {}", row.officer_name, row.stage)
                    };
                    CalEvent {
                        id: row.id.clone(),
                        title: row.title.clone(),
                        date: row.date.clone(),
                        start: row.start.clone(),
                        end: row.end_at.clone(),
                        detail,
                        officer: row.officer.clone(),
                        tone: crate::leads_api::stage_tone(&row.stage).to_owned(),
                        lead_id: row.lead_id.clone(),
                        locked: row.converted && !manages,
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    // Appointments booked from this page are kept in the local workspace.
    events.extend(
        ws.calendar
            .iter()
            .filter(|item| item.officer == staff_id)
            .map(|item| {
                let officer_name = if item.officer.is_empty() {
                    String::new()
                } else {
                    ws.staff_name(&item.officer)
                };
                let client = ws.client_name(&item.client_id);
                let detail = match (officer_name.is_empty(), client.is_empty()) {
                    (true, true) => item.kind.clone(),
                    (false, true) => officer_name,
                    (true, false) => client,
                    (false, false) => format!("{officer_name} · {client}"),
                };
                CalEvent {
                    id: item.id.clone(),
                    title: item.title.clone(),
                    date: item.date.clone(),
                    start: item.start.clone(),
                    end: item.end.clone(),
                    detail,
                    officer: item.officer.clone(),
                    tone: String::new(),
                    lead_id: String::new(),
                    locked: false,
                }
            }),
    );
    let notices: Vec<crate::components::calendar::CalNotice> = book
        .as_ref()
        .map(|body| {
            body.absences
                .iter()
                .filter(|row| row.officer == staff_id)
                .map(|row| crate::components::calendar::CalNotice {
                    date: row.date.clone(),
                    officer: row.officer.clone(),
                    name: row.name.clone(),
                    kind: "absent".into(),
                })
                .collect()
        })
        .unwrap_or_default();

    rsx! {
        div { class: "cal-page sales-page",
            if !load_error().is_empty() {
                Notice { tone: "error", text: load_error() }
            }
            CalendarView {
                events,
                roster: Vec::new(),
                composer_open,
                notices,
                officers: Vec::new(),
                viewer: staff_id.clone(),
                on_mark_absent: move |_: (String, String)| {},
                on_clear_absent: move |_: (String, String)| {},
                on_open_lead: move |id: String| {
                    // Open the lead. The lead page loads it with GET /api/leads/{id},
                    // which records the "viewed" audit entry for this staff member.
                    if !id.is_empty() {
                        nav.push(Route::SalesLead { id });
                    }
                },
                on_focus: move |_| {},
                on_open: move |slot: Option<(String, String)>| {
                    notice.set(String::new());
                    if let Some((next_date, next_start)) = slot {
                        date.set(next_date);
                        start.set(next_start.clone());
                        end.set(hour_later(&next_start));
                    }
                },
            div { class: "cal-form",
                p { class: "cal-hint",
                    "A booking is refused when that officer already has an overlapping slot."
                }
                if !notice().is_empty() {
                    Notice { tone: tone(), text: notice() }
                }
                div { class: "portal-form",
                    TextField {
                        label: "Title".to_owned(),
                        value: title(),
                        on_input: move |v| title.set(v),
                    }
                    TextField {
                        label: "Date".to_owned(),
                        value: date(),
                        on_input: move |v| date.set(v),
                    }
                    TextField {
                        label: "Start".to_owned(),
                        value: start(),
                        on_input: move |v| start.set(v),
                    }
                    TextField {
                        label: "End".to_owned(),
                        value: end(),
                        on_input: move |v| end.set(v),
                    }
                    SelectField {
                        label: "Officer".to_owned(),
                        value: officer(),
                        options: people,
                        on_input: move |v| officer.set(v),
                    }
                    SelectField {
                        label: "Client".to_owned(),
                        value: client_id(),
                        options: clients,
                        on_input: move |v| client_id.set(v),
                    }
                }
                PrimaryButton {
                    onclick: move |_| {
                        let id = store
                            .map(|ws| {
                                let mut seq = ws.seq;
                                seq += 1;
                                format!("preview-{seq}")
                            });
                        let item = CalendarItem {
                            id,
                            title: title(),
                            date: date(),
                            start: start(),
                            end: end(),
                            officer: officer(),
                            client_id: client_id(),
                            kind: "team".into(),
                        };
                        match store
                            .update(|ws| {
                                let id = ws.alloc("CA");
                                let mut item = item;
                                item.id = id;
                                ws.book_appointment(item)
                            })
                        {
                            Ok(()) => {
                                tone.set("ok");
                                notice.set("Appointment booked.".to_owned());
                                composer_open.set(false);
                            }
                            Err(err) => {
                                tone.set("error");
                                notice.set(err);
                            }
                        }
                    },
                    "Book"
                }
            }
        }
        }
    }
}

#[component]
pub fn SalesFollowUps() -> Element {
    let store = use_workspace();
    let ws = store.snapshot();
    let rows: Vec<TableRow> = ws
        .tasks
        .iter()
        .filter(|t| t.kind == "follow_up" || t.link_kind == "proposal")
        .map(|task| TableRow {
            id: task.id.clone(),
            cells: vec![
                Cell::text(task.title.clone()),
                Cell::text(task.due.clone()),
                Cell::text(task.link_id.clone()),
                Cell::badge(if task.done { "completed" } else { "pending" }),
            ],
        })
        .collect();
    rsx! {
        section { class: "portal-stack sales-page",
            div { class: "page-header",
                h1 { class: "page-title", "Follow-ups" }
                p { class: "page-sub",
                    "A team task is created when a proposal is marked sent or viewed."
                }
            }
            RecordTable {
                columns: vec!["Task".into(), "Due".into(), "Proposal".into(), "Status".into()],
                rows,
                empty: "No follow-ups yet. Mark a proposal sent to create one.".to_owned(),
                on_open: move |id: String| {
                    store
                        .update(move |ws| {
                            if let Some(task) = ws.tasks.iter_mut().find(|t| t.id == id) {
                                task.done = !task.done;
                            }
                        });
                },
            }
        }
    }
}

#[component]
pub fn SalesApprovals() -> Element {
    let nav = navigator();
    let auth = use_auth();
    let mut proposals = use_signal(Vec::<crate::proposals_api::ProposalRecord>::new);
    let mut loading = use_signal(|| true);
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let session_token = auth.session().map(|session| session.access_token);
    use_effect(move || {
        let Some(token) = session_token.clone() else {
            loading.set(false);
            tone.set("error");
            notice.set("Sign in to continue.".to_owned());
            return;
        };
        spawn(async move {
            match crate::proposals_api::list_proposals(&token).await {
                Ok(rows) => proposals.set(rows),
                Err(err) => {
                    tone.set("error");
                    notice.set(err.message);
                }
            }
            loading.set(false);
        });
    });
    let loaded = proposals();
    let rows: Vec<TableRow> = loaded
        .iter()
        .filter(|proposal| {
            proposal.status == "pending"
                || proposal.status == "draft"
                || proposal.approvals_done < proposal.approvals_needed
        })
        .map(|proposal| TableRow {
            id: proposal.id.clone(),
            cells: vec![
                Cell::text(proposal.title.clone()),
                Cell::text(proposal.client_name.clone()),
                Cell::text(crate::state::format_money(
                    proposal.price,
                    &proposal.currency,
                )),
                Cell::text(format!("{}%", proposal.discount_pct)),
                Cell::text(format!(
                    "{}/{}",
                    proposal.approvals_done, proposal.approvals_needed
                )),
                Cell::badge(proposal.status.clone()),
            ],
        })
        .collect();
    rsx! {
        section { class: "portal-stack sales-page",
            div { class: "page-header",
                h1 { class: "page-title", "Approvals" }
                p { class: "page-sub",
                    "Sales managers and marketing managers approve proposals. One approval is enough."
                }
            }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            if loading() && loaded.is_empty() {
                p { class: "page-sub", "Loading proposals." }
            } else {
                RecordTable {
                    columns: vec![
                        "Proposal".into(),
                        "Client".into(),
                        "Price".into(),
                        "Discount".into(),
                        "Approvals".into(),
                        "Status".into(),
                    ],
                    rows,
                    empty: "No proposals to approve.".to_owned(),
                    on_open: move |id: String| {
                        nav.push(Route::SalesProposal { id });
                    },
                }
            }
        }
    }
}

#[component]
pub fn SalesRankings() -> Element {
    let store = use_workspace();
    let ws = store.snapshot();
    let mut ranks: Vec<(String, usize, usize)> = ws
        .people("case_officer")
        .into_iter()
        .map(|(id, name)| {
            let conversions = ws
                .leads
                .iter()
                .filter(|l| l.assigned_to == id && l.stage == "Converted")
                .count();
            let clients = ws.clients.iter().filter(|c| c.case_officer == id).count();
            (name, conversions, clients)
        })
        .collect();
    ranks.sort_by(|a, b| b.1.cmp(&a.1).then(b.2.cmp(&a.2)));
    let rows: Vec<TableRow> = ranks
        .iter()
        .enumerate()
        .map(|(index, (name, conversions, clients))| TableRow {
            id: name.clone(),
            cells: vec![
                Cell::text((index + 1).to_string()),
                Cell::text(name.clone()),
                Cell::text(conversions.to_string()),
                Cell::text(clients.to_string()),
            ],
        })
        .collect();
    rsx! {
        section { class: "portal-stack sales-page",
            PageToolbar {
                title: "Team rankings".to_owned(),
                subtitle: "Case officers by converted leads, then active clients.".to_owned(),
                export_name: "sales-rankings".to_owned(),
                export_headers: vec!["Rank".into(), "Officer".into(), "Conversions".into(), "Clients".into()],
                export_rows: rows.iter().map(|r| r.cells.iter().map(|c| c.text.clone()).collect()).collect(),
            }
            RecordTable {
                columns: vec!["Rank".into(), "Officer".into(), "Conversions".into(), "Clients".into()],
                rows,
                on_open: move |_| {},
            }
        }
    }
}

#[component]
pub fn SalesLookups() -> Element {
    let store = use_workspace();
    let ws = store.snapshot();
    let staff_id = use_auth()
        .session()
        .map(|session| session.staff.id)
        .unwrap_or_default();
    let mut tab = use_signal(|| "Appointments".to_owned());
    let rows = match tab().as_str() {
        "Schools and programs" => ws
            .schools
            .iter()
            .map(|s| TableRow {
                id: s.id.clone(),
                cells: vec![
                    Cell::text(s.school.clone()),
                    Cell::text(s.program.clone()),
                    Cell::text(s.country.clone()),
                ],
            })
            .collect(),
        "Contracts" => ws
            .contracts
            .iter()
            .map(|c| TableRow {
                id: c.id.clone(),
                cells: vec![
                    Cell::text(c.title.clone()),
                    Cell::text(ws.client_name(&c.client_id)),
                    Cell::text(crate::state::contract_label(&c.kind)),
                    Cell::badge(c.status.clone()),
                ],
            })
            .collect(),
        "Payments" => ws
            .payments
            .iter()
            .map(|p| TableRow {
                id: p.id.clone(),
                cells: vec![
                    Cell::text(ws.client_name(&p.client_id)),
                    Cell::text(crate::state::format_money(p.amount, &p.currency)),
                    Cell::text(p.at.clone()),
                    Cell::badge(p.kind.clone()),
                ],
            })
            .collect(),
        _ => ws
            .calendar
            .iter()
            .filter(|item| item.officer == staff_id)
            .map(|item| TableRow {
                id: item.id.clone(),
                cells: vec![
                    Cell::text(item.title.clone()),
                    Cell::text(item.date.clone()),
                    Cell::text(ws.staff_name(&item.officer)),
                    Cell::text(ws.client_name(&item.client_id)),
                ],
            })
            .collect(),
    };
    let columns = match tab().as_str() {
        "Schools and programs" => vec!["School".into(), "Program".into(), "Country".into()],
        "Contracts" => vec![
            "Contract".into(),
            "Client".into(),
            "Type".into(),
            "Status".into(),
        ],
        "Payments" => vec![
            "Client".into(),
            "Amount".into(),
            "Date".into(),
            "Kind".into(),
        ],
        _ => vec![
            "Title".into(),
            "Date".into(),
            "Officer".into(),
            "Client".into(),
        ],
    };
    rsx! {
        section { class: "portal-stack sales-page",
            div { class: "page-header",
                h1 { class: "page-title", "Lookups" }
                p { class: "page-sub", "Appointments, schools and programs, contracts, and payments." }
            }
            FilterBar {
                options: vec![
                    "Appointments".into(),
                    "Schools and programs".into(),
                    "Contracts".into(),
                    "Payments".into(),
                ],
                current: tab(),
                on_pick: move |v| tab.set(v),
            }
            RecordTable { columns, rows, on_open: move |_| {} }
        }
    }
}
