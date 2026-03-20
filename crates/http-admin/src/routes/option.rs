use crate::AdminState;
use crate::admin_service::{AdminReadService, AdminWriteService};
use crate::audit::append_admin_audit_log;
use crate::repository::AdminOptionRecord;
use axum::extract::State;
use axum::Json;
use axum::http::HeaderMap;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use super::common::ApiEnvelope;

#[derive(Debug, Serialize)]
pub(crate) struct OptionData {
    options: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct OptionUpdate {
    options: BTreeMap<String, String>,
}

fn to_map(records: Vec<AdminOptionRecord>) -> BTreeMap<String, String> {
    records.into_iter().map(|record| (record.key, record.value)).collect()
}

pub async fn get_options(State(state): State<AdminState>) -> Json<ApiEnvelope<OptionData>> {
    let options = AdminReadService.options_map(&state).await.unwrap_or_default();
    Json(ApiEnvelope::ok(OptionData { options }))
}

pub async fn update_options(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<OptionUpdate>,
) -> Json<ApiEnvelope<OptionData>> {
    let records = body
        .options
        .into_iter()
        .map(|(key, value)| AdminOptionRecord { key, value })
        .collect::<Vec<_>>();
    let actor_name = actor_name(&headers);
    let options = if state.db_pools.is_some() {
        AdminWriteService
            .replace_options(&state, actor_name, records, "option:update".to_string())
            .await
    } else {
        let result = AdminWriteService
            .replace_options(&state, actor_name, records, "option:update".to_string())
            .await;
        if result.is_ok() {
            append_admin_audit_log(&state, &headers, "option:update", "success").await;
        }
        result
    }
    .map(to_map)
    .unwrap_or_default();
    Json(ApiEnvelope::with_message(
        "updated",
        OptionData { options },
    ))
}

fn actor_name(headers: &HeaderMap) -> String {
    headers
        .get("x-user-name")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("system")
        .to_string()
}
