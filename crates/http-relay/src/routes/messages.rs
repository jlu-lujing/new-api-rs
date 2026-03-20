use super::support::{execute_json_operation_for_provider, invalid_request_response};
use crate::RelayRouteState;
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, Uri},
    response::Response,
};
use kernel::StreamMode;
use provider_core::{OperationKind, ProviderKind};
use serde_json::Value;

pub async fn create_message(
    State(state): State<RelayRouteState>,
    headers: HeaderMap,
    uri: Uri,
    Json(body): Json<Value>,
) -> Response {
    let Some(model) = body.get("model").and_then(Value::as_str) else {
        return invalid_request_response(&state, "/v1/messages", "missing `model`");
    };
    execute_json_operation_for_provider(
        &state,
        ProviderKind::Anthropic,
        OperationKind::Messages,
        model,
        StreamMode::None,
        "/v1/messages",
        &headers,
        &uri,
        &body,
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
    use serde_json::Value;
    use tower::ServiceExt;

    #[tokio::test]
    async fn messages_route_passes_messages_payload_to_provider() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1/messages")
            .header("content-type", "application/json")
            .header("x-api-key", "anthropic-key")
            .body(Body::from(
                serde_json::json!({
                    "model": "claude-3",
                    "messages": [{"role": "user", "content": "anthropic route text"}]
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert!(payload.to_string().contains("anthropic route text"));
    }
}
