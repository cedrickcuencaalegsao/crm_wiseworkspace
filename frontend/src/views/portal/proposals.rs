use dioxus::prelude::*;

use crate::components::icons::{self, Icon};

use crate::components::buttons::{PrimaryButton, SecondaryButton};
use crate::hooks::use_auth::use_auth;
use crate::portal_api::{
    add_proposal_comment, confirm_proposal, fetch_contract_detail, fetch_contracts,
    fetch_proposal_detail, fetch_proposals, sign_contract, ContractDetail, ContractSummary,
    PortalApiError, ProposalDetail, ProposalSummary,
};
use crate::routes::Route;

use super::locale::{format_portal_money, format_status_label, use_portal_locale};
use super::placeholders::{PortalEmptyState, PortalSkeleton, SkeletonKind};

/// C.7 — List of proposals prepared for this client.
#[component]
pub fn ClientProposals() -> Element {
    let locale = use_portal_locale();
    let text = locale.text();
    let auth = use_auth();
    let nav = navigator();

    let mut items = use_signal(|| None::<Vec<ProposalSummary>>);
    let mut loading = use_signal(|| true);
    let mut error = use_signal(|| None::<String>);
    let mut reload = use_signal(|| 0u32);

    use_effect(move || {
        let _tick = reload();
        let Some(session) = auth.client() else {
            return;
        };
        loading.set(true);
        error.set(None);
        spawn(async move {
            match fetch_proposals(&session.access_token).await {
                Ok(res) => {
                    items.set(Some(res.proposals));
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

    rsx! {
        section { class: "portal-stack",
            header { class: "page-header",
                h1 { class: "page-title", "{text.proposals}" }
                p { class: "page-sub", "{text.proposals_sub}" }
            }

            if loading() && items().is_none() {
                PortalSkeleton { kind: SkeletonKind::List, label: text.loading }
            } else if let Some(msg) = error() {
                div { class: "card",
                    p { class: "page-sub", "{msg}" }
                    button {
                        class: "portal-profile-retry",
                        r#type: "button",
                        onclick: move |_| reload += 1,
                        "{text.retry}"
                    }
                }
            } else if let Some(list) = items() {
                div { class: "card",
                    if list.is_empty() {
                        PortalEmptyState {
                            icon: icons::FILE_TEXT,
                            title: "No Proposals Yet",
                            text: "No proposals have been sent to you yet. When your consultant sends one, you can review it here, ask for revisions or updates, and confirm it.",
                            Link { class: "portal-btn portal-btn-secondary", to: Route::ClientMessages {},
                                Icon { svg: icons::MESSAGE_SQUARE, size: 16 }
                                span { "{text.message_consultant}" }
                            }
                            Link { class: "portal-btn portal-btn-secondary", to: Route::ClientHome {},
                                Icon { svg: icons::LAYOUT_DASHBOARD, size: 16 }
                                span { "Go to Journey" }
                            }
                        }
                    } else {
                        ul { class: "portal-profile-list",
                            for p in list.iter() {
                                li { key: "{p.id}", class: "portal-profile-list-item",
                                    div { class: "portal-profile-head",
                                        div {
                                            Link {
                                                class: "portal-row-title-link",
                                                to: Route::ClientProposal { id: p.id.clone() },
                                                "{p.title.as_deref().map(str::trim).filter(|t| !t.is_empty()).unwrap_or(&p.proposal_no)}"
                                            }
                                            p { class: "portal-profile-meta",
                                                if p.title.as_deref().is_some_and(|t| !t.trim().is_empty()) {
                                                    "{p.proposal_no} · "
                                                }
                                                "{format_portal_money(p.total_minor, &p.currency)} · Prepared by {p.owner_name}"
                                                if let Some(v) = p.valid_until.as_deref() {
                                                    " · Valid until {locale.fmt_date(v)}"
                                                }
                                            }
                                        }
                                        div { class: "portal-notif-actions",
                                            span {
                                                class: if p.status == "accepted" {
                                                    "portal-profile-badge is-status"
                                                } else {
                                                    "portal-profile-badge is-folio"
                                                },
                                                "{format_status_label(&p.status)}"
                                            }
                                            Link {
                                                class: "portal-mini-btn",
                                                to: Route::ClientProposal { id: p.id.clone() },
                                                "Open"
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

/// Human label for a proposal activity event.
fn event_label(event_type: &str, actor_type: &str) -> String {
    match event_type {
        "created" => "Proposal created".to_owned(),
        "sent" => "Proposal sent to you".to_owned(),
        "viewed" => "Proposal viewed".to_owned(),
        "approved" => "Proposal approved".to_owned(),
        "accepted" | "client_accepted" => "Proposal confirmed".to_owned(),
        "revision_requested" | "client_revision_requested" => "Revision requested".to_owned(),
        "commented" | "client_commented" => {
            if actor_type == "portal" {
                "Comment or update request posted".to_owned()
            } else {
                "Your consultant commented".to_owned()
            }
        }
        "version_saved" | "new_version" | "version_created" => "Proposal updated (new version)".to_owned(),
        other => format_status_label(other),
    }
}

/// Human label for a proposal section key.
fn section_label(section: &str) -> &'static str {
    match section {
        "title" => "Title",
        "service" => "Service",
        "pricing" => "Pricing",
        "summary" => "Summary",
        "items" => "Included Items",
        "milestones" => "Payment Milestones",
        _ => "Proposal",
    }
}

/// Statuses in which the client can confirm (approve) the proposal.
fn proposal_open(status: &str) -> bool {
    matches!(status, "approved" | "sent" | "viewed" | "negotiation")
}

/// Statuses in which the client can comment or ask for revisions. A proposal
/// that staff marked confirmed (`accepted`) stays open for comments and
/// revision requests; only rejected and expired proposals are closed.
fn proposal_respondable(status: &str) -> bool {
    proposal_open(status) || status == "accepted"
}

/// C.7 & C.10 — Proposal detail, line items, milestones, confirmation, comments & revision requests.
#[component]
pub fn ClientProposal(id: String) -> Element {
    let locale = use_portal_locale();
    let text = locale.text();
    let auth = use_auth();
    let nav = navigator();

    let mut detail = use_signal(|| None::<ProposalDetail>);
    let mut loading = use_signal(|| true);
    let mut error = use_signal(|| None::<String>);
    let mut notice = use_signal(|| None::<String>);
    let mut comment_text = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut reload = use_signal(|| 0u32);
    let mut revision_section = use_signal(|| None::<&'static str>);
    let mut section_text = use_signal(String::new);
    let mut signer_name = use_signal(|| {
        auth.client()
            .map(|c| c.portal_user.full_name())
            .unwrap_or_default()
    });
    let mut consent = use_signal(|| false);

    let id_for_load = id.clone();
    use_effect(move || {
        let _tick = reload();
        let pid = id_for_load.clone();
        let Some(session) = auth.client() else {
            return;
        };
        loading.set(true);
        error.set(None);
        spawn(async move {
            match fetch_proposal_detail(&session.access_token, &pid).await {
                Ok(d) => {
                    detail.set(Some(d));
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

    let id_for_confirm = id.clone();
    let on_confirm = move |_| {
        let pid = id_for_confirm.clone();
        let name = signer_name().trim().to_owned();
        if name.len() < 2 {
            notice.set(Some("Please enter your full legal name.".to_owned()));
            return;
        }
        if !consent() {
            notice.set(Some(
                "Please check the electronic signature consent box before signing.".to_owned(),
            ));
            return;
        }
        let Some(session) = auth.client() else {
            return;
        };
        busy.set(true);
        notice.set(None);
        spawn(async move {
            match confirm_proposal(&session.access_token, &pid, &name, true).await {
                Ok(_) => {
                    notice.set(Some(
                        "Proposal signed and approved. Your signature certificate is recorded below."
                            .to_owned(),
                    ));
                    consent.set(false);
                    busy.set(false);
                    reload += 1;
                }
                Err(err) => {
                    notice.set(Some(err.message().to_owned()));
                    busy.set(false);
                }
            }
        });
    };

    let id_for_comment = id.clone();
    let mut submit_comment = move |request_revision: bool| {
        let pid = id_for_comment.clone();
        let body = comment_text().trim().to_owned();
        if body.is_empty() {
            notice.set(Some("Please enter your comment first.".to_owned()));
            return;
        }
        let Some(session) = auth.client() else {
            return;
        };
        busy.set(true);
        notice.set(None);
        spawn(async move {
            match add_proposal_comment(&session.access_token, &pid, &body, request_revision, None).await {
                Ok(_) => {
                    comment_text.set(String::new());
                    notice.set(Some(if request_revision {
                        "Revision request sent to your consultant.".to_owned()
                    } else {
                        "Comment posted.".to_owned()
                    }));
                    busy.set(false);
                    reload += 1;
                }
                Err(err) => {
                    notice.set(Some(err.message().to_owned()));
                    busy.set(false);
                }
            }
        });
    };

    let id_for_section = use_signal(|| id.clone());
    let submit_section_revision = move |_| {
        let pid = id_for_section.peek().clone();
        let Some(section) = revision_section() else {
            return;
        };
        let body = section_text().trim().to_owned();
        if body.is_empty() {
            notice.set(Some(format!(
                "Please describe the revision you would like for the {} section.",
                section_label(section)
            )));
            return;
        }
        let Some(session) = auth.client() else {
            return;
        };
        busy.set(true);
        notice.set(None);
        spawn(async move {
            match add_proposal_comment(&session.access_token, &pid, &body, true, Some(section)).await {
                Ok(_) => {
                    section_text.set(String::new());
                    revision_section.set(None);
                    notice.set(Some(format!(
                        "Revision request for the {} section sent to your consultant.",
                        section_label(section)
                    )));
                    busy.set(false);
                    reload += 1;
                }
                Err(err) => {
                    notice.set(Some(err.message().to_owned()));
                    busy.set(false);
                }
            }
        });
    };

    rsx! {
        section { class: "portal-stack",
            div { class: "portal-back-row",
                Link { class: "portal-inline-link", to: Route::ClientProposals {}, "← Back to proposals" }
            }

            if let Some(msg) = notice() {
                div { class: "card portal-banner",
                    p { "{msg}" }
                    button { class: "portal-mini-btn", r#type: "button", onclick: move |_| notice.set(None), "Dismiss" }
                }
            }

            if loading() && detail().is_none() {
                PortalSkeleton { kind: SkeletonKind::Detail, label: text.loading }
            } else if let Some(msg) = error() {
                div { class: "card",
                    p { class: "page-sub", "{msg}" }
                    button { class: "portal-profile-retry", r#type: "button", onclick: move |_| reload += 1, "{text.retry}" }
                }
            } else if let Some(d) = detail() {
                {
                    let can_respond = proposal_respondable(&d.proposal.status);
                    // Staff can mark a proposal confirmed on their side. The client
                    // can still approve it until they confirm it themselves.
                    let client_confirmed = d.proposal.status == "accepted"
                        && d.events.iter().any(|e| {
                            e.actor_type == "portal"
                                && matches!(e.event_type.as_str(), "client_accepted" | "accepted")
                        });
                    let can_approve = proposal_open(&d.proposal.status) || (d.proposal.status == "accepted" && !client_confirmed);
                    // A proposal the client approved before e-signatures can still be signed.
                    let needs_signature = d.signatures.is_empty()
                        && (can_approve || (client_confirmed && proposal_respondable(&d.proposal.status)));
                    let currency = d.proposal.currency.clone();
                    let title = d
                        .title
                        .as_deref()
                        .map(str::trim)
                        .filter(|t| !t.is_empty())
                        .unwrap_or(&d.proposal.proposal_no)
                        .to_owned();
                    let service = d
                        .service
                        .as_deref()
                        .map(str::trim)
                        .filter(|t| !t.is_empty())
                        .map(str::to_owned);
                    let summary = d
                        .summary
                        .as_deref()
                        .or(d.notes.as_deref())
                        .map(str::trim)
                        .filter(|t| !t.is_empty())
                        .map(str::to_owned);
                    let amount = if d.amount_minor > 0 { d.amount_minor } else { d.subtotal_minor };
                    let revision_form = move |section: &'static str| {
                        rsx! {
                            if can_respond && revision_section() == Some(section) {
                                div { class: "portal-section-revision",
                                    label { class: "portal-section-revision-label", r#for: "portal-section-revision-text",
                                        "Request Revision: {section_label(section)}"
                                    }
                                    textarea {
                                        id: "portal-section-revision-text",
                                        class: "portal-textarea",
                                        rows: "3",
                                        placeholder: "Describe what should change in the {section_label(section)} section…",
                                        value: "{section_text}",
                                        oninput: move |evt: Event<FormData>| section_text.set(evt.value()),
                                    }
                                    div { class: "portal-invoice-actions",
                                        PrimaryButton {
                                            disabled: busy(),
                                            onclick: submit_section_revision,
                                            "Send Revision Request"
                                        }
                                        SecondaryButton {
                                            disabled: busy(),
                                            onclick: move |_| {
                                                revision_section.set(None);
                                                section_text.set(String::new());
                                            },
                                            "Cancel"
                                        }
                                    }
                                }
                            }
                        }
                    };
                    let revision_button = move |section: &'static str| {
                        rsx! {
                            if can_respond {
                                button {
                                    class: "portal-mini-btn portal-section-revise-btn",
                                    r#type: "button",
                                    disabled: busy(),
                                    aria_label: "Request Revision: {section_label(section)}",
                                    onclick: move |_| {
                                        if revision_section() == Some(section) {
                                            revision_section.set(None);
                                        } else {
                                            revision_section.set(Some(section));
                                            section_text.set(String::new());
                                        }
                                    },
                                    Icon { svg: icons::PENCIL, size: 14 }
                                    span { "Request Revision" }
                                }
                            }
                        }
                    };
                    rsx! {
                div { class: "card portal-proposal-doc",
                    div { class: "portal-profile-head",
                        div {
                            p { class: "portal-eyebrow",
                                "Proposal {d.proposal.proposal_no}"
                                if let Some(v) = d.version_no {
                                    " · v{v}"
                                }
                            }
                            h1 { class: "page-title", "{title}" }
                            p { class: "page-sub",
                                "Prepared by {d.proposal.owner_name}"
                                if let Some(valid) = d.proposal.valid_until.as_deref() {
                                    " · Valid until {locale.fmt_date(valid)}"
                                }
                            }
                        }
                        span {
                            class: if d.proposal.status == "accepted" {
                                "portal-profile-badge is-status"
                            } else {
                                "portal-profile-badge is-folio"
                            },
                            "{format_status_label(&d.proposal.status)}"
                        }
                    }

                    // Title
                    div { class: "portal-proposal-section",
                        div { class: "portal-proposal-section-head",
                            h2 { class: "card-title", "Title" }
                            {revision_button("title")}
                        }
                        p { class: "portal-proposal-value", "{title}" }
                        {revision_form("title")}
                    }

                    // Service
                    div { class: "portal-proposal-section",
                        div { class: "portal-proposal-section-head",
                            h2 { class: "card-title", "Service" }
                            {revision_button("service")}
                        }
                        if let Some(service) = service.as_deref() {
                            p { class: "portal-proposal-value", "{service}" }
                        } else {
                            p { class: "portal-proposal-value is-muted", "No service specified." }
                        }
                        {revision_form("service")}
                    }

                    // Pricing
                    div { class: "portal-proposal-section",
                        div { class: "portal-proposal-section-head",
                            h2 { class: "card-title", "Pricing" }
                            {revision_button("pricing")}
                        }
                        dl { class: "portal-proposal-pricing",
                            div { class: "portal-proposal-pricing-row",
                                dt { "Currency" }
                                dd { "{currency}" }
                            }
                            div { class: "portal-proposal-pricing-row",
                                dt { "Amount" }
                                dd { "{format_portal_money(amount, &currency)}" }
                            }
                            div { class: "portal-proposal-pricing-row",
                                dt { "Discount" }
                                dd {
                                    if d.discount_pct > 0 {
                                        "{d.discount_pct}% (-{format_portal_money(d.discount_amount_minor, &currency)})"
                                    } else if d.discount_amount_minor > 0 {
                                        "-{format_portal_money(d.discount_amount_minor, &currency)}"
                                    } else {
                                        "0%"
                                    }
                                }
                            }
                            if d.tax_minor > 0 {
                                div { class: "portal-proposal-pricing-row",
                                    dt { "Tax" }
                                    dd { "{format_portal_money(d.tax_minor, &currency)}" }
                                }
                            }
                            div { class: "portal-proposal-pricing-row is-net",
                                dt { "Net Total" }
                                dd { "{format_portal_money(d.net_total_minor, &currency)}" }
                            }
                        }
                        {revision_form("pricing")}
                    }

                    // Summary / notes
                    div { class: "portal-proposal-section",
                        div { class: "portal-proposal-section-head",
                            h2 { class: "card-title", "Summary / Notes" }
                            {revision_button("summary")}
                        }
                        if let Some(summary) = summary.as_deref() {
                            p { class: "portal-profile-note portal-proposal-summary", "{summary}" }
                        } else {
                            p { class: "portal-proposal-value is-muted", "No summary or notes were added to this proposal." }
                        }
                        {revision_form("summary")}
                    }

                    // Included items
                    if !d.items.is_empty() {
                        div { class: "portal-proposal-section",
                            div { class: "portal-proposal-section-head",
                                h2 { class: "card-title", "Included Items" }
                                {revision_button("items")}
                            }
                            ul { class: "portal-line-items",
                                for item in d.items.iter() {
                                    li { key: "{item.id}",
                                        span { "{item.description} ({format_status_label(&item.kind)}) × {item.quantity}" }
                                        span { "{format_portal_money(item.unit_price_minor * (item.quantity as i64) - item.discount_minor, &currency)}" }
                                    }
                                }
                            }
                            {revision_form("items")}
                        }
                    }

                    // Payment milestones
                    if !d.milestones.is_empty() {
                        div { class: "portal-proposal-section",
                            div { class: "portal-proposal-section-head",
                                h2 { class: "card-title", "Payment Milestones" }
                                {revision_button("milestones")}
                            }
                            ul { class: "portal-line-items",
                                for m in d.milestones.iter() {
                                    li { key: "{m.id}",
                                        span {
                                            "{m.label}"
                                            if let Some(due) = m.due_on.as_deref() {
                                                " (Due {locale.fmt_date(due)})"
                                            }
                                        }
                                        span { "{format_portal_money(m.amount_minor, &currency)}" }
                                    }
                                }
                            }
                            {revision_form("milestones")}
                        }
                    }

                    div { class: "portal-proposal-approve portal-esign-card",
                        if needs_signature {
                            h2 { class: "card-title", "Sign and approve" }
                            p { class: "page-sub", "Happy with this proposal? Type your full legal name to sign and approve it, or use Request Revision on any section that should change." }
                            label { class: "portal-field",
                                span { "Full legal name" }
                                input {
                                    r#type: "text",
                                    placeholder: "Type your full legal name",
                                    value: "{signer_name}",
                                    oninput: move |evt: Event<FormData>| signer_name.set(evt.value()),
                                }
                            }
                            if !signer_name().trim().is_empty() {
                                div { class: "portal-sig-preview",
                                    span { class: "portal-sig-caption", "Electronic signature preview" }
                                    div { class: "portal-sig-script", "{signer_name}" }
                                }
                            }
                            label { class: "portal-checkbox",
                                input {
                                    r#type: "checkbox",
                                    checked: consent(),
                                    onchange: move |evt: Event<FormData>| consent.set(evt.checked()),
                                }
                                span { "I have read this proposal and agree that my typed name constitutes my legally binding electronic signature." }
                            }
                            div { class: "portal-invoice-actions",
                                PrimaryButton {
                                    disabled: busy() || !consent() || signer_name().trim().len() < 2,
                                    onclick: on_confirm,
                                    if busy() { "Signing…" } else { "Sign and approve" }
                                }
                            }
                        } else if client_confirmed {
                            p { class: "portal-proposal-approved",
                                Icon { svg: icons::BADGE_CHECK, size: 18 }
                                span {
                                    "Approved"
                                    if let Some(acc) = d.proposal.accepted_at.as_deref() {
                                        " on {locale.fmt_date(acc)}"
                                    }
                                }
                            }
                        }
                    }
                }

                if let Some(d) = detail() {
                    if !d.signatures.is_empty() {
                        div { class: "card",
                            h2 { class: "card-title", "Electronic Signature Certificate" }
                            ul { class: "portal-profile-list",
                                for sig in d.signatures.iter() {
                                    li { key: "{sig.id}", class: "portal-profile-list-item",
                                        div { class: "portal-profile-head",
                                            strong { {format!("{} ({})", sig.signer_name.as_deref().unwrap_or("Signer"), if sig.signer_type == "staff" { "Administrator".to_owned() } else { "Client".to_owned() })} }
                                            span { class: "portal-profile-meta", "Signed {locale.fmt_date(&sig.signed_at)}" }
                                        }
                                        if let Some(script) = sig.signature_data.as_deref() {
                                            div { class: "portal-sig-script is-compact", "{script}" }
                                        }
                                        p { class: "portal-profile-meta", "SHA-256 Evidence Hash: {sig.evidence_hash}" }
                                    }
                                }
                            }
                        }
                    }
                }

                // Updates & activity timeline
                div { class: "card",
                    h2 { class: "card-title", "Updates & Activity" }
                    if d.events.is_empty() {
                        PortalEmptyState {
                            icon: icons::HISTORY,
                            title: "No Updates Yet",
                            text: "Activity on this proposal, such as sending, revisions, and approvals, will appear here.",
                            compact: true,
                        }
                    } else {
                        ol { class: "portal-timeline",
                            for e in d.events.iter().rev() {
                                li { key: "{e.id}", class: "portal-timeline-item",
                                    span { class: "portal-timeline-dot", "aria-hidden": "true" }
                                    div {
                                        strong { "{event_label(&e.event_type, &e.actor_type)}" }
                                        p { class: "portal-profile-meta",
                                            "{locale.fmt_date(&e.occurred_at)}"
                                            if let Some(v) = e.version_no {
                                                " · v{v}"
                                            }
                                            if e.actor_type == "portal" {
                                                " · by you"
                                            } else if e.actor_type == "staff" {
                                                " · by your consultant"
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // Comments & Revision Requests (C.10)
                div { class: "card",
                    h2 { class: "card-title", "Comments & Revision Requests" }
                    if d.comments.is_empty() {
                        PortalEmptyState {
                            icon: icons::MESSAGE_SQUARE,
                            title: "No Comments Yet",
                            text: "Have a question or want an adjustment? Use Request Revision on a section, or leave a comment below.",
                            compact: true,
                        }
                    } else {
                        ul { class: "portal-profile-list",
                            for c in d.comments.iter() {
                                li { key: "{c.id}", class: "portal-profile-list-item",
                                    div { class: "portal-profile-head",
                                        strong {
                                            "{c.author_name}"
                                            if c.is_revision_request {
                                                span { class: "portal-profile-badge is-danger", style: "margin-left: 8px;", "Revision Requested" }
                                            }
                                            if let Some(section) = c.section.as_deref().filter(|s| !s.trim().is_empty()) {
                                                span { class: "portal-profile-badge is-folio", style: "margin-left: 8px;", "Section: {section_label(section)}" }
                                            }
                                        }
                                        span { class: "portal-profile-meta", "{locale.fmt_date(&c.created_at)}" }
                                    }
                                    p { class: "portal-profile-note", "{c.body}" }
                                }
                            }
                        }
                    }

                    if can_respond {
                    div { class: "portal-comment-form",
                        p { class: "page-sub", "Ask for an update or post a comment with a question. To change part of the proposal, use Request Revision on that section above." }
                        textarea {
                            class: "portal-textarea",
                            rows: "3",
                            placeholder: "Write a question or ask for an update…",
                            value: "{comment_text}",
                            oninput: move |evt: Event<FormData>| comment_text.set(evt.value()),
                        }
                        div { class: "portal-invoice-actions",
                            PrimaryButton {
                                disabled: busy(),
                                onclick: {
                                    let mut submit = submit_comment.clone();
                                    move |_| submit(false)
                                },
                                "Ask for Update / Post Comment"
                            }
                            SecondaryButton {
                                disabled: busy(),
                                onclick: move |_| submit_comment(true),
                                "Request Revision of Whole Proposal"
                            }
                        }
                    }
                    } else {
                        p { class: "page-sub", "This proposal is closed, so new comments and revision requests are no longer accepted." }
                    }
                }
                    }
                }
            }
        }
    }
}

/// C.7 — List of contracts for this client.
#[component]
pub fn ClientContracts() -> Element {
    let locale = use_portal_locale();
    let text = locale.text();
    let auth = use_auth();
    let nav = navigator();

    let mut items = use_signal(|| None::<Vec<ContractSummary>>);
    let mut loading = use_signal(|| true);
    let mut error = use_signal(|| None::<String>);
    let mut reload = use_signal(|| 0u32);

    use_effect(move || {
        let _tick = reload();
        let Some(session) = auth.client() else {
            return;
        };
        loading.set(true);
        error.set(None);
        spawn(async move {
            match fetch_contracts(&session.access_token).await {
                Ok(res) => {
                    items.set(Some(res.contracts));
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

    rsx! {
        section { class: "portal-stack",
            header { class: "page-header",
                h1 { class: "page-title", "{text.contracts}" }
                p { class: "page-sub", "{text.contracts_sub}" }
            }

            if loading() && items().is_none() {
                PortalSkeleton { kind: SkeletonKind::List, label: text.loading }
            } else if let Some(msg) = error() {
                div { class: "card",
                    p { class: "page-sub", "{msg}" }
                    button { class: "portal-profile-retry", r#type: "button", onclick: move |_| reload += 1, "{text.retry}" }
                }
            } else if let Some(list) = items() {
                div { class: "card",
                    if list.is_empty() {
                        PortalEmptyState {
                            icon: icons::FILE_SIGNATURE,
                            title: "No Contracts Yet",
                            text: "No contracts have been issued yet. When your consultant issues one, you can review the terms and sign it electronically here.",
                            Link { class: "portal-btn portal-btn-secondary", to: Route::ClientProposals {},
                                Icon { svg: icons::FILE_TEXT, size: 16 }
                                span { "View Proposals" }
                            }
                            Link { class: "portal-btn portal-btn-secondary", to: Route::ClientMessages {},
                                Icon { svg: icons::MESSAGE_SQUARE, size: 16 }
                                span { "{text.message_consultant}" }
                            }
                        }
                    } else {
                        ul { class: "portal-profile-list",
                            for c in list.iter() {
                                li { key: "{c.id}", class: "portal-profile-list-item",
                                    div { class: "portal-profile-head",
                                        div {
                                            Link {
                                                class: "portal-row-title-link",
                                                to: Route::ClientContract { id: c.id.clone() },
                                                "{c.contract_no} — {format_status_label(&c.kind)}"
                                            }
                                            p { class: "portal-profile-meta",
                                                "Version {c.version_no}"
                                                if let Some(s) = c.signed_at.as_deref() {
                                                    " · Signed {locale.fmt_date(s)}"
                                                } else if let Some(exp) = c.expires_on.as_deref() {
                                                    " · Valid until {locale.fmt_date(exp)}"
                                                }
                                            }
                                        }
                                        div { class: "portal-notif-actions",
                                            span {
                                                class: if c.status == "signed" || c.status == "active" {
                                                    "portal-profile-badge is-status"
                                                } else {
                                                    "portal-profile-badge is-folio"
                                                },
                                                "{format_status_label(&c.status)}"
                                            }
                                            Link {
                                                class: "portal-mini-btn",
                                                to: Route::ClientContract { id: c.id.clone() },
                                                if c.status == "sent" && c.signed_at.is_none() { "Review & sign" } else { "View" }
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

/// C.7 & C.12 — Contract details and electronic signature with tamper-evident SHA-256 certificate.
#[component]
pub fn ClientContract(id: String) -> Element {
    let locale = use_portal_locale();
    let text = locale.text();
    let auth = use_auth();
    let nav = navigator();

    let mut detail = use_signal(|| None::<ContractDetail>);
    let mut loading = use_signal(|| true);
    let mut error = use_signal(|| None::<String>);
    let mut notice = use_signal(|| None::<String>);
    let mut signer_name = use_signal(|| {
        auth.client()
            .map(|c| c.portal_user.full_name())
            .unwrap_or_default()
    });
    let mut consent = use_signal(|| false);
    let mut signing = use_signal(|| false);
    let mut reload = use_signal(|| 0u32);

    let id_for_load = id.clone();
    use_effect(move || {
        let _tick = reload();
        let cid = id_for_load.clone();
        let Some(session) = auth.client() else {
            return;
        };
        loading.set(true);
        error.set(None);
        spawn(async move {
            match fetch_contract_detail(&session.access_token, &cid).await {
                Ok(d) => {
                    detail.set(Some(d));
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

    let id_for_sign = id.clone();
    let on_sign = move |_| {
        let cid = id_for_sign.clone();
        let name = signer_name().trim().to_owned();
        if name.len() < 2 {
            notice.set(Some("Please enter your full legal name.".to_owned()));
            return;
        }
        if !consent() {
            notice.set(Some(
                "Please check the electronic signature consent box before signing.".to_owned(),
            ));
            return;
        }
        let Some(session) = auth.client() else {
            return;
        };
        signing.set(true);
        notice.set(None);
        spawn(async move {
            match sign_contract(&session.access_token, &cid, &name, true).await {
                Ok(_) => {
                    notice.set(Some("Contract signed electronically. Your signature certificate is recorded below.".to_owned()));
                    signing.set(false);
                    reload += 1;
                }
                Err(err) => {
                    notice.set(Some(err.message().to_owned()));
                    signing.set(false);
                }
            }
        });
    };

    rsx! {
        section { class: "portal-stack",
            div { class: "portal-back-row",
                Link { class: "portal-inline-link", to: Route::ClientContracts {}, "← Back to contracts" }
            }

            if let Some(msg) = notice() {
                div { class: "card portal-banner",
                    p { "{msg}" }
                    button { class: "portal-mini-btn", r#type: "button", onclick: move |_| notice.set(None), "Dismiss" }
                }
            }

            if loading() && detail().is_none() {
                PortalSkeleton { kind: SkeletonKind::Detail, label: text.loading }
            } else if let Some(msg) = error() {
                div { class: "card",
                    p { class: "page-sub", "{msg}" }
                    button { class: "portal-profile-retry", r#type: "button", onclick: move |_| reload += 1, "{text.retry}" }
                }
            } else if let Some(d) = detail() {
                div { class: "card",
                    div { class: "portal-profile-head",
                        div {
                            p { class: "portal-eyebrow", "{format_status_label(&d.contract.kind)} · v{d.contract.version_no}" }
                            h1 { class: "page-title", "{d.contract.contract_no}" }
                        }
                        span {
                            class: if d.contract.status == "signed" || d.contract.status == "active" {
                                "portal-profile-badge is-status"
                            } else {
                                "portal-profile-badge is-folio"
                            },
                            "{format_status_label(&d.contract.status)}"
                        }
                    }

                    dl { class: "portal-profile-dl",
                        if let Some(start) = d.contract.starts_on.as_deref() {
                            div { class: "portal-profile-row", dt { "Starts on" } dd { "{locale.fmt_date(start)}" } }
                        }
                        if let Some(exp) = d.contract.expires_on.as_deref() {
                            div { class: "portal-profile-row", dt { "Expires on" } dd { "{locale.fmt_date(exp)}" } }
                        }
                        if let Some(signed) = d.contract.signed_at.as_deref() {
                            div { class: "portal-profile-row", dt { "Signed at" } dd { "{locale.fmt_date(signed)}" } }
                        }
                    }

                    // Render structured terms from content JSON
                    div { class: "portal-contract-terms",
                        h2 { class: "card-title", "Agreement Terms" }
                        if let Some(body) = d.content.get("body").or_else(|| d.content.get("terms")).and_then(|v| v.as_str()) {
                            p { class: "portal-profile-note", "{body}" }
                        } else if let Some(obj) = d.content.as_object() {
                            if obj.is_empty() {
                                PortalEmptyState {
                                    icon: icons::FILE_CHECK,
                                    title: "Standard Agreement Terms",
                                    text: "Standard WISE Immigration & Study Services agreement terms apply.",
                                    compact: true,
                                }
                            } else {
                                dl { class: "portal-profile-dl",
                                    for (k, v) in obj.iter() {
                                        div { key: "{k}", class: "portal-profile-row",
                                            dt { "{format_status_label(k)}" }
                                            dd {
                                                if let Some(s) = v.as_str() {
                                                    "{s}"
                                                } else {
                                                    "{v}"
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        } else {
                            PortalEmptyState {
                                icon: icons::FILE_CHECK,
                                title: "Standard Agreement Terms",
                                text: "Standard WISE Immigration & Study Services agreement terms apply.",
                                compact: true,
                            }
                        }
                    }
                }

                // E-Signature Section (C.12)
                if d.contract.status == "sent" && d.contract.signed_at.is_none() {
                    div { class: "card portal-esign-card",
                        h2 { class: "card-title", "{text.sign_contract}" }
                        p { class: "page-sub", "Type your full legal name below to create a binding electronic signature." }
                        label { class: "portal-field",
                            span { "Full legal name" }
                            input {
                                r#type: "text",
                                placeholder: "Type your full legal name",
                                value: "{signer_name}",
                                oninput: move |evt: Event<FormData>| signer_name.set(evt.value()),
                            }
                        }
                        if !signer_name().trim().is_empty() {
                            div { class: "portal-sig-preview",
                                span { class: "portal-sig-caption", "Electronic signature preview" }
                                div { class: "portal-sig-script", "{signer_name}" }
                            }
                        }
                        label { class: "portal-checkbox",
                            input {
                                r#type: "checkbox",
                                checked: consent(),
                                onchange: move |evt: Event<FormData>| consent.set(evt.checked()),
                            }
                            span { "I have read this contract and agree that my typed name constitutes my legally binding electronic signature." }
                        }
                        div { class: "portal-invoice-actions",
                            PrimaryButton {
                                disabled: signing() || !consent() || signer_name().trim().len() < 2,
                                onclick: on_sign,
                                if signing() { "Signing…" } else { "{text.sign_contract}" }
                            }
                        }
                    }
                }

                // Signature Certificates
                if d.signatures.is_empty() && !(d.contract.status == "sent" && d.contract.signed_at.is_none()) {
                    div { class: "card",
                        h2 { class: "card-title", "Electronic Signature Certificate" }
                        PortalEmptyState {
                            icon: icons::PENCIL,
                            title: "No Signatures Yet",
                            text: "No electronic signatures have been recorded for this contract yet. Your signature certificate will appear here once it is signed.",
                            compact: true,
                            Link { class: "portal-btn portal-btn-secondary", to: Route::ClientMessages {},
                                Icon { svg: icons::MESSAGE_SQUARE, size: 16 }
                                span { "{text.message_consultant}" }
                            }
                        }
                    }
                }
                if !d.signatures.is_empty() {
                    div { class: "card",
                        h2 { class: "card-title", "Electronic Signature Certificate" }
                        ul { class: "portal-profile-list",
                            for sig in d.signatures.iter() {
                                li { key: "{sig.id}", class: "portal-profile-list-item",
                                    div { class: "portal-profile-head",
                                        strong { {format!("{} ({})", sig.signer_name.as_deref().unwrap_or("Signer"), if sig.signer_type == "staff" { "Administrator".to_owned() } else { "Client".to_owned() })} }
                                        span { class: "portal-profile-meta", "Signed {locale.fmt_date(&sig.signed_at)}" }
                                    }
                                    if let Some(script) = sig.signature_data.as_deref() {
                                        div { class: "portal-sig-script is-compact", "{script}" }
                                    }
                                    p { class: "portal-profile-meta", "SHA-256 Evidence Hash: {sig.evidence_hash}" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
