//! Admin API client for features.md section 6 (A.4 to A.16).

use serde_json::Value;

pub fn token() -> Option<String> {
    crate::hooks::use_auth::use_auth()
        .session()
        .map(|session| session.access_token)
}

async fn error_message(response: reqwest::Response) -> String {
    let status = response.status().as_u16();
    let body = response.json::<Value>().await.unwrap_or(Value::Null);
    if let Some(message) = body.get("message").and_then(Value::as_str) {
        return message.to_owned();
    }
    match status {
        401 => "Sign in to continue.".to_owned(),
        403 => "Only administrators can use this page.".to_owned(),
        _ => "The request could not be completed.".to_owned(),
    }
}

pub async fn get(token: &str, path: &str) -> Result<Value, String> {
    send(reqwest::Method::GET, token, path, None).await
}

pub async fn send(
    method: reqwest::Method,
    token: &str,
    path: &str,
    body: Option<Value>,
) -> Result<Value, String> {
    let mut request = reqwest::Client::new()
        .request(method, crate::api_url(path))
        .bearer_auth(token);
    if let Some(body) = body {
        request = request.json(&body);
    }
    let response = request
        .send()
        .await
        .map_err(|_| "Can't reach the server. Please try again.".to_owned())?;
    if !response.status().is_success() {
        return Err(error_message(response).await);
    }
    let text = response.text().await.unwrap_or_default();
    if text.trim().is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_str(&text).map_err(|_| "The server response could not be read.".to_owned())
}

/// Downloads an export file (csv, xlsx or pdf) from the admin export endpoint.
pub async fn download(token: &str, dataset: &str, format: &str, branch_id: &str) -> Result<(), String> {
    let mut path = format!("/api/admin/export?dataset={dataset}&format={format}");
    if !branch_id.is_empty() {
        path.push_str("&branch_id=");
        path.push_str(branch_id);
    }
    let response = reqwest::Client::new()
        .get(crate::api_url(&path))
        .bearer_auth(token)
        .send()
        .await
        .map_err(|_| "Can't reach the server. Please try again.".to_owned())?;
    if !response.status().is_success() {
        return Err(error_message(response).await);
    }
    let filename = response
        .headers()
        .get(reqwest::header::CONTENT_DISPOSITION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split("filename=\"").nth(1))
        .map(|v| v.trim_end_matches('"').to_owned())
        .unwrap_or_else(|| format!("{dataset}.{format}"));
    let bytes = response
        .bytes()
        .await
        .map_err(|_| "The export could not be read.".to_owned())?;
    save_bytes(&filename, &bytes)
}

fn save_bytes(filename: &str, bytes: &[u8]) -> Result<(), String> {
    use wasm_bindgen::JsCast;
    let array = js_sys::Uint8Array::from(bytes);
    let parts = js_sys::Array::new();
    parts.push(&array.buffer());
    let blob = web_sys::Blob::new_with_u8_array_sequence(&parts)
        .map_err(|_| "The file could not be created.".to_owned())?;
    let url = web_sys::Url::create_object_url_with_blob(&blob)
        .map_err(|_| "The file could not be created.".to_owned())?;
    let document = web_sys::window()
        .and_then(|w| w.document())
        .ok_or_else(|| "The file could not be saved.".to_owned())?;
    let anchor = document
        .create_element("a")
        .map_err(|_| "The file could not be saved.".to_owned())?
        .dyn_into::<web_sys::HtmlAnchorElement>()
        .map_err(|_| "The file could not be saved.".to_owned())?;
    anchor.set_href(&url);
    anchor.set_download(filename);
    anchor.click();
    let _ = web_sys::Url::revoke_object_url(&url);
    Ok(())
}

pub fn s(value: &Value, key: &str) -> String {
    match value.get(key) {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Null) | None => String::new(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Number(n)) => {
            if let Some(f) = n.as_f64() {
                if f.fract() == 0.0 {
                    format!("{}", f as i64)
                } else {
                    format!("{f:.2}")
                }
            } else {
                n.to_string()
            }
        }
        Some(other) => other.to_string(),
    }
}

pub fn b(value: &Value, key: &str) -> bool {
    value.get(key).and_then(Value::as_bool).unwrap_or(false)
}

pub fn list(value: &Value, key: &str) -> Vec<Value> {
    value
        .get(key)
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

pub fn arr(value: &Value) -> Vec<Value> {
    value.as_array().cloned().unwrap_or_default()
}

pub fn money(value: &Value, key: &str, currency_key: &str) -> String {
    let amount = s(value, key);
    if amount.is_empty() {
        return String::new();
    }
    let currency = s(value, currency_key);
    if currency.is_empty() {
        amount
    } else {
        format!("{currency} {amount}")
    }
}

/// Percent-encodes a query value.
pub fn enc(value: &str) -> String {
    js_sys::encode_uri_component(value)
        .as_string()
        .unwrap_or_default()
}
