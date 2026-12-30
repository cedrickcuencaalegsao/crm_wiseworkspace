//! Maps use-case results back to the HTTP responses the handlers returned before.

use axum::{http::StatusCode, Json};
use platform::Failure;

pub fn api_failure(failure: Failure) -> (StatusCode, Json<serde_json::Value>) {
    (status_code(failure.status), Json(failure.body))
}

pub fn status_code(status: u16) -> StatusCode {
    StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR)
}

pub fn download_response(file: platform::FileDownload) -> axum::response::Response {
    use axum::http::{header, HeaderValue};
    let mut response = axum::response::Response::new(axum::body::Body::from(file.bytes));
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(&file.content_type)
            .unwrap_or(HeaderValue::from_static("application/octet-stream")),
    );
    if !file.content_disposition.is_empty() {
        if let Ok(value) = HeaderValue::from_str(&file.content_disposition) {
            response
                .headers_mut()
                .insert(header::CONTENT_DISPOSITION, value);
        }
    }
    response
}
