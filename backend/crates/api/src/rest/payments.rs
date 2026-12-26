use std::sync::Arc;

use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::get,
    Json, Router,
};
use serde::Deserialize;

use crate::ApiState;

use super::invoices::{self, Caller};
use super::leads::{invalid, unexpected, ErrorBody};

pub(super) fn routes() -> Router<Arc<ApiState>> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{id}/refunds", axum::routing::post(refund))
        .route("/{id}", get(one).patch(update).put(update).delete(remove))
}

#[derive(Deserialize)]
struct CreatePayment {
    #[serde(default)]
    invoice_id: String,
    #[serde(default)]
    amount_minor: i64,
    #[serde(default)]
    method: String,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    reference_no: Option<String>,
    #[serde(default)]
    received_at: Option<String>,
}

#[derive(Deserialize)]
struct PatchPayment {
    #[serde(default)]
    method: Option<String>,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    amount_minor: Option<i64>,
    #[serde(default)]
    reference_no: Option<String>,
    #[serde(default)]
    received_at: Option<String>,
}

#[derive(Deserialize)]
struct CreateRefund {
    #[serde(default)]
    amount_minor: i64,
    #[serde(default)]
    reason: String,
}

#[derive(Clone, serde::Serialize, sqlx::FromRow)]
struct LedgerBody {
    id: String,
    payment_id: String,
    invoice_id: Option<String>,
    client_id: String,
    client_name: String,
    currency: String,
    amount_minor: i64,
    kind: String,
    method: String,
    status: String,
    note: String,
    at: String,
}

#[derive(serde::Serialize, sqlx::FromRow)]
struct PaymentBody {
    id: String,
    payment_no: String,
    invoice_id: Option<String>,
    client_id: String,
    client_name: String,
    currency: String,
    amount_minor: i64,
    method: String,
    status: String,
    reference_no: String,
    received_at: String,
    refunded_minor: i64,
}

struct OpenInvoice {
    status: String,
    client_id: String,
    proposal_id: Option<String>,
    currency: String,
}

async fn list(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> Result<Json<Vec<LedgerBody>>, (StatusCode, Json<ErrorBody>)> {
    let caller = invoices::authorize(&state, &headers).await?;
    let rows: Vec<LedgerBody> = sqlx::query_as(
        r#"
        SELECT id, payment_id, invoice_id, client_id, client_name, currency,
               amount_minor, kind, method, status, note, at
        FROM (
          SELECT p.id::text AS id,
                 p.id::text AS payment_id,
                 p.invoice_id::text AS invoice_id,
                 p.client_id::text AS client_id,
                 trim(c.first_name || ' ' || c.last_name) AS client_name,
                 trim(p.currency) AS currency,
                 p.amount_minor,
                 'payment' AS kind,
                 p.method,
                 p.status,
                 COALESCE(NULLIF(p.reference_no, ''), p.method) AS note,
                 to_char(COALESCE(p.received_at, p.created_at), 'YYYY-MM-DD') AS at,
                 COALESCE(p.received_at, p.created_at) AS sort_at
          FROM payments p
          JOIN clients c ON c.id = p.client_id
          WHERE c.branch_id = $1::uuid
          UNION ALL
          SELECT r.id::text,
                 p.id::text,
                 p.invoice_id::text,
                 p.client_id::text,
                 trim(c.first_name || ' ' || c.last_name),
                 trim(p.currency),
                 r.amount_minor,
                 'refund',
                 p.method,
                 r.status,
                 COALESCE(NULLIF(r.reason, ''), 'Refund'),
                 to_char(r.created_at, 'YYYY-MM-DD'),
                 r.created_at
          FROM refunds r
          JOIN payments p ON p.id = r.payment_id
          JOIN clients c ON c.id = p.client_id
          WHERE c.branch_id = $1::uuid AND r.status = 'succeeded'
        ) ledger
        ORDER BY sort_at DESC, id DESC
        "#,
    )
    .bind(&caller.branch_id)
    .fetch_all(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "payment list failed");
        unexpected()
    })?;
    Ok(Json(rows))
}

