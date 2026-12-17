use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
#[allow(dead_code)]
pub struct InvoiceItem {
    pub description: String,
    pub quantity: i32,
    pub unit_price_minor: i64,
}

#[derive(Clone, Debug, Deserialize)]
#[allow(dead_code)]
pub struct InvoiceRecord {
    pub id: String,
    pub invoice_no: String,
    pub client_id: String,
    pub client_name: String,
    pub proposal_id: Option<String>,
    pub contract_id: Option<String>,
    pub status: String,
    pub currency: String,
    pub total_minor: i64,
    pub paid_minor: i64,
    pub outstanding_minor: i64,
    pub issued_on: Option<String>,
    pub due_on: Option<String>,
    pub stripe: String,
    pub items: Vec<InvoiceItem>,
}

#[derive(Clone, Debug, Deserialize)]
#[allow(dead_code)]
pub struct PaymentRecord {
    pub id: String,
    pub payment_id: String,
    pub invoice_id: Option<String>,
    pub client_id: String,
    pub client_name: String,
    pub currency: String,
    pub amount_minor: i64,
    pub kind: String,
    pub method: String,
    pub status: String,
    pub note: String,
    pub at: String,
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct ApiFailure {
    pub status: u16,
    pub message: String,
}

#[derive(Deserialize)]
struct ErrorBody {
    message: String,
}

pub async fn list_invoices(token: &str) -> Result<Vec<InvoiceRecord>, ApiFailure> {
    read_json(reqwest::Method::GET, token, "/api/invoices", None).await
}

pub async fn list_payments(token: &str) -> Result<Vec<PaymentRecord>, ApiFailure> {
    read_json(reqwest::Method::GET, token, "/api/payments", None).await
}

pub async fn record_payment(token: &str, body: serde_json::Value) -> Result<(), ApiFailure> {
    let _: serde_json::Value =
        read_json(reqwest::Method::POST, token, "/api/payments", Some(body)).await?;
    Ok(())
}

pub async fn refund_payment(
    token: &str,
    payment_id: &str,
    body: serde_json::Value,
) -> Result<(), ApiFailure> {
    let _: serde_json::Value = read_json(
        reqwest::Method::POST,
        token,
        &format!("/api/payments/{payment_id}/refunds"),
        Some(body),
    )
    .await?;
    Ok(())
}

pub async fn remind_invoice(token: &str, invoice_id: &str) -> Result<(), ApiFailure> {
    let _: serde_json::Value = read_json(
        reqwest::Method::POST,
        token,
        &format!("/api/invoices/{invoice_id}/reminders"),
        Some(serde_json::json!({})),
    )
    .await?;
    Ok(())
}

async fn read_json<T: serde::de::DeserializeOwned>(
    method: reqwest::Method,
    token: &str,
    path: &str,
    body: Option<serde_json::Value>,
) -> Result<T, ApiFailure> {
    let request = reqwest::Client::new()
        .request(method, crate::api_url(path))
        .bearer_auth(token);
    let request = if let Some(body) = body {
        request.json(&body)
    } else {
        request
    };
    let response = request.send().await.map_err(|_| unreachable_failure())?;
    if !response.status().is_success() {
        return Err(failure_from(response).await);
    }
    response.json().await.map_err(|_| ApiFailure {
        status: 500,
        message: "The response could not be read.".to_owned(),
    })
}

async fn failure_from(response: reqwest::Response) -> ApiFailure {
    let status = response.status().as_u16();
    let message = response
        .json::<ErrorBody>()
        .await
        .map(|body| body.message)
        .unwrap_or_else(|_| match status {
            401 => "Sign in to continue.".to_owned(),
            403 => "You cannot change invoices.".to_owned(),
            404 => "Invoice not found.".to_owned(),
            _ => "Something went wrong. Please try again.".to_owned(),
        });
    ApiFailure { status, message }
}

fn unreachable_failure() -> ApiFailure {
    ApiFailure {
        status: 0,
        message: "Can't reach the server. Please try again.".to_owned(),
    }
}
