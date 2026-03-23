use crate::AdminState;
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};

use super::common::{ApiEnvelope, bad_request, ok};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct RedemptionRecord {
    id: i64,
    user_id: i64,
    key: String,
    status: i32,
    name: String,
    quota: i64,
    created_time: i64,
    redeemed_time: i64,
    used_user_id: i64,
    expired_time: i64,
}

#[derive(Debug, Deserialize)]
pub(crate) struct RedemptionListQuery {
    keyword: Option<String>,
    page: Option<usize>,
    page_size: Option<usize>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct RedemptionUpdateQuery {
    status_only: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct RedemptionMutation {
    id: Option<i64>,
    name: String,
    quota: i64,
    count: Option<i64>,
    expired_time: i64,
    status: Option<i32>,
}

pub async fn list_redemptions(
    State(state): State<AdminState>,
    Query(query): Query<RedemptionListQuery>,
) -> Response {
    let page = query.page.unwrap_or(0);
    let page_size = query.page_size.unwrap_or(20).max(1);
    let mut rows = load_redemptions(&state).unwrap_or_default();
    if let Some(keyword) = query.keyword.as_deref() {
        rows.retain(|row| row.name.starts_with(keyword) || row.id.to_string() == keyword);
    }
    rows.sort_by(|left, right| right.id.cmp(&left.id));
    let total = rows.len();
    let start = page.saturating_mul(page_size);
    let rows = rows
        .into_iter()
        .skip(start)
        .take(page_size)
        .collect::<Vec<_>>();
    ok(serde_json::json!({
        "items": rows,
        "total": total,
        "page": page,
        "page_size": page_size
    }))
    .into_response()
}

pub async fn get_redemption(State(state): State<AdminState>, Path(id): Path<i64>) -> Response {
    let rows = load_redemptions(&state).unwrap_or_default();
    let Some(row) = rows.into_iter().find(|row| row.id == id) else {
        return super::common::not_found("redemption not found").into_response();
    };
    ok(row).into_response()
}

pub async fn create_redemption(
    State(state): State<AdminState>,
    Json(body): Json<RedemptionMutation>,
) -> Response {
    if body.name.trim().is_empty() {
        return bad_request("兑换码名称不能为空").into_response();
    }
    if body.name.chars().count() > 20 {
        return bad_request("兑换码名称长度不能超过 20").into_response();
    }
    if body.quota <= 0 {
        return bad_request("兑换额度必须大于 0").into_response();
    }
    let count = body.count.unwrap_or(1);
    if count <= 0 {
        return bad_request("兑换码数量必须大于 0").into_response();
    }
    if count > 100 {
        return bad_request("兑换码数量不能超过 100").into_response();
    }
    if body.expired_time != 0 && body.expired_time < current_unix_timestamp() {
        return bad_request("兑换码过期时间无效").into_response();
    }
    let now = current_unix_timestamp();
    let mut rows = load_redemptions(&state).unwrap_or_default();
    if rows.iter().any(|row| row.name == body.name) {
        return bad_request("兑换码名称已存在").into_response();
    }
    let mut keys = Vec::new();
    let mut next_id = rows.iter().map(|row| row.id).max().unwrap_or_default() + 1;
    for _ in 0..count {
        let key = format!("redeem-{next_id}-{now}");
        rows.push(RedemptionRecord {
            id: next_id,
            user_id: 1000,
            key: key.clone(),
            status: 1,
            name: body.name.clone(),
            quota: body.quota,
            created_time: now,
            redeemed_time: 0,
            used_user_id: 0,
            expired_time: body.expired_time,
        });
        keys.push(key);
        next_id += 1;
    }
    if let Err(message) = save_redemptions(&state, rows) {
        return super::common::text_error(StatusCode::INTERNAL_SERVER_ERROR, message);
    }
    (
        StatusCode::CREATED,
        Json(ApiEnvelope::with_message("created", keys)),
    )
        .into_response()
}

pub async fn update_redemption(
    State(state): State<AdminState>,
    Query(query): Query<RedemptionUpdateQuery>,
    Json(body): Json<RedemptionMutation>,
) -> Response {
    let Some(id) = body.id else {
        return bad_request("缺少兑换码 ID").into_response();
    };
    let mut rows = load_redemptions(&state).unwrap_or_default();
    let Some(index) = rows.iter().position(|row| row.id == id) else {
        return super::common::not_found("redemption not found").into_response();
    };
    if query.status_only.unwrap_or(false) {
        if let Some(status) = body.status {
            rows[index].status = status;
        }
    } else {
        if body.name.trim().is_empty() {
            return bad_request("兑换码名称不能为空").into_response();
        }
        if body.name.chars().count() > 20 {
            return bad_request("兑换码名称长度不能超过 20").into_response();
        }
        if body.quota <= 0 {
            return bad_request("兑换额度必须大于 0").into_response();
        }
        if body.expired_time != 0 && body.expired_time < current_unix_timestamp() {
            return bad_request("兑换码过期时间无效").into_response();
        }
        if rows
            .iter()
            .any(|existing| existing.name == body.name && existing.id != id)
        {
            return bad_request("兑换码名称已存在").into_response();
        }
        rows[index].name = body.name;
        rows[index].quota = body.quota;
        rows[index].expired_time = body.expired_time;
    }
    let record = rows[index].clone();
    if let Err(message) = save_redemptions(&state, rows) {
        return super::common::text_error(StatusCode::INTERNAL_SERVER_ERROR, message);
    }
    ok(record).into_response()
}

pub async fn delete_redemption(State(state): State<AdminState>, Path(id): Path<i64>) -> Response {
    let mut rows = load_redemptions(&state).unwrap_or_default();
    let before = rows.len();
    rows.retain(|row| row.id != id);
    if before == rows.len() {
        return super::common::not_found("redemption not found").into_response();
    }
    if let Err(message) = save_redemptions(&state, rows) {
        return super::common::text_error(StatusCode::INTERNAL_SERVER_ERROR, message);
    }
    ok(serde_json::json!({})).into_response()
}

pub async fn delete_invalid_redemptions(State(state): State<AdminState>) -> Response {
    let mut rows = load_redemptions(&state).unwrap_or_default();
    let now = current_unix_timestamp();
    let before = rows.len();
    rows.retain(|row| {
        !(row.status != 1 || (row.status == 1 && row.expired_time != 0 && row.expired_time < now))
    });
    let deleted = (before - rows.len()) as u64;
    if let Err(message) = save_redemptions(&state, rows) {
        return super::common::text_error(StatusCode::INTERNAL_SERVER_ERROR, message);
    }
    ok(deleted).into_response()
}

fn load_redemptions(state: &AdminState) -> Result<Vec<RedemptionRecord>, String> {
    let Some(pools) = &state.db_pools else {
        return Ok(vec![RedemptionRecord {
            id: 1,
            user_id: 1000,
            key: "redeem-seed-1".to_string(),
            status: 1,
            name: "starter-pack".to_string(),
            quota: 100,
            created_time: 1710000000,
            redeemed_time: 0,
            used_user_id: 0,
            expired_time: 0,
        }]);
    };
    crate::db_support::load_rows(pools, crate::db_queries::ADMIN_REDEMPTIONS_LIST_QUERY)
}

fn save_redemptions(state: &AdminState, rows: Vec<RedemptionRecord>) -> Result<(), String> {
    let Some(pools) = &state.db_pools else {
        return Err("redemption requires persistent admin state".to_string());
    };
    crate::db_support::replace_rows(pools, crate::db_queries::ADMIN_REDEMPTIONS_LIST_QUERY, rows)
}

fn current_unix_timestamp() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or_default()
}
