use crate::AdminState;
use crate::admin_service::{AdminReadService, AdminTokenView};
use axum::{
    Json,
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use serde::Deserialize;

use super::auth::session_from_headers;

#[derive(Debug, Deserialize)]
pub(crate) struct UsageQuery {
    start_date: Option<String>,
    end_date: Option<String>,
}

pub async fn subscription(State(state): State<AdminState>, headers: HeaderMap) -> Response {
    let subject = match resolve_billing_subject(&state, &headers).await {
        Ok(subject) => subject,
        Err(response) => return response,
    };
    let options = AdminReadService
        .options_map(&state)
        .await
        .unwrap_or_default();
    let amount = quota_amount_for_display(
        subject.total_quota(),
        &options,
        subject.is_unlimited_token(),
    );
    (
        StatusCode::OK,
        Json(serde_json::json!({
            "object": "billing_subscription",
            "has_payment_method": true,
            "soft_limit_usd": amount,
            "hard_limit_usd": amount,
            "system_hard_limit_usd": amount,
            "access_until": subject.access_until(),
        })),
    )
        .into_response()
}

pub async fn usage(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Query(query): Query<UsageQuery>,
) -> Response {
    let _ = (&query.start_date, &query.end_date);
    let subject = match resolve_billing_subject(&state, &headers).await {
        Ok(subject) => subject,
        Err(response) => return response,
    };
    let options = AdminReadService
        .options_map(&state)
        .await
        .unwrap_or_default();
    let amount = quota_amount_for_display(subject.used_quota(), &options, false);
    (
        StatusCode::OK,
        Json(serde_json::json!({
            "object": "list",
            "total_usage": amount * 100.0
        })),
    )
        .into_response()
}

enum BillingSubject {
    Token(AdminTokenView),
    User(crate::admin_service::AdminUserProfileView),
}

impl BillingSubject {
    fn total_quota(&self) -> i64 {
        match self {
            Self::Token(token) => token.remain_quota + token.used_quota,
            Self::User(user) => user.quota + user.used_quota,
        }
    }

    fn used_quota(&self) -> i64 {
        match self {
            Self::Token(token) => token.used_quota,
            Self::User(user) => user.used_quota,
        }
    }

    fn access_until(&self) -> i64 {
        match self {
            Self::Token(token) if token.expired_time > 0 => token.expired_time,
            _ => 0,
        }
    }

    fn is_unlimited_token(&self) -> bool {
        matches!(self, Self::Token(token) if token.unlimited_quota)
    }
}

async fn resolve_billing_subject(
    state: &AdminState,
    headers: &HeaderMap,
) -> Result<BillingSubject, Response> {
    if let Some(auth_header) = headers
        .get("authorization")
        .and_then(|value| value.to_str().ok())
    {
        let Some(token_value) = auth_header.strip_prefix("Bearer ") else {
            return Err(invalid_bearer_token());
        };
        let tokens = AdminReadService
            .list_token_views(state)
            .await
            .map_err(|_| internal_error())?;
        let Some(token) = tokens.into_iter().find(|token| {
            token.key == token_value
                || token.key.strip_prefix("sk-") == Some(token_value)
                || format!("sk-{token_value}") == token.key
        }) else {
            return Err(invalid_bearer_token());
        };
        return Ok(BillingSubject::Token(token));
    }

    let Some(session) = session_from_headers(headers) else {
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({
                "success": false,
                "message": "user or token auth required"
            })),
        )
            .into_response());
    };
    let profile = AdminReadService
        .user_profile_view(state, session)
        .await
        .map_err(|_| internal_error())?;
    Ok(BillingSubject::User(profile))
}

fn quota_amount_for_display(
    quota: i64,
    options: &std::collections::BTreeMap<String, String>,
    unlimited: bool,
) -> f64 {
    if unlimited {
        return 100_000_000.0;
    }
    let quota_per_unit = options
        .get("QuotaPerUnit")
        .and_then(|value| value.parse::<f64>().ok())
        .filter(|value| *value > 0.0)
        .unwrap_or(500_000.0);
    let quota_display_type = options
        .get("QuotaDisplayType")
        .map(|value| value.to_ascii_uppercase())
        .unwrap_or_else(|| "USD".to_string());
    let usd_exchange_rate = options
        .get("USDExchangeRate")
        .and_then(|value| value.parse::<f64>().ok())
        .filter(|value| *value > 0.0)
        .unwrap_or(7.2);
    let amount = quota as f64;
    match quota_display_type.as_str() {
        "CNY" => amount / quota_per_unit * usd_exchange_rate,
        "TOKENS" => amount,
        _ => amount / quota_per_unit,
    }
}

fn invalid_bearer_token() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        Json(serde_json::json!({
            "error": {
                "message": "Invalid Bearer token",
                "type": "invalid_request_error"
            }
        })),
    )
        .into_response()
}

fn internal_error() -> Response {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(serde_json::json!({
            "error": {
                "message": "dashboard billing repository failure",
                "type": "upstream_error"
            }
        })),
    )
        .into_response()
}
