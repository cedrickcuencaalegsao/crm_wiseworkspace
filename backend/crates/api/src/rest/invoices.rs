use std::sync::Arc;

use axum::{
    extract::{Path, State},
    http::{header::AUTHORIZATION, HeaderMap, StatusCode},
    routing::get,
    Json, Router,
};
use serde::Deserialize;
use sqlx::{PgPool, Postgres, Transaction};

use crate::ApiState;

use super::leads::{invalid, unexpected, ErrorBody};

pub(super) fn routes() -> Router<Arc<ApiState>> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{id}/reminders", axum::routing::post(remind))
        .route("/{id}", get(one).patch(update).put(update).delete(remove))
}

#[derive(Deserialize)]
struct ItemIn {
    #[serde(default)]
    description: String,
    #[serde(default)]
    quantity: i32,
    #[serde(default)]
    unit_price_minor: i64,
}

#[derive(Deserialize)]
struct CreateInvoice {
    #[serde(default)]
    client_id: String,
    #[serde(default)]
    proposal_id: Option<String>,
    #[serde(default)]
    contract_id: Option<String>,
    #[serde(default)]
    currency: String,
    #[serde(default)]
    total_minor: Option<i64>,
    #[serde(default)]
    items: Option<Vec<ItemIn>>,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    issued_on: Option<String>,
    #[serde(default)]
    due_on: Option<String>,
}

#[derive(Deserialize)]
struct PatchInvoice {
    #[serde(default)]
    client_id: Option<String>,
    #[serde(default)]
    proposal_id: Option<String>,
    #[serde(default)]
    contract_id: Option<String>,
    #[serde(default)]
    currency: Option<String>,
    #[serde(default)]
    total_minor: Option<i64>,
    #[serde(default)]
    items: Option<Vec<ItemIn>>,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    issued_on: Option<String>,
    #[serde(default)]
    due_on: Option<String>,
}

#[derive(Clone, serde::Serialize)]
struct ItemBody {
    description: String,
    quantity: i32,
    unit_price_minor: i64,
}

#[derive(Clone, serde::Serialize)]
struct InvoiceBody {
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
    items: Vec<ItemBody>,
}

#[derive(serde::Serialize)]
struct MessageBody {
    message: String,
}

#[derive(sqlx::FromRow)]
struct Head {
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
struct ItemRow {
    invoice_id: String,
    description: String,
    quantity: i32,
    unit_price_minor: i64,
}

struct Line {
    description: String,
    quantity: i32,
    unit_price_minor: i64,
}

pub(super) struct Caller {
    pub(super) staff_id: String,
    pub(super) branch_id: String,
    role: String,
}

struct LockedInvoice {
    status: String,
    total_minor: i64,
    client_id: String,
    proposal_id: Option<String>,
    currency: String,
    issued_on: Option<String>,
    due_on: Option<String>,
}

async fn list(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> Result<Json<Vec<InvoiceBody>>, (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
    if !can_read(&caller.role) {
        return Err(cannot_view());
    }
    let heads = load_heads(&state.db, &caller.branch_id, None).await?;
    Ok(Json(assemble(&state.db, heads).await?))
}

async fn one(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<InvoiceBody>, (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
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
        .map(Json)
        .ok_or_else(not_found)
}

async fn create(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<CreateInvoice>,
) -> Result<(StatusCode, Json<InvoiceBody>), (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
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
    Ok((StatusCode::CREATED, Json(body)))
}

async fn update(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<PatchInvoice>,
) -> Result<Json<InvoiceBody>, (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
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
        .map(Json)
        .ok_or_else(not_found)
}

async fn remove(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<StatusCode, (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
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
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM payments WHERE invoice_id = $1::uuid)")
            .bind(&id)
            .fetch_one(&mut *tx)
            .await
            .map_err(|error| {
                tracing::error!(%error, "invoice payment check failed");
                unexpected()
            })?;
    if linked {
        return Err(invalid("This invoice has payments.".into()));
    }
    sqlx::query("SELECT set_config('app.current_user_id', $1, true)")
        .bind(&caller.staff_id)
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "invoice delete user context failed");
            unexpected()
        })?;
    sqlx::query("DELETE FROM invoices WHERE id = $1::uuid")
        .bind(&id)
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "invoice delete failed");
            unexpected()
        })?;
    tx.commit().await.map_err(|error| {
        tracing::error!(%error, "invoice delete commit failed");
        unexpected()
    })?;
    Ok(StatusCode::NO_CONTENT)
}

