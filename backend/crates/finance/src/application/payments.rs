pub use crate::domain::payments_rules::*;
use http::HeaderMap;
use platform::Failure;
use runtime::ApiState;


use super::invoices::{self, Caller};
use leads::application::leads::{invalid, unexpected};

#[derive(Clone, serde::Serialize, sqlx::FromRow)]
pub struct LedgerBody {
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
pub struct PaymentBody {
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

pub async fn list(state: &ApiState, headers: HeaderMap) -> Result<Vec<LedgerBody>, Failure> {
    let caller = invoices::authorize(state, &headers).await?;
    let rows: Vec<LedgerBody> = crate::infrastructure::payments_queries::payments_1(&state.db, &caller.branch_id).await
    .map_err(|error| {
        tracing::error!(%error, "payment list failed");
        unexpected()
    })?;
    Ok(rows)
}

pub async fn one(state: &ApiState, headers: HeaderMap, id: String) -> Result<PaymentBody, Failure> {
    let caller = invoices::authorize(state, &headers).await?;
    let Some(id) = uuid_id(&id) else {
        return Err(not_found());
    };
    load_payment(&state.db, &caller.branch_id, &id)
        .await?
        .ok_or_else(not_found)
}

pub async fn create(
    state: &ApiState,
    headers: HeaderMap,
    body: CreatePayment,
) -> Result<(u16, PaymentBody), Failure> {
    let caller = invoices::authorize(state, &headers).await?;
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
            state,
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
    Ok((201, payment))
}

pub async fn update(
    state: &ApiState,
    headers: HeaderMap,
    id: String,
    body: PatchPayment,
) -> Result<PaymentBody, Failure> {
    let caller = invoices::authorize(state, &headers).await?;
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
    if settled
        && (body
            .amount_minor
            .is_some_and(|amount| amount != current.amount_minor)
            || body
                .status
                .as_ref()
                .is_some_and(|status| status.trim() != current.status))
        {
            return Err(invalid(
                "A collected payment keeps its amount and status. Record a refund to reverse it."
                    .into(),
            ));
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
    crate::infrastructure::payments_queries::payments_2(&mut *tx, &id, &method, &status, amount, &reference, &received_at).await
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
        .ok_or_else(not_found)
}

pub async fn remove(state: &ApiState, headers: HeaderMap, id: String) -> Result<u16, Failure> {
    let caller = invoices::authorize(state, &headers).await?;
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
        crate::infrastructure::payments_queries::payments_3(&mut *tx, &id).await
            .map_err(|error| {
                tracing::error!(%error, "payment refund check failed");
                unexpected()
            })?;
    if refunded {
        return Err(invalid("This payment has a refund.".into()));
    }
    crate::infrastructure::payments_queries::payments_4(&mut *tx, &caller.staff_id).await
        .map_err(|error| {
            tracing::error!(%error, "payment delete user context failed");
            unexpected()
        })?;
    crate::infrastructure::payments_queries::payments_5(&mut *tx, &id).await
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
    Ok(204)
}

pub async fn refund(
    state: &ApiState,
    headers: HeaderMap,
    id: String,
    body: CreateRefund,
) -> Result<(u16, PaymentBody), Failure> {
    let caller = invoices::authorize(state, &headers).await?;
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
    let already: i64 = crate::infrastructure::payments_queries::payments_6(&mut *tx, &id).await
    .map_err(|error| {
        tracing::error!(%error, "refund total lookup failed");
        unexpected()
    })?;
    let remaining = current.amount_minor.saturating_sub(already);
    if body.amount_minor > remaining {
        return Err(invalid("Refund cannot exceed the amount paid.".into()));
    }
    crate::infrastructure::payments_queries::payments_7(&mut *tx, &id, body.amount_minor, reason, &caller.staff_id).await
    .map_err(|error| {
        tracing::error!(%error, "refund insert failed");
        unexpected()
    })?;
    let next_status = if body.amount_minor == remaining {
        "refunded"
    } else {
        "partially_refunded"
    };
    crate::infrastructure::payments_queries::payments_8(&mut *tx, &id, next_status).await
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
    Ok((201, payment))
}

#[allow(clippy::too_many_arguments)]
pub async fn insert_payment(
    state: &ApiState,
    caller: &Caller,
    invoice_id: &str,
    amount: i64,
    method: &str,
    status: &str,
    reference: Option<&str>,
    received_at: Option<&str>,
) -> Result<Result<String, Failure>, sqlx::Error> {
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
    let id: String = crate::infrastructure::payments_queries::payments_9(&mut *tx, &invoice.client_id, invoice_id, &invoice.proposal_id, method, status, &invoice.currency, amount, reference, received_at, &caller.staff_id).await?;
    if status == "succeeded" {
        invoices::refresh_invoice_status(&mut tx, invoice_id).await?;
    }
    tx.commit().await?;
    Ok(Ok(id))
}

pub async fn ensure_room(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    invoice_id: &str,
    except_payment_id: Option<&str>,
    amount: i64,
) -> Result<(), Failure> {
    let total: i64 = crate::infrastructure::payments_queries::payments_10(&mut **tx, invoice_id).await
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

pub async fn ensure_reference(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    invoice_id: &str,
    reference: &str,
    except_payment_id: Option<&str>,
) -> Result<(), Failure> {
    let duplicate: bool = crate::infrastructure::payments_queries::payments_11(&mut **tx, invoice_id, reference, except_payment_id).await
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

pub async fn lock_open_invoice(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    branch_id: &str,
    invoice_id: &str,
) -> Result<Option<OpenInvoice>, sqlx::Error> {
    let row: Option<(String, String, Option<String>, String)> = crate::infrastructure::payments_queries::payments_12(&mut **tx, invoice_id, branch_id).await?;
    Ok(
        row.map(|(status, client_id, proposal_id, currency)| OpenInvoice {
            status,
            client_id,
            proposal_id,
            currency,
        }),
    )
}

pub async fn lock_payment(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    caller: &Caller,
    id: &str,
) -> Result<Option<LockedPayment>, Failure> {
    let row: Option<(
        Option<String>,
        i64,
        String,
        String,
        Option<String>,
        Option<String>,
    )> = crate::infrastructure::payments_queries::payments_13(&mut **tx, id, &caller.branch_id).await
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

pub async fn load_payment(
    db: &sqlx::PgPool,
    branch_id: &str,
    id: &str,
) -> Result<Option<PaymentBody>, Failure> {
    crate::infrastructure::payments_queries::payments_14(db, id, branch_id).await
    .map_err(|error| {
        tracing::error!(%error, "payment lookup failed");
        unexpected()
    })
}

pub fn is_unique(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .and_then(|db| db.code())
        .is_some_and(|code| code == "23505")
}
