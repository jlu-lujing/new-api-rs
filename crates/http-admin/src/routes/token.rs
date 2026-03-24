use crate::AdminState;
use crate::admin_service::{AdminReadService, AdminWriteService};
use crate::audit::append_admin_audit_log;
use crate::repository::AdminTokenRecord;
use axum::{
    Json,
    extract::{Path, Query, State},
    http::HeaderMap,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};

use super::common::{ApiEnvelope, actor_name, bad_request, created, ok, or_internal, or_not_found};

#[derive(Debug, Serialize)]
pub(crate) struct TokenListData {
    items: Vec<TokenItem>,
    page: usize,
    total: usize,
    page_size: usize,
}

#[derive(Debug, Deserialize)]
pub(crate) struct TokenListQuery {
    keyword: Option<String>,
    token: Option<String>,
    page: Option<usize>,
    page_size: Option<usize>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct TokenItem {
    id: i64,
    user_id: i64,
    name: String,
    key: String,
    group: String,
    status: String,
    created_time: i64,
    accessed_time: i64,
    expired_time: i64,
    remain_quota: i64,
    unlimited_quota: bool,
    model_limits_enabled: bool,
    model_limits: Vec<String>,
    used_quota: i64,
    cross_group_retry: bool,
    allowed_ips: Vec<String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct TokenKeyData {
    key: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct TokenMutation {
    id: Option<i64>,
    name: String,
    group: String,
    #[serde(default)]
    allowed_ips: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct TokenBatchDeleteRequest {
    ids: Vec<i64>,
}

pub async fn list_tokens(
    State(state): State<AdminState>,
    Query(query): Query<TokenListQuery>,
) -> Response {
    let page = query.page.unwrap_or(0);
    let page_size = query.page_size.unwrap_or(20).max(1);
    let mut items = match or_internal(
        AdminReadService.list_token_views(&state).await,
        "token repository failure",
    ) {
        Ok(items) => items,
        Err(response) => return response,
    }
    .into_iter()
    .filter(|item| {
        let keyword_matches = query
            .keyword
            .as_ref()
            .is_none_or(|keyword| item.name.contains(keyword) || item.group.contains(keyword));
        let token_matches = query
            .token
            .as_ref()
            .is_none_or(|token| item.key.contains(token));
        keyword_matches && token_matches
    })
    .map(Into::into)
    .collect::<Vec<_>>();
    let total = items.len();
    let start = page.saturating_mul(page_size);
    items = items.into_iter().skip(start).take(page_size).collect();
    ok(TokenListData {
        total,
        items,
        page,
        page_size,
    })
    .into_response()
}

pub async fn get_token(State(state): State<AdminState>, Path(id): Path<i64>) -> Response {
    let token = match or_internal(
        AdminReadService.get_token_view(&state, id).await,
        "token repository failure",
    ) {
        Ok(token) => token.map(TokenItem::from),
        Err(response) => return response,
    };
    let token = match or_not_found(token, "token not found") {
        Ok(token) => token,
        Err(response) => return response,
    };
    ok(token).into_response()
}

pub async fn get_token_key(State(state): State<AdminState>, Path(id): Path<i64>) -> Response {
    let key = match or_internal(
        AdminReadService.get_token_view(&state, id).await,
        "token repository failure",
    ) {
        Ok(token) => token,
        Err(response) => return response,
    };
    let key = match or_not_found(key, "token not found") {
        Ok(token) => token.key,
        Err(response) => return response,
    };
    ok(TokenKeyData { key }).into_response()
}

pub async fn token_usage(State(state): State<AdminState>, headers: HeaderMap) -> Response {
    let Some(auth_header) = headers
        .get("authorization")
        .and_then(|value| value.to_str().ok())
    else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({
                "success": false,
                "message": "No Authorization header"
            })),
        )
            .into_response();
    };
    let Some(token_value) = auth_header.strip_prefix("Bearer ") else {
        return (
            StatusCode::UNAUTHORIZED,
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
    let token = tokens.into_iter().find(|token| {
        token.key == token_value
            || token.key.strip_prefix("sk-") == Some(token_value)
            || format!("sk-{token_value}") == token.key
    });
    let Some(token) = token else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({
                "success": false,
                "message": "Invalid Bearer token"
            })),
        )
            .into_response();
    };
    if !token_allows_client_ip(&token.allowed_ips, &headers) {
        return (
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({
                "success": false,
                "message": "Token IP not allowed"
            })),
        )
            .into_response();
    }
    let expires_at = if token.expired_time == -1 {
        0
    } else {
        token.expired_time * 1000
    };
    Json(serde_json::json!({
        "object": "credit_summary",
        "total_granted": token.remain_quota,
        "total_used": 0,
        "total_available": token.remain_quota,
        "expires_at": expires_at
    }))
    .into_response()
}