async fn one(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<PaymentBody>, (StatusCode, Json<ErrorBody>)> {
    let caller = invoices::authorize(&state, &headers).await?;
    let Some(id) = uuid_id(&id) else {
        return Err(not_found());
    };
    load_payment(&state.db, &caller.branch_id, &id)
        .await?
        .map(Json)
        .ok_or_else(not_found)
}

async fn create(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<CreatePayment>,
) -> Result<(StatusCode, Json<PaymentBody>), (StatusCode, Json<ErrorBody>)> {
    let caller = invoices::authorize(&state, &headers).await?;
    let Some(invoice_id) = uuid_id(&body.invoice_id) else {
        return Err(invalid("Choose an invoice.".into()));
    };
    let method = payment_method(&body.method)?;
    let status = create_status(method, body.status.as_deref())?;
    if body.amount_minor <= 0 {
        return Err(invalid("Enter an amount greater than zero.".into()));
    }
    let reference = optional_text(body.reference_no.as_deref(), 200, "Reference")?;
    let received_at = optional_timestamp(body.received_at.as_deref())?;

    let mut created = None;
    for attempt in 0..2 {
        match insert_payment(
            &state,
            &caller,
            &invoice_id,
            body.amount_minor,
            method,
            status,
            reference.as_deref(),
            received_at.as_deref(),
        )
        .await
        {
            Ok(Ok(id)) => {
                created = Some(id);
                break;
            }
            Ok(Err(response)) => return Err(response),
            Err(error) if is_unique(&error) && attempt == 0 => continue,
            Err(error) if is_unique(&error) => {
                return Err(invalid("Could not allocate a payment number.".into()));
            }
            Err(error) => {
                tracing::error!(%error, "payment insert failed");
                return Err(unexpected());
            }
        }
    }
    let Some(id) = created else {
        return Err(unexpected());
    };
    let payment = load_payment(&state.db, &caller.branch_id, &id)
        .await?
        .ok_or_else(not_found)?;
    Ok((StatusCode::CREATED, Json(payment)))
}

async fn update(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<PatchPayment>,
) -> Result<Json<PaymentBody>, (StatusCode, Json<ErrorBody>)> {
    let caller = invoices::authorize(&state, &headers).await?;
    let Some(id) = uuid_id(&id) else {
        return Err(not_found());
    };
    let mut tx = state.db.begin().await.map_err(|error| {
        tracing::error!(%error, "payment update transaction failed");
        unexpected()
    })?;
    let Some(current) = lock_payment(&mut tx, &caller, &id).await? else {
        return Err(not_found());
    };
    let settled = matches!(
        current.status.as_str(),
        "succeeded" | "refunded" | "partially_refunded"
    );
    if settled {
        if body
            .amount_minor
            .is_some_and(|amount| amount != current.amount_minor)
            || body
                .status
                .as_ref()
                .is_some_and(|status| status.trim() != current.status)
        {
            return Err(invalid(
                "A collected payment keeps its amount and status. Record a refund to reverse it."
                    .into(),
            ));
        }
    }
    let method = match body.method.as_deref() {
        Some(value) => payment_method(value)?.to_owned(),
        None => current.method.clone(),
    };
    let reference = match body.reference_no.as_deref() {
        Some(value) => optional_text(Some(value), 200, "Reference")?,
        None => current.reference_no.clone(),
    };
    let received_at = match body.received_at.as_deref() {
        Some(value) => optional_timestamp(Some(value))?,
        None => current.received_at.clone(),
    };
    let mut amount = current.amount_minor;
    let mut status = current.status.clone();
    if !settled {
        if let Some(next_amount) = body.amount_minor {
            if next_amount <= 0 {
                return Err(invalid("Enter an amount greater than zero.".into()));
            }
            amount = next_amount;
        }
        if let Some(value) = body.status.as_deref() {
            status = patch_status(&method, value)?.to_owned();
        }
        if let Some(invoice_id) = &current.invoice_id {
            if status == "succeeded" || status == "pending" {
                ensure_room(&mut tx, invoice_id, Some(&id), amount).await?;
            }
        }
    }
    if let Some(invoice_id) = &current.invoice_id {
        if let Some(reference) = reference.as_deref() {
            ensure_reference(&mut tx, invoice_id, reference, Some(&id)).await?;
        }
    }
    let counts = status == "succeeded" || current.status == "succeeded";
    sqlx::query(
        r#"
        UPDATE payments
        SET method = $2,
            status = $3,
            amount_minor = $4,
            reference_no = $5,
            received_at = CASE
              WHEN $3 = 'succeeded' THEN COALESCE($6::timestamptz, received_at, now())
              ELSE $6::timestamptz
            END
        WHERE id = $1::uuid
        "#,
    )
    .bind(&id)
    .bind(&method)
    .bind(&status)
    .bind(amount)
    .bind(&reference)
    .bind(&received_at)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "payment update failed");
        unexpected()
    })?;
    if counts {
        if let Some(invoice_id) = &current.invoice_id {
            invoices::refresh_invoice_status(&mut tx, invoice_id)
                .await
                .map_err(|error| {
                    tracing::error!(%error, "invoice balance update failed");
                    unexpected()
                })?;
        }
    }
    tx.commit().await.map_err(|error| {
        tracing::error!(%error, "payment update commit failed");
        unexpected()
    })?;
    load_payment(&state.db, &caller.branch_id, &id)
        .await?
        .map(Json)
        .ok_or_else(not_found)
}

