use crate::AdminState;
use crate::admin_service::{AdminReadService, AdminWriteService};
use crate::audit::append_admin_audit_log;
use crate::repository::AdminChannelRecord;
use axum::{
    Json,
    extract::{Path, State},
    http::HeaderMap,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};

use super::common::{ApiEnvelope, actor_name, bad_request, created, ok, or_internal, or_not_found};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct ChannelItem {
    id: i64,
    name: String,
    group: String,
    status: String,
    models: Vec<String>,
    priority: i64,
    weight: u32,
    base_url: Option<String>,
    credential: Option<String>,
    credentials: Vec<String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct ChannelListData {
    items: Vec<ChannelItem>,
    page: usize,
    total: usize,
    page_size: usize,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ChannelMutation {
    id: Option<i64>,
    name: String,
    group: String,
    models: Vec<String>,
    priority: Option<i64>,
    weight: Option<u32>,
    base_url: Option<String>,
    credential: Option<String>,
}

pub async fn list_channels(State(state): State<AdminState>) -> Response {
    let items = match or_internal(
        AdminReadService.list_channel_views(&state).await,
        "channel repository failure",
    ) {
        Ok(items) => items,
        Err(response) => return response,
    }
        .into_iter()
        .map(Into::into)
        .collect::<Vec<_>>();
    ok(ChannelListData {
        total: items.len(),
        items,
        page: 0,
        page_size: 20,
    })
    .into_response()
}

pub async fn get_channel(
    State(state): State<AdminState>,
    Path(id): Path<i64>,
) -> Response {
    let channel = match or_internal(
        AdminReadService.get_channel_view(&state, id).await,
        "channel repository failure",
    ) {
        Ok(channel) => channel.map(ChannelItem::from),
        Err(response) => return response,
    };
    let channel = match or_not_found(channel, "channel not found") {
        Ok(channel) => channel,
        Err(response) => return response,
    };
    ok(channel).into_response()
}

pub async fn create_channel(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<ChannelMutation>,
) -> Response {
    let actor_name = actor_name(&headers);
    let priority = body.priority.unwrap_or(10);
    let weight = body.weight.unwrap_or(100);
    let channel = AdminWriteService
        .create_channel(&state, actor_name, body.name, body.group, body.models, priority, weight, body.base_url, body.credential)
        .await;
    let channel = match or_internal(channel, "channel repository failure") {
        Ok(channel) => channel,
        Err(response) => return response,
    };
    if state.db_pools.is_none() {
        append_admin_audit_log(
            &state,
            &headers,
            format!("channel:create:{}", channel.name),
            "success",
        )
        .await;
    }
    if let Err(err) = state.runtime_sync.refresh_after_channel_write().await {
        return or_internal::<ChannelItem, String>(Err(err), "channel runtime refresh failure")
            .unwrap_err();
    }
    created("created", ChannelItem::from(channel)).into_response()
}

pub async fn update_channel(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<ChannelMutation>,
) -> Response {
    let Some(id) = body.id else {
        return bad_request("channel id is required").into_response();
    };
    let actor_name = actor_name(&headers);
    let priority = body.priority.unwrap_or(10);
    let weight = body.weight.unwrap_or(100);
    let channel = AdminWriteService
        .update_channel(&state, actor_name, id, body.name, body.group, body.models, priority, weight, body.base_url, body.credential)
        .await;
    let channel = match or_internal(channel, "channel repository failure") {
        Ok(channel) => channel,
        Err(response) => return response,
    };
    let channel = match or_not_found(channel, "channel not found") {
        Ok(channel) => channel,
        Err(response) => return response,
    };
    if state.db_pools.is_none() {
        append_admin_audit_log(
            &state,
            &headers,
            format!("channel:update:{}", channel.name),
            "success",
        )
        .await;
    }
    if let Err(err) = state.runtime_sync.refresh_after_channel_write().await {
        return or_internal::<ChannelItem, String>(Err(err), "channel runtime refresh failure")
            .unwrap_err();
    }
    (
        StatusCode::OK,
        Json(ApiEnvelope::with_message("updated", ChannelItem::from(channel))),
    )
        .into_response()
}

impl From<crate::admin_service::AdminChannelView> for ChannelItem {
    fn from(value: crate::admin_service::AdminChannelView) -> Self {
        Self {
            id: value.id,
            name: value.name,
            group: value.group,
            status: value.status,
            models: value.models,
            priority: value.priority,
            weight: value.weight,
            base_url: value.base_url,
            credential: value.credential,
            credentials: value.credentials,
        }
    }
}

impl From<AdminChannelRecord> for ChannelItem {
    fn from(value: AdminChannelRecord) -> Self {
        Self {
            id: value.id,
            name: value.name,
            group: value.group,
            status: value.status,
            models: value.models,
            priority: value.priority,
            weight: value.weight,
            base_url: value.base_url,
            credential: value.credential,
            credentials: value.credentials,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::repository::{
        AdminChannelRecord, AdminChannelRepository, MemoryAdminTokenRepository,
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
    async fn create_channel_persists_and_returns_created_item() {
        let app = router_with_state(AdminState::new());
        let response = app
            .clone()
            .oneshot(admin_request(
                "POST",
                "/api/channel",
                Body::from(
                    serde_json::json!({
                        "name": "gemini-primary",
                        "group": "default",
                        "models": ["gemini-2.5-pro"],
                        "priority": 9,
                        "weight": 80,
                        "base_url": "https://gemini-primary.invalid"
                    })
                    .to_string(),
                ),
            ))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::CREATED);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"]["name"], "gemini-primary");
        assert_eq!(payload["data"]["models"][0], "gemini-2.5-pro");
        assert_eq!(payload["data"]["priority"], 9);
        assert_eq!(payload["data"]["base_url"], "https://gemini-primary.invalid");

        let list = app
            .oneshot(admin_request("GET", "/api/channel", Body::empty()))
            .await
            .unwrap();
        let list_body = to_bytes(list.into_body(), usize::MAX).await.unwrap();
        let list_payload: Value = serde_json::from_slice(&list_body).unwrap();
        assert_eq!(list_payload["data"]["total"], 3);
    }

    #[tokio::test]
    async fn get_channel_returns_detail_item() {
        let app = router_with_state(AdminState::new());
        let response = app
            .oneshot(admin_request("GET", "/api/channel/1", Body::empty()))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"]["name"], "openai-primary");
    }

    #[tokio::test]
    async fn update_channel_without_existing_id_returns_404() {
        let app = router_with_state(AdminState::new());
        let response = app
            .oneshot(admin_request(
                "PUT",
                "/api/channel",
                Body::from(
                    serde_json::json!({
                        "id": 999,
                        "name": "ghost-channel",
                        "group": "ops",
                        "models": ["gpt-4.1"],
                        "priority": 1,
                        "weight": 1,
                        "base_url": "https://ghost.invalid"
                    })
                    .to_string(),
                ),
            ))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn get_channel_returns_404_for_missing_item() {
        let app = router_with_state(AdminState::new());
        let response = app
            .oneshot(admin_request("GET", "/api/channel/999", Body::empty()))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    #[derive(Clone, Default)]
    struct FailingChannelRepo;

    #[async_trait]
    impl AdminChannelRepository for FailingChannelRepo {
        async fn list_channels(&self) -> Result<Vec<AdminChannelRecord>, String> {
            Err("boom".into())
        }

        async fn find_channel(&self, _id: i64) -> Result<Option<AdminChannelRecord>, String> {
            Err("boom".into())
        }

        async fn create_channel(
            &self,
            _name: String,
            _group: String,
            _models: Vec<String>,
            _priority: i64,
            _weight: u32,
            _base_url: Option<String>,
            _credential: Option<String>,
        ) -> Result<AdminChannelRecord, String> {
            Err("boom".into())
        }

        async fn update_channel(
            &self,
            _id: i64,
            _name: String,
            _group: String,
            _models: Vec<String>,
            _priority: i64,
            _weight: u32,
            _base_url: Option<String>,
            _credential: Option<String>,
        ) -> Result<Option<AdminChannelRecord>, String> {
            Err("boom".into())
        }
    }

    #[tokio::test]
    async fn channel_routes_return_500_on_repository_failure() {
        let state = AdminState::with_repositories(
            Arc::new(MemoryAdminTokenRepository::seeded()),
            Arc::new(FailingChannelRepo),
            Arc::new(MemoryModelRepository::seeded()),
            Arc::new(MemoryVendorRepository::seeded()),
        );
        let app = router_with_state(state);

        let list = app
            .clone()
            .oneshot(admin_request("GET", "/api/channel", Body::empty()))
            .await
            .unwrap();
        assert_eq!(list.status(), StatusCode::INTERNAL_SERVER_ERROR);

        let create = app
            .clone()
            .oneshot(admin_request(
                "POST",
                "/api/channel",
                Body::from(
                    serde_json::json!({"name": "x", "group": "y", "models": ["gpt-4.1"]})
                        .to_string(),
                ),
            ))
            .await
            .unwrap();
        assert_eq!(create.status(), StatusCode::INTERNAL_SERVER_ERROR);

        let update = app
            .clone()
            .oneshot(admin_request(
                "PUT",
                "/api/channel",
                Body::from(
                    serde_json::json!({"id": 1, "name": "x", "group": "y", "models": ["gpt-4.1"]})
                        .to_string(),
                ),
            ))
            .await
            .unwrap();
        assert_eq!(update.status(), StatusCode::INTERNAL_SERVER_ERROR);

        let detail = app
            .oneshot(admin_request("GET", "/api/channel/1", Body::empty()))
            .await
            .unwrap();
        assert_eq!(detail.status(), StatusCode::INTERNAL_SERVER_ERROR);
    }
}
