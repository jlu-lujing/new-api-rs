use crate::AdminState;
use crate::admin_service::{AdminReadService, AdminWriteService};
use crate::audit::append_admin_audit_log;
use axum::{
    Json,
    extract::{Path, Query, State},
    http::HeaderMap,
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};

use super::common::{ApiEnvelope, actor_name, bad_request, created, ok, or_internal, or_not_found};

#[derive(Debug, Clone, Serialize)]
pub(crate) struct VendorItem {
    id: i64,
    name: String,
    description: Option<String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct VendorListData {
    items: Vec<VendorItem>,
    total: usize,
    page: usize,
    page_size: usize,
}

#[derive(Debug, Deserialize)]
pub(crate) struct VendorListQuery {
    keyword: Option<String>,
    page: Option<usize>,
    page_size: Option<usize>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct VendorMutation {
    id: Option<i64>,
    name: String,
    description: Option<String>,
}

pub async fn list_vendors(
    State(state): State<AdminState>,
    Query(query): Query<VendorListQuery>,
) -> Response {
    let vendors = match or_internal(
        AdminReadService.list_vendor_views(&state).await,
        "vendor repository failure",
    ) {
        Ok(vendors) => vendors,
        Err(response) => return response,
    };
    let page = query.page.unwrap_or(0);
    let page_size = query.page_size.unwrap_or(20).max(1);
    let mut items = vendors
        .into_iter()
        .filter(|vendor| {
            query.keyword.as_ref().is_none_or(|keyword| {
                vendor.name.contains(keyword)
                    || vendor
                        .description
                        .as_ref()
                        .is_some_and(|description| description.contains(keyword))
            })
        })
        .map(VendorItem::from)
        .collect::<Vec<_>>();
    let total = items.len();
    let start = page.saturating_mul(page_size);
    items = items.into_iter().skip(start).take(page_size).collect();
    ok(VendorListData {
        items,
        total,
        page,
        page_size,
    })
    .into_response()
}

pub async fn get_vendor(State(state): State<AdminState>, Path(vendor_id): Path<i64>) -> Response {
    let vendor = match or_internal(
        AdminReadService.get_vendor_view(&state, vendor_id).await,
        "vendor repository failure",
    ) {
        Ok(vendor) => vendor,
        Err(response) => return response,
    };
    let vendor = match or_not_found(vendor, "vendor not found") {
        Ok(vendor) => vendor,
        Err(response) => return response,
    };
    ok(VendorItem::from(vendor)).into_response()
}

pub async fn delete_vendor(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Path(vendor_id): Path<i64>,
) -> Response {
    let actor_name = actor_name(&headers);
    let vendor = AdminWriteService
        .delete_vendor(&state, actor_name, vendor_id)
        .await;
    let vendor = match or_internal(vendor, "vendor repository failure") {
        Ok(vendor) => vendor,
        Err(response) => return response,
    };
    let _vendor = match or_not_found(vendor, "vendor not found") {
        Ok(vendor) => vendor,
        Err(response) => return response,
    };
    ok(serde_json::json!({})).into_response()
}

pub async fn create_vendor(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<VendorMutation>,
) -> Response {
    if body.name.trim().is_empty() {
        return bad_request("供应商名称不能为空").into_response();
    }
    let actor_name = actor_name(&headers);
    let vendor = AdminWriteService
        .create_vendor(&state, actor_name, body.name, body.description)
        .await;
    let vendor = match vendor {
        Ok(vendor) => vendor,
        Err(message) if message == "供应商名称已存在" => {
            return bad_request("供应商名称已存在").into_response();
        }
        Err(_) => {
            return super::common::internal_error("vendor repository failure").into_response();
        }
    };
    if state.db_pools.is_none() {
        append_admin_audit_log(
            &state,
            &headers,
            format!("vendor:create:{}", vendor.name),
            "success",
        )
        .await;
    }
    created("created", VendorItem::from(vendor)).into_response()
}

pub async fn update_vendor(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<VendorMutation>,
) -> Response {
    let Some(id) = body.id else {
        return bad_request("vendor id is required").into_response();
    };
    if body.name.trim().is_empty() {
        return bad_request("供应商名称不能为空").into_response();
    }
    let actor_name = actor_name(&headers);
    let vendor = AdminWriteService
        .update_vendor(&state, actor_name, id, body.name, body.description)
        .await;
    let vendor = match vendor {
        Ok(vendor) => vendor,
        Err(message) if message == "供应商名称已存在" => {
            return bad_request("供应商名称已存在").into_response();
        }
        Err(_) => {
            return super::common::internal_error("vendor repository failure").into_response();
        }
    };
    let vendor = match or_not_found(vendor, "vendor not found") {
        Ok(vendor) => vendor,
        Err(response) => return response,
    };
    if state.db_pools.is_none() {
        append_admin_audit_log(
            &state,
            &headers,
            format!("vendor:update:{}", vendor.name),
            "success",
        )
        .await;
    }
    (
        axum::http::StatusCode::OK,
        Json(ApiEnvelope::with_message(
            "updated",
            VendorItem::from(vendor),
        )),
    )
        .into_response()
}

impl From<domain_model::VendorMeta> for VendorItem {
    fn from(value: domain_model::VendorMeta) -> Self {
        Self {
            id: value.id,
            name: value.name,
            description: value.description,
        }
    }
}

impl From<crate::admin_service::AdminVendorView> for VendorItem {
    fn from(value: crate::admin_service::AdminVendorView) -> Self {
        Self {
            id: value.id,
            name: value.name,
            description: value.description,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::repository::{
        MemoryAdminChannelRepository, MemoryAdminTokenRepository, MemoryModelRepository,
    };
    use crate::{AdminState, router_with_state};
    use async_trait::async_trait;
    use axum::{
        body::{Body, to_bytes},
        http::{Request, StatusCode},
    };
    use domain_model::{VendorMeta, VendorRepository};
    use serde_json::Value;
    use std::sync::Arc;
    use tower::ServiceExt;

    #[tokio::test]
    async fn list_vendors_returns_repository_items() {
        let app = router_with_state(AdminState::new());
        let request = Request::builder()
            .method("GET")
            .uri("/api/vendors")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"]["total"], 3);
        assert_eq!(payload["data"]["items"][0]["name"], "openai");
    }

    #[tokio::test]
    async fn get_vendor_returns_detail_item() {
        let app = router_with_state(AdminState::new());
        let request = Request::builder()
            .method("GET")
            .uri("/api/vendors/1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"]["name"], "openai");
    }

    #[tokio::test]
    async fn create_and_update_vendor_routes_persist_changes() {
        let app = router_with_state(AdminState::new());
        let create_request = Request::builder()
            .method("POST")
            .uri("/api/vendors")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "name": "deepseek",
                    "description": "DeepSeek"
                })
                .to_string(),
            ))
            .unwrap();
        let create_response = app.clone().oneshot(create_request).await.unwrap();
        assert_eq!(create_response.status(), StatusCode::CREATED);

