use crate::AdminState;
use super::common::ApiEnvelope;
use axum::{Json, extract::State};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub(crate) struct StatusData {
    version: &'static str,
    service_name: &'static str,
    chat_enabled: bool,
    admin_backend: &'static str,
    admin_persistent: bool,
    admin_backend_path: Option<String>,
}

pub async fn status(State(state): State<AdminState>) -> Json<ApiEnvelope<StatusData>> {
    Json(ApiEnvelope::with_message(
        "service is running",
        StatusData {
            version: env!("CARGO_PKG_VERSION"),
            service_name: "new-api-rust",
            chat_enabled: true,
            admin_backend: state.backend_label(),
            admin_persistent: state.is_persistent(),
            admin_backend_path: state.backend_path().map(ToOwned::to_owned),
        },
    ))
}
