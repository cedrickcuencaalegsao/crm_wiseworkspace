pub use crate::domain::invoices_rules::*;
use http::HeaderMap;
use platform::Failure;
use runtime::ApiState;

use sqlx::{PgPool, Postgres, Transaction};

use leads::application::leads::{invalid, unexpected};

#[derive(sqlx::FromRow)]
pub struct Head {
    id: String,
    invoice_no: String,
    client_id: String,
    client_name: String,
    proposal_id: Option<String>,
    contract_id: Option<String>,
    status: String,
    currency: String,
    total_minor: i64,
    paid_minor: i64,
    outstanding_minor: i64,
    issued_on: Option<String>,
    due_on: Option<String>,
    stripe: String,
}

#[derive(sqlx::FromRow)]
pub struct ItemRow {
    invoice_id: String,
    description: String,
    quantity: i32,
    unit_price_minor: i64,
}

pub async fn list(state: &ApiState, headers: HeaderMap) -> Result<Vec<InvoiceBody>, Failure> {
    let caller = authorize(state, &headers).await?;
    if !can_read(&caller.role) {
        return Err(cannot_view());
    }
    let heads = load_heads(&state.db, &caller.branch_id, None).await?;
    assemble(&state.db, heads).await
}

pub async fn one(state: &ApiState, headers: HeaderMap, id: String) -> Result<InvoiceBody, Failure> {
    let caller = authorize(state, &headers).await?;
    if !can_read(&caller.role) {
        return Err(cannot_view());
    }
    let Some(id) = uuid_id(&id) else {
        return Err(not_found());
    };
    let heads = load_heads(&state.db, &caller.branch_id, Some(&id)).await?;
    assemble(&state.db, heads)
        .await?
        .into_iter()
        .next()
        .ok_or_else(not_found)
}

pub async fn create(
    state: &ApiState,
    headers: HeaderMap,
    body: CreateInvoice,
) -> Result<(u16, InvoiceBody), Failure> {
    let caller = authorize(state, &headers).await?;
    if !can_write(&caller.role) {
        return Err(cannot_change());
    }
    let client_id = uuid_id(&body.client_id).ok_or_else(|| invalid("Choose a client.".into()))?;
    client_in_branch(&state.db, &caller.branch_id, &client_id).await?;
    let proposal_id = optional_link(&body.proposal_id)?;
    let contract_id = optional_link(&body.contract_id)?;
    if let Some(proposal_id) = &proposal_id {
        proposal_for_client(&state.db, &caller.branch_id, &client_id, proposal_id).await?;
    }
    if let Some(contract_id) = &contract_id {
        contract_for_client(&state.db, &client_id, contract_id).await?;
    }
    let currency = currency_code(&body.currency)?;
    let lines = lines_from(body.items.as_deref(), body.total_minor)?;
    let total = line_total(&lines)?;
    let status = match body.status.as_deref() {
        None => "draft",
        Some(value) => match requested_status(value)? {
            "draft" | "issued" => requested_status(value)?,
            "void" => return Err(invalid("A new invoice starts as draft or issued.".into())),
            _ => return Err(invalid("Unknown invoice status.".into())),
        },
    };
    let issued_on = optional_date(body.issued_on.as_deref())?;
    let due_on = optional_date(body.due_on.as_deref())?;
    dates_in_order(issued_on.as_deref(), due_on.as_deref())?;

    let mut created = None;
    for attempt in 0..2 {
        match insert_invoice(
            &state.db,
            &caller,
            &client_id,
            proposal_id.as_deref(),
            contract_id.as_deref(),
            status,
            &currency,
            total,
            issued_on.as_deref(),
            due_on.as_deref(),
            &lines,
        )
        .await
        {
            Ok(id) => {
                created = Some(id);
                break;
            }
            Err(error) if is_unique(&error) && attempt == 0 => continue,
            Err(error) if is_unique(&error) => {
                return Err(invalid("Could not allocate an invoice number.".into()));
            }
            Err(error) => {
                tracing::error!(%error, "invoice insert failed");
                return Err(unexpected());
            }
        }
    }
    let Some(id) = created else {
        return Err(unexpected());
    };
    let heads = load_heads(&state.db, &caller.branch_id, Some(&id)).await?;
    let body = assemble(&state.db, heads)
        .await?
        .into_iter()
        .next()
        .ok_or_else(not_found)?;
    Ok((201, body))
}

