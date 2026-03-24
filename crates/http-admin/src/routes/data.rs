use crate::AdminState;
use crate::admin_service::AdminReadService;
use axum::Json;
use axum::extract::{Query, State};
use axum::http::HeaderMap;
use axum::response::IntoResponse;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use super::auth::session_from_headers;
use super::common::{ApiEnvelope, text_error};

#[derive(Debug, Deserialize)]
pub(crate) struct QuotaDataQuery {
    start_timestamp: Option<i64>,
    end_timestamp: Option<i64>,
    username: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct QuotaDataItem {
    id: i64,
    user_id: i64,
    username: String,
    model_name: String,
    created_at: i64,
    token_used: i64,
    count: i64,
    quota: i64,
}

pub async fn all_quota_dates(
    State(state): State<AdminState>,
    Query(query): Query<QuotaDataQuery>,
) -> Json<ApiEnvelope<Vec<QuotaDataItem>>> {
    Json(ApiEnvelope::ok(
        build_quota_data(
            &state,
            query.start_timestamp.unwrap_or_default(),
            query.end_timestamp.unwrap_or(i64::MAX),
            query.username.as_deref(),
        )
        .await,
    ))
}

pub async fn self_quota_dates(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Query(query): Query<QuotaDataQuery>,
) -> axum::response::Response {
    let Some(session) = session_from_headers(&headers) else {
        return text_error(
            axum::http::StatusCode::UNAUTHORIZED,
            "user session required",
        );
    };
    let start = query.start_timestamp.unwrap_or_default();
    let end = query.end_timestamp.unwrap_or(i64::MAX);
    if end - start > 2_592_000 {
        return text_error(
            axum::http::StatusCode::BAD_REQUEST,
            "时间跨度不能超过 1 个月",
        );
    }
    Json(ApiEnvelope::ok(
        build_quota_data(&state, start, end, Some(session.username.as_str())).await,
    ))
    .into_response()
}

async fn build_quota_data(
    state: &AdminState,
    start_timestamp: i64,
    end_timestamp: i64,
    username: Option<&str>,
) -> Vec<QuotaDataItem> {
    let items = AdminReadService
        .list_log_views_filtered(
            state,
            None,
            None,
            username,
            None,
            None,
            None,
            None,
            None,
            None,
            Some(start_timestamp),
            Some(end_timestamp),
        )
        .await
        .unwrap_or_default();
    let mut grouped = BTreeMap::<(i64, i64, String, String), QuotaDataItem>::new();
    for item in items {
        let bucket = item.created_at - (item.created_at % 3600);
        let key = (
            item.user_id,
            bucket,
            item.user.clone(),
            item.model_name.clone(),
        );
        let entry = grouped.entry(key).or_insert_with(|| QuotaDataItem {
            id: 0,
            user_id: item.user_id,
            username: item.user.clone(),
            model_name: item.model_name.clone(),
            created_at: bucket,
            token_used: 0,
            count: 0,
            quota: 0,
        });
        entry.count += 1;
        entry.quota += item.quota;
        entry.token_used += item.prompt_tokens + item.completion_tokens;
    }
    grouped
        .into_values()
        .enumerate()
        .map(|(index, mut item)| {
            item.id = index as i64 + 1;
            item
        })
        .collect()
}