pub async fn delete_token(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Response {
    let actor_name = actor_name(&headers);
    let token = AdminWriteService.delete_token(&state, actor_name, id).await;
    let token = match or_internal(token, "token repository failure") {
        Ok(token) => token,
        Err(response) => return response,
    };
    let _token = match or_not_found(token, "token not found") {
        Ok(token) => token,
        Err(response) => return response,
    };
    ok(serde_json::json!({})).into_response()
}

pub async fn delete_token_batch(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<TokenBatchDeleteRequest>,
) -> Response {
    let actor_name = actor_name(&headers);
    let count = AdminWriteService
        .delete_tokens(&state, actor_name, body.ids)
        .await;
    let count = match or_internal(count, "token repository failure") {
        Ok(count) => count,
        Err(response) => return response,
    };
    ok(count).into_response()
}

pub async fn create_token(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<TokenMutation>,
) -> Response {
    let actor_name = actor_name(&headers);
    let token = AdminWriteService
        .create_token(
            &state,
            actor_name,
            body.name,
            body.group,
            normalize_ip_list(body.allowed_ips),
        )
        .await;
    let token = match or_internal(token, "token repository failure") {
        Ok(token) => token,
        Err(response) => return response,
    };
    if state.db_pools.is_none() {
        append_admin_audit_log(
            &state,
            &headers,
            format!("token:create:{}", token.name),
            "success",
        )
        .await;
    }
    created("created", TokenItem::from(token)).into_response()
}

pub async fn update_token(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<TokenMutation>,
) -> Response {
    let Some(id) = body.id else {
        return bad_request("token id is required").into_response();
    };
    let actor_name = actor_name(&headers);
    let token = AdminWriteService
        .update_token(
            &state,
            actor_name,
            id,
            body.name,
            body.group,
            normalize_ip_list(body.allowed_ips),
        )
        .await;
    let token = match or_internal(token, "token repository failure") {
        Ok(token) => token,
        Err(response) => return response,
    };
    let token = match or_not_found(token, "token not found") {
        Ok(token) => token,
        Err(response) => return response,
    };
    if state.db_pools.is_none() {
        append_admin_audit_log(
            &state,
            &headers,
            format!("token:update:{}", token.name),
            "success",
        )
        .await;
    }
    (
        StatusCode::OK,
        Json(ApiEnvelope::with_message("updated", TokenItem::from(token))),
    )
        .into_response()
}

impl From<crate::admin_service::AdminTokenView> for TokenItem {
    fn from(value: crate::admin_service::AdminTokenView) -> Self {
        Self {
            id: value.id,
            user_id: value.user_id,
            name: value.name,
            key: value.key,
            group: value.group,
            status: value.status,
            created_time: value.created_time,
            accessed_time: value.accessed_time,
            expired_time: value.expired_time,
            remain_quota: value.remain_quota,
            unlimited_quota: value.unlimited_quota,
            model_limits_enabled: value.model_limits_enabled,
            model_limits: value.model_limits,
            used_quota: value.used_quota,
            cross_group_retry: value.cross_group_retry,
            allowed_ips: value.allowed_ips,
        }
    }
}

impl From<AdminTokenRecord> for TokenItem {
    fn from(value: AdminTokenRecord) -> Self {
        Self {
            id: value.id,
            user_id: value.user_id,
            name: value.name,
            key: value.key,
            group: value.group,
            status: value.status,
            created_time: value.created_time,
            accessed_time: value.accessed_time,
            expired_time: value.expired_time,
            remain_quota: value.remain_quota,
            unlimited_quota: value.unlimited_quota,
            model_limits_enabled: value.model_limits_enabled,
            model_limits: value.model_limits,
            used_quota: value.used_quota,
            cross_group_retry: value.cross_group_retry,
            allowed_ips: value.allowed_ips,
        }
    }
}

fn normalize_ip_list(values: Vec<String>) -> Vec<String> {
    let mut normalized = Vec::new();
    for value in values {
        let value = value.trim();
        if value.is_empty() {
            continue;
        }
        if !normalized.iter().any(|existing| existing == value) {
            normalized.push(value.to_string());
        }
    }
    normalized
}

fn request_client_ip(headers: &HeaderMap) -> Option<String> {
    for header_name in ["cf-connecting-ip", "x-real-ip", "x-forwarded-for"] {
        let Some(value) = headers
            .get(header_name)
            .and_then(|value| value.to_str().ok())
        else {
            continue;
        };
        let candidate = if header_name == "x-forwarded-for" {
            value.split(',').next().unwrap_or_default().trim()
        } else {
            value.trim()
        };
        if !candidate.is_empty() {
            return Some(candidate.to_string());
        }
    }
    None
}

fn token_allows_client_ip(allowed_ips: &[String], headers: &HeaderMap) -> bool {
    if allowed_ips.is_empty() {
        return true;
    }
    request_client_ip(headers)
        .is_some_and(|client_ip| allowed_ips.iter().any(|allowed| allowed == &client_ip))
}

#[cfg(test)]
mod tests {
    use crate::repository::{
        AdminTokenRecord, AdminTokenRepository, MemoryAdminChannelRepository,
        MemoryModelRepository, MemoryVendorRepository,
    };
    use crate::{AdminState, router_with_state};
    use async_trait::async_trait;
    use axum::{
        body::{Body, to_bytes},
        http::{Request, StatusCode},
    };
    use serde_json::Value;
    use std::sync::Arc;
    use tower::ServiceExt;

    fn admin_request(method: &str, path: &str, body: Body) -> Request<Body> {
        Request::builder()
            .method(method)
            .uri(path)
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(body)
            .unwrap()
    }

    #[tokio::test]
    async fn create_token_persists_and_returns_created_item() {
        let app = router_with_state(AdminState::new());
        let response = app
            .clone()
            .oneshot(admin_request(
                "POST",
                "/api/token",
                Body::from(
                    serde_json::json!({
                        "name": "ops token",
                        "group": "ops",
                        "allowed_ips": ["10.0.0.1", "10.0.0.1", "  "]
                    })
                    .to_string(),
                ),
            ))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::CREATED);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"]["name"], "ops token");
        assert_eq!(payload["data"]["group"], "ops");
        assert_eq!(payload["data"]["user_id"], 0);
        assert_eq!(payload["data"]["expired_time"], -1);
        assert_eq!(payload["data"]["model_limits_enabled"], false);
        assert_eq!(payload["data"]["cross_group_retry"], false);
        assert_eq!(
            payload["data"]["allowed_ips"],
            serde_json::json!(["10.0.0.1"])
        );

        let list = app
            .oneshot(admin_request("GET", "/api/token", Body::empty()))
            .await
            .unwrap();
        let list_body = to_bytes(list.into_body(), usize::MAX).await.unwrap();
        let list_payload: Value = serde_json::from_slice(&list_body).unwrap();
        assert_eq!(list_payload["data"]["total"], 3);
    }

    #[tokio::test]
    async fn update_token_persists_and_returns_updated_item() {
        let app = router_with_state(AdminState::new());
        let response = app
            .clone()
            .oneshot(admin_request(
                "PUT",
                "/api/token",
                Body::from(
                    serde_json::json!({
                        "id": 1,
                        "name": "default-token-v2",
                        "group": "ops",
                        "allowed_ips": ["192.168.1.10"]
                    })
                    .to_string(),
                ),
            ))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"]["name"], "default-token-v2");
        assert_eq!(payload["data"]["group"], "ops");
        assert_eq!(payload["data"]["remain_quota"], 5000);
        assert_eq!(payload["data"]["model_limits_enabled"], true);
        assert_eq!(payload["data"]["model_limits"][0], "gpt-4.1");
        assert_eq!(
            payload["data"]["allowed_ips"],
            serde_json::json!(["192.168.1.10"])
        );

        let detail = app
            .oneshot(admin_request("GET", "/api/token/1", Body::empty()))
            .await
            .unwrap();
        let detail_body = to_bytes(detail.into_body(), usize::MAX).await.unwrap();
        let detail_payload: Value = serde_json::from_slice(&detail_body).unwrap();
        assert_eq!(detail_payload["data"]["name"], "default-token-v2");
        assert_eq!(detail_payload["data"]["key"], "sk-default");
        assert_eq!(detail_payload["data"]["user_id"], 1000);
        assert_eq!(detail_payload["data"]["used_quota"], 42);
        assert_eq!(
            detail_payload["data"]["allowed_ips"],
            serde_json::json!(["192.168.1.10"])
        );
    }

    #[tokio::test]
    async fn missing_token_detail_and_key_return_404() {
        let app = router_with_state(AdminState::new());

        let detail = app
            .clone()
            .oneshot(admin_request("GET", "/api/token/999", Body::empty()))
            .await
            .unwrap();
        assert_eq!(detail.status(), StatusCode::NOT_FOUND);

        let key = app
            .oneshot(admin_request("POST", "/api/token/999/key", Body::empty()))
            .await
            .unwrap();
        assert_eq!(key.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn update_token_without_existing_id_returns_404() {
        let app = router_with_state(AdminState::new());
        let response = app
            .oneshot(admin_request(
                "PUT",
                "/api/token",
                Body::from(
                    serde_json::json!({
                        "id": 999,
                        "name": "ghost",
                        "group": "ops"
                    })
                    .to_string(),
                ),
            ))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    #[derive(Clone, Default)]
    struct FailingTokenRepo;

    #[async_trait]
    impl AdminTokenRepository for FailingTokenRepo {
        async fn list_tokens(&self) -> Result<Vec<AdminTokenRecord>, String> {
            Err("boom".into())
        }

        async fn find_token(&self, _id: i64) -> Result<Option<AdminTokenRecord>, String> {
            Err("boom".into())
        }

        async fn create_token(
            &self,
            _name: String,
            _group: String,
            _allowed_ips: Vec<String>,
        ) -> Result<AdminTokenRecord, String> {
            Err("boom".into())
        }

        async fn update_token(
            &self,
            _id: i64,
            _name: String,
            _group: String,
            _allowed_ips: Vec<String>,
        ) -> Result<Option<AdminTokenRecord>, String> {
            Err("boom".into())
        }
    }

    #[tokio::test]
    async fn token_routes_return_500_on_repository_failure() {
        let state = AdminState::with_repositories(
            Arc::new(FailingTokenRepo),
            Arc::new(MemoryAdminChannelRepository::seeded()),
            Arc::new(MemoryModelRepository::seeded()),
            Arc::new(MemoryVendorRepository::seeded()),
        );
        let app = router_with_state(state);

        let list = app
            .clone()
            .oneshot(admin_request("GET", "/api/token", Body::empty()))
            .await
            .unwrap();
        assert_eq!(list.status(), StatusCode::INTERNAL_SERVER_ERROR);

        let create = app
            .clone()
            .oneshot(admin_request(
                "POST",
                "/api/token",
                Body::from(serde_json::json!({"name": "x", "group": "y"}).to_string()),
            ))
            .await
            .unwrap();
        assert_eq!(create.status(), StatusCode::INTERNAL_SERVER_ERROR);

        let detail = app
            .clone()
            .oneshot(admin_request("GET", "/api/token/1", Body::empty()))
            .await
            .unwrap();
        assert_eq!(detail.status(), StatusCode::INTERNAL_SERVER_ERROR);

        let update = app
            .oneshot(admin_request(
                "PUT",
                "/api/token",
                Body::from(serde_json::json!({"id": 1, "name": "x", "group": "y"}).to_string()),
            ))
            .await
            .unwrap();
        assert_eq!(update.status(), StatusCode::INTERNAL_SERVER_ERROR);
    }
}
