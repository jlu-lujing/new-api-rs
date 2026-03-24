use axum::{
    Json,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use serde::Serialize;
use serde_json::json;

#[derive(Debug, Serialize)]
pub(crate) struct ApiEnvelope<T> {
    success: bool,
    message: &'static str,
    data: T,
}

impl<T> ApiEnvelope<T> {
    pub(crate) fn ok(data: T) -> Self {
        Self {
            success: true,
            message: "ok",
            data,
        }
    }

    pub(crate) fn with_message(message: &'static str, data: T) -> Self {
        Self {
            success: true,
            message,
            data,
        }
    }
}

pub(crate) fn ok<T: Serialize>(data: T) -> impl IntoResponse {
    (StatusCode::OK, Json(ApiEnvelope::ok(data)))
}

pub(crate) fn created<T: Serialize>(message: &'static str, data: T) -> impl IntoResponse {
    (
        StatusCode::CREATED,
        Json(ApiEnvelope::with_message(message, data)),
    )
}

pub(crate) fn bad_request(message: &'static str) -> impl IntoResponse {
    (
        StatusCode::BAD_REQUEST,
        Json(ApiEnvelope::with_message(message, json!(null))),
    )
}

pub(crate) fn not_found(message: &'static str) -> impl IntoResponse {
    (
        StatusCode::NOT_FOUND,
        Json(ApiEnvelope::with_message(message, json!(null))),
    )
}

pub(crate) fn internal_error(message: &'static str) -> impl IntoResponse {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(ApiEnvelope::with_message(message, json!(null))),
    )
}

pub(crate) fn text_error(status: StatusCode, message: impl Into<String>) -> Response {
    (
        status,
        Json(json!({
            "success": false,
            "message": message.into(),
            "data": null
        })),
    )
        .into_response()
}

pub(crate) fn actor_name(headers: &HeaderMap) -> String {
    headers
        .get("x-user-name")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("system")
        .to_string()
}

pub(crate) fn or_internal<T, E>(
    result: Result<T, E>,
    message: &'static str,
) -> Result<T, Response> {
    result.map_err(|_| internal_error(message).into_response())
}

pub(crate) fn or_not_found<T>(value: Option<T>, message: &'static str) -> Result<T, Response> {
    value.ok_or_else(|| not_found(message).into_response())
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct UserSettingData {
    pub(crate) theme: String,
    pub(crate) language: String,
    pub(crate) notifications: bool,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct SelfUserData {
    pub(crate) id: i64,
    pub(crate) username: String,
    pub(crate) display_name: String,
    pub(crate) role: i32,
    pub(crate) status: i32,
    pub(crate) email: String,
    pub(crate) github_id: String,
    pub(crate) discord_id: String,
    pub(crate) oidc_id: String,
    pub(crate) wechat_id: String,
    pub(crate) telegram_id: String,
    pub(crate) group: String,
    pub(crate) quota: i64,
    pub(crate) used_quota: i64,
    pub(crate) request_count: i64,
    pub(crate) aff_code: String,
    pub(crate) aff_count: i64,
    pub(crate) aff_quota: i64,
    pub(crate) aff_history_quota: i64,
    pub(crate) inviter_id: i64,
    pub(crate) stripe_customer: String,
    pub(crate) linux_do_id: String,
    pub(crate) permissions: Vec<String>,
    pub(crate) sidebar_modules: Vec<String>,
    pub(crate) setting: UserSettingData,
}
