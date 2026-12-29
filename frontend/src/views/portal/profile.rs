use dioxus::prelude::*;

use crate::components::icons::{self, Icon};
use crate::hooks::use_auth::use_auth;
use crate::portal_api::{
    fetch_portal_profile, update_preferences, PortalApiError, PortalProfile,
    UpdatePreferencesPayload,
};
use crate::routes::Route;

use super::locale::{
    format_portal_money, format_status_label, use_portal_locale, PortalDateFormat, PortalLang,
};

/// C.8 & C.13 — Client profile with engagement, payment, document, proposal & contract history
/// plus persisted language, currency, date format, phone region & timezone preferences.
#[component]
pub fn ClientProfile() -> Element {
    let locale = use_portal_locale();
    let text = locale.text();
    let auth = use_auth();
    let nav = navigator();

    let mut profile = use_signal(|| None::<PortalProfile>);
    let mut loading = use_signal(|| true);
    let mut error = use_signal(|| None::<String>);
    let mut active_tab = use_signal(|| "engagements");
    let mut pref_lang = use_signal(|| "en".to_owned());
    let mut pref_currency = use_signal(|| "PHP".to_owned());
    let mut pref_date_fmt = use_signal(|| "locale".to_owned());
    let mut pref_phone_region = use_signal(|| "PH".to_owned());
    let mut pref_timezone = use_signal(|| "Asia/Manila".to_owned());
    let mut pref_phone = use_signal(String::new);
    let mut pref_saving = use_signal(|| false);
    let mut pref_notice = use_signal(|| None::<String>);
    let mut reload = use_signal(|| 0u32);

    use_effect(move || {
        let _tick = reload();
        let Some(session) = auth.client() else {
            return;
        };
        loading.set(true);
        error.set(None);
        spawn(async move {
            match fetch_portal_profile(&session.access_token).await {
                Ok(data) => {
                    let lang_code = data
                        .preferred_language
                        .clone()
                        .unwrap_or_else(|| "en".to_owned());
                    pref_lang.set(lang_code.clone());
                    pref_currency.set(
                        data.preferred_currency
                            .clone()
                            .unwrap_or_else(|| "PHP".to_owned()),
                    );
                    pref_date_fmt.set(data.date_format.clone());
                    pref_phone_region.set(data.phone_region.clone());
                    pref_timezone.set(
                        data.timezone
                            .clone()
                            .unwrap_or_else(|| "Asia/Manila".to_owned()),
                    );
                    pref_phone.set(data.phone.clone().unwrap_or_default());

                    locale.set(PortalLang::from_code(Some(&lang_code)));
                    locale.set_date_format(PortalDateFormat::from_code(&data.date_format));
                    locale.set_phone_region(data.phone_region.clone());
                    locale.set_currency(data.preferred_currency.clone());

                    profile.set(Some(data));
                    loading.set(false);
                }
                Err(PortalApiError::Unauthorized) => {
                    auth.sign_out();
                    nav.replace(Route::ClientAuth {});
                }
                Err(PortalApiError::Message(msg)) => {
                    error.set(Some(msg));
                    loading.set(false);
                }
            }
        });
    });

    let on_save_prefs = move |evt: Event<FormData>| {
        evt.prevent_default();
        let Some(session) = auth.client() else {
            return;
        };
        let lang_val = pref_lang();
        let cur_val = pref_currency();
        let df_val = pref_date_fmt();
        let pr_val = pref_phone_region();
        let tz_val = pref_timezone();
        let phone_val = pref_phone().trim().to_owned();

        pref_saving.set(true);
        pref_notice.set(None);
        spawn(async move {
            let payload = UpdatePreferencesPayload {
                preferred_language: Some(lang_val.clone()),
                preferred_currency: Some(cur_val.clone()),
                date_format: Some(df_val.clone()),
                phone_region: Some(pr_val.clone()),
                timezone: Some(tz_val),
                phone: if phone_val.is_empty() { None } else { Some(phone_val) },
            };
            match update_preferences(&session.access_token, &payload).await {
                Ok(saved) => {
                    if let Some(ref l) = saved.preferred_language {
                        locale.set(PortalLang::from_code(Some(l)));
                        auth.set_client_language(l);
                    }
                    locale.set_date_format(PortalDateFormat::from_code(&saved.date_format));
                    locale.set_phone_region(saved.phone_region.clone());
                    locale.set_currency(saved.preferred_currency.clone());
                    pref_notice.set(Some(text.preferences_saved.to_owned()));
                    pref_saving.set(false);
                    reload += 1;
                }
                Err(err) => {
                    pref_notice.set(Some(err.message().to_owned()));
                    pref_saving.set(false);
                }
            }
        });
    };

    if loading() && profile().is_none() {
        return rsx! {
            section { class: "portal-stack portal-page", "aria-busy": "true", "aria-live": "polite",
                span { class: "portal-sr-only", "{text.loading}" }
                header { class: "portal-page-header",
                    h1 { class: "portal-large-title", "{text.profile}" }
                }
                div { class: "portal-identity portal-skeleton-card",
                    div { class: "portal-skeleton portal-skeleton-avatar" }
                    div { class: "portal-identity-text",
                        div { class: "portal-skeleton portal-skeleton-line is-title" }
                        div { class: "portal-skeleton portal-skeleton-line is-medium" }
                    }
                }
                div { class: "portal-two-col",
                    for i in 0..2 {
                        div { key: "{i}", class: "portal-group portal-skeleton-card",
                            div { class: "portal-skeleton portal-skeleton-line is-medium" }
                            div { class: "portal-skeleton portal-skeleton-line" }
                            div { class: "portal-skeleton portal-skeleton-line" }
                            div { class: "portal-skeleton portal-skeleton-line is-short" }
                        }
                    }
                }
            }
        };
    }

    if let Some(msg) = error() {
        return rsx! {
            section { class: "portal-stack portal-page",
                header { class: "portal-page-header",
                    h1 { class: "portal-large-title", "{text.profile}" }
                }
                div { class: "portal-error-state", role: "alert",
                    span { class: "portal-error-icon", Icon { svg: icons::CIRCLE_ALERT, size: 26 } }
                    h2 { class: "portal-error-title", "{text.profile_error_title}" }
                    p { class: "portal-error-text", "{msg} {text.profile_error_hint}" }
                    button {
                        class: "portal-btn portal-btn-primary",
                        r#type: "button",
                        onclick: move |_| reload += 1,
                        Icon { svg: icons::REFRESH_CW, size: 16 }
                        span { "{text.retry}" }
                    }
                }
            }
        };
    }

    let Some(p) = profile() else {
        return rsx! {};
    };

    let tab = active_tab();
    let full_name = super::chrome::display_name(&p.full_name);
    let mono = super::chrome::initials(&full_name);
    let status_label = format_status_label(&p.status);
    let status_class = match p.status.trim().to_ascii_lowercase().as_str() {
        "active" | "approved" | "completed" => "portal-pill is-success",
        "on_hold" | "pending" => "portal-pill is-warning",
        _ => "portal-pill is-neutral",
    };
    let status_icon = match p.status.trim().to_ascii_lowercase().as_str() {
        "active" | "approved" | "completed" => icons::BADGE_CHECK,
        "on_hold" | "pending" => icons::TIMER,
        _ => icons::ACTIVITY,
    };
    let phone_display = p
        .phone
        .as_deref()
        .map(str::trim)
        .filter(|s: &&str| !s.is_empty())
        .map(|v: &str| locale.fmt_phone(v))
        .unwrap_or_else(|| "—".to_owned());
    let dob_display = p
        .date_of_birth
        .as_deref()
        .map(|v: &str| locale.fmt_date(v))
        .unwrap_or_else(|| "—".to_owned());
    let consultant = p
        .case_officer
        .as_deref()
        .map(str::trim)
        .filter(|s: &&str| !s.is_empty())
        .map(str::to_owned);
    let partner_display = {
        let name = p.partner_name.as_deref().map(str::trim).unwrap_or("");
        if name.is_empty() {
            "—".to_owned()
        } else {
            match p.partner_kind.as_deref().map(str::trim).unwrap_or("") {
                "school" => format!("{name} (School)"),
                "company" => format!("{name} (Company)"),
                "" => name.to_owned(),
                other => format!("{name} ({other})"),
            }
        }
    };
    let notice = pref_notice();
    let notice_ok = notice.as_deref() == Some(text.preferences_saved);

    let history_tabs: Vec<(&'static str, &'static str, usize)> = vec![
        ("engagements", text.engagements, p.engagements.len()),
        ("payments", text.payments, p.payments.len()),
        ("documents", text.documents, p.documents.len()),
        ("proposals", text.proposals, p.proposals.len()),
        ("contracts", text.contracts, p.contracts.len()),
    ];

    rsx! {
        section { class: "portal-stack portal-page",
            header { class: "portal-page-header",
                h1 { class: "portal-large-title", "{text.profile}" }
                p { class: "portal-page-sub", "{text.profile_sub}" }
            }

            // Client identity header card
            div { class: "portal-identity",
                span { class: "portal-avatar portal-avatar-xl", "aria-hidden": "true", "{mono}" }
                div { class: "portal-identity-text",
                    p { class: "portal-eyebrow", "{text.folio} {p.client_no}" }
                    h2 { class: "portal-identity-name", "{full_name}" }
                    div { class: "portal-pill-row",
                        if let Some(stage) = p.stage.as_deref() {
                            span { class: "portal-pill is-stage",
                                Icon { svg: icons::LOCATE_FIXED, size: 14 }
                                span { "{stage}" }
                            }
                        }
                        span { class: "{status_class}",
                            Icon { svg: status_icon, size: 14 }
                            span { "{status_label}" }
                        }
                    }
                }
                div { class: "portal-consultant-card",
                    span { class: "portal-consultant-icon", Icon { svg: icons::USER, size: 18 } }
                    div {
                        p { class: "portal-consultant-label", "{text.consultant}" }
                        p { class: "portal-consultant-name",
                            if let Some(officer) = consultant.as_deref() {
                                "{officer}"
                            } else {
                                "{text.not_assigned}"
                            }
                        }
                        if let Some(branch) = p.branch_name.as_deref().filter(|b: &&str| !b.trim().is_empty()) {
                            p { class: "portal-consultant-branch", "{branch}" }
                        }
                    }
                }
            }

            div { class: "portal-two-col",
                // Personal information
                div { class: "portal-group-wrap",
                    div { class: "portal-group-head",
                        h2 { class: "portal-group-title", "{text.personal_information}" }
                    }
                    dl { class: "portal-group portal-settings-list",
                        div { class: "portal-settings-row",
                            dt { span { class: "portal-row-icon is-blue", Icon { svg: icons::USER, size: 16 } } span { "{text.full_name}" } }
                            dd { "{full_name}" }
                        }
                        div { class: "portal-settings-row",
                            dt { span { class: "portal-row-icon is-indigo", Icon { svg: icons::INBOX, size: 16 } } span { "{text.email}" } }
                            dd { "{p.email}" }
                        }
                        div { class: "portal-settings-row",
                            dt { span { class: "portal-row-icon is-teal", Icon { svg: icons::PHONE, size: 16 } } span { "{text.phone}" } }
                            dd { class: "portal-tabular", "{phone_display}" }
                        }
                        div { class: "portal-settings-row",
                            dt { span { class: "portal-row-icon is-orange", Icon { svg: icons::CALENDAR, size: 16 } } span { "{text.date_of_birth}" } }
                            dd { class: "portal-tabular", "{dob_display}" }
                        }
                        div { class: "portal-settings-row",
                            dt { span { class: "portal-row-icon is-blue", Icon { svg: icons::MAP_PIN, size: 16 } } span { "{text.nationality}" } }
                            dd { "{opt_dash(p.nationality.as_deref())}" }
                        }
                        div { class: "portal-settings-row",
                            dt { span { class: "portal-row-icon is-indigo", Icon { svg: icons::BUILDING_2, size: 16 } } span { "{text.residence}" } }
                            dd { "{opt_dash(p.residence_country.as_deref())}" }
                        }
                        div { class: "portal-settings-row",
                            dt { span { class: "portal-row-icon is-teal", Icon { svg: icons::LOCATE_FIXED, size: 16 } } span { "{text.destination}" } }
                            dd { "{opt_dash(p.destination_country.as_deref())}" }
                        }
                        div { class: "portal-settings-row",
                            dt { span { class: "portal-row-icon is-neutral", Icon { svg: icons::TIMER, size: 16 } } span { "{text.opened}" } }
                            dd { class: "portal-tabular", "{locale.fmt_date(&p.created_at)}" }
                        }
                    }
                }

                // Assigned team
                div { class: "portal-group-wrap",
                    div { class: "portal-group-head",
                        h2 { class: "portal-group-title", "{text.assigned_team}" }
                    }
                    dl { class: "portal-group portal-settings-list",
                        div { class: "portal-settings-row",
                            dt { span { "{text.branch}" } }
                            dd { "{opt_dash(p.branch_name.as_deref())}" }
                        }
                        div { class: "portal-settings-row",
                            dt { span { "{text.case_officer}" } }
                            dd { "{opt_dash(p.case_officer.as_deref())}" }
                        }
                        div { class: "portal-settings-row",
                            dt { span { "{text.admission_officer}" } }
                            dd { "{opt_dash(p.admission_officer.as_deref())}" }
                        }
                        div { class: "portal-settings-row",
                            dt { span { "{text.processing_officer}" } }
                            dd { "{opt_dash(p.processing_officer.as_deref())}" }
                        }
                    }
                    if !p.applicants.is_empty() {
                        div { class: "portal-group-head portal-group-head-sub",
                            h3 { class: "portal-group-title", "{text.co_applicants}" }
                        }
                        ul { class: "portal-group portal-list",
                            for app in p.applicants.iter() {
                                li { key: "{app.id}", class: "portal-list-row",
                                    span { class: "portal-avatar portal-avatar-sm", "aria-hidden": "true",
                                        "{super::chrome::initials(&app.full_name)}"
                                    }
                                    div { class: "portal-row-body",
                                        strong { class: "portal-row-title", "{super::chrome::display_name(&app.full_name)}" }
                                        p { class: "portal-row-sub",
                                            "{format_status_label(&app.relationship)}"
                                            if let Some(nat) = app.nationality.as_deref() {
                                                " · {nat}"
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // Lead details carried over from the linked lead
            div { class: "portal-group-wrap",
                div { class: "portal-group-head",
                    h2 { class: "portal-group-title", "{text.lead_details}" }
                    if let Some(lead_no) = p.lead_no.as_deref().filter(|v: &&str| !v.trim().is_empty()) {
                        span { class: "portal-group-meta portal-tabular", "{lead_no}" }
                    }
                }
                dl { class: "portal-group portal-settings-list",
                    div { class: "portal-settings-row",
                        dt { span { class: "portal-row-icon is-blue", Icon { svg: icons::MEGAPHONE, size: 16 } } span { "{text.source}" } }
                        dd { "{opt_dash(p.source.as_deref())}" }
                    }
                    div { class: "portal-settings-row",
                        dt { span { class: "portal-row-icon is-indigo", Icon { svg: icons::GRADUATION_CAP, size: 16 } } span { "{text.interest_program}" } }
                        dd { "{opt_dash(p.interest.as_deref())}" }
                    }
                    div { class: "portal-settings-row",
                        dt { span { class: "portal-row-icon is-teal", Icon { svg: icons::BUILDING_2, size: 16 } } span { "{text.partner}" } }
                        dd { "{partner_display}" }
                    }
                    div { class: "portal-settings-row",
                        dt { span { class: "portal-row-icon is-orange", Icon { svg: icons::MESSAGE_SQUARE, size: 16 } } span { "{text.language}" } }
                        dd { "{opt_dash(p.language.as_deref())}" }
                    }
                    div { class: "portal-settings-row",
                        dt { span { class: "portal-row-icon is-neutral", Icon { svg: icons::CLOCK, size: 16 } } span { "{text.timezone}" } }
                        dd { "{opt_dash(p.timezone.as_deref())}" }
                    }
                    div { class: "portal-settings-row",
                        dt { span { class: "portal-row-icon is-blue", Icon { svg: icons::MAP_PIN, size: 16 } } span { "{text.home_address}" } }
                        dd { "{opt_dash(p.home_address.as_deref())}" }
                    }
                }
            }

            // C.13 Regional preferences
            div { class: "portal-group-wrap",
                div { class: "portal-group-head",
                    h2 { class: "portal-group-title", "{text.preferences}" }
                }
                form { class: "portal-group portal-settings-list portal-prefs-form", onsubmit: on_save_prefs,
                    div { class: "portal-settings-row",
                        label { r#for: "portal-pref-lang", "{text.language}" }
                        select {
                            id: "portal-pref-lang",
                            class: "portal-settings-select",
                            value: "{pref_lang}",
                            onchange: move |evt: Event<FormData>| pref_lang.set(evt.value()),
                            option { value: "en", "English (EN)" }
                            option { value: "fil", "Filipino (FIL)" }
                        }
                    }
                    div { class: "portal-settings-row",
                        label { r#for: "portal-pref-currency", "{text.currency}" }
                        select {
                            id: "portal-pref-currency",
                            class: "portal-settings-select",
                            value: "{pref_currency}",
                            onchange: move |evt: Event<FormData>| pref_currency.set(evt.value()),
                            option { value: "PHP", "PHP (₱)" }
                            option { value: "USD", "USD ($)" }
                            option { value: "AUD", "AUD (A$)" }
                            option { value: "CAD", "CAD (C$)" }
                            option { value: "NZD", "NZD (NZ$)" }
                            option { value: "GBP", "GBP (£)" }
                            option { value: "EUR", "EUR (€)" }
                        }
                    }
                    div { class: "portal-settings-row",
                        label { r#for: "portal-pref-date", "{text.date_format}" }
                        select {
                            id: "portal-pref-date",
                            class: "portal-settings-select",
                            value: "{pref_date_fmt}",
                            onchange: move |evt: Event<FormData>| pref_date_fmt.set(evt.value()),
                            option { value: "locale", "Regional (Dec 27, 2026 / 27 Dis 2026)" }
                            option { value: "iso", "ISO (2026-12-27)" }
                            option { value: "dmy", "DD/MM/YYYY (27/12/2026)" }
                            option { value: "mdy", "MM/DD/YYYY (12/27/2026)" }
                        }
                    }
                    div { class: "portal-settings-row",
                        label { r#for: "portal-pref-region", "{text.phone_region}" }
                        select {
                            id: "portal-pref-region",
                            class: "portal-settings-select",
                            value: "{pref_phone_region}",
                            onchange: move |evt: Event<FormData>| pref_phone_region.set(evt.value()),
                            option { value: "PH", "Philippines (+63)" }
                            option { value: "AU", "Australia (+61)" }
                            option { value: "CA", "Canada (+1)" }
                            option { value: "US", "United States (+1)" }
                            option { value: "GB", "United Kingdom (+44)" }
                        }
                    }
                    div { class: "portal-settings-row",
                        label { r#for: "portal-pref-tz", "{text.timezone}" }
                        input {
                            id: "portal-pref-tz",
                            class: "portal-settings-input",
                            r#type: "text",
                            placeholder: "e.g. Asia/Manila",
                            value: "{pref_timezone}",
                            oninput: move |evt: Event<FormData>| pref_timezone.set(evt.value()),
                        }
                    }
                    div { class: "portal-settings-row",
                        label { r#for: "portal-pref-phone", "{text.phone_number}" }
                        input {
                            id: "portal-pref-phone",
                            class: "portal-settings-input",
                            r#type: "tel",
                            placeholder: "e.g. +63 917 123 4567",
                            autocomplete: "tel",
                            value: "{pref_phone}",
                            oninput: move |evt: Event<FormData>| pref_phone.set(evt.value()),
                        }
                    }
                    div { class: "portal-settings-footer",
                        p {
                            class: if notice_ok { "portal-prefs-status is-ok" } else { "portal-prefs-status is-error" },
                            role: "status",
                            "aria-live": "polite",
                            if let Some(msg) = notice.as_deref() {
                                if notice_ok {
                                    Icon { svg: icons::CHECK, size: 15 }
                                }
                                span { "{msg}" }
                            }
                        }
                        button {
                            class: "portal-btn portal-btn-primary",
                            r#type: "submit",
                            disabled: pref_saving(),
                            if pref_saving() { "{text.saving}" } else { "{text.save_preferences}" }
                        }
                    }
                }
            }

            // Activity & history (same entries as the staff lead Activity & History, without internal comments)
            div { class: "portal-group-wrap",
                div { class: "portal-group-head",
                    h2 { class: "portal-group-title", "{text.activity_history}" }
                    span { class: "portal-group-meta", "{text.activity_history_sub}" }
                }
                if p.activity.is_empty() {
                    div { class: "portal-group portal-empty",
                        span { class: "portal-empty-icon", Icon { svg: icons::HISTORY, size: 22 } }
                        p { class: "portal-empty-title", "{text.no_activity_history_title}" }
                        p { class: "portal-empty-text", "{text.no_activity_history_text}" }
                    }
                } else {
                    ul { class: "portal-group portal-list",
                        for item in p.activity.iter() {
                            li { key: "{item.id}", class: "portal-list-row",
                                span {
                                    class: match item.kind.as_str() {
                                        "stage_change" | "client_stage_change" => "portal-row-icon is-blue",
                                        "assignment" => "portal-row-icon is-indigo",
                                        "schedule" => "portal-row-icon is-orange",
                                        "event" => "portal-row-icon is-teal",
                                        _ => "portal-row-icon is-neutral",
                                    },
                                    Icon {
                                        svg: match item.kind.as_str() {
                                            "stage_change" | "client_stage_change" => icons::ACTIVITY,
                                            "assignment" => icons::USER,
                                            "schedule" => icons::CALENDAR,
                                            "event" => icons::MEGAPHONE,
                                            _ => icons::MESSAGE_SQUARE,
                                        },
                                        size: 18,
                                    }
                                }
                                div { class: "portal-row-body",
                                    strong { class: "portal-row-title", "{item.title}" }
                                    if !item.detail.trim().is_empty() {
                                        p { class: "portal-row-sub", "{item.detail}" }
                                    }
                                }
                                span { class: "portal-row-meta portal-tabular", "{item.occurred_at}" }
                            }
                        }
                    }
                }
            }

            // C.8 Complete case history
            div { class: "portal-group-wrap",
                div { class: "portal-group-head",
                    h2 { class: "portal-group-title", "{text.case_history}" }
                }
                div { class: "portal-segmented", role: "tablist", "aria-label": "{text.case_history}",
                    for (key, label, count) in history_tabs {
                        button {
                            key: "{key}",
                            class: if tab == key { "portal-segment is-active" } else { "portal-segment" },
                            r#type: "button",
                            role: "tab",
                            "aria-selected": if tab == key { "true" } else { "false" },
                            onclick: move |_| active_tab.set(key),
                            span { "{label}" }
                            span { class: "portal-segment-count", "{count}" }
                        }
                    }
                }

                match tab {
                    "payments" => rsx! {
                        if p.payments.is_empty() {
                            div { class: "portal-group portal-empty",
                                span { class: "portal-empty-icon", Icon { svg: icons::SHEET, size: 22 } }
                                p { class: "portal-empty-title", "{text.no_payments}" }
                                p { class: "portal-empty-text", "{text.no_payments_hint}" }
                                div { class: "portal-empty-actions",
                                    Link { class: "portal-btn portal-btn-secondary", to: Route::ClientPayments {}, "{text.payments}" }
                                }
                            }
                        } else {
                            ul { class: "portal-group portal-list",
                                for item in p.payments.iter() {
                                    li { key: "{item.id}", class: "portal-list-row",
                                        span { class: "portal-row-icon is-orange", Icon { svg: icons::SHEET, size: 18 } }
                                        div { class: "portal-row-body",
                                            strong { class: "portal-row-title portal-tabular",
                                                "{item.payment_no} · {format_portal_money(item.amount_minor, &item.currency)}"
                                            }
                                            p { class: "portal-row-sub",
                                                "{format_status_label(&item.method)}"
                                                if let Some(inv) = item.invoice_no.as_deref() {
                                                    " · {text.invoice} {inv}"
                                                }
                                                if let Some(rec) = item.received_at.as_deref() {
                                                    " · {locale.fmt_date(rec)}"
                                                }
                                            }
                                        }
                                        span { class: "portal-pill is-neutral", "{format_status_label(&item.status)}" }
                                    }
                                }
                            }
                        }
                    },
                    "documents" => rsx! {
                        if p.documents.is_empty() {
                            div { class: "portal-group portal-empty",
                                span { class: "portal-empty-icon", Icon { svg: icons::FOLDER, size: 22 } }
                                p { class: "portal-empty-title", "{text.no_documents}" }
                                p { class: "portal-empty-text", "{text.no_documents_hint}" }
                                div { class: "portal-empty-actions",
                                    Link { class: "portal-btn portal-btn-secondary", to: Route::ClientDocuments {},
                                        Icon { svg: icons::UPLOAD, size: 16 }
                                        span { "{text.upload_document_tc}" }
                                    }
                                }
                            }
                        } else {
                            ul { class: "portal-group portal-list",
                                for item in p.documents.iter() {
                                    li { key: "{item.id}", class: "portal-list-row",
                                        span { class: "portal-row-icon is-blue", Icon { svg: icons::FILE_TEXT, size: 18 } }
                                        div { class: "portal-row-body",
                                            strong { class: "portal-row-title", "{item.document_type_name}" }
                                            p { class: "portal-row-sub", "{item.file_name} · {text.uploaded} {locale.fmt_date(&item.created_at)}" }
                                            if let Some(reason) = item.rejection_reason.as_deref().filter(|r: &&str| !r.trim().is_empty()) {
                                                p { class: "portal-row-sub is-danger", "{text.rejection_reason}: {reason}" }
                                            }
                                        }
                                        span {
                                            class: match item.review_status.as_str() {
                                                "approved" => "portal-pill is-success",
                                                "rejected" => "portal-pill is-danger",
                                                _ => "portal-pill is-warning",
                                            },
                                            Icon {
                                                svg: match item.review_status.as_str() {
                                                    "approved" => icons::BADGE_CHECK,
                                                    "rejected" => icons::CIRCLE_ALERT,
                                                    _ => icons::TIMER,
                                                },
                                                size: 13,
                                            }
                                            span { "{format_status_label(&item.review_status)}" }
                                        }
                                    }
                                }
                            }
                        }
                    },
                    "proposals" => rsx! {
                        if p.proposals.is_empty() {
                            div { class: "portal-group portal-empty",
                                span { class: "portal-empty-icon", Icon { svg: icons::FILE_TEXT, size: 22 } }
                                p { class: "portal-empty-title", "{text.no_proposals}" }
                                p { class: "portal-empty-text", "{text.no_proposals_hint}" }
                            }
                        } else {
                            ul { class: "portal-group portal-list",
                                for item in p.proposals.iter() {
                                    li { key: "{item.id}", class: "portal-list-row",
                                        span { class: "portal-row-icon is-indigo", Icon { svg: icons::FILE_TEXT, size: 18 } }
                                        div { class: "portal-row-body",
                                            Link {
                                                class: "portal-row-title portal-row-title-link portal-tabular",
                                                to: Route::ClientProposal { id: item.id.clone() },
                                                "{item.proposal_no} · {format_portal_money(item.total_minor, &item.currency)}"
                                            }
                                            p { class: "portal-row-sub", "{locale.fmt_date(&item.created_at)}" }
                                        }
                                        span { class: "portal-pill is-stage", "{format_status_label(&item.status)}" }
                                        Icon { svg: icons::CHEVRON_RIGHT, size: 16, class: "portal-row-chevron" }
                                    }
                                }
                            }
                        }
                    },
                    "contracts" => rsx! {
                        if p.contracts.is_empty() {
                            div { class: "portal-group portal-empty",
                                span { class: "portal-empty-icon", Icon { svg: icons::PENCIL, size: 22 } }
                                p { class: "portal-empty-title", "{text.no_contracts}" }
                                p { class: "portal-empty-text", "{text.no_contracts_hint}" }
                            }
                        } else {
                            ul { class: "portal-group portal-list",
                                for item in p.contracts.iter() {
                                    li { key: "{item.id}", class: "portal-list-row",
                                        span { class: "portal-row-icon is-teal", Icon { svg: icons::PENCIL, size: 18 } }
                                        div { class: "portal-row-body",
                                            Link {
                                                class: "portal-row-title portal-row-title-link",
                                                to: Route::ClientContract { id: item.id.clone() },
                                                "{item.contract_no} · {format_status_label(&item.kind)}"
                                            }
                                            p { class: "portal-row-sub",
                                                if let Some(s) = item.signed_at.as_deref() {
                                                    "{text.signed} {locale.fmt_date(s)}"
                                                } else {
                                                    "{text.created} {locale.fmt_date(&item.created_at)}"
                                                }
                                            }
                                        }
                                        span { class: "portal-pill is-neutral", "{format_status_label(&item.status)}" }
                                        Icon { svg: icons::CHEVRON_RIGHT, size: 16, class: "portal-row-chevron" }
                                    }
                                }
                            }
                        }
                    },
                    _ => rsx! {
                        if p.engagements.is_empty() {
                            div { class: "portal-group portal-empty",
                                span { class: "portal-empty-icon", Icon { svg: icons::MESSAGE_SQUARE, size: 22 } }
                                p { class: "portal-empty-title", "{text.no_engagements}" }
                                p { class: "portal-empty-text", "{text.no_engagements_hint}" }
                                div { class: "portal-empty-actions",
                                    Link { class: "portal-btn portal-btn-secondary", to: Route::ClientMessages {},
                                        Icon { svg: icons::MESSAGE_SQUARE, size: 16 }
                                        span { "{text.message_consultant}" }
                                    }
                                }
                            }
                        } else {
                            ul { class: "portal-group portal-list",
                                for item in p.engagements.iter() {
                                    li { key: "{item.id}", class: "portal-list-row",
                                        span { class: "portal-row-icon is-blue", Icon { svg: icons::MESSAGE_SQUARE, size: 18 } }
                                        div { class: "portal-row-body",
                                            strong { class: "portal-row-title", "{format_status_label(&item.kind)} · {item.staff_name}" }
                                            if !item.summary.trim().is_empty() {
                                                p { class: "portal-row-sub", "{item.summary}" }
                                            }
                                        }
                                        span { class: "portal-row-meta", "{locale.fmt_date(&item.occurred_at)}" }
                                    }
                                }
                            }
                        }
                    },
                }
            }
        }
    }
}

fn opt_dash(value: Option<&str>) -> String {
    value
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| "—".to_owned())
}
