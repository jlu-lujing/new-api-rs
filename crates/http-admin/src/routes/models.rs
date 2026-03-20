use crate::AdminState;
use crate::admin_service::{AdminReadService, AdminWriteService};
use crate::audit::append_admin_audit_log;
use axum::{
    Json,
    extract::{Path, State},
    http::HeaderMap,
    response::{IntoResponse, Response},
};
use domain_model::ModelMeta;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use super::common::{ApiEnvelope, actor_name, bad_request, created, ok, or_internal, or_not_found};

#[derive(Debug, Clone, Serialize)]
pub(crate) struct ModelItem {
    id: i64,
    name: String,
    vendor: String,
    status: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct ModelListData {
    items: Vec<ModelItem>,
    vendor_counts: BTreeMap<String, usize>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ModelMutation {
    id: Option<i64>,
    name: String,
    vendor_id: Option<i64>,
    enabled: bool,
}

pub async fn list_models(State(state): State<AdminState>) -> Response {
    let (items, vendor_counts) = match or_internal(
        AdminReadService.list_model_views(&state).await,
        "model repository failure",
    ) {
        Ok(result) => result,
        Err(response) => return response,
    };
    ok(ModelListData {
        items: items.into_iter().map(ModelItem::from).collect(),
        vendor_counts,
    })
    .into_response()
}

pub async fn get_model(
    State(state): State<AdminState>,
    Path(model_id): Path<i64>,
) -> Response {
    let model = match or_internal(
        AdminReadService.get_model_view(&state, model_id).await,
        "model repository failure",
    ) {
        Ok(model) => model,
        Err(response) => return response,
    };
    let model = match or_not_found(model, "model not found") {
        Ok(model) => model,
        Err(response) => return response,
    };
    ok(ModelItem::from(model)).into_response()
}

pub async fn create_model(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<ModelMutation>,
) -> Response {
    let actor_name = actor_name(&headers);
    let model = AdminWriteService
        .create_model(
            &state,
            actor_name,
            body.name,
            body.vendor_id,
            body.enabled,
        )
        .await;
    let model = match or_internal(model, "model repository failure") {
        Ok(model) => model,
        Err(response) => return response,
    };
    if state.db_pools.is_none() {
        append_admin_audit_log(
            &state,
            &headers,
            format!("model:create:{}", model.name),
            "success",
        )
        .await;
    }
    created("created", model_item_from(&state, model).await).into_response()
}

pub async fn update_model(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<ModelMutation>,
) -> Response {
    let Some(id) = body.id else {
        return bad_request("model id is required").into_response();
    };
    let actor_name = actor_name(&headers);
    let model = AdminWriteService
        .update_model(
            &state,
            actor_name,
            id,
            body.name,
            body.vendor_id,
            body.enabled,
        )
        .await;
    let model = match or_internal(model, "model repository failure") {
        Ok(model) => model,
        Err(response) => return response,
    };
    let model = match or_not_found(model, "model not found") {
        Ok(model) => model,
        Err(response) => return response,
    };
    if state.db_pools.is_none() {
        append_admin_audit_log(
            &state,
            &headers,
            format!("model:update:{}", model.name),
            "success",
        )
        .await;
    }
    (
        axum::http::StatusCode::OK,
        Json(ApiEnvelope::with_message("updated", model_item_from(&state, model).await)),
    )
        .into_response()
}

async fn model_item_from(state: &AdminState, model: ModelMeta) -> ModelItem {
    match AdminReadService.model_view(state, model).await {
        Ok(view) => ModelItem::from(view),
        Err(_) => ModelItem {
            id: 0,
            name: "unknown".into(),
            vendor: "unknown".into(),
            status: "disabled".into(),
        },
    }
}

impl From<crate::admin_service::AdminModelView> for ModelItem {
    fn from(value: crate::admin_service::AdminModelView) -> Self {
        Self {
            id: value.id,
            name: value.name,
            vendor: value.vendor,
            status: value.status,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::repository::{
        MemoryAdminChannelRepository, MemoryAdminTokenRepository, MemoryVendorRepository,
    };
    use crate::{AdminState, router_with_state};
    use async_trait::async_trait;
    use axum::{
        body::{Body, to_bytes},
        http::{Request, StatusCode},
    };
    use domain_model::{ModelMeta, ModelRepository, VendorMeta, VendorRepository};
    use serde_json::Value;
    use std::sync::Arc;
    use tower::ServiceExt;

    #[tokio::test]
    async fn list_models_returns_repository_items_with_vendor_counts() {
        let app = router_with_state(AdminState::new());
        let request = Request::builder()
            .method("GET")
            .uri("/api/models")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"]["items"][0]["name"], "gpt-4.1");
        assert_eq!(payload["data"]["vendor_counts"]["openai"], 1);
        assert_eq!(payload["data"]["vendor_counts"]["anthropic"], 1);
        assert_eq!(payload["data"]["vendor_counts"]["google"], 1);
    }

    #[tokio::test]
    async fn get_model_returns_detail_item() {
        let app = router_with_state(AdminState::new());
        let request = Request::builder()
            .method("GET")
            .uri("/api/models/1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"]["name"], "gpt-4.1");
        assert_eq!(payload["data"]["vendor"], "openai");
    }

    #[tokio::test]
    async fn create_and_update_model_routes_persist_changes() {
        let app = router_with_state(AdminState::new());
        let create_request = Request::builder()
            .method("POST")
            .uri("/api/models")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "name": "gpt-4o",
                    "vendor_id": 1,
                    "enabled": true
                })
                .to_string(),
            ))
            .unwrap();
        let create_response = app.clone().oneshot(create_request).await.unwrap();
        assert_eq!(create_response.status(), StatusCode::CREATED);

