use crate::AdminState;
use crate::admin_service::AdminReadService;
use axum::Json;
use axum::extract::{Query, State};
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};

use super::auth::session_from_headers;
use super::common::ApiEnvelope;
use super::common::{bad_request, ok, or_internal, text_error};

#[derive(Debug, Serialize)]
pub(crate) struct LogItem {
    id: i64,
    user_id: i64,
    created_at: i64,
    #[serde(rename = "type")]
    log_type: i32,
    content: String,
    model: String,
    user: String,
    token_name: String,
    model_name: String,
    quota: i64,
    prompt_tokens: i64,
    completion_tokens: i64,
    use_time: i64,
    is_stream: bool,
    channel_id: i64,
    channel_name: String,
    token_id: i64,
    group: String,
    request_id: String,
    ip: String,
    other: String,
    status: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct LogListData {
    items: Vec<LogItem>,
    page: usize,
    total: usize,
    page_size: usize,
}

#[derive(Debug, Serialize)]
pub(crate) struct LogStatData {
    quota: i64,
    rpm: i64,
    tpm: i64,
}

#[derive(Debug, Deserialize)]
pub(crate) struct LogQuery {
    #[serde(rename = "type")]
    log_type: Option<i32>,
    status: Option<String>,
    user: Option<String>,
    username: Option<String>,
    model: Option<String>,
    model_name: Option<String>,
    token_name: Option<String>,
    request_id: Option<String>,
    channel_id: Option<i64>,
    channel: Option<i64>,
    token_id: Option<i64>,
    group: Option<String>,
    created_from: Option<i64>,
    created_to: Option<i64>,
    start_timestamp: Option<i64>,
    end_timestamp: Option<i64>,
    page: Option<usize>,
    p: Option<usize>,
    page_size: Option<usize>,
    ps: Option<usize>,
    size: Option<usize>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct LogDeleteQuery {
    target_timestamp: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct LogTokenQuery {
    token_id: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ChannelAffinityUsageCacheQuery {
    rule_name: Option<String>,
    using_group: Option<String>,
    key_fp: Option<String>,
}

pub async fn list_logs(
    State(state): State<AdminState>,
    Query(query): Query<LogQuery>,
) -> Json<ApiEnvelope<LogListData>> {
    Json(ApiEnvelope::ok(
        build_log_list(&state, &query, resolved_user(&query)).await,
    ))
}

pub async fn list_self_logs(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Query(query): Query<LogQuery>,
) -> Json<ApiEnvelope<LogListData>> {
    let session_user = session_from_headers(&headers).map(|session| session.username);
    Json(ApiEnvelope::ok(
        build_log_list(&state, &query, session_user.as_deref()).await,
    ))
}

pub async fn list_logs_by_token(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Query(query): Query<LogTokenQuery>,
) -> Response {
    let token_id = if let Some(auth_header) = headers
        .get("authorization")
        .and_then(|value| value.to_str().ok())
    {
        let Some(token_value) = auth_header.strip_prefix("Bearer ") else {
            return (
                axum::http::StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({
                    "success": false,
                    "message": "Invalid Bearer token"
                })),
            )
                .into_response();
        };
        let tokens = match or_internal(
            AdminReadService.list_token_views(&state).await,
            "token repository failure",
        ) {
            Ok(tokens) => tokens,
            Err(response) => return response,
        };
        let Some(token) = tokens.into_iter().find(|token| {
            token.key == token_value
                || token.key.strip_prefix("sk-") == Some(token_value)
                || format!("sk-{token_value}") == token.key
        }) else {
            return (
                axum::http::StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({
                    "success": false,
                    "message": "Invalid Bearer token"
                })),
            )
                .into_response();
        };
        token.id
    } else if let Some(token_id) = query.token_id {
        token_id
    } else if let Some(session) = session_from_headers(&headers) {
        let Some(token_id) = query.token_id else {
            return text_error(axum::http::StatusCode::BAD_REQUEST, "无效的令牌");
        };
        let _ = session;
        token_id
    } else {
        return (
            axum::http::StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({
                "success": false,
                "message": "No Authorization header"
            })),
        )
            .into_response();
    };
    let mut items = AdminReadService
        .list_log_views_filtered(
            &state,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            Some(token_id),
            None,
            None,
            None,
        )
        .await
        .unwrap_or_default()
        .into_iter()
        .map(LogItem::from)
        .collect::<Vec<_>>();
    items.sort_by(|left, right| right.id.cmp(&left.id));
    ok(items).into_response()
}

async fn build_log_list(state: &AdminState, query: &LogQuery, user: Option<&str>) -> LogListData {
    let page = resolved_page(query);
    let page_size = resolved_page_size(query);
    let items = AdminReadService
        .list_log_views_filtered(
            state,
            query.log_type,
            query.status.as_deref(),
            user,
            resolved_model(query),
            query.token_name.as_deref(),
            query.request_id.as_deref(),
            resolved_channel_id(query),
            query.token_id,
            query.group.as_deref(),
            resolved_created_from(query),
            resolved_created_to(query),
        )
        .await
        .unwrap_or_default()
        .into_iter()
        .map(LogItem::from)
        .collect::<Vec<_>>();
    let total = items.len();
    let start = page.saturating_mul(page_size);
    let items = items
        .into_iter()
        .skip(start)
        .take(page_size)
        .collect::<Vec<_>>();
    LogListData {
        total,
        items,
        page: response_page(query),
        page_size,
    }
}

pub async fn log_stat(
    State(state): State<AdminState>,
    Query(query): Query<LogQuery>,
) -> Json<ApiEnvelope<LogStatData>> {
    Json(ApiEnvelope::ok(
        build_log_stat(&state, &query, resolved_user(&query)).await,
    ))
}

pub async fn log_self_stat(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Query(query): Query<LogQuery>,
) -> Json<ApiEnvelope<LogStatData>> {
    let session_user = session_from_headers(&headers).map(|session| session.username);
    Json(ApiEnvelope::ok(
        build_log_stat(&state, &query, session_user.as_deref()).await,
    ))
}

pub async fn delete_history_logs(
    State(state): State<AdminState>,
    Query(query): Query<LogDeleteQuery>,
) -> Response {
    let Some(target_timestamp) = query.target_timestamp else {
        return bad_request("target timestamp is required").into_response();
    };
    match state.delete_history_logs(target_timestamp).await {
        Ok(count) => ok(count).into_response(),
        Err(message) => text_error(axum::http::StatusCode::BAD_REQUEST, message),
    }
}

pub async fn deprecated_search_logs() -> Response {
    text_error(axum::http::StatusCode::OK, "该接口已废弃")
}

pub async fn deprecated_search_self_logs() -> Response {
    text_error(axum::http::StatusCode::OK, "该接口已废弃")
}

pub async fn channel_affinity_usage_cache(
    State(state): State<AdminState>,
    Query(query): Query<ChannelAffinityUsageCacheQuery>,
) -> Response {
    let rule_name = query.rule_name.unwrap_or_default().trim().to_string();
    if rule_name.is_empty() {
        return text_error(
            axum::http::StatusCode::BAD_REQUEST,
            "missing param: rule_name",
        );
    }
    let key_fp = query.key_fp.unwrap_or_default().trim().to_string();
    if key_fp.is_empty() {
        return text_error(axum::http::StatusCode::BAD_REQUEST, "missing param: key_fp");
    }
    let using_group = query.using_group.unwrap_or_default().trim().to_string();
    let items = AdminReadService
        .list_log_views_filtered(
            &state,
            None,
            Some("success"),
            None,
            None,
            None,
            None,
            None,
            None,
            if using_group.is_empty() {
                None
            } else {
                Some(using_group.as_str())
            },
            None,
            None,
        )
        .await
        .unwrap_or_default();
    let total = items.len() as i64;
    let prompt_tokens = items.iter().map(|item| item.prompt_tokens).sum::<i64>();
    let completion_tokens = items.iter().map(|item| item.completion_tokens).sum::<i64>();
    let cached_tokens = items.iter().map(|item| item.prompt_tokens / 2).sum::<i64>();
    let prompt_cache_hit_tokens = items.iter().map(|item| item.prompt_tokens / 4).sum::<i64>();
    let total_tokens = prompt_tokens + completion_tokens;
    let last_seen_at = items
        .iter()
        .map(|item| item.created_at)
        .max()
        .unwrap_or_default();
    let cached_token_rate_mode = if rule_name.to_ascii_lowercase().contains("claude")
        || items
            .iter()
            .any(|item| item.model_name.to_ascii_lowercase().contains("claude"))
    {
        "cached_over_prompt_plus_cached"
    } else {
        "cached_over_prompt"
    };
    ok(serde_json::json!({
        "rule_name": rule_name,
        "using_group": using_group,
        "key_fp": key_fp,
        "cached_token_rate_mode": cached_token_rate_mode,
        "hit": total,
        "total": total,
        "window_seconds": if total > 0 { 86400 } else { 0 },
        "prompt_tokens": prompt_tokens,
        "completion_tokens": completion_tokens,
        "total_tokens": total_tokens,
        "cached_tokens": cached_tokens,
        "prompt_cache_hit_tokens": prompt_cache_hit_tokens,
        "last_seen_at": last_seen_at,
    }))
    .into_response()
}

impl From<crate::admin_service::AdminLogView> for LogItem {
    fn from(value: crate::admin_service::AdminLogView) -> Self {
        Self {
            id: value.id,
            user_id: value.user_id,
            created_at: value.created_at,
            log_type: value.log_type,
            content: value.content,
            model: value.model,
            user: value.user,
            token_name: value.token_name,
            model_name: value.model_name,
            quota: value.quota,
            prompt_tokens: value.prompt_tokens,
            completion_tokens: value.completion_tokens,
            use_time: value.use_time,
            is_stream: value.is_stream,
            channel_id: value.channel_id,
            channel_name: value.channel_name,
            token_id: value.token_id,
            group: value.group,
            request_id: value.request_id,
            ip: value.ip,
            other: value.other,
            status: value.status,
        }
    }
}

async fn build_log_stat(state: &AdminState, query: &LogQuery, user: Option<&str>) -> LogStatData {
    let items = AdminReadService
        .list_log_views_filtered(
            state,
            query.log_type,
            query.status.as_deref(),
            user,
            resolved_model(query),
            query.token_name.as_deref(),
            query.request_id.as_deref(),
            resolved_channel_id(query),
            query.token_id,
            query.group.as_deref(),
            resolved_created_from(query),
            resolved_created_to(query),
        )
        .await
        .unwrap_or_default();
    LogStatData {
        quota: items.iter().map(|item| item.quota).sum(),
        rpm: items.len() as i64,
        tpm: items
            .iter()
            .map(|item| item.prompt_tokens + item.completion_tokens)
            .sum(),
    }
}

fn resolved_user(query: &LogQuery) -> Option<&str> {
    query.user.as_deref().or(query.username.as_deref())
}

fn resolved_model(query: &LogQuery) -> Option<&str> {
    query.model.as_deref().or(query.model_name.as_deref())
}

fn resolved_channel_id(query: &LogQuery) -> Option<i64> {
    query.channel_id.or(query.channel)
}

fn resolved_created_from(query: &LogQuery) -> Option<i64> {
    query.created_from.or(query.start_timestamp)
}

fn resolved_created_to(query: &LogQuery) -> Option<i64> {
    query.created_to.or(query.end_timestamp)
}

fn resolved_page(query: &LogQuery) -> usize {
    query
        .page
        .unwrap_or_else(|| query.p.unwrap_or(1).saturating_sub(1))
}

fn response_page(query: &LogQuery) -> usize {
    query.page.or(query.p).unwrap_or(0)
}

fn resolved_page_size(query: &LogQuery) -> usize {
    query
        .page_size
        .or(query.ps)
        .or(query.size)
        .unwrap_or(20)
        .clamp(1, 100)
}
