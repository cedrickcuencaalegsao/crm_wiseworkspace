//! Business rules and types that do not touch the database or HTTP.

use http::{header::AUTHORIZATION, HeaderMap};
use platform::Failure;
use serde::Deserialize;
use leads::application::leads::{invalid, ErrorBody};

#[derive(Deserialize)]
pub struct ItemIn {
    #[serde(default)]
    pub(crate) description: String,
    #[serde(default)]
    pub(crate) quantity: i32,
    #[serde(default)]
    pub(crate) unit_price_minor: i64,
}

#[derive(Deserialize)]
pub struct CreateInvoice {
    #[serde(default)]
    pub(crate) client_id: String,
    #[serde(default)]
    pub(crate) proposal_id: Option<String>,
    #[serde(default)]
    pub(crate) contract_id: Option<String>,
    #[serde(default)]
    pub(crate) currency: String,
    #[serde(default)]
    pub(crate) total_minor: Option<i64>,
    #[serde(default)]
    pub(crate) items: Option<Vec<ItemIn>>,
    #[serde(default)]
    pub(crate) status: Option<String>,
    #[serde(default)]
    pub(crate) issued_on: Option<String>,
    #[serde(default)]
    pub(crate) due_on: Option<String>,
}

#[derive(Deserialize)]
pub struct PatchInvoice {
    #[serde(default)]
    pub(crate) client_id: Option<String>,
    #[serde(default)]
    pub(crate) proposal_id: Option<String>,
    #[serde(default)]
    pub(crate) contract_id: Option<String>,
    #[serde(default)]
    pub(crate) currency: Option<String>,
    #[serde(default)]
    pub(crate) total_minor: Option<i64>,
    #[serde(default)]
    pub(crate) items: Option<Vec<ItemIn>>,
    #[serde(default)]
    pub(crate) status: Option<String>,
    #[serde(default)]
    pub(crate) issued_on: Option<String>,
    #[serde(default)]
    pub(crate) due_on: Option<String>,
}

#[derive(Clone, serde::Serialize)]
pub struct ItemBody {
    pub(crate) description: String,
    pub(crate) quantity: i32,
    pub(crate) unit_price_minor: i64,
}

#[derive(Clone, serde::Serialize)]
pub struct InvoiceBody {
    pub(crate) id: String,
    pub(crate) invoice_no: String,
    pub(crate) client_id: String,
    pub(crate) client_name: String,
    pub(crate) proposal_id: Option<String>,
    pub(crate) contract_id: Option<String>,
    pub(crate) status: String,
    pub(crate) currency: String,
    pub(crate) total_minor: i64,
    pub(crate) paid_minor: i64,
    pub(crate) outstanding_minor: i64,
    pub(crate) issued_on: Option<String>,
    pub(crate) due_on: Option<String>,
    pub(crate) stripe: String,
    pub(crate) items: Vec<ItemBody>,
}

#[derive(serde::Serialize)]
pub struct MessageBody {
    pub(crate) message: String,
}

pub struct Line {
    pub(crate) description: String,
    pub(crate) quantity: i32,
    pub(crate) unit_price_minor: i64,
}

pub struct Caller {
    pub staff_id: String,
    pub branch_id: String,
    pub(crate) role: String,
}

pub struct LockedInvoice {
    pub(crate) status: String,
    pub(crate) total_minor: i64,
    pub(crate) client_id: String,
    pub(crate) proposal_id: Option<String>,
    pub(crate) currency: String,
    pub(crate) issued_on: Option<String>,
    pub(crate) due_on: Option<String>,
}

pub fn lines_from(
    items: Option<&[ItemIn]>,
    total_minor: Option<i64>,
) -> Result<Vec<Line>, Failure> {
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

pub fn line_total(lines: &[Line]) -> Result<i64, Failure> {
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

pub fn can_read(role: &str) -> bool {
    matches!(role, "admin" | "accountant" | "accounting_manager")
}

pub fn can_write(role: &str) -> bool {
    can_read(role)
}

pub fn requested_status(value: &str) -> Result<&'static str, Failure> {
    match value.trim() {
        "draft" => Ok("draft"),
        "issued" => Ok("issued"),
        "void" => Ok("void"),
        "paid" | "partially_paid" => Err(invalid("Invoice status follows payments.".into())),
        _ => Err(invalid("Unknown invoice status.".into())),
    }
}

pub fn optional_link(value: &Option<String>) -> Result<Option<String>, Failure> {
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

pub fn optional_date(value: Option<&str>) -> Result<Option<String>, Failure> {
    let Some(value) = value else {
        return Ok(None);
    };
    let value = value.trim();
    if value.is_empty() {
        return Ok(None);
    }
    calendar_date(value).map(Some)
}

pub fn calendar_date(value: &str) -> Result<String, Failure> {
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

pub fn dates_in_order(issued_on: Option<&str>, due_on: Option<&str>) -> Result<(), Failure> {
    if let (Some(issued_on), Some(due_on)) = (issued_on, due_on) {
        if due_on < issued_on {
            return Err(invalid(
                "The due date must be on or after the issue date.".into(),
            ));
        }
    }
    Ok(())
}

pub fn currency_code(value: &str) -> Result<String, Failure> {
    let value = value.trim().to_ascii_uppercase();
    if value.len() != 3 || !value.bytes().all(|byte| byte.is_ascii_uppercase()) {
        return Err(invalid("Choose a currency.".into()));
    }
    Ok(value)
}

pub fn bearer(headers: &HeaderMap) -> Option<String> {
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

pub fn unauthorized() -> Failure {
    Failure::new(
        401,
        ErrorBody {
            error: "unauthorized".into(),
            message: "Sign in to continue.".into(),
        },
    )
}

pub fn cannot_view() -> Failure {
    Failure::new(
        403,
        ErrorBody {
            error: "forbidden".into(),
            message: "You cannot view invoices.".into(),
        },
    )
}

pub fn cannot_change() -> Failure {
    Failure::new(
        403,
        ErrorBody {
            error: "forbidden".into(),
            message: "You cannot change invoices.".into(),
        },
    )
}

pub fn not_found() -> Failure {
    Failure::new(
        404,
        ErrorBody {
            error: "not_found".into(),
            message: "Invoice not found.".into(),
        },
    )
}