async fn remove(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<StatusCode, (StatusCode, Json<ErrorBody>)> {
    let caller = invoices::authorize(&state, &headers).await?;
    let Some(id) = uuid_id(&id) else {
        return Err(not_found());
    };
    let mut tx = state.db.begin().await.map_err(|error| {
        tracing::error!(%error, "payment delete transaction failed");
        unexpected()
    })?;
    let Some(current) = lock_payment(&mut tx, &caller, &id).await? else {
        return Err(not_found());
    };
    if current.status != "pending" && current.status != "failed" {
        return Err(invalid(
            "A collected payment is reversed with a refund, not deleted.".into(),
        ));
    }
    let refunded: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM refunds WHERE payment_id = $1::uuid)")
            .bind(&id)
            .fetch_one(&mut *tx)
            .await
            .map_err(|error| {
                tracing::error!(%error, "payment refund check failed");
                unexpected()
            })?;
    if refunded {
        return Err(invalid("This payment has a refund.".into()));
    }
    sqlx::query("SELECT set_config('app.current_user_id', $1, true)")
        .bind(&caller.staff_id)
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "payment delete user context failed");
            unexpected()
        })?;
    sqlx::query("DELETE FROM payments WHERE id = $1::uuid")
        .bind(&id)
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "payment delete failed");
            unexpected()
        })?;
    if let Some(invoice_id) = &current.invoice_id {
        invoices::refresh_invoice_status(&mut tx, invoice_id)
            .await
            .map_err(|error| {
                tracing::error!(%error, "invoice balance update failed");
                unexpected()
            })?;
    }
    tx.commit().await.map_err(|error| {
        tracing::error!(%error, "payment delete commit failed");
        unexpected()
    })?;
    Ok(StatusCode::NO_CONTENT)
}

