use axum::Json;
use serde::Serialize;
use super::common::ApiEnvelope;

#[derive(Debug, Serialize)]
pub(crate) struct StatusData {
    version: &'static str,
    service_name: &'static str,
    chat_enabled: bool,
}

pub async fn status() -> Json<ApiEnvelope<StatusData>> {
    Json(ApiEnvelope::with_message(
        "service is running",
        StatusData {
            version: env!("CARGO_PKG_VERSION"),
            service_name: "new-api-rust",
            chat_enabled: true,
        },
    ))
}