        let update_request = Request::builder()
            .method("PUT")
            .uri("/api/vendors")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "id": 4,
                    "name": "deepseek-ai",
                    "description": "DeepSeek AI"
                })
                .to_string(),
            ))
            .unwrap();
        let update_response = app.clone().oneshot(update_request).await.unwrap();
        assert_eq!(update_response.status(), StatusCode::OK);

        let detail_request = Request::builder()
            .method("GET")
            .uri("/api/vendors/4")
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
        assert_eq!(payload["data"]["name"], "deepseek-ai");
    }

    #[tokio::test]
    async fn create_and_update_vendor_routes_reject_duplicate_names() {
        let app = router_with_state(AdminState::new());

        let create_request = Request::builder()
            .method("POST")
            .uri("/api/vendors")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "name": "openai",
                    "description": "Duplicate"
                })
                .to_string(),
            ))
            .unwrap();
        let create_response = app.clone().oneshot(create_request).await.unwrap();
        assert_eq!(create_response.status(), StatusCode::BAD_REQUEST);

        let update_request = Request::builder()
            .method("PUT")
            .uri("/api/vendors")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "id": 2,
                    "name": "openai",
                    "description": "Duplicate"
                })
                .to_string(),
            ))
            .unwrap();
        let update_response = app.oneshot(update_request).await.unwrap();
        assert_eq!(update_response.status(), StatusCode::BAD_REQUEST);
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
    async fn vendor_routes_return_500_on_repository_failure() {
        let state = AdminState::with_repositories(
            Arc::new(MemoryAdminTokenRepository::seeded()),
            Arc::new(MemoryAdminChannelRepository::seeded()),
            Arc::new(MemoryModelRepository::seeded()),
            Arc::new(FailingVendorRepo),
        );
        let app = router_with_state(state);

        let list_request = Request::builder()
            .method("GET")
            .uri("/api/vendors")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let list_response = app.clone().oneshot(list_request).await.unwrap();
        assert_eq!(list_response.status(), StatusCode::INTERNAL_SERVER_ERROR);

        let detail_request = Request::builder()
            .method("GET")
            .uri("/api/vendors/1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let detail_response = app.oneshot(detail_request).await.unwrap();
        assert_eq!(detail_response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    }

    #[tokio::test]
    async fn get_vendor_returns_404_for_missing_item() {
        let app = router_with_state(AdminState::new());
        let request = Request::builder()
            .method("GET")
            .uri("/api/vendors/999")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn update_vendor_returns_400_without_id() {
        let app = router_with_state(AdminState::new());
        let request = Request::builder()
            .method("PUT")
            .uri("/api/vendors")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "name": "deepseek-ai",
                    "description": "DeepSeek AI"
                })
                .to_string(),
            ))
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }
}