async fn refund(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<CreateRefund>,
) -> Result<(StatusCode, Json<PaymentBody>), (StatusCode, Json<ErrorBody>)> {
    let caller = invoices::authorize(&state, &headers).await?;
    let Some(id) = uuid_id(&id) else {
        return Err(not_found());
    };
    if body.amount_minor <= 0 {
        return Err(invalid("Enter an amount greater than zero.".into()));
    }
    let reason = body.reason.trim();
    if reason.is_empty() {
        return Err(invalid("Enter a reason.".into()));
    }
    if reason.chars().count() > 500 {
        return Err(invalid("Reason must be 500 characters or fewer.".into()));
    }
    let mut tx = state.db.begin().await.map_err(|error| {
        tracing::error!(%error, "refund transaction failed");
        unexpected()
    })?;
    let Some(current) = lock_payment(&mut tx, &caller, &id).await? else {
        return Err(not_found());
    };
    if current.status != "succeeded" && current.status != "partially_refunded" {
        return Err(invalid("This payment cannot be refunded.".into()));
    }
    let already: i64 = sqlx::query_scalar(
        r#"
        SELECT COALESCE(SUM(amount_minor), 0)::bigint
        FROM refunds
        WHERE payment_id = $1::uuid AND status = 'succeeded'
        "#,
    )
    .bind(&id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "refund total lookup failed");
        unexpected()
    })?;
    let remaining = current.amount_minor.saturating_sub(already);
    if body.amount_minor > remaining {
        return Err(invalid("Refund cannot exceed the amount paid.".into()));
    }
    sqlx::query(
        r#"
        INSERT INTO refunds (payment_id, amount_minor, reason, status, created_by)
        VALUES ($1::uuid, $2, $3, 'succeeded', $4::uuid)
        "#,
    )
    .bind(&id)
    .bind(body.amount_minor)
    .bind(reason)
    .bind(&caller.staff_id)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "refund insert failed");
        unexpected()
    })?;
    let next_status = if body.amount_minor == remaining {
        "refunded"
    } else {
        "partially_refunded"
    };
    sqlx::query("UPDATE payments SET status = $2 WHERE id = $1::uuid")
        .bind(&id)
        .bind(next_status)
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "payment refund status failed");
            unexpected()
        })?;
    if let Some(invoice_id) = &current.invoice_id {
        invoices::refresh_invoice_status(&mut tx, invoice_id)
            .await
            .map_err(|error| {
                tracing::error!(%error, "invoice balance update failed");
                unexpected()
            })?;
    }
    tx.commit().await.map_err(|error| {
        tracing::error!(%error, "refund commit failed");
        unexpected()
    })?;
    let payment = load_payment(&state.db, &caller.branch_id, &id)
        .await?
        .ok_or_else(not_found)?;
    Ok((StatusCode::CREATED, Json(payment)))
}

#[allow(clippy::too_many_arguments)]
async fn insert_payment(
    state: &ApiState,
    caller: &Caller,
    invoice_id: &str,
    amount: i64,
    method: &str,
    status: &str,
    reference: Option<&str>,
    received_at: Option<&str>,
) -> Result<Result<String, (StatusCode, Json<ErrorBody>)>, sqlx::Error> {
    let mut tx = state.db.begin().await?;
    let Some(invoice) = lock_open_invoice(&mut tx, &caller.branch_id, invoice_id).await? else {
        return Ok(Err(invalid("Invoice not found.".into())));
    };
    if invoice.status == "draft" || invoice.status == "void" {
        return Ok(Err(invalid("This invoice cannot take a payment.".into())));
    }
    if status == "succeeded" || status == "pending" {
        if let Err(error) = ensure_room(&mut tx, invoice_id, None, amount).await {
            return Ok(Err(error));
        }
    }
    if let Some(reference) = reference {
        if let Err(error) = ensure_reference(&mut tx, invoice_id, reference, None).await {
            return Ok(Err(error));
        }
    }
    let id: String = sqlx::query_scalar(
        r#"
        WITH next_no AS (
          SELECT COALESCE(MAX(CAST(substring(payment_no FROM '([0-9]+)$') AS int)), 0) + 1 AS n
          FROM payments
          WHERE payment_no ~ ('^PAY-' || to_char(now() AT TIME ZONE 'UTC', 'YYYY') || '-[0-9]+$')
        )
        INSERT INTO payments (
          payment_no, client_id, invoice_id, proposal_id, method, status, currency,
          amount_minor, reference_no, received_at, recorded_by
        )
        SELECT 'PAY-' || to_char(now() AT TIME ZONE 'UTC', 'YYYY') || '-' ||
                 lpad(next_no.n::text, GREATEST(5, length(next_no.n::text)), '0'),
               $1::uuid,
               $2::uuid,
               $3::uuid,
               $4,
               $5,
               $6,
               $7,
               $8,
               CASE
                 WHEN $5 = 'succeeded' THEN COALESCE($9::timestamptz, now())
                 ELSE $9::timestamptz
               END,
               $10::uuid
        FROM next_no
        RETURNING id::text
        "#,
    )
    .bind(&invoice.client_id)
    .bind(invoice_id)
    .bind(&invoice.proposal_id)
    .bind(method)
    .bind(status)
    .bind(&invoice.currency)
    .bind(amount)
    .bind(reference)
    .bind(received_at)
    .bind(&caller.staff_id)
    .fetch_one(&mut *tx)
    .await?;
    if status == "succeeded" {
        invoices::refresh_invoice_status(&mut tx, invoice_id).await?;
    }
    tx.commit().await?;
    Ok(Ok(id))
}

