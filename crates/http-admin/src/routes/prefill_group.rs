use crate::AdminState;
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::common::{ApiEnvelope, bad_request, ok};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct PrefillGroupRecord {
    id: i64,
    name: String,
    #[serde(rename = "type")]
    group_type: String,
    items: Value,
    #[serde(default)]
    description: String,
    created_time: i64,
    updated_time: i64,
}

#[derive(Debug, Deserialize)]
pub(crate) struct PrefillGroupQuery {
    #[serde(rename = "type")]
    group_type: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct PrefillGroupMutation {
    id: Option<i64>,
    name: String,
    #[serde(rename = "type")]
    group_type: String,
    items: Value,
    #[serde(default)]
    description: String,
}

pub async fn list_prefill_groups(
    State(state): State<AdminState>,
    Query(query): Query<PrefillGroupQuery>,
) -> Response {
    let mut rows = load_prefill_groups(&state).unwrap_or_default();
    if let Some(group_type) = query.group_type.as_deref() {
        rows.retain(|row| row.group_type == group_type);
    }
    rows.sort_by(|left, right| right.updated_time.cmp(&left.updated_time));
    ok(rows).into_response()
}

pub async fn create_prefill_group(
    State(state): State<AdminState>,
    Json(body): Json<PrefillGroupMutation>,
) -> Response {
    if body.name.trim().is_empty() || body.group_type.trim().is_empty() {
        return bad_request("组名称和类型不能为空").into_response();
    }
    let mut rows = load_prefill_groups(&state).unwrap_or_default();
    if rows.iter().any(|row| row.name == body.name) {
        return bad_request("组名称已存在").into_response();
    }
    let now = current_unix_timestamp();
    let record = PrefillGroupRecord {
        id: rows.iter().map(|row| row.id).max().unwrap_or_default() + 1,
        name: body.name,
        group_type: body.group_type,
        items: body.items,
        description: body.description,
        created_time: now,
        updated_time: now,
    };
    rows.push(record.clone());
    if let Err(message) = save_prefill_groups(&state, rows) {
        return super::common::text_error(StatusCode::INTERNAL_SERVER_ERROR, message);
    }
    (
        StatusCode::CREATED,
        Json(ApiEnvelope::with_message("created", record)),
    )
        .into_response()
}

pub async fn update_prefill_group(
    State(state): State<AdminState>,
    Json(body): Json<PrefillGroupMutation>,
) -> Response {
    let Some(id) = body.id else {
        return bad_request("缺少组 ID").into_response();
    };
    let mut rows = load_prefill_groups(&state).unwrap_or_default();
    if rows.iter().any(|row| row.name == body.name && row.id != id) {
        return bad_request("组名称已存在").into_response();
    }
    let Some(group) = rows.iter_mut().find(|row| row.id == id) else {
        return super::common::not_found("prefill group not found").into_response();
    };
    group.name = body.name;
    group.group_type = body.group_type;
    group.items = body.items;
    group.description = body.description;
    group.updated_time = current_unix_timestamp();
    let record = group.clone();
    if let Err(message) = save_prefill_groups(&state, rows) {
        return super::common::text_error(StatusCode::INTERNAL_SERVER_ERROR, message);
    }
    ok(record).into_response()
}

pub async fn delete_prefill_group(
    State(state): State<AdminState>,
    Path(id): Path<i64>,
) -> Response {
    let mut rows = load_prefill_groups(&state).unwrap_or_default();
    let before = rows.len();
    rows.retain(|row| row.id != id);
    if before == rows.len() {
        return super::common::not_found("prefill group not found").into_response();
    }
    if let Err(message) = save_prefill_groups(&state, rows) {
        return super::common::text_error(StatusCode::INTERNAL_SERVER_ERROR, message);
    }
    ok(serde_json::json!({})).into_response()
}

fn load_prefill_groups(state: &AdminState) -> Result<Vec<PrefillGroupRecord>, String> {
    let Some(pools) = &state.db_pools else {
        return Ok(vec![PrefillGroupRecord {
            id: 1,
            name: "starter-models".to_string(),
            group_type: "models".to_string(),
            items: serde_json::json!(["gpt-4.1", "claude-3-7-sonnet"]),
            description: "Seed prefill model group".to_string(),
            created_time: 1710000000,
            updated_time: 1710000000,
        }]);
    };
    crate::db_support::load_rows(pools, crate::db_queries::ADMIN_PREFILL_GROUPS_LIST_QUERY)
}

fn save_prefill_groups(state: &AdminState, rows: Vec<PrefillGroupRecord>) -> Result<(), String> {
    let Some(pools) = &state.db_pools else {
        return Err("prefill group requires persistent admin state".to_string());
    };
    crate::db_support::replace_rows(
        pools,
        crate::db_queries::ADMIN_PREFILL_GROUPS_LIST_QUERY,
        rows,
    )
}

fn current_unix_timestamp() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or_default()
}
