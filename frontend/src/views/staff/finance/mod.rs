use dioxus::prelude::*;

use crate::components::buttons::{PrimaryButton, SecondaryButton};
use crate::components::page_toolbar::PageToolbar;
use crate::components::portal_form::{Notice, SelectField, TextField};
use crate::components::record_table::{Cell, RecordTable, TableRow};
use crate::finance_api::{InvoiceRecord, PaymentRecord};
use crate::hooks::use_auth::use_auth;
use crate::state::{
    contract_label, format_money, parse_money, use_workspace, CURRENCIES,
};

#[component]
pub fn FinanceClients() -> Element {
    let store = use_workspace();
    let ws = store.snapshot();
    let mut query = use_signal(String::new);
    let needle = query().to_ascii_lowercase();
    let clients: Vec<_> = ws
        .clients
        .iter()
        .filter(|c| {
            needle.is_empty()
                || c.name.to_ascii_lowercase().contains(&needle)
                || c.email.to_ascii_lowercase().contains(&needle)
                || c.id.to_ascii_lowercase().contains(&needle)
        })
        .cloned()
        .collect();
    let rows: Vec<TableRow> = clients
        .iter()
        .map(|c| TableRow {
            id: c.id.clone(),
            cells: vec![
                Cell::text(c.name.clone()),
                Cell::text(c.email.clone()),
                Cell::badge(if c.endorsed_finance {
                    "endorsed".to_owned()
                } else {
                    c.stage.clone()
                }),
            ],
        })
        .collect();
    rsx! {
        section { class: "portal-stack",
            div { class: "page-header",
                h1 { class: "page-title", "Client lookup" }
                p { class: "page-sub", "Find a client before recording a payment or contract." }
            }
            TextField { label: "Name, email, or id".to_owned(), value: query(), on_input: move |v| query.set(v) }
            RecordTable {
                columns: vec!["Client".into(), "Email".into(), "Status".into()],
                rows,
                on_open: move |_| {},
            }
        }
    }
}