async fn remind(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<MessageBody>, (StatusCode, Json<ErrorBody>)> {
    let caller = authorize(&state, &headers).await?;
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
    Ok(Json(MessageBody {
        message: "Reminder sent.".into(),
    }))
}

async fn apply_draft(
    tx: &mut Transaction<'_, Postgres>,
    caller: &Caller,
    id: &str,
    locked: &LockedInvoice,
    body: &PatchInvoice,
) -> Result<(), (StatusCode, Json<ErrorBody>)> {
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
    sqlx::query(
        r#"
        UPDATE invoices
        SET client_id = $2::uuid,
            proposal_id = $3::uuid,
            contract_id = $4::uuid,
            status = $5,
            currency = $6,
            total_minor = $7,
            issued_on = CASE
              WHEN $5 = 'issued' THEN COALESCE($8::date, CURRENT_DATE)
              ELSE $8::date
            END,
            due_on = $9::date
        WHERE id = $1::uuid
        "#,
    )
    .bind(id)
    .bind(&client_id)
    .bind(&proposal_id)
    .bind(&contract_id)
    .bind(status)
    .bind(&currency)
    .bind(total)
    .bind(&issued_on)
    .bind(&due_on)
    .execute(&mut **tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "invoice draft update failed");
        unexpected()
    })?;
    if let Some(lines) = lines {
        replace_items(tx, id, &lines).await?;
    }
    Ok(())
}

async fn apply_issued(
    tx: &mut Transaction<'_, Postgres>,
    id: &str,
    locked: &LockedInvoice,
    body: &PatchInvoice,
) -> Result<(), (StatusCode, Json<ErrorBody>)> {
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
    sqlx::query("UPDATE invoices SET status = $2, due_on = $3::date WHERE id = $1::uuid")
        .bind(id)
        .bind(&status)
        .bind(&due_on)
        .execute(&mut **tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "invoice update failed");
            unexpected()
        })?;
    Ok(())
}

async fn insert_invoice(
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
    let id: String = sqlx::query_scalar(
        r#"
        WITH next_no AS (
          SELECT COALESCE(MAX(CAST(substring(invoice_no FROM '([0-9]+)$') AS int)), 0) + 1 AS n
          FROM invoices
          WHERE invoice_no ~ ('^INV-' || to_char(now() AT TIME ZONE 'UTC', 'YYYY') || '-[0-9]+$')
        )
        INSERT INTO invoices (
          invoice_no, client_id, proposal_id, contract_id, status, currency, total_minor,
          issued_on, due_on, created_by
        )
        SELECT 'INV-' || to_char(now() AT TIME ZONE 'UTC', 'YYYY') || '-' ||
                 lpad(next_no.n::text, GREATEST(5, length(next_no.n::text)), '0'),
               $1::uuid,
               $2::uuid,
               $3::uuid,
               $4,
               $5,
               $6,
               CASE
                 WHEN $4 = 'issued' THEN COALESCE($7::date, CURRENT_DATE)
                 ELSE $7::date
               END,
               $8::date,
               $9::uuid
        FROM next_no
        RETURNING id::text
        "#,
    )
    .bind(client_id)
    .bind(proposal_id)
    .bind(contract_id)
    .bind(status)
    .bind(currency)
    .bind(total)
    .bind(issued_on)
    .bind(due_on)
    .bind(&caller.staff_id)
    .fetch_one(&mut *tx)
    .await?;
    for (index, line) in lines.iter().enumerate() {
        sqlx::query(
            r#"
            INSERT INTO invoice_items (
              invoice_id, description, quantity, unit_price_minor, sort_order
            )
            VALUES ($1::uuid, $2, $3, $4, $5)
            "#,
        )
        .bind(&id)
        .bind(&line.description)
        .bind(line.quantity)
        .bind(line.unit_price_minor)
        .bind(index as i32)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(id)
}

async fn replace_items(
    tx: &mut Transaction<'_, Postgres>,
    invoice_id: &str,
    lines: &[Line],
) -> Result<(), (StatusCode, Json<ErrorBody>)> {
    sqlx::query("DELETE FROM invoice_items WHERE invoice_id = $1::uuid")
        .bind(invoice_id)
        .execute(&mut **tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "invoice item delete failed");
            unexpected()
        })?;
    for (index, line) in lines.iter().enumerate() {
        sqlx::query(
            r#"
            INSERT INTO invoice_items (
              invoice_id, description, quantity, unit_price_minor, sort_order
            )
            VALUES ($1::uuid, $2, $3, $4, $5)
            "#,
        )
        .bind(invoice_id)
        .bind(&line.description)
        .bind(line.quantity)
        .bind(line.unit_price_minor)
        .bind(index as i32)
        .execute(&mut **tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "invoice item insert failed");
            unexpected()
        })?;
    }
    Ok(())
}

