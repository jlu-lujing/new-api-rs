use crate::AdminState;
use crate::admin_service::{AdminReadService, AdminWriteService};
use crate::audit::append_admin_audit_log;
use crate::repository::AdminTokenRecord;
use axum::{
    Json,
    extract::{Path, State},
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

#[derive(Debug, Clone, Serialize)]
pub(crate) struct TokenItem {
    id: i64,
    name: String,
    key: String,
    group: String,
    status: String,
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
}

pub async fn list_tokens(State(state): State<AdminState>) -> Response {
    let items = match or_internal(
        AdminReadService.list_token_views(&state).await,
        "token repository failure",
    ) {
        Ok(items) => items,
        Err(response) => return response,
    }
        .into_iter()
        .map(Into::into)
        .collect::<Vec<_>>();
    ok(TokenListData {
        total: items.len(),
        items,
        page: 0,
        page_size: 20,
    })
    .into_response()
}

pub async fn get_token(
    State(state): State<AdminState>,
    Path(id): Path<i64>,
) -> Response {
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

pub async fn get_token_key(
    State(state): State<AdminState>,
    Path(id): Path<i64>,
) -> Response {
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

pub async fn create_token(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<TokenMutation>,
) -> Response {
    let actor_name = actor_name(&headers);
    let token = AdminWriteService
        .create_token(&state, actor_name, body.name, body.group)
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
        .update_token(&state, actor_name, id, body.name, body.group)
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
            name: value.name,
            key: value.key,
            group: value.group,
            status: value.status,
        }
    }
}

impl From<AdminTokenRecord> for TokenItem {
    fn from(value: AdminTokenRecord) -> Self {
        Self {
            id: value.id,
            name: value.name,
            key: value.key,
            group: value.group,
            status: value.status,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::repository::{
        AdminTokenRecord, AdminTokenRepository,
        MemoryAdminChannelRepository, MemoryModelRepository, MemoryVendorRepository,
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
                        "group": "ops"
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
                        "group": "ops"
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

        let detail = app
            .oneshot(admin_request("GET", "/api/token/1", Body::empty()))
            .await
            .unwrap();
        let detail_body = to_bytes(detail.into_body(), usize::MAX).await.unwrap();
        let detail_payload: Value = serde_json::from_slice(&detail_body).unwrap();
        assert_eq!(detail_payload["data"]["name"], "default-token-v2");
        assert_eq!(detail_payload["data"]["key"], "sk-default");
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
        ) -> Result<AdminTokenRecord, String> {
            Err("boom".into())
        }

        async fn update_token(
            &self,
            _id: i64,
            _name: String,
            _group: String,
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