pub async fn update(
    state: &ApiState,
    headers: HeaderMap,
    id: String,
    body: PatchInvoice,
) -> Result<InvoiceBody, Failure> {
    let caller = authorize(state, &headers).await?;
    if !can_write(&caller.role) {
        return Err(cannot_change());
    }
    let Some(id) = uuid_id(&id) else {
        return Err(not_found());
    };
    let mut tx = state.db.begin().await.map_err(|error| {
        tracing::error!(%error, "invoice update transaction failed");
        unexpected()
    })?;
    let Some(locked) = lock_invoice(&mut tx, &caller.branch_id, &id).await? else {
        return Err(not_found());
    };
    if locked.status == "draft" {
        apply_draft(&mut tx, &caller, &id, &locked, &body).await?;
    } else {
        apply_issued(&mut tx, &id, &locked, &body).await?;
    }
    tx.commit().await.map_err(|error| {
        tracing::error!(%error, "invoice update commit failed");
        unexpected()
    })?;
    let heads = load_heads(&state.db, &caller.branch_id, Some(&id)).await?;
    assemble(&state.db, heads)
        .await?
        .into_iter()
        .next()
        .ok_or_else(not_found)
}

pub async fn remove(state: &ApiState, headers: HeaderMap, id: String) -> Result<u16, Failure> {
    let caller = authorize(state, &headers).await?;
    if !can_write(&caller.role) {
        return Err(cannot_change());
    }
    let Some(id) = uuid_id(&id) else {
        return Err(not_found());
    };
    let mut tx = state.db.begin().await.map_err(|error| {
        tracing::error!(%error, "invoice delete transaction failed");
        unexpected()
    })?;
    let Some(locked) = lock_invoice(&mut tx, &caller.branch_id, &id).await? else {
        return Err(not_found());
    };
    if locked.status != "draft" && locked.status != "void" {
        return Err(invalid(
            "Only a draft or void invoice can be deleted.".into(),
        ));
    }
    let linked: bool =
        crate::infrastructure::invoices_queries::invoices_1(&mut *tx, &id).await
            .map_err(|error| {
                tracing::error!(%error, "invoice payment check failed");
                unexpected()
            })?;
    if linked {
        return Err(invalid("This invoice has payments.".into()));
    }
    crate::infrastructure::invoices_queries::invoices_2(&mut *tx, &caller.staff_id).await
        .map_err(|error| {
            tracing::error!(%error, "invoice delete user context failed");
            unexpected()
        })?;
    crate::infrastructure::invoices_queries::invoices_3(&mut *tx, &id).await
        .map_err(|error| {
            tracing::error!(%error, "invoice delete failed");
            unexpected()
        })?;
    tx.commit().await.map_err(|error| {
        tracing::error!(%error, "invoice delete commit failed");
        unexpected()
    })?;
    Ok(204)
}

pub async fn remind(
    state: &ApiState,
    headers: HeaderMap,
    id: String,
) -> Result<MessageBody, Failure> {
    let caller = authorize(state, &headers).await?;
    if !can_write(&caller.role) {
        return Err(cannot_change());
    }
    let Some(id) = uuid_id(&id) else {
        return Err(not_found());
    };
    let heads = load_heads(&state.db, &caller.branch_id, Some(&id)).await?;
    let Some(invoice) = heads.first() else {
        return Err(not_found());
    };
    if invoice.status != "issued" && invoice.status != "partially_paid" {
        return Err(invalid(
            "Reminders are for issued or partially paid invoices.".into(),
        ));
    }
    Ok(MessageBody {
        message: "Reminder sent.".into(),
    })
}