fn lines_from(
    items: Option<&[ItemIn]>,
    total_minor: Option<i64>,
) -> Result<Vec<Line>, (StatusCode, Json<ErrorBody>)> {
    if let Some(items) = items {
        if items.is_empty() && total_minor.is_none() {
            return Err(invalid("Enter a total or at least one line.".into()));
        }
        if !items.is_empty() {
            let mut lines = Vec::with_capacity(items.len());
            for item in items {
                let description = item.description.trim();
                if description.is_empty() {
                    return Err(invalid("Enter a line description.".into()));
                }
                if description.chars().count() > 500 {
                    return Err(invalid(
                        "Line description must be 500 characters or fewer.".into(),
                    ));
                }
                if item.quantity <= 0 {
                    return Err(invalid("Enter a line quantity.".into()));
                }
                if item.unit_price_minor < 0 {
                    return Err(invalid("Enter a line amount.".into()));
                }
                lines.push(Line {
                    description: description.to_owned(),
                    quantity: item.quantity,
                    unit_price_minor: item.unit_price_minor,
                });
            }
            return Ok(lines);
        }
    }
    let Some(total) = total_minor else {
        return Err(invalid("Enter a total or at least one line.".into()));
    };
    if total < 0 {
        return Err(invalid("Enter a valid amount.".into()));
    }
    Ok(vec![Line {
        description: "Invoice".to_owned(),
        quantity: 1,
        unit_price_minor: total,
    }])
}

fn line_total(lines: &[Line]) -> Result<i64, (StatusCode, Json<ErrorBody>)> {
    let mut total: i64 = 0;
    for line in lines {
        let amount = (line.quantity as i64)
            .checked_mul(line.unit_price_minor)
            .ok_or_else(|| invalid("The invoice total is too large.".into()))?;
        total = total
            .checked_add(amount)
            .ok_or_else(|| invalid("The invoice total is too large.".into()))?;
    }
    Ok(total)
}

async fn load_heads(
    db: &PgPool,
    branch_id: &str,
    id: Option<&str>,
) -> Result<Vec<Head>, (StatusCode, Json<ErrorBody>)> {
    sqlx::query_as(
        r#"
        SELECT i.id::text AS id,
               i.invoice_no,
               i.client_id::text AS client_id,
               trim(c.first_name || ' ' || c.last_name) AS client_name,
               i.proposal_id::text AS proposal_id,
               i.contract_id::text AS contract_id,
               i.status,
               trim(i.currency) AS currency,
               i.total_minor,
               paid.amount AS paid_minor,
               GREATEST(i.total_minor - paid.amount, 0) AS outstanding_minor,
               to_char(i.issued_on, 'YYYY-MM-DD') AS issued_on,
               to_char(i.due_on, 'YYYY-MM-DD') AS due_on,
               COALESCE(stripe.stripe, 'none') AS stripe
        FROM invoices i
        JOIN clients c ON c.id = i.client_id
        LEFT JOIN LATERAL (
          SELECT COALESCE((
            SELECT SUM(
              CASE
                WHEN p.status = 'succeeded' THEN p.amount_minor
                WHEN p.status = 'partially_refunded' THEN GREATEST(
                  p.amount_minor - COALESCE((
                    SELECT SUM(r.amount_minor)
                    FROM refunds r
                    WHERE r.payment_id = p.id AND r.status = 'succeeded'
                  ), 0),
                  0
                )
                ELSE 0
              END
            )
            FROM payments p
            WHERE p.invoice_id = i.id
          ), 0)::bigint AS amount
        ) paid ON TRUE
        LEFT JOIN LATERAL (
          SELECT CASE p.status
                   WHEN 'succeeded' THEN 'paid'
                   WHEN 'failed' THEN 'failed'
                   ELSE 'none'
                 END AS stripe
          FROM payments p
          WHERE p.invoice_id = i.id AND p.method = 'stripe'
          ORDER BY p.created_at DESC, p.id DESC
          LIMIT 1
        ) stripe ON TRUE
        WHERE c.branch_id = $1::uuid
          AND ($2::text IS NULL OR i.id::text = $2)
        ORDER BY i.created_at DESC, i.id DESC
        "#,
    )
    .bind(branch_id)
    .bind(id)
    .fetch_all(db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "invoice list failed");
        unexpected()
    })
}