#[component]
pub fn FinancePayments() -> Element {
    let auth = use_auth();
    let mut invoices = use_signal(Vec::<InvoiceRecord>::new);
    let mut payments = use_signal(Vec::<PaymentRecord>::new);
    let mut invoice_id = use_signal(String::new);
    let mut amount = use_signal(|| "1000".to_owned());
    let mut note = use_signal(|| "Bank transfer".to_owned());
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let mut loading = use_signal(|| true);
    let mut saving = use_signal(|| false);
    let mut revision = use_signal(|| 0u32);

    let session_token = auth.session().map(|session| session.access_token);
    use_effect(move || {
        let _ = revision();
        let Some(token) = session_token.clone() else {
            loading.set(false);
            tone.set("error");
            notice.set("Sign in to continue.".to_owned());
            return;
        };
        spawn(async move {
            loading.set(true);
            match crate::finance_api::list_invoices(&token).await {
                Ok(rows) => {
                    let current = invoice_id.peek().clone();
                    if !payable(&rows).iter().any(|row| row.id == current) {
                        if let Some(first) = payable(&rows).first() {
                            invoice_id.set(first.id.clone());
                        }
                    }
                    invoices.set(rows);
                }
                Err(err) => {
                    tone.set("error");
                    notice.set(err.message);
                }
            }
            match crate::finance_api::list_payments(&token).await {
                Ok(rows) => payments.set(rows),
                Err(err) => {
                    tone.set("error");
                    notice.set(err.message);
                }
            }
            loading.set(false);
        });
    });

    let options: Vec<(String, String)> = payable(&invoices())
        .iter()
        .map(|invoice| {
            (
                invoice.id.clone(),
                format!(
                    "{} · {} · due {}",
                    invoice.client_name,
                    invoice.invoice_no,
                    format_money(invoice.outstanding_minor, &invoice.currency)
                ),
            )
        })
        .collect();
    let rows: Vec<TableRow> = payments()
        .iter()
        .map(|payment| TableRow {
            id: payment.id.clone(),
            cells: vec![
                Cell::text(payment.client_name.clone()),
                Cell::text(format_money(payment.amount_minor, &payment.currency)),
                Cell::badge(payment.kind.clone()),
                Cell::text(payment.at.clone()),
                Cell::text(payment.note.clone()),
            ],
        })
        .collect();

    rsx! {
        section { class: "portal-stack",
            PageToolbar {
                title: "Payments".to_owned(),
                subtitle: "Only confirmed proposals can take a payment.".to_owned(),
                export_name: "payments".to_owned(),
                export_headers: vec!["Client".into(), "Amount".into(), "Kind".into(), "Date".into(), "Note".into()],
                export_rows: rows.iter().map(|r| r.cells.iter().map(|c| c.text.clone()).collect()).collect(),
            }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            if loading() && invoices().is_empty() {
                p { class: "page-sub", "Loading payments." }
            } else if options.is_empty() {
                p { class: "page-sub", "No confirmed proposals have an invoice yet." }
            } else {
                div { class: "card",
                    div { class: "portal-form",
                        SelectField { label: "Invoice".to_owned(), value: invoice_id(), options, on_input: move |v| invoice_id.set(v) }
                        TextField { label: "Amount".to_owned(), value: amount(), on_input: move |v| amount.set(v) }
                        TextField { label: "Note".to_owned(), value: note(), on_input: move |v| note.set(v) }
                    }
                    PrimaryButton {
                        disabled: saving(),
                        onclick: move |_| {
                            let Some(value) = parse_money(&amount()) else {
                                tone.set("error");
                                notice.set("Enter an amount.".to_owned());
                                return;
                            };
                            let Some(token) = auth.session().map(|session| session.access_token) else {
                                tone.set("error");
                                notice.set("Sign in to continue.".to_owned());
                                return;
                            };
                            let reference = note().trim().to_owned();
                            let body = serde_json::json!({
                                "invoice_id": invoice_id(),
                                "amount_minor": value,
                                "method": "bank_transfer",
                                "reference_no": if reference.is_empty() { serde_json::Value::Null } else { serde_json::Value::String(reference) },
                            });
                            saving.set(true);
                            spawn(async move {
                                match crate::finance_api::record_payment(&token, body).await {
                                    Ok(()) => {
                                        tone.set("ok");
                                        notice.set("Payment recorded.".to_owned());
                                        let next = revision.peek().saturating_add(1);
                                        revision.set(next);
                                    }
                                    Err(err) => {
                                        tone.set("error");
                                        notice.set(err.message);
                                    }
                                }
                                saving.set(false);
                            });
                        },
                        "Record payment"
                    }
                }
            }
            if !(loading() && payments().is_empty()) {
                RecordTable {
                    columns: vec!["Client".into(), "Amount".into(), "Kind".into(), "Date".into(), "Note".into()],
                    rows,
                    empty: "No payments yet.".to_owned(),
                    on_open: move |_| {},
                }
            }
        }
    }
}