pub async fn apply_draft(
    tx: &mut Transaction<'_, Postgres>,
    caller: &Caller,
    id: &str,
    locked: &LockedInvoice,
    body: &PatchInvoice,
) -> Result<(), Failure> {
    let client_id = match body.client_id.as_deref() {
        Some(value) => uuid_id(value).ok_or_else(|| invalid("Choose a client.".into()))?,
        None => locked.client_id.clone(),
    };
    if client_id != locked.client_id {
        client_in_branch(&mut **tx, &caller.branch_id, &client_id).await?;
    }
    let proposal_id = match body.proposal_id.as_deref() {
        Some(value) => optional_link(&Some(value.to_owned()))?,
        None => locked.proposal_id.clone(),
    };
    let contract_id = match body.contract_id.as_deref() {
        Some(value) => optional_link(&Some(value.to_owned()))?,
        None => None,
    };
    let contract_id = if body.contract_id.is_some() {
        contract_id
    } else {
        current_contract(tx, id).await?
    };
    if let Some(proposal_id) = &proposal_id {
        proposal_for_client(&mut **tx, &caller.branch_id, &client_id, proposal_id).await?;
    }
    if let Some(contract_id) = &contract_id {
        contract_for_client(&mut **tx, &client_id, contract_id).await?;
    }
    let currency = match body.currency.as_deref() {
        Some(value) => currency_code(value)?,
        None => locked.currency.clone(),
    };
    let lines = if body.items.is_some() || body.total_minor.is_some() {
        Some(lines_from(body.items.as_deref(), body.total_minor)?)
    } else {
        None
    };
    let total = if let Some(lines) = &lines {
        line_total(lines)?
    } else {
        locked.total_minor
    };
    let status = match body.status.as_deref() {
        Some(value) => match requested_status(value)? {
            "draft" | "issued" | "void" => requested_status(value)?,
            _ => return Err(invalid("Unknown invoice status.".into())),
        },
        None => "draft",
    };
    if status == "void" {
        let paid = paid_amount(&mut **tx, id).await.map_err(|error| {
            tracing::error!(%error, "invoice paid lookup failed");
            unexpected()
        })?;
        if paid > 0 {
            return Err(invalid(
                "This invoice still has a collected payment.".into(),
            ));
        }
    }
    let issued_on = match body.issued_on.as_deref() {
        Some(value) => optional_date(Some(value))?,
        None => locked.issued_on.clone(),
    };
    let due_on = match body.due_on.as_deref() {
        Some(value) => optional_date(Some(value))?,
        None => locked.due_on.clone(),
    };
    dates_in_order(issued_on.as_deref(), due_on.as_deref())?;
    crate::infrastructure::invoices_queries::invoices_4(&mut **tx, id, &client_id, &proposal_id, &contract_id, status, &currency, total, &issued_on, &due_on).await
    .map_err(|error| {
        tracing::error!(%error, "invoice draft update failed");
        unexpected()
    })?;
    if let Some(lines) = lines {
        replace_items(tx, id, &lines).await?;
    }
    Ok(())
}

pub async fn apply_issued(
    tx: &mut Transaction<'_, Postgres>,
    id: &str,
    locked: &LockedInvoice,
    body: &PatchInvoice,
) -> Result<(), Failure> {
    if body.client_id.is_some()
        || body.proposal_id.is_some()
        || body.contract_id.is_some()
        || body.currency.is_some()
        || body.total_minor.is_some()
        || body.items.is_some()
        || body.issued_on.is_some()
    {
        return Err(invalid(
            "Issued invoices can only change the due date or be voided.".into(),
        ));
    }
    let mut due_on = locked.due_on.clone();
    if let Some(value) = body.due_on.as_deref() {
        due_on = optional_date(Some(value))?;
        dates_in_order(locked.issued_on.as_deref(), due_on.as_deref())?;
    }
    let mut status = locked.status.clone();
    if let Some(value) = body.status.as_deref() {
        match requested_status(value)? {
            "void" => {
                let paid = paid_amount(&mut **tx, id).await.map_err(|error| {
                    tracing::error!(%error, "invoice paid lookup failed");
                    unexpected()
                })?;
                if paid > 0 {
                    return Err(invalid(
                        "This invoice still has a collected payment.".into(),
                    ));
                }
                status = "void".to_owned();
            }
            other if other == locked.status => {}
            "draft" | "issued" => {
                return Err(invalid(
                    "Issued invoices can only change the due date or be voided.".into(),
                ));
            }
            _ => return Err(invalid("Unknown invoice status.".into())),
        }
    }
    crate::infrastructure::invoices_queries::invoices_5(&mut **tx, id, &status, &due_on).await
        .map_err(|error| {
            tracing::error!(%error, "invoice update failed");
            unexpected()
        })?;
    Ok(())
}