async fn ensure_room(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    invoice_id: &str,
    except_payment_id: Option<&str>,
    amount: i64,
) -> Result<(), (StatusCode, Json<ErrorBody>)> {
    let total: i64 = sqlx::query_scalar("SELECT total_minor FROM invoices WHERE id = $1::uuid")
        .bind(invoice_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "invoice total lookup failed");
            unexpected()
        })?;
    let paid = invoices::paid_amount(&mut **tx, invoice_id)
        .await
        .map_err(|error| {
            tracing::error!(%error, "invoice paid lookup failed");
            unexpected()
        })?;
    let pending = invoices::pending_reserved(&mut **tx, invoice_id, except_payment_id)
        .await
        .map_err(|error| {
            tracing::error!(%error, "invoice pending lookup failed");
            unexpected()
        })?;
    let available = total.saturating_sub(paid).saturating_sub(pending);
    if amount > available {
        return Err(invalid(
            "The amount is more than the outstanding balance.".into(),
        ));
    }
    Ok(())
}

async fn ensure_reference(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    invoice_id: &str,
    reference: &str,
    except_payment_id: Option<&str>,
) -> Result<(), (StatusCode, Json<ErrorBody>)> {
    let duplicate: bool = sqlx::query_scalar(
        r#"
        SELECT EXISTS(
          SELECT 1 FROM payments
          WHERE invoice_id = $1::uuid
            AND reference_no = $2
            AND ($3::text IS NULL OR id::text <> $3)
        )
        "#,
    )
    .bind(invoice_id)
    .bind(reference)
    .bind(except_payment_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "payment reference lookup failed");
        unexpected()
    })?;
    if duplicate {
        return Err(invalid(
            "This reference is already recorded on the invoice.".into(),
        ));
    }
    Ok(())
}

async fn lock_open_invoice(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    branch_id: &str,
    invoice_id: &str,
) -> Result<Option<OpenInvoice>, sqlx::Error> {
    let row: Option<(String, String, Option<String>, String)> = sqlx::query_as(
        r#"
        SELECT i.status, i.client_id::text, i.proposal_id::text, trim(i.currency)
        FROM invoices i
        JOIN clients c ON c.id = i.client_id
        WHERE i.id = $1::uuid AND c.branch_id = $2::uuid
        FOR UPDATE OF i
        "#,
    )
    .bind(invoice_id)
    .bind(branch_id)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(
        row.map(|(status, client_id, proposal_id, currency)| OpenInvoice {
            status,
            client_id,
            proposal_id,
            currency,
        }),
    )
}

struct LockedPayment {
    invoice_id: Option<String>,
    amount_minor: i64,
    method: String,
    status: String,
    reference_no: Option<String>,
    received_at: Option<String>,
}

async fn lock_payment(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    caller: &Caller,
    id: &str,
) -> Result<Option<LockedPayment>, (StatusCode, Json<ErrorBody>)> {
    let row: Option<(
        Option<String>,
        i64,
        String,
        String,
        Option<String>,
        Option<String>,
    )> = sqlx::query_as(
        r#"
        SELECT p.invoice_id::text,
               p.amount_minor,
               p.method,
               p.status,
               NULLIF(p.reference_no, ''),
               to_char(p.received_at, 'YYYY-MM-DD"T"HH24:MI:SSOF')
        FROM payments p
        JOIN clients c ON c.id = p.client_id
        WHERE p.id = $1::uuid AND c.branch_id = $2::uuid
        FOR UPDATE OF p
        "#,
    )
    .bind(id)
    .bind(&caller.branch_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "payment lock failed");
        unexpected()
    })?;
    Ok(row.map(
        |(invoice_id, amount_minor, method, status, reference_no, received_at)| LockedPayment {
            invoice_id,
            amount_minor,
            method,
            status,
            reference_no,
            received_at,
        },
    ))
}