async fn assemble(
    db: &PgPool,
    heads: Vec<Head>,
) -> Result<Vec<InvoiceBody>, (StatusCode, Json<ErrorBody>)> {
    if heads.is_empty() {
        return Ok(Vec::new());
    }
    let ids: Vec<String> = heads.iter().map(|head| head.id.clone()).collect();
    let items: Vec<ItemRow> = sqlx::query_as(
        r#"
        SELECT invoice_id::text AS invoice_id,
               description,
               quantity,
               unit_price_minor
        FROM invoice_items
        WHERE invoice_id::text = ANY($1::text[])
        ORDER BY sort_order, id
        "#,
    )
    .bind(&ids)
    .fetch_all(db)
    .await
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

async fn lock_invoice(
    tx: &mut Transaction<'_, Postgres>,
    branch_id: &str,
    id: &str,
) -> Result<Option<LockedInvoice>, (StatusCode, Json<ErrorBody>)> {
    let row: Option<(
        String,
        i64,
        String,
        Option<String>,
        String,
        Option<String>,
        Option<String>,
    )> = sqlx::query_as(
        r#"
        SELECT i.status,
               i.total_minor,
               i.client_id::text,
               i.proposal_id::text,
               trim(i.currency),
               to_char(i.issued_on, 'YYYY-MM-DD'),
               to_char(i.due_on, 'YYYY-MM-DD')
        FROM invoices i
        JOIN clients c ON c.id = i.client_id
        WHERE i.id = $1::uuid AND c.branch_id = $2::uuid
        FOR UPDATE OF i
        "#,
    )
    .bind(id)
    .bind(branch_id)
    .fetch_optional(&mut **tx)
    .await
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

pub(super) async fn paid_amount<'e, E>(executor: E, invoice_id: &str) -> Result<i64, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = Postgres>,
{
    sqlx::query_scalar(
        r#"
        SELECT COALESCE(SUM(
          CASE
            WHEN p.status = 'succeeded' THEN p.amount_minor
            WHEN p.status = 'partially_refunded' THEN GREATEST(
              p.amount_minor - COALESCE((
                SELECT SUM(r.amount_minor)
                FROM refunds r
                WHERE r.payment_id = p.id AND r.status = 'succeeded'
              ), 0),
              0
            )
            ELSE 0
          END
        ), 0)::bigint
        FROM payments p
        WHERE p.invoice_id = $1::uuid
        "#,
    )
    .bind(invoice_id)
    .fetch_one(executor)
    .await
}

pub(super) async fn pending_reserved<'e, E>(
    executor: E,
    invoice_id: &str,
    except_payment_id: Option<&str>,
) -> Result<i64, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = Postgres>,
{
    sqlx::query_scalar(
        r#"
        SELECT COALESCE(SUM(amount_minor), 0)::bigint
        FROM payments
        WHERE invoice_id = $1::uuid
          AND status = 'pending'
          AND ($2::text IS NULL OR id::text <> $2)
        "#,
    )
    .bind(invoice_id)
    .bind(except_payment_id)
    .fetch_one(executor)
    .await
}

pub(super) async fn refresh_invoice_status(
    tx: &mut Transaction<'_, Postgres>,
    invoice_id: &str,
) -> Result<(), sqlx::Error> {
    let row: Option<(String, i64)> =
        sqlx::query_as("SELECT status, total_minor FROM invoices WHERE id = $1::uuid")
            .bind(invoice_id)
            .fetch_optional(&mut **tx)
            .await?;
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
        sqlx::query("UPDATE invoices SET status = $2 WHERE id = $1::uuid")
            .bind(invoice_id)
            .bind(&next)
            .execute(&mut **tx)
            .await?;
    }
    Ok(())
}

