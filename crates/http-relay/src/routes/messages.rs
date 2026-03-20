use super::support::execute_stub_json_operation_for_provider;
use crate::RelayRouteState;
use axum::{
    extract::State,
    response::Response,
    http::{HeaderMap, Uri},
    Json,
};
use kernel::StreamMode;
use provider_core::{OperationKind, ProviderKind};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct MessagesRequest {
    pub model: String,
    pub instructions: String,
}

pub async fn create_message(
    State(state): State<RelayRouteState>,
    headers: HeaderMap,
    uri: Uri,
    Json(body): Json<MessagesRequest>,
) -> Response {
    execute_stub_json_operation_for_provider(
        &state,
        ProviderKind::Anthropic,
        OperationKind::Messages,
        &body.model,
        StreamMode::None,
        "/v1/messages",
        &headers,
        &uri,
        &serde_json::json!({
            "instructions": body.instructions,
            "model": body.model
        }),
    )
    .await
}

#[cfg(test)]
mod tests {
    use crate::routes::support;
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use tower::ServiceExt;

    #[tokio::test]
    async fn messages_route_returns_stub() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1/messages")
            .header("content-type", "application/json")
            .header("x-api-key", "anthropic-key")
            .body(Body::from(
                serde_json::json!({
                    "model": "claude-3",
                    "instructions": "say hi"
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }
}