async fn load_payment(
    db: &sqlx::PgPool,
    branch_id: &str,
    id: &str,
) -> Result<Option<PaymentBody>, (StatusCode, Json<ErrorBody>)> {
    sqlx::query_as(
        r#"
        SELECT p.id::text AS id,
               p.payment_no,
               p.invoice_id::text AS invoice_id,
               p.client_id::text AS client_id,
               trim(c.first_name || ' ' || c.last_name) AS client_name,
               trim(p.currency) AS currency,
               p.amount_minor,
               p.method,
               p.status,
               COALESCE(p.reference_no, '') AS reference_no,
               to_char(COALESCE(p.received_at, p.created_at), 'YYYY-MM-DD') AS received_at,
               COALESCE((
                 SELECT SUM(r.amount_minor)
                 FROM refunds r
                 WHERE r.payment_id = p.id AND r.status = 'succeeded'
               ), 0)::bigint AS refunded_minor
        FROM payments p
        JOIN clients c ON c.id = p.client_id
        WHERE p.id = $1::uuid AND c.branch_id = $2::uuid
        "#,
    )
    .bind(id)
    .bind(branch_id)
    .fetch_optional(db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "payment lookup failed");
        unexpected()
    })
}

fn payment_method(value: &str) -> Result<&'static str, (StatusCode, Json<ErrorBody>)> {
    match value.trim() {
        "stripe" => Ok("stripe"),
        "bank_transfer" => Ok("bank_transfer"),
        "cash" => Ok("cash"),
        "e_wallet" => Ok("e_wallet"),
        "other" => Ok("other"),
        _ => Err(invalid("Unknown payment method.".into())),
    }
}

fn create_status(
    method: &str,
    requested: Option<&str>,
) -> Result<&'static str, (StatusCode, Json<ErrorBody>)> {
    match requested.unwrap_or("").trim() {
        "" | "succeeded" => Ok("succeeded"),
        "pending" => Ok("pending"),
        "failed" if method == "stripe" => Ok("failed"),
        "failed" => Err(invalid(
            "Only a Stripe attempt can be recorded as failed.".into(),
        )),
        _ => Err(invalid("Unknown payment status.".into())),
    }
}

fn patch_status(
    method: &str,
    requested: &str,
) -> Result<&'static str, (StatusCode, Json<ErrorBody>)> {
    match requested.trim() {
        "succeeded" => Ok("succeeded"),
        "pending" => Ok("pending"),
        "failed" if method == "stripe" => Ok("failed"),
        "failed" => Err(invalid(
            "Only a Stripe attempt can be recorded as failed.".into(),
        )),
        "refunded" | "partially_refunded" => {
            Err(invalid("Record a refund to reverse a payment.".into()))
        }
        _ => Err(invalid("Unknown payment status.".into())),
    }
}

fn optional_text(
    value: Option<&str>,
    limit: usize,
    field: &str,
) -> Result<Option<String>, (StatusCode, Json<ErrorBody>)> {
    let Some(value) = value else {
        return Ok(None);
    };
    let value = value.trim();
    if value.is_empty() {
        return Ok(None);
    }
    if value.chars().count() > limit {
        return Err(invalid(format!(
            "{field} must be {limit} characters or fewer."
        )));
    }
    Ok(Some(value.to_owned()))
}

fn optional_timestamp(
    value: Option<&str>,
) -> Result<Option<String>, (StatusCode, Json<ErrorBody>)> {
    let Some(value) = value else {
        return Ok(None);
    };
    let value = value.trim();
    if value.is_empty() {
        return Ok(None);
    }
    if value.len() < 10 {
        return Err(invalid("Enter a received date as YYYY-MM-DD.".into()));
    }
    Ok(Some(value.to_owned()))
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

fn not_found() -> (StatusCode, Json<ErrorBody>) {
    (
        StatusCode::NOT_FOUND,
        Json(ErrorBody {
            error: "not_found".into(),
            message: "Payment not found.".into(),
        }),
    )
}