#[component]
pub fn FinanceContracts() -> Element {
    let lookups = crate::lookups::use_lookups();
    let auth = use_auth();
    let mut kind = use_signal(|| "all".to_owned());
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let mut contracts = use_signal(Vec::<crate::contracts_api::StaffContract>::new);
    let mut clients = use_signal(Vec::<crate::contracts_api::ContractClientOption>::new);
    let mut selected = use_signal(|| None::<crate::contracts_api::StaffContractDetail>);
    let mut loading = use_signal(|| true);
    let mut saving = use_signal(|| false);
    let mut revision = use_signal(|| 0u32);

    let mut client_id = use_signal(String::new);
    let mut new_kind = use_signal(String::new);
    let mut terms = use_signal(String::new);
    let mut starts_on = use_signal(String::new);
    let mut expires_on = use_signal(String::new);
    let access = crate::access::use_access();
    let is_admin = access.admin;
    let mut admin_signer = use_signal(|| {
        auth.session()
            .map(|session| {
                format!("{} {}", session.staff.first_name.trim(), session.staff.last_name.trim())
                    .trim()
                    .to_owned()
            })
            .unwrap_or_default()
    });
    let mut admin_consent = use_signal(|| false);
    let mut admin_signing = use_signal(|| false);

    let session_token = auth.session().map(|session| session.access_token);
    let token_for_load = session_token.clone();
    use_effect(move || {
        let _ = revision();
        let Some(token) = token_for_load.clone() else {
            loading.set(false);
            tone.set("error");
            notice.set("Sign in to continue.".to_owned());
            return;
        };
        spawn(async move {
            loading.set(true);
            match crate::contracts_api::list_contracts(&token, None).await {
                Ok(rows) => contracts.set(rows),
                Err(err) => {
                    tone.set("error");
                    notice.set(err.message);
                }
            }
            if let Ok(rows) = crate::contracts_api::contract_clients(&token).await {
                clients.set(rows);
            }
            loading.set(false);
        });
    });

    let kind_choices = lookups.read().choices("contract_kind");
    let options: Vec<(String, String)> = std::iter::once(("all".to_owned(), "All types".to_owned()))
        .chain(kind_choices.iter().cloned())
        .collect();
    let mut new_kind_options: Vec<(String, String)> =
        vec![("".to_owned(), "Choose a type".to_owned())];
    new_kind_options.extend(kind_choices.iter().cloned());
    let mut client_options: Vec<(String, String)> =
        vec![("".to_owned(), "Choose a client".to_owned())];
    client_options.extend(clients().into_iter().map(|c| {
        let label = match c.email.as_deref().filter(|e| !e.is_empty()) {
            Some(email) => format!("{} · {}", c.name, email),
            None => c.name,
        };
        (c.id, label)
    }));

    let rows: Vec<TableRow> = contracts()
        .iter()
        .filter(|c| kind() == "all" || c.kind == kind())
        .map(|c| TableRow {
            id: c.id.clone(),
            cells: vec![
                Cell::text(c.contract_no.clone()),
                Cell::text(c.client_name.clone()),
                Cell::text(contract_label(&c.kind)),
                Cell::badge(c.status.clone()),
                Cell::text(c.expires_on.clone().unwrap_or_else(|| "—".to_owned())),
                Cell::text(if c.signature_count > 0 {
                    format!(
                        "Signed by {}",
                        c.signer_name.clone().unwrap_or_else(|| "client".to_owned())
                    )
                } else if c.status == "sent" {
                    "Awaiting signature".to_owned()
                } else {
                    "—".to_owned()
                }),
            ],
        })
        .collect();

    let token_for_open = session_token.clone();
    let open = move |id: String| {
        let Some(token) = token_for_open.clone() else {
            return;
        };
        spawn(async move {
            match crate::contracts_api::contract_detail(&token, &id).await {
                Ok(detail) => selected.set(Some(detail)),
                Err(err) => {
                    tone.set("error");
                    notice.set(err.message);
                }
            }
        });
    };

    let mut create = move |send: bool| {
        let Some(token) = auth.session().map(|session| session.access_token) else {
            return;
        };
        if client_id().is_empty() || new_kind().is_empty() || terms().trim().is_empty() {
            tone.set("error");
            notice.set("Choose the client and contract type, and write the terms.".to_owned());
            return;
        }
        let body = serde_json::json!({
            "client_id": client_id(),
            "kind": new_kind(),
            "terms": terms(),
            "starts_on": starts_on(),
            "expires_on": expires_on(),
            "send": send,
        });
        saving.set(true);
        spawn(async move {
            match crate::contracts_api::create_contract(&token, body).await {
                Ok(detail) => {
                    tone.set("ok");
                    notice.set(if send {
                        format!("{} was created and sent to the client for signing.", detail.contract.contract_no)
                    } else {
                        format!("{} was saved as a draft.", detail.contract.contract_no)
                    });
                    selected.set(Some(detail));
                    terms.set(String::new());
                    revision += 1;
                }
                Err(err) => {
                    tone.set("error");
                    notice.set(err.message);
                }
            }
            saving.set(false);
        });
    };

    let admin_sign = move |_| {
        let Some(token) = auth.session().map(|session| session.access_token) else {
            return;
        };
        let Some(id) = selected().map(|d| d.contract.id) else {
            return;
        };
        let name = admin_signer().trim().to_owned();
        if name.chars().count() < 2 {
            tone.set("error");
            notice.set("Type your full legal name to sign.".to_owned());
            return;
        }
        if !admin_consent() {
            tone.set("error");
            notice.set("Check the consent box before signing.".to_owned());
            return;
        }
        admin_signing.set(true);
        spawn(async move {
            match crate::contracts_api::sign_contract(&token, &id, &name).await {
                Ok(detail) => {
                    tone.set("ok");
                    notice.set(format!("{} was signed electronically for the agency.", detail.contract.contract_no));
                    selected.set(Some(detail));
                    admin_consent.set(false);
                    revision += 1;
                }
                Err(err) => {
                    tone.set("error");
                    notice.set(err.message);
                }
            }
            admin_signing.set(false);
        });
    };

    let token_for_send = session_token.clone();
    let send_selected = move |_| {
        let Some(token) = token_for_send.clone() else {
            return;
        };
        let Some(id) = selected().map(|d| d.contract.id) else {
            return;
        };
        saving.set(true);
        spawn(async move {
            match crate::contracts_api::send_contract(&token, &id).await {
                Ok(detail) => {
                    tone.set("ok");
                    notice.set(format!("{} was sent to the client for signing.", detail.contract.contract_no));
                    selected.set(Some(detail));
                    revision += 1;
                }
                Err(err) => {
                    tone.set("error");
                    notice.set(err.message);
                }
            }
            saving.set(false);
        });
    };

    rsx! {
        section { class: "portal-stack",
            div { class: "page-header",
                h1 { class: "page-title", "Contracts" }
                p { class: "page-sub", "Initial consultation, MOA education, MOA generic, and retainer. Open a contract to see its electronic signatures." }
            }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            div { class: "esign-split",
                div { class: "card esign-panel",
                    h2 { class: "card-title", "New contract" }
                    SelectField { label: "Client".to_owned(), value: client_id(), options: client_options, on_input: move |v| client_id.set(v) }
                    SelectField { label: "Type".to_owned(), value: new_kind(), options: new_kind_options, on_input: move |v| new_kind.set(v) }
                    crate::components::portal_form::AreaField { label: "Terms".to_owned(), value: terms(), on_input: move |v| terms.set(v) }
                    TextField { label: "Starts on".to_owned(), value: starts_on(), input_type: "date".to_owned(), on_input: move |v| starts_on.set(v) }
                    TextField { label: "Expires on".to_owned(), value: expires_on(), input_type: "date".to_owned(), on_input: move |v| expires_on.set(v) }
                    div { class: "esign-actions",
                        SecondaryButton { disabled: saving(), onclick: move |_| create(false), "Save draft" }
                        PrimaryButton { disabled: saving(), onclick: move |_| create(true), "Create and send for signature" }
                    }
                }
                div { class: "card esign-panel",
                    h2 { class: "card-title", "Contracts" }
                    SelectField { label: "Type".to_owned(), value: kind(), options, on_input: move |v| kind.set(v) }
                    if loading() && contracts().is_empty() {
                        p { class: "page-sub", "Loading contracts." }
                    }
                    RecordTable {
                        columns: vec!["Contract".into(), "Client".into(), "Type".into(), "Status".into(), "Expires".into(), "E-signature".into()],
                        rows,
                        empty: "No contracts yet.".to_owned(),
                        on_open: open,
                    }
                }
            }
            if let Some(d) = selected() {
                div { class: "card esign-panel",
                    div { class: "esign-detail-head",
                        div {
                            h2 { class: "card-title", "{d.contract.contract_no} · {d.contract.client_name}" }
                            p { class: "page-sub", "{contract_label(&d.contract.kind)} · version {d.contract.version_no} · {d.contract.status}" }
                        }
                        if d.contract.status == "draft" {
                            PrimaryButton { disabled: saving(), onclick: send_selected, "Send for signature" }
                        }
                    }
                    if let Some(body) = d.content.get("body").or_else(|| d.content.get("terms")).and_then(|v| v.as_str()) {
                        p { class: "esign-terms", "{body}" }
                    }
                    h3 { class: "esign-subtitle", "Electronic signatures" }
                    if d.signatures.is_empty() {
                        p { class: "page-sub",
                            if d.contract.status == "draft" {
                                "This contract is a draft. Send it to the client so they can sign it."
                            } else {
                                "No electronic signature has been recorded yet."
                            }
                        }
                    } else {
                        ul { class: "esign-list",
                            for sig in d.signatures.iter() {
                                li { key: "{sig.id}", class: "esign-item",
                                    div { class: "esign-item-head",
                                        strong {
                                            "{sig.signer_name.as_deref().unwrap_or_default()} · "
                                            if sig.signer_type == "staff" { "Administrator" } else { "Client" }
                                        }
                                        span { class: "page-sub", "Signed {sig.signed_at} (PHT)" }
                                    }
                                    if let Some(script) = sig.signature_data.as_deref() {
                                        div { class: "portal-sig-script is-compact", "{script}" }
                                    }
                                    p { class: "page-sub esign-hash", "SHA-256 evidence hash: {sig.evidence_hash}" }
                                    if let Some(ip) = sig.ip_address.as_deref() {
                                        p { class: "page-sub", "IP address: {ip}" }
                                    }
                                }
                            }
                        }
                    }
                    if is_admin {
                        {
                            let admin_signed = d.signatures.iter().any(|sig| sig.signer_type == "staff");
                            let signable = matches!(d.contract.status.as_str(), "sent" | "signed" | "active");
                            rsx! {
                                if admin_signed {
                                    p { class: "page-sub", "You have signed this contract for the agency." }
                                } else if signable {
                                    div { class: "esign-admin-sign",
                                        h3 { class: "esign-subtitle", "Administrator e-signature" }
                                        p { class: "page-sub", "Type your full legal name to sign this contract for the agency. Your signature is recorded next to the client's." }
                                        TextField {
                                            label: "Full legal name".to_owned(),
                                            value: admin_signer(),
                                            on_input: move |v| admin_signer.set(v),
                                        }
                                        if !admin_signer().trim().is_empty() {
                                            div { class: "portal-sig-preview",
                                                span { class: "portal-sig-caption", "Electronic signature preview" }
                                                div { class: "portal-sig-script", "{admin_signer}" }
                                            }
                                        }
                                        label { class: "portal-checkbox",
                                            input {
                                                r#type: "checkbox",
                                                checked: admin_consent(),
                                                onchange: move |evt: Event<FormData>| admin_consent.set(evt.checked()),
                                            }
                                            span { "I agree that my typed name is my legally binding electronic signature for the agency." }
                                        }
                                        div { class: "esign-actions",
                                            PrimaryButton {
                                                disabled: admin_signing() || !admin_consent() || admin_signer().trim().chars().count() < 2,
                                                onclick: admin_sign,
                                                if admin_signing() { "Signing…" } else { "Sign as administrator" }
                                            }
                                        }
                                    }
                                } else {
                                    p { class: "page-sub", "Send this contract to the client before signing it for the agency." }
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
pub fn FinanceInvoices() -> Element {
    let auth = use_auth();
    let mut invoices = use_signal(Vec::<InvoiceRecord>::new);
    let mut payments = use_signal(Vec::<PaymentRecord>::new);
    let mut invoice_id = use_signal(String::new);
    let mut amount = use_signal(|| "500".to_owned());
    let mut notice = use_signal(String::new);
    let mut tone = use_signal(|| "ok");
    let mut loading = use_signal(|| true);
    let mut saving = use_signal(|| false);
    let mut revision = use_signal(|| 0u32);

    let session_token = auth.session().map(|session| session.access_token);
    use_effect(move || {
        let _ = revision();
        let Some(token) = session_token.clone() else {
            loading.set(false);
            tone.set("error");
            notice.set("Sign in to continue.".to_owned());
            return;
        };
        spawn(async move {
            loading.set(true);
            match crate::finance_api::list_invoices(&token).await {
                Ok(rows) => {
                    let current = invoice_id.peek().clone();
                    if !rows.iter().any(|row| row.id == current) {
                        if let Some(first) = rows.first() {
                            invoice_id.set(first.id.clone());
                        }
                    }
                    invoices.set(rows);
                }
                Err(err) => {
                    tone.set("error");
                    notice.set(err.message);
                }
            }
            match crate::finance_api::list_payments(&token).await {
                Ok(rows) => payments.set(rows),
                Err(err) => {
                    tone.set("error");
                    notice.set(err.message);
                }
            }
            loading.set(false);
        });
    });

    let options: Vec<(String, String)> = invoices()
        .iter()
        .map(|invoice| {
            (
                invoice.id.clone(),
                format!(
                    "{} · {} {}",
                    invoice.client_name,
                    invoice.currency,
                    invoice_badge(&invoice.status)
                ),
            )
        })
        .collect();
    let rows: Vec<TableRow> = invoices()
        .iter()
        .map(|invoice| TableRow {
            id: invoice.id.clone(),
            cells: vec![
                Cell::text(invoice.client_name.clone()),
                Cell::text(invoice.currency.clone()),
                Cell::text(format_money(invoice.total_minor, &invoice.currency)),
                Cell::text(format_money(invoice.paid_minor, &invoice.currency)),
                Cell::badge(invoice_badge(&invoice.status)),
                Cell::text(if invoice.stripe == "none" {
                    "—".into()
                } else {
                    invoice.stripe.clone()
                }),
            ],
        })
        .collect();
    let currencies = CURRENCIES.join(", ");

    rsx! {
        section { class: "portal-stack",
            div { class: "page-header",
                h1 { class: "page-title", "Invoices" }
                p { class: "page-sub", "Partial payments, refunds, reminders, and a simulated Stripe checkout. Currencies: {currencies}." }
            }
            if !notice().is_empty() {
                Notice { tone: tone(), text: notice() }
            }
            if loading() && invoices().is_empty() {
                p { class: "page-sub", "Loading invoices." }
            } else if options.is_empty() {
                p { class: "page-sub", "No invoices yet." }
            } else {
                div { class: "card",
                    div { class: "portal-form",
                        SelectField { label: "Invoice".to_owned(), value: invoice_id(), options, on_input: move |v| invoice_id.set(v) }
                        TextField { label: "Amount".to_owned(), value: amount(), on_input: move |v| amount.set(v) }
                    }
                    div { class: "portal-inline",
                        SecondaryButton {
                            disabled: saving(),
                            onclick: move |_| {
                                let Some(value) = parse_money(&amount()) else { tone.set("error"); notice.set("Enter an amount.".into()); return; };
                                let Some(token) = auth.session().map(|session| session.access_token) else {
                                    tone.set("error");
                                    notice.set("Sign in to continue.".into());
                                    return;
                                };
                                let body = serde_json::json!({
                                    "invoice_id": invoice_id(),
                                    "amount_minor": value,
                                    "method": "other",
                                    "reference_no": "Partial payment",
                                });
                                saving.set(true);
                                spawn(async move {
                                    match crate::finance_api::record_payment(&token, body).await {
                                        Ok(()) => {
                                            tone.set("ok");
                                            notice.set("Partial payment recorded.".into());
                                            let next = revision.peek().saturating_add(1);
                                        revision.set(next);
                                        }
                                        Err(err) => {
                                            tone.set("error");
                                            notice.set(err.message);
                                        }
                                    }
                                    saving.set(false);
                                });
                            },
                            "Partial payment"
                        }
                        SecondaryButton {
                            disabled: saving(),
                            onclick: move |_| {
                                let Some(value) = parse_money(&amount()) else { tone.set("error"); notice.set("Enter an amount.".into()); return; };
                                let selected = invoice_id();
                                let Some(payment) = payments().iter().find(|payment| {
                                    payment.kind == "payment"
                                        && payment.invoice_id.as_deref() == Some(selected.as_str())
                                        && matches!(payment.status.as_str(), "succeeded" | "partially_refunded")
                                }).cloned() else {
                                    tone.set("error");
                                    notice.set("This invoice has no payment to refund.".into());
                                    return;
                                };
                                let Some(token) = auth.session().map(|session| session.access_token) else {
                                    tone.set("error");
                                    notice.set("Sign in to continue.".into());
                                    return;
                                };
                                let body = serde_json::json!({
                                    "amount_minor": value,
                                    "reason": "Refund",
                                });
                                saving.set(true);
                                spawn(async move {
                                    match crate::finance_api::refund_payment(&token, &payment.payment_id, body).await {
                                        Ok(()) => {
                                            tone.set("ok");
                                            notice.set("Refund recorded.".into());
                                            let next = revision.peek().saturating_add(1);
                                        revision.set(next);
                                        }
                                        Err(err) => {
                                            tone.set("error");
                                            notice.set(err.message);
                                        }
                                    }
                                    saving.set(false);
                                });
                            },
                            "Refund"
                        }
                        SecondaryButton {
                            disabled: saving(),
                            onclick: move |_| {
                                let Some(token) = auth.session().map(|session| session.access_token) else {
                                    tone.set("error");
                                    notice.set("Sign in to continue.".into());
                                    return;
                                };
                                let id = invoice_id();
                                saving.set(true);
                                spawn(async move {
                                    match crate::finance_api::remind_invoice(&token, &id).await {
                                        Ok(()) => {
                                            tone.set("ok");
                                            notice.set("Reminder sent.".into());
                                        }
                                        Err(err) => {
                                            tone.set("error");
                                            notice.set(err.message);
                                        }
                                    }
                                    saving.set(false);
                                });
                            },
                            "Send reminder"
                        }
                        PrimaryButton {
                            disabled: saving(),
                            onclick: move |_| {
                                let selected = invoice_id();
                                let Some(invoice) = invoices().iter().find(|invoice| invoice.id == selected).cloned() else {
                                    tone.set("error");
                                    notice.set("Invoice not found.".into());
                                    return;
                                };
                                if invoice.outstanding_minor <= 0 {
                                    tone.set("ok");
                                    notice.set("This invoice is already paid.".into());
                                    return;
                                }
                                let Some(token) = auth.session().map(|session| session.access_token) else {
                                    tone.set("error");
                                    notice.set("Sign in to continue.".into());
                                    return;
                                };
                                let body = serde_json::json!({
                                    "invoice_id": invoice.id,
                                    "amount_minor": invoice.outstanding_minor,
                                    "method": "stripe",
                                    "status": "succeeded",
                                    "reference_no": "Stripe checkout",
                                });
                                saving.set(true);
                                spawn(async move {
                                    match crate::finance_api::record_payment(&token, body).await {
                                        Ok(()) => {
                                            tone.set("ok");
                                            notice.set("Stripe marked this invoice paid. No card was charged.".into());
                                            let next = revision.peek().saturating_add(1);
                                        revision.set(next);
                                        }
                                        Err(err) => {
                                            tone.set("error");
                                            notice.set(err.message);
                                        }
                                    }
                                    saving.set(false);
                                });
                            },
                            "Stripe success"
                        }
                        SecondaryButton {
                            disabled: saving(),
                            onclick: move |_| {
                                let selected = invoice_id();
                                let Some(invoice) = invoices().iter().find(|invoice| invoice.id == selected).cloned() else {
                                    tone.set("error");
                                    notice.set("Invoice not found.".into());
                                    return;
                                };
                                if invoice.outstanding_minor <= 0 {
                                    tone.set("warn");
                                    notice.set("Stripe marked this invoice failed. No card was charged.".into());
                                    return;
                                }
                                let Some(token) = auth.session().map(|session| session.access_token) else {
                                    tone.set("error");
                                    notice.set("Sign in to continue.".into());
                                    return;
                                };
                                let body = serde_json::json!({
                                    "invoice_id": invoice.id,
                                    "amount_minor": invoice.outstanding_minor,
                                    "method": "stripe",
                                    "status": "failed",
                                    "reference_no": "Stripe failed",
                                });
                                saving.set(true);
                                spawn(async move {
                                    match crate::finance_api::record_payment(&token, body).await {
                                        Ok(()) => {
                                            tone.set("warn");
                                            notice.set("Stripe marked this invoice failed. No card was charged.".into());
                                            let next = revision.peek().saturating_add(1);
                                        revision.set(next);
                                        }
                                        Err(err) => {
                                            tone.set("error");
                                            notice.set(err.message);
                                        }
                                    }
                                    saving.set(false);
                                });
                            },
                            "Stripe failed"
                        }
                    }
                    p { class: "page-sub", "Stripe here is a local stand-in. No card number is collected or charged." }
                }
            }
            if !(loading() && invoices().is_empty()) {
                RecordTable {
                    columns: vec!["Client".into(), "Currency".into(), "Total".into(), "Paid".into(), "Status".into(), "Stripe".into()],
                    rows,
                    empty: "No invoices yet.".to_owned(),
                    on_open: move |id: String| invoice_id.set(id),
                }
            }
        }
    }
}

fn payable(invoices: &[InvoiceRecord]) -> Vec<InvoiceRecord> {
    invoices
        .iter()
        .filter(|invoice| {
            invoice.outstanding_minor > 0
                && matches!(invoice.status.as_str(), "issued" | "partially_paid")
        })
        .cloned()
        .collect()
}

fn invoice_badge(status: &str) -> String {
    match status {
        "issued" => "open".to_owned(),
        "partially_paid" => "partial".to_owned(),
        "void" => "refunded".to_owned(),
        other => other.to_owned(),
    }
}

#[component]
pub fn FinanceRenewals() -> Element {
    let store = use_workspace();
    let ws = store.snapshot();
    let rows: Vec<TableRow> = ws
        .contracts
        .iter()
        .filter(|c| c.renewal_alert || c.expires.as_str() <= "2026-12-31")
        .map(|c| TableRow {
            id: c.id.clone(),
            cells: vec![
                Cell::text(ws.client_name(&c.client_id)),
                Cell::text(contract_label(&c.kind)),
                Cell::text(c.expires.clone()),
                Cell::badge(if c.renewal_alert {
                    "expiring".to_owned()
                } else {
                    c.status.clone()
                }),
            ],
        })
        .collect();
    rsx! {
        section { class: "portal-stack",
            div { class: "page-header",
                h1 { class: "page-title", "Renewals" }
                p { class: "page-sub", "Contracts that expire this year, or that were flagged for renewal." }
            }
            RecordTable {
                columns: vec!["Client".into(), "Type".into(), "Expires".into(), "Alert".into()],
                rows,
                empty: "No renewals due.".to_owned(),
                on_open: move |id: String| {
                    store.update(move |ws| {
                        if let Some(row) = ws.contracts.iter_mut().find(|c| c.id == id) {
                            row.expires = "2027-12-14".into();
                            row.renewal_alert = false;
                            row.status = "active".into();
                        }
                        ws.audit("changed", &format!("renewed {id}"));
                    });
                },
            }
        }
    }
}

#[component]
pub fn FinanceReports() -> Element {
    let ws = use_workspace().snapshot();
    let mut totals: Vec<(String, i64)> = CURRENCIES.iter().map(|c| (c.to_string(), 0)).collect();
    for payment in &ws.payments {
        if payment.kind == "refund" {
            continue;
        }
        if let Some(row) = totals.iter_mut().find(|t| t.0 == payment.currency) {
            row.1 += payment.amount;
        }
    }
    let rows: Vec<TableRow> = totals
        .iter()
        .map(|(currency, amount)| TableRow {
            id: currency.clone(),
            cells: vec![
                Cell::text(currency.clone()),
                Cell::text(format_money(*amount, currency)),
            ],
        })
        .collect();
    rsx! {
        section { class: "portal-stack",
            PageToolbar {
                title: "Revenue".to_owned(),
                subtitle: "Collected payments by currency. Amounts stay in the currency they were recorded in.".to_owned(),
                export_name: "revenue".to_owned(),
                export_headers: vec!["Currency".into(), "Collected".into()],
                export_rows: rows.iter().map(|r| r.cells.iter().map(|c| c.text.clone()).collect()).collect(),
            }
            RecordTable {
                columns: vec!["Currency".into(), "Collected".into()],
                rows,
                on_open: move |_| {},
            }
        }
    }
}
