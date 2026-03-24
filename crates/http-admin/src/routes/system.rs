use crate::AdminState;
use crate::admin_service::{AdminReadService, AdminWriteService};
use crate::audit::append_admin_audit_log;
use axum::Json;
use axum::extract::State;
use axum::http::HeaderMap;
use serde::Serialize;

use super::common::ApiEnvelope;

#[derive(Debug, Serialize)]
pub(crate) struct SetupData {
    version: String,
    initialized: bool,
}

#[derive(Debug, Serialize)]
pub(crate) struct NoticeData {
    content: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct AboutData {
    title: String,
    description: String,
}

pub async fn setup(State(state): State<AdminState>) -> Json<ApiEnvelope<SetupData>> {
    let options = AdminReadService
        .options_map(&state)
        .await
        .unwrap_or_default();
    Json(ApiEnvelope::ok(SetupData {
        version: env!("CARGO_PKG_VERSION").to_string(),
        initialized: options
            .get("Initialized")
            .map(|value| value == "true")
            .unwrap_or(false),
    }))
}

pub async fn setup_post(
    State(state): State<AdminState>,
    headers: HeaderMap,
) -> Json<ApiEnvelope<SetupData>> {
    let mut options = state.option_repo.list_options().await.unwrap_or_default();
    if let Some(record) = options
        .iter_mut()
        .find(|record| record.key == "Initialized")
    {
        record.value = "true".to_string();
    } else {
        options.push(crate::repository::AdminOptionRecord {
            key: "Initialized".into(),
            value: "true".into(),
        });
    }
    let actor_name = actor_name(&headers);
    if state.db_pools.is_some() {
        let _ = AdminWriteService
            .replace_options(&state, actor_name, options, "system:setup".to_string())
            .await;
    } else {
        let replaced = AdminWriteService
            .replace_options(&state, actor_name, options, "system:setup".to_string())
            .await;
        if replaced.is_ok() {
            append_admin_audit_log(&state, &headers, "system:setup", "success").await;
        }
    }
    Json(ApiEnvelope::with_message(
        "initialized",
        SetupData {
            version: env!("CARGO_PKG_VERSION").to_string(),
            initialized: true,
        },
    ))
}

pub async fn notice(State(state): State<AdminState>) -> Json<ApiEnvelope<NoticeData>> {
    let options = AdminReadService
        .options_map(&state)
        .await
        .unwrap_or_default();
    let content = options
        .get("Notice")
        .cloned()
        .unwrap_or_else(|| "Rust rewrite bootstrap notice".to_string());
    Json(ApiEnvelope::ok(NoticeData { content }))
}

pub async fn about(State(state): State<AdminState>) -> Json<ApiEnvelope<AboutData>> {
    let options = AdminReadService
        .options_map(&state)
        .await
        .unwrap_or_default();
    Json(ApiEnvelope::ok(AboutData {
        title: options
            .get("AboutTitle")
            .cloned()
            .unwrap_or_else(|| "New API Rust".to_string()),
        description: options
            .get("AboutDescription")
            .cloned()
            .unwrap_or_else(|| "Compatibility-oriented backend rewrite bootstrap".to_string()),
    }))
}

fn actor_name(headers: &HeaderMap) -> String {
    headers
        .get("x-user-name")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("system")
        .to_string()
}