pub async fn insert_invoice(
    db: &PgPool,
    caller: &Caller,
    client_id: &str,
    proposal_id: Option<&str>,
    contract_id: Option<&str>,
    status: &str,
    currency: &str,
    total: i64,
    issued_on: Option<&str>,
    due_on: Option<&str>,
    lines: &[Line],
) -> Result<String, sqlx::Error> {
    let mut tx = db.begin().await?;
    let id: String = crate::infrastructure::invoices_queries::invoices_6(&mut *tx, client_id, proposal_id, contract_id, status, currency, total, issued_on, due_on, &caller.staff_id).await?;
    for (index, line) in lines.iter().enumerate() {
        crate::infrastructure::invoices_queries::invoices_7(&mut *tx, &id, &line.description, line.quantity, line.unit_price_minor, index as i32).await?;
    }
    tx.commit().await?;
    Ok(id)
}

pub async fn replace_items(
    tx: &mut Transaction<'_, Postgres>,
    invoice_id: &str,
    lines: &[Line],
) -> Result<(), Failure> {
    crate::infrastructure::invoices_queries::invoices_8(&mut **tx, invoice_id).await
        .map_err(|error| {
            tracing::error!(%error, "invoice item delete failed");
            unexpected()
        })?;
    for (index, line) in lines.iter().enumerate() {
        crate::infrastructure::invoices_queries::invoices_9(&mut **tx, invoice_id, &line.description, line.quantity, line.unit_price_minor, index as i32).await
        .map_err(|error| {
            tracing::error!(%error, "invoice item insert failed");
            unexpected()
        })?;
    }
    Ok(())
}

pub async fn load_heads(
    db: &PgPool,
    branch_id: &str,
    id: Option<&str>,
) -> Result<Vec<Head>, Failure> {
    crate::infrastructure::invoices_queries::invoices_10(db, branch_id, id).await
    .map_err(|error| {
        tracing::error!(%error, "invoice list failed");
        unexpected()
    })
}

pub async fn assemble(db: &PgPool, heads: Vec<Head>) -> Result<Vec<InvoiceBody>, Failure> {
    if heads.is_empty() {
        return Ok(Vec::new());
    }
    let ids: Vec<String> = heads.iter().map(|head| head.id.clone()).collect();
    let items: Vec<ItemRow> = crate::infrastructure::invoices_queries::invoices_11(db, &ids).await
    .map_err(|error| {
        tracing::error!(%error, "invoice items failed");
        unexpected()
    })?;
    Ok(heads
        .into_iter()
        .map(|head| {
            let items = items
                .iter()
                .filter(|item| item.invoice_id == head.id)
                .map(|item| ItemBody {
                    description: item.description.clone(),
                    quantity: item.quantity,
                    unit_price_minor: item.unit_price_minor,
                })
                .collect();
            InvoiceBody {
                id: head.id,
                invoice_no: head.invoice_no,
                client_id: head.client_id,
                client_name: head.client_name,
                proposal_id: head.proposal_id,
                contract_id: head.contract_id,
                status: head.status,
                currency: head.currency,
                total_minor: head.total_minor,
                paid_minor: head.paid_minor,
                outstanding_minor: head.outstanding_minor,
                issued_on: head.issued_on,
                due_on: head.due_on,
                stripe: head.stripe,
                items,
            }
        })
        .collect())
}

pub async fn lock_invoice(
    tx: &mut Transaction<'_, Postgres>,
    branch_id: &str,
    id: &str,
) -> Result<Option<LockedInvoice>, Failure> {
    let row: Option<(
        String,
        i64,
        String,
        Option<String>,
        String,
        Option<String>,
        Option<String>,
    )> = crate::infrastructure::invoices_queries::invoices_12(&mut **tx, id, branch_id).await
    .map_err(|error| {
        tracing::error!(%error, "invoice lock failed");
        unexpected()
    })?;
    Ok(row.map(
        |(status, total_minor, client_id, proposal_id, currency, issued_on, due_on)| {
            LockedInvoice {
                status,
                total_minor,
                client_id,
                proposal_id,
                currency,
                issued_on,
                due_on,
            }
        },
    ))
}

pub async fn paid_amount<'e, E>(executor: E, invoice_id: &str) -> Result<i64, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = Postgres>,
{
    crate::infrastructure::invoices_queries::invoices_13(executor, invoice_id).await
}