        let update_request = Request::builder()
            .method("PUT")
            .uri("/api/models")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "id": 4,
                    "name": "gpt-4o-mini",
                    "vendor_id": 1,
                    "enabled": false
                })
                .to_string(),
            ))
            .unwrap();
        let update_response = app.clone().oneshot(update_request).await.unwrap();
        assert_eq!(update_response.status(), StatusCode::OK);

        let detail_request = Request::builder()
            .method("GET")
            .uri("/api/models/4")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let detail_response = app.oneshot(detail_request).await.unwrap();
        assert_eq!(detail_response.status(), StatusCode::OK);
        let body = to_bytes(detail_response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"]["name"], "gpt-4o-mini");
        assert_eq!(payload["data"]["status"], "disabled");
    }

    #[derive(Clone, Default)]
    struct FailingModelRepo;

    #[async_trait]
    impl ModelRepository for FailingModelRepo {
        async fn list_models(&self, _limit: usize, _offset: usize) -> Result<Vec<ModelMeta>, String> {
            Err("boom".into())
        }

        async fn find_model(&self, _model_id: i64) -> Result<Option<ModelMeta>, String> {
            Err("boom".into())
        }

        async fn find_model_by_name(&self, _name: &str) -> Result<Option<ModelMeta>, String> {
            Err("boom".into())
        }

        async fn save_model(&self, _model: &ModelMeta) -> Result<(), String> {
            Err("boom".into())
        }
    }

    #[tokio::test]
    async fn list_models_returns_500_on_repository_failure() {
        let state = AdminState::with_repositories(
            Arc::new(MemoryAdminTokenRepository::seeded()),
            Arc::new(MemoryAdminChannelRepository::seeded()),
            Arc::new(FailingModelRepo),
            Arc::new(MemoryVendorRepository::seeded()),
        );
        let app = router_with_state(state);
        let request = Request::builder()
            .method("GET")
            .uri("/api/models")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    }

    #[tokio::test]
    async fn get_model_returns_500_on_repository_failure() {
        let state = AdminState::with_repositories(
            Arc::new(MemoryAdminTokenRepository::seeded()),
            Arc::new(MemoryAdminChannelRepository::seeded()),
            Arc::new(FailingModelRepo),
            Arc::new(MemoryVendorRepository::seeded()),
        );
        let app = router_with_state(state);
        let request = Request::builder()
            .method("GET")
            .uri("/api/models/1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    }

    #[derive(Clone, Default)]
    struct FailingVendorRepo;

    #[async_trait]
    impl VendorRepository for FailingVendorRepo {
        async fn list_vendors(&self, _limit: usize, _offset: usize) -> Result<Vec<VendorMeta>, String> {
            Err("boom".into())
        }

        async fn find_vendor(&self, _vendor_id: i64) -> Result<Option<VendorMeta>, String> {
            Err("boom".into())
        }

        async fn find_vendor_by_name(&self, _name: &str) -> Result<Option<VendorMeta>, String> {
            Err("boom".into())
        }

        async fn save_vendor(&self, _vendor: &VendorMeta) -> Result<(), String> {
            Err("boom".into())
        }
    }

    #[tokio::test]
    async fn list_models_returns_500_on_vendor_repository_failure() {
        let state = AdminState::with_repositories(
            Arc::new(MemoryAdminTokenRepository::seeded()),
            Arc::new(MemoryAdminChannelRepository::seeded()),
            Arc::new(crate::repository::MemoryModelRepository::seeded()),
            Arc::new(FailingVendorRepo),
        );
        let app = router_with_state(state);
        let request = Request::builder()
            .method("GET")
            .uri("/api/models")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    }

    #[tokio::test]
    async fn get_model_returns_404_for_missing_item() {
        let app = router_with_state(AdminState::new());
        let request = Request::builder()
            .method("GET")
            .uri("/api/models/999")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn update_model_returns_400_without_id() {
        let app = router_with_state(AdminState::new());
        let request = Request::builder()
            .method("PUT")
            .uri("/api/models")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "name": "gpt-4o-mini",
                    "vendor_id": 1,
                    "enabled": true
                })
                .to_string(),
            ))
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }
}
