//! Business rules and types that do not touch the database or HTTP.

use platform::Failure;
use serde::Deserialize;
use leads::application::leads::{invalid, ErrorBody};

#[derive(Deserialize)]
pub struct CreatePayment {
    #[serde(default)]
    pub(crate) invoice_id: String,
    #[serde(default)]
    pub(crate) amount_minor: i64,
    #[serde(default)]
    pub(crate) method: String,
    #[serde(default)]
    pub(crate) status: Option<String>,
    #[serde(default)]
    pub(crate) reference_no: Option<String>,
    #[serde(default)]
    pub(crate) received_at: Option<String>,
}

#[derive(Deserialize)]
pub struct PatchPayment {
    #[serde(default)]
    pub(crate) method: Option<String>,
    #[serde(default)]
    pub(crate) status: Option<String>,
    #[serde(default)]
    pub(crate) amount_minor: Option<i64>,
    #[serde(default)]
    pub(crate) reference_no: Option<String>,
    #[serde(default)]
    pub(crate) received_at: Option<String>,
}

#[derive(Deserialize)]
pub struct CreateRefund {
    #[serde(default)]
    pub(crate) amount_minor: i64,
    #[serde(default)]
    pub(crate) reason: String,
}

pub struct OpenInvoice {
    pub(crate) status: String,
    pub(crate) client_id: String,
    pub(crate) proposal_id: Option<String>,
    pub(crate) currency: String,
}

pub struct LockedPayment {
    pub(crate) invoice_id: Option<String>,
    pub(crate) amount_minor: i64,
    pub(crate) method: String,
    pub(crate) status: String,
    pub(crate) reference_no: Option<String>,
    pub(crate) received_at: Option<String>,
}

pub fn payment_method(value: &str) -> Result<&'static str, Failure> {
    match value.trim() {
        "stripe" => Ok("stripe"),
        "bank_transfer" => Ok("bank_transfer"),
        "cash" => Ok("cash"),
        "e_wallet" => Ok("e_wallet"),
        "other" => Ok("other"),
        _ => Err(invalid("Unknown payment method.".into())),
    }
}

pub fn create_status(method: &str, requested: Option<&str>) -> Result<&'static str, Failure> {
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

pub fn patch_status(method: &str, requested: &str) -> Result<&'static str, Failure> {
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

pub fn optional_text(
    value: Option<&str>,
    limit: usize,
    field: &str,
) -> Result<Option<String>, Failure> {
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

pub fn optional_timestamp(value: Option<&str>) -> Result<Option<String>, Failure> {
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

pub fn uuid_id(raw: &str) -> Option<String> {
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

pub fn not_found() -> Failure {
    Failure::new(
        404,
        ErrorBody {
            error: "not_found".into(),
            message: "Payment not found.".into(),
        },
    )
}