pub async fn pending_reserved<'e, E>(
    executor: E,
    invoice_id: &str,
    except_payment_id: Option<&str>,
) -> Result<i64, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = Postgres>,
{
    crate::infrastructure::invoices_queries::invoices_14(executor, invoice_id, except_payment_id).await
}

pub async fn refresh_invoice_status(
    tx: &mut Transaction<'_, Postgres>,
    invoice_id: &str,
) -> Result<(), sqlx::Error> {
    let row: Option<(String, i64)> =
        crate::infrastructure::invoices_queries::invoices_15(&mut **tx, invoice_id).await?;
    let Some((status, total)) = row else {
        return Ok(());
    };
    let paid = paid_amount(&mut **tx, invoice_id).await?;
    let next = if status == "draft" {
        status.clone()
    } else if paid >= total && total > 0 {
        "paid".to_owned()
    } else if paid > 0 {
        "partially_paid".to_owned()
    } else if status == "paid" || status == "partially_paid" {
        "void".to_owned()
    } else if status == "void" {
        "void".to_owned()
    } else {
        "issued".to_owned()
    };
    if next != status {
        crate::infrastructure::invoices_queries::invoices_16(&mut **tx, invoice_id, &next).await?;
    }
    Ok(())
}

pub async fn authorize(state: &ApiState, headers: &HeaderMap) -> Result<Caller, Failure> {
    let Some(token) = bearer(headers) else {
        return Err(unauthorized());
    };
    let identity = state
        .login
        .verify_access(&token)
        .map_err(|_| unauthorized())?;
    let staff_id = identity.staff_id.to_string();
    let row: Option<(String, String)> = crate::infrastructure::invoices_queries::invoices_17(&state.db, &staff_id).await
    .map_err(|error| {
        tracing::error!(%error, "invoice role lookup failed");
        unexpected()
    })?;
    let Some((branch_id, role)) = row else {
        return Err(cannot_view());
    };
    Ok(Caller {
        staff_id,
        branch_id,
        role,
    })
}

pub async fn client_in_branch<'e, E>(
    executor: E,
    branch_id: &str,
    client_id: &str,
) -> Result<(), Failure>
where
    E: sqlx::Executor<'e, Database = Postgres>,
{
    let found: Option<(i32,)> =
        crate::infrastructure::invoices_queries::invoices_18(executor, client_id, branch_id).await
            .map_err(|error| {
                tracing::error!(%error, "invoice client lookup failed");
                unexpected()
            })?;
    found
        .map(|_| ())
        .ok_or_else(|| invalid("Unknown client.".into()))
}

pub async fn proposal_for_client<'e, E>(
    executor: E,
    branch_id: &str,
    client_id: &str,
    proposal_id: &str,
) -> Result<(), Failure>
where
    E: sqlx::Executor<'e, Database = Postgres>,
{
    let found: Option<(i32,)> = crate::infrastructure::invoices_queries::invoices_19(executor, proposal_id, client_id, branch_id).await
    .map_err(|error| {
        tracing::error!(%error, "invoice proposal lookup failed");
        unexpected()
    })?;
    found
        .map(|_| ())
        .ok_or_else(|| invalid("Unknown proposal for this client.".into()))
}

pub async fn contract_for_client<'e, E>(
    executor: E,
    client_id: &str,
    contract_id: &str,
) -> Result<(), Failure>
where
    E: sqlx::Executor<'e, Database = Postgres>,
{
    let found: Option<(i32,)> =
        crate::infrastructure::invoices_queries::invoices_20(executor, contract_id, client_id).await
            .map_err(|error| {
                tracing::error!(%error, "invoice contract lookup failed");
                unexpected()
            })?;
    found
        .map(|_| ())
        .ok_or_else(|| invalid("Unknown contract for this client.".into()))
}

pub async fn current_contract(
    tx: &mut Transaction<'_, Postgres>,
    invoice_id: &str,
) -> Result<Option<String>, Failure> {
    crate::infrastructure::invoices_queries::invoices_21(&mut **tx, invoice_id).await
        .map_err(|error| {
            tracing::error!(%error, "invoice contract lookup failed");
            unexpected()
        })
}

pub fn is_unique(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .and_then(|db| db.code())
        .is_some_and(|code| code == "23505")
}
