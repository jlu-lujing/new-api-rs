use axum::Json;
use serde::Serialize;

use super::common::ApiEnvelope;

#[derive(Debug, Serialize)]
pub(crate) struct SetupData {
    version: &'static str,
    initialized: bool,
}

#[derive(Debug, Serialize)]
pub(crate) struct NoticeData {
    content: &'static str,
}

#[derive(Debug, Serialize)]
pub(crate) struct AboutData {
    title: &'static str,
    description: &'static str,
}

pub async fn setup() -> Json<ApiEnvelope<SetupData>> {
    Json(ApiEnvelope::ok(SetupData {
        version: env!("CARGO_PKG_VERSION"),
        initialized: true,
    }))
}

pub async fn setup_post() -> Json<ApiEnvelope<SetupData>> {
    Json(ApiEnvelope::with_message(
        "initialized",
        SetupData {
            version: env!("CARGO_PKG_VERSION"),
            initialized: true,
        },
    ))
}

pub async fn notice() -> Json<ApiEnvelope<NoticeData>> {
    Json(ApiEnvelope::ok(NoticeData {
        content: "Rust rewrite bootstrap notice",
    }))
}

pub async fn about() -> Json<ApiEnvelope<AboutData>> {
    Json(ApiEnvelope::ok(AboutData {
        title: "New API Rust",
        description: "Compatibility-oriented backend rewrite bootstrap",
    }))
}
