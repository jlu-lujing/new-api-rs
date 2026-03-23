use crate::AdminState;
use axum::{
    Json,
    extract::{Query, State},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::common::{bad_request, ok};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct VerificationRecord {
    kind: String,
    key: String,
    token: String,
    created_at: i64,
}

#[derive(Debug, Deserialize)]
pub(crate) struct EmailQuery {
    email: Option<String>,
    turnstile: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct PasswordResetRequest {
    email: String,
    token: String,
}

pub async fn user_agreement(State(state): State<AdminState>) -> Response {
    let options = crate::admin_service::AdminReadService
        .options_map(&state)
        .await
        .unwrap_or_default();
    ok(options.get("UserAgreement").cloned().unwrap_or_default()).into_response()
}

pub async fn privacy_policy(State(state): State<AdminState>) -> Response {
    let options = crate::admin_service::AdminReadService
        .options_map(&state)
        .await
        .unwrap_or_default();
    ok(options.get("PrivacyPolicy").cloned().unwrap_or_default()).into_response()
}

pub async fn home_page_content(State(state): State<AdminState>) -> Response {
    let options = crate::admin_service::AdminReadService
        .options_map(&state)
        .await
        .unwrap_or_default();
    ok(options.get("HomePageContent").cloned().unwrap_or_default()).into_response()
}

pub async fn pricing(State(state): State<AdminState>) -> Response {
    let options = crate::admin_service::AdminReadService
        .options_map(&state)
        .await
        .unwrap_or_default();
    let vendors = state
        .vendor_repo
        .list_vendors(10_000, 0)
        .await
        .unwrap_or_default();
    ok(json!({
        "data": {
            "top_up_link": options.get("TopUpLink").cloned().unwrap_or_default(),
            "quota_per_unit": 500000,
            "price": 1.0
        },
        "vendors": vendors,
        "group_ratio": {
            "default": 1.0,
            "fallback": 1.0
        },
        "usable_group": {
            "default": "default",
            "fallback": "fallback"
        },
        "supported_endpoint": {
            "chat": ["/v1/chat/completions"]
        },
        "auto_groups": [],
        "_": "local-pricing"
    }))
    .into_response()
}

pub async fn ratio_config(State(state): State<AdminState>) -> Response {
    let options = crate::admin_service::AdminReadService
        .options_map(&state)
        .await
        .unwrap_or_default();
    let expose_enabled = options
        .get("ExposeRatioConfig")
        .and_then(|value| value.parse::<bool>().ok())
        .unwrap_or(true);
    if !expose_enabled {
        return (
            axum::http::StatusCode::FORBIDDEN,
            Json(json!({
                "success": false,
                "message": "倍率配置接口未启用"
            })),
        )
            .into_response();
    }
    ok(json!({
        "model_ratio": parse_ratio_map(options.get("ModelRatio")),
        "completion_ratio": parse_ratio_map(options.get("CompletionRatio")),
        "cache_ratio": parse_ratio_map(options.get("CacheRatio")),
        "model_price": parse_ratio_map(options.get("ModelPrice")),
        "group_ratio": parse_ratio_map(options.get("GroupRatio")),
    }))
    .into_response()
}

pub async fn send_email_verification(
    State(state): State<AdminState>,
    Query(query): Query<EmailQuery>,
) -> Response {
    let _ = query.turnstile;
    let Some(email) = query.email else {
        return bad_request("无效的参数").into_response();
    };
    if !email.contains('@') {
        return bad_request("无效的邮箱地址").into_response();
    }
    let token = format!("verify-{}", current_unix_timestamp());
    if let Err(response) = save_verification(&state, "email_verification", email, token) {
        return response;
    }
    ok(json!({})).into_response()
}

pub async fn send_password_reset_email(
    State(state): State<AdminState>,
    Query(query): Query<EmailQuery>,
) -> Response {
    let _ = query.turnstile;
    let Some(email) = query.email else {
        return bad_request("无效的参数").into_response();
    };
    if !email.contains('@') {
        return bad_request("无效的参数").into_response();
    }
    let token = format!("reset-{}", current_unix_timestamp());
    if let Err(response) = save_verification(&state, "password_reset", email, token) {
        return response;
    }
    ok(json!({})).into_response()
}

pub async fn reset_user_password(
    State(state): State<AdminState>,
    Json(body): Json<PasswordResetRequest>,
) -> Response {
    if body.email.trim().is_empty() || body.token.trim().is_empty() {
        return bad_request("无效的参数").into_response();
    }
    let rows = load_verifications(&state).unwrap_or_default();
    let valid = rows.iter().any(|row| {
        row.kind == "password_reset" && row.key == body.email && row.token == body.token
    });
    if !valid {
        return (
            axum::http::StatusCode::OK,
            Json(json!({"success": false, "message": "重置链接非法或已过期"})),
        )
            .into_response();
    }
    (
        axum::http::StatusCode::OK,
        Json(json!({
            "success": true,
            "message": "",
            "data": "new-password-1234"
        })),
    )
        .into_response()
}

fn load_verifications(state: &AdminState) -> Result<Vec<VerificationRecord>, String> {
    let Some(pools) = &state.db_pools else {
        return Ok(vec![]);
    };
    crate::db_support::load_rows(pools, crate::db_queries::ADMIN_VERIFICATIONS_LIST_QUERY)
}

fn save_verification(
    state: &AdminState,
    kind: &str,
    key: String,
    token: String,
) -> Result<(), Response> {
    let Some(pools) = &state.db_pools else {
        return Ok(());
    };
    let mut rows = load_verifications(state).unwrap_or_default();
    rows.push(VerificationRecord {
        kind: kind.to_string(),
        key,
        token,
        created_at: current_unix_timestamp(),
    });
    crate::db_support::replace_rows(
        pools,
        crate::db_queries::ADMIN_VERIFICATIONS_LIST_QUERY,
        rows,
    )
    .map_err(|_| super::common::internal_error("verification repository failure").into_response())
}

fn current_unix_timestamp() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or_default()
}

fn parse_ratio_map(value: Option<&String>) -> serde_json::Value {
    value
        .and_then(|item| serde_json::from_str::<serde_json::Value>(item).ok())
        .filter(|item| item.is_object())
        .unwrap_or_else(|| json!({}))
}
