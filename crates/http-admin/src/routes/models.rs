use crate::AdminState;
use crate::admin_service::{AdminReadService, AdminWriteService};
use crate::audit::append_admin_audit_log;
use axum::{
    Json,
    extract::{Path, Query, State},
    http::HeaderMap,
    response::{IntoResponse, Response},
};
use domain_model::{ModelMeta, ModelService, VendorMeta, VendorService};
use serde::{Deserialize, Serialize};
use serde_json::Value;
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
    total: usize,
    page: usize,
    page_size: usize,
    vendor_counts: BTreeMap<String, usize>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ModelListQuery {
    keyword: Option<String>,
    vendor: Option<String>,
    page: Option<usize>,
    page_size: Option<usize>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ModelMutation {
    id: Option<i64>,
    name: String,
    vendor_id: Option<i64>,
    enabled: bool,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ModelUpdateQuery {
    status_only: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct SyncUpstreamQuery {
    locale: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct SyncUpstreamRequest {
    #[serde(default)]
    overwrite: Vec<OverwriteField>,
    #[serde(default)]
    locale: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct OverwriteField {
    model_name: String,
    #[serde(default)]
    fields: Vec<String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct SyncPreviewData {
    missing: Vec<String>,
    conflicts: Vec<Value>,
}

pub async fn list_models_compat(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Query(query): Query<ModelListQuery>,
) -> Response {
    if is_admin_role(&headers) {
        return list_models_admin(State(state), Query(query)).await;
    }
    let items = match or_internal(
        AdminReadService.list_channel_views(&state).await,
        "channel repository failure",
    ) {
        Ok(items) => items,
        Err(response) => return response,
    };
    let mut by_type = BTreeMap::<String, Vec<String>>::new();
    for channel in items.into_iter().filter(|item| item.status == "enabled") {
        let entry = by_type.entry(channel.channel_type.to_string()).or_default();
        for model in channel.models {
            if !entry.iter().any(|item| item == &model) {
                entry.push(model);
            }
        }
        entry.sort();
    }
    (
        axum::http::StatusCode::OK,
        Json(serde_json::json!({
            "success": true,
            "data": by_type
        })),
    )
        .into_response()
}

pub async fn list_models_admin(
    State(state): State<AdminState>,
    Query(query): Query<ModelListQuery>,
) -> Response {
    let (items, vendor_counts) = match or_internal(
        AdminReadService.list_model_views(&state).await,
        "model repository failure",
    ) {
        Ok(result) => result,
        Err(response) => return response,
    };
    let page = query.page.unwrap_or(0);
    let page_size = query.page_size.unwrap_or(20).max(1);
    let mut items = items
        .into_iter()
        .filter(|item| {
            let keyword_matches = query
                .keyword
                .as_ref()
                .is_none_or(|keyword| item.name.contains(keyword) || item.vendor.contains(keyword));
            let vendor_matches = query
                .vendor
                .as_ref()
                .is_none_or(|vendor| item.vendor.contains(vendor));
            keyword_matches && vendor_matches
        })
        .collect::<Vec<_>>();
    let total = items.len();
    let start = page.saturating_mul(page_size);
    items = items.into_iter().skip(start).take(page_size).collect();
    ok(ModelListData {
        items: items.into_iter().map(ModelItem::from).collect(),
        total,
        page,
        page_size,
        vendor_counts,
    })
    .into_response()
}

pub async fn get_model(State(state): State<AdminState>, Path(model_id): Path<i64>) -> Response {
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

pub async fn delete_model(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Path(model_id): Path<i64>,
) -> Response {
    let actor_name = actor_name(&headers);
    let model = AdminWriteService
        .delete_model(&state, actor_name, model_id)
        .await;
    let model = match or_internal(model, "model repository failure") {
        Ok(model) => model,
        Err(response) => return response,
    };
    let _model = match or_not_found(model, "model not found") {
        Ok(model) => model,
        Err(response) => return response,
    };
    ok(serde_json::json!({})).into_response()
}

pub async fn create_model(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<ModelMutation>,
) -> Response {
    if body.name.trim().is_empty() {
        return bad_request("模型名称不能为空").into_response();
    }
    let actor_name = actor_name(&headers);
    let model = AdminWriteService
        .create_model(&state, actor_name, body.name, body.vendor_id, body.enabled)
        .await;
    let model = match model {
        Ok(model) => model,
        Err(message) if message == "模型名称已存在" => {
            return bad_request("模型名称已存在").into_response();
        }
        Err(_) => return super::common::internal_error("model repository failure").into_response(),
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
    Query(query): Query<ModelUpdateQuery>,
    Json(body): Json<ModelMutation>,
) -> Response {
    let Some(id) = body.id else {
        return bad_request("model id is required").into_response();
    };
    if !query.status_only.unwrap_or(false) && body.name.trim().is_empty() {
        return bad_request("模型名称不能为空").into_response();
    }
    let actor_name = actor_name(&headers);
    let model = if query.status_only.unwrap_or(false) {
        AdminWriteService
            .update_model_status_only(&state, actor_name, id, body.enabled)
            .await
    } else {
        AdminWriteService
            .update_model(
                &state,
                actor_name,
                id,
                body.name,
                body.vendor_id,
                body.enabled,
            )
            .await
    };
    let model = match model {
        Ok(model) => model,
        Err(message) if message == "模型名称已存在" => {
            return bad_request("模型名称已存在").into_response();
        }
        Err(_) => return super::common::internal_error("model repository failure").into_response(),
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
        Json(ApiEnvelope::with_message(
            "updated",
            model_item_from(&state, model).await,
        )),
    )
        .into_response()
}

pub async fn get_missing_models(State(state): State<AdminState>) -> Response {
    match compute_missing_models(&state).await {
        Ok(missing) => ok(missing).into_response(),
        Err(message) => {
            super::common::internal_error(Box::leak(message.into_boxed_str())).into_response()
        }
    }
}

pub async fn preview_sync_upstream(
    State(state): State<AdminState>,
    Query(query): Query<SyncUpstreamQuery>,
) -> Response {
    let _ = query.locale;
    match compute_missing_models(&state).await {
        Ok(missing) => ok(SyncPreviewData {
            missing,
            conflicts: Vec::new(),
        })
        .into_response(),
        Err(message) => {
            super::common::internal_error(Box::leak(message.into_boxed_str())).into_response()
        }
    }
}

pub async fn sync_upstream_models(
    State(state): State<AdminState>,
    Json(body): Json<SyncUpstreamRequest>,
) -> Response {
    let _ = body.locale;
    let missing = match compute_missing_models(&state).await {
        Ok(missing) => missing,
        Err(message) => {
            return super::common::internal_error(Box::leak(message.into_boxed_str()))
                .into_response();
        }
    };
    let model_service = ModelService;
    let vendor_service = VendorService;
    let existing_vendors = state
        .vendor_repo
        .list_vendors(10_000, 0)
        .await
        .unwrap_or_default();
    let mut vendor_by_name = existing_vendors
        .iter()
        .map(|vendor| (vendor.name.clone(), vendor.id))
        .collect::<BTreeMap<_, _>>();
    let mut next_vendor_id = existing_vendors
        .iter()
        .map(|vendor| vendor.id)
        .max()
        .unwrap_or(0)
        + 1;
    let existing_models = state
        .model_repo
        .list_models(10_000, 0)
        .await
        .unwrap_or_default();
    let mut next_model_id = existing_models
        .iter()
        .map(|model| model.id)
        .max()
        .unwrap_or(0)
        + 1;
    let overwrite_names = body
        .overwrite
        .iter()
        .map(|item| {
            let _ = &item.fields;
            item.model_name.clone()
        })
        .collect::<Vec<_>>();
    let mut created_models = 0usize;
    let mut updated_models = 0usize;
    let mut created_vendors = 0usize;
    let mut skipped_models = Vec::new();

    for model_name in missing {
        let vendor_name = guess_vendor_name_for_model(&model_name);
        let vendor_id = if let Some(vendor_id) = vendor_by_name.get(&vendor_name).copied() {
            Some(vendor_id)
        } else {
            let vendor = VendorMeta {
                id: next_vendor_id,
                name: vendor_name.clone(),
                description: Some(format!("{vendor_name} vendor")),
            };
            if vendor_service
                .upsert_vendor(&*state.vendor_repo, &vendor)
                .await
                .is_ok()
            {
                vendor_by_name.insert(vendor_name, next_vendor_id);
                created_vendors += 1;
                next_vendor_id += 1;
                Some(vendor.id)
            } else {
                None
            }
        };
        let model = ModelMeta {
            id: next_model_id,
            name: model_name.clone(),
            vendor_id,
            status: domain_model::ModelStatus::Enabled,
        };
        if model_service
            .upsert_model(&*state.model_repo, &model)
            .await
            .is_ok()
        {
            created_models += 1;
            next_model_id += 1;
        } else {
            skipped_models.push(model_name);
        }
    }

    for model_name in overwrite_names {
        if let Ok(Some(existing)) = state.model_repo.find_model_by_name(&model_name).await {
            if model_service
                .upsert_model(&*state.model_repo, &existing)
                .await
                .is_ok()
            {
                updated_models += 1;
            }
        }
    }

    ok(serde_json::json!({
        "created_models": created_models,
        "updated_models": updated_models,
        "created_vendors": created_vendors,
        "skipped_models": skipped_models
    }))
    .into_response()
}

async fn compute_missing_models(state: &AdminState) -> Result<Vec<String>, String> {
    let channels = AdminReadService
        .list_channel_views(state)
        .await
        .map_err(|_| "channel repository failure".to_string())?;
    let existing_models = state
        .model_repo
        .list_models(10_000, 0)
        .await
        .map_err(|_| "model repository failure".to_string())?
        .into_iter()
        .map(|model| model.name)
        .collect::<Vec<_>>();
    let mut missing = channels
        .into_iter()
        .flat_map(|channel| channel.models)
        .filter(|model| !existing_models.iter().any(|existing| existing == model))
        .collect::<Vec<_>>();
    missing.sort();
    missing.dedup();
    Ok(missing)
}

fn guess_vendor_name_for_model(model_name: &str) -> String {
    let lower = model_name.to_ascii_lowercase();
    if lower.starts_with("gpt") || lower.starts_with("o1") || lower.starts_with("o3") {
        "openai".to_string()
    } else if lower.starts_with("claude") {
        "anthropic".to_string()
    } else if lower.starts_with("gemini") {
        "google".to_string()
    } else {
        "unknown".to_string()
    }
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

fn is_admin_role(headers: &HeaderMap) -> bool {
    headers
        .get("x-user-role")
        .and_then(|value| value.to_str().ok())
        .map(|role| role == "root" || role == "admin")
        .unwrap_or(false)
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
    async fn list_models_includes_disabled_models_for_admin_surface() {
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
                    "name": "disabled-test-model",
                    "vendor_id": 1,
                    "enabled": false
                })
                .to_string(),
            ))
            .unwrap();
        let create_response = app.clone().oneshot(create_request).await.unwrap();
        assert_eq!(create_response.status(), StatusCode::CREATED);

        let list_request = Request::builder()
            .method("GET")
            .uri("/api/models")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let list_response = app.oneshot(list_request).await.unwrap();
        assert_eq!(list_response.status(), StatusCode::OK);
        let list_body = to_bytes(list_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let list_payload: Value = serde_json::from_slice(&list_body).unwrap();
        assert!(list_payload.to_string().contains("disabled-test-model"));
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
        let body = to_bytes(detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"]["name"], "gpt-4o-mini");
        assert_eq!(payload["data"]["status"], "disabled");
    }

    #[tokio::test]
    async fn create_and_update_model_routes_reject_duplicate_names() {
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
                    "name": "gpt-4.1",
                    "vendor_id": 1,
                    "enabled": true
                })
                .to_string(),
            ))
            .unwrap();
        let create_response = app.clone().oneshot(create_request).await.unwrap();
        assert_eq!(create_response.status(), StatusCode::BAD_REQUEST);

        let update_request = Request::builder()
            .method("PUT")
            .uri("/api/models")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "id": 2,
                    "name": "gpt-4.1",
                    "vendor_id": 2,
                    "enabled": true
                })
                .to_string(),
            ))
            .unwrap();
        let update_response = app.oneshot(update_request).await.unwrap();
        assert_eq!(update_response.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn update_model_route_supports_status_only_mode() {
        let app = router_with_state(AdminState::new());
        let update_request = Request::builder()
            .method("PUT")
            .uri("/api/models?status_only=true")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "id": 1,
                    "name": "",
                    "vendor_id": null,
                    "enabled": false
                })
                .to_string(),
            ))
            .unwrap();
        let update_response = app.clone().oneshot(update_request).await.unwrap();
        assert_eq!(update_response.status(), StatusCode::OK);

        let detail_request = Request::builder()
            .method("GET")
            .uri("/api/models/1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let detail_response = app.oneshot(detail_request).await.unwrap();
        let body = to_bytes(detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"]["name"], "gpt-4.1");
        assert_eq!(payload["data"]["status"], "disabled");
    }

    #[derive(Clone, Default)]
    struct FailingModelRepo;

    #[async_trait]
    impl ModelRepository for FailingModelRepo {
        async fn list_models(
            &self,
            _limit: usize,
            _offset: usize,
        ) -> Result<Vec<ModelMeta>, String> {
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
        async fn list_vendors(
            &self,
            _limit: usize,
            _offset: usize,
        ) -> Result<Vec<VendorMeta>, String> {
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