pub(super) async fn authorize(
    state: &ApiState,
    headers: &HeaderMap,
) -> Result<Caller, (StatusCode, Json<ErrorBody>)> {
    let Some(token) = bearer(headers) else {
        return Err(unauthorized());
    };
    let identity = state
        .login
        .verify_access(&token)
        .map_err(|_| unauthorized())?;
    let staff_id = identity.staff_id.to_string();
    let row: Option<(String, String)> = sqlx::query_as(
        r#"
        SELECT a.branch_id::text, r.code::text
        FROM staff_assignments a
        JOIN roles r ON r.id = a.role_id
        WHERE a.staff_id = $1::uuid
          AND r.code IN ('admin', 'accountant', 'accounting_manager')
        ORDER BY CASE r.code
                   WHEN 'admin' THEN 0
                   WHEN 'accounting_manager' THEN 1
                   ELSE 2
                 END,
                 a.is_primary DESC
        LIMIT 1
        "#,
    )
    .bind(&staff_id)
    .fetch_optional(&state.db)
    .await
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

fn can_read(role: &str) -> bool {
    matches!(role, "admin" | "accountant" | "accounting_manager")
}

fn can_write(role: &str) -> bool {
    can_read(role)
}

async fn client_in_branch<'e, E>(
    executor: E,
    branch_id: &str,
    client_id: &str,
) -> Result<(), (StatusCode, Json<ErrorBody>)>
where
    E: sqlx::Executor<'e, Database = Postgres>,
{
    let found: Option<(i32,)> =
        sqlx::query_as("SELECT 1 FROM clients WHERE id = $1::uuid AND branch_id = $2::uuid")
            .bind(client_id)
            .bind(branch_id)
            .fetch_optional(executor)
            .await
            .map_err(|error| {
                tracing::error!(%error, "invoice client lookup failed");
                unexpected()
            })?;
    found
        .map(|_| ())
        .ok_or_else(|| invalid("Unknown client.".into()))
}

async fn proposal_for_client<'e, E>(
    executor: E,
    branch_id: &str,
    client_id: &str,
    proposal_id: &str,
) -> Result<(), (StatusCode, Json<ErrorBody>)>
where
    E: sqlx::Executor<'e, Database = Postgres>,
{
    let found: Option<(i32,)> = sqlx::query_as(
        r#"
        SELECT 1 FROM proposals
        WHERE id = $1::uuid AND client_id = $2::uuid AND branch_id = $3::uuid
        "#,
    )
    .bind(proposal_id)
    .bind(client_id)
    .bind(branch_id)
    .fetch_optional(executor)
    .await
    .map_err(|error| {
        tracing::error!(%error, "invoice proposal lookup failed");
        unexpected()
    })?;
    found
        .map(|_| ())
        .ok_or_else(|| invalid("Unknown proposal for this client.".into()))
}

async fn contract_for_client<'e, E>(
    executor: E,
    client_id: &str,
    contract_id: &str,
) -> Result<(), (StatusCode, Json<ErrorBody>)>
where
    E: sqlx::Executor<'e, Database = Postgres>,
{
    let found: Option<(i32,)> =
        sqlx::query_as("SELECT 1 FROM contracts WHERE id = $1::uuid AND client_id = $2::uuid")
            .bind(contract_id)
            .bind(client_id)
            .fetch_optional(executor)
            .await
            .map_err(|error| {
                tracing::error!(%error, "invoice contract lookup failed");
                unexpected()
            })?;
    found
        .map(|_| ())
        .ok_or_else(|| invalid("Unknown contract for this client.".into()))
}

async fn current_contract(
    tx: &mut Transaction<'_, Postgres>,
    invoice_id: &str,
) -> Result<Option<String>, (StatusCode, Json<ErrorBody>)> {
    sqlx::query_scalar("SELECT contract_id::text FROM invoices WHERE id = $1::uuid")
        .bind(invoice_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "invoice contract lookup failed");
            unexpected()
        })
}

fn requested_status(value: &str) -> Result<&'static str, (StatusCode, Json<ErrorBody>)> {
    match value.trim() {
        "draft" => Ok("draft"),
        "issued" => Ok("issued"),
        "void" => Ok("void"),
        "paid" | "partially_paid" => Err(invalid("Invoice status follows payments.".into())),
        _ => Err(invalid("Unknown invoice status.".into())),
    }
}

fn optional_link(value: &Option<String>) -> Result<Option<String>, (StatusCode, Json<ErrorBody>)> {
    let Some(value) = value else {
        return Ok(None);
    };
    let value = value.trim();
    if value.is_empty() {
        return Ok(None);
    }
    uuid_id(value)
        .map(Some)
        .ok_or_else(|| invalid("Choose a valid record.".into()))
}

fn optional_date(value: Option<&str>) -> Result<Option<String>, (StatusCode, Json<ErrorBody>)> {
    let Some(value) = value else {
        return Ok(None);
    };
    let value = value.trim();
    if value.is_empty() {
        return Ok(None);
    }
    calendar_date(value).map(Some)
}

fn calendar_date(value: &str) -> Result<String, (StatusCode, Json<ErrorBody>)> {
    let bytes = value.as_bytes();
    let shape = value.len() == 10
        && bytes.get(4) == Some(&b'-')
        && bytes.get(7) == Some(&b'-')
        && value
            .bytes()
            .enumerate()
            .all(|(index, byte)| index == 4 || index == 7 || byte.is_ascii_digit());
    if !shape {
        return Err(invalid("Enter a date as YYYY-MM-DD.".into()));
    }
    let month: u32 = value[5..7].parse().unwrap_or(0);
    let day: u32 = value[8..10].parse().unwrap_or(0);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return Err(invalid("Enter a date as YYYY-MM-DD.".into()));
    }
    Ok(value.to_owned())
}

fn dates_in_order(
    issued_on: Option<&str>,
    due_on: Option<&str>,
) -> Result<(), (StatusCode, Json<ErrorBody>)> {
    if let (Some(issued_on), Some(due_on)) = (issued_on, due_on) {
        if due_on < issued_on {
            return Err(invalid(
                "The due date must be on or after the issue date.".into(),
            ));
        }
    }
    Ok(())
}

fn currency_code(value: &str) -> Result<String, (StatusCode, Json<ErrorBody>)> {
    let value = value.trim().to_ascii_uppercase();
    if value.len() != 3 || !value.bytes().all(|byte| byte.is_ascii_uppercase()) {
        return Err(invalid("Choose a currency.".into()));
    }
    Ok(value)
}

fn bearer(headers: &HeaderMap) -> Option<String> {
    let value = headers.get(AUTHORIZATION)?.to_str().ok()?;
    let token = value
        .strip_prefix("Bearer ")
        .or_else(|| value.strip_prefix("bearer "))?
        .trim();
    if token.is_empty() {
        None
    } else {
        Some(token.to_owned())
    }
}

fn uuid_id(raw: &str) -> Option<String> {
    let raw = raw.trim();
    let mut groups = raw.split('-');
    for width in [8, 4, 4, 4, 12] {
        let group = groups.next()?;
        if group.len() != width || !group.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
    }
    if groups.next().is_some() {
        return None;
    }
    Some(raw.to_owned())
}

fn is_unique(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .and_then(|db| db.code())
        .is_some_and(|code| code == "23505")
}

fn unauthorized() -> (StatusCode, Json<ErrorBody>) {
    (
        StatusCode::UNAUTHORIZED,
        Json(ErrorBody {
            error: "unauthorized".into(),
            message: "Sign in to continue.".into(),
        }),
    )
}

fn cannot_view() -> (StatusCode, Json<ErrorBody>) {
    (
        StatusCode::FORBIDDEN,
        Json(ErrorBody {
            error: "forbidden".into(),
            message: "You cannot view invoices.".into(),
        }),
    )
}

fn cannot_change() -> (StatusCode, Json<ErrorBody>) {
    (
        StatusCode::FORBIDDEN,
        Json(ErrorBody {
            error: "forbidden".into(),
            message: "You cannot change invoices.".into(),
        }),
    )
}

fn not_found() -> (StatusCode, Json<ErrorBody>) {
    (
        StatusCode::NOT_FOUND,
        Json(ErrorBody {
            error: "not_found".into(),
            message: "Invoice not found.".into(),
        }),
    )
}
