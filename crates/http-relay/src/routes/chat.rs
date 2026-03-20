use super::support::{
    execute_json_operation, invalid_request_response, model_from_json_body,
    stream_mode_from_json_body,
};
use crate::RelayRouteState;
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, Uri},
    response::Response,
};
use provider_core::OperationKind;
use serde_json::Value;

pub async fn chat_completions(
    State(state): State<RelayRouteState>,
    headers: HeaderMap,
    uri: Uri,
    Json(body): Json<Value>,
) -> Response {
    let model = match model_from_json_body(&body, "model") {
        Ok(model) => model,
        Err(message) => return invalid_request_response(&state, "/v1/chat/completions", &message),
    };
    execute_json_operation(
        &state,
        OperationKind::ChatCompletions,
        model,
        stream_mode_from_json_body(&body),
        "/v1/chat/completions",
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
    async fn chat_completions_passes_messages_payload_to_provider() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1/chat/completions")
            .header("authorization", "Bearer sk-test")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "model": "gpt-4.1",
                    "messages": [{"role": "user", "content": "route chat text"}],
                    "stream": false
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert!(payload.to_string().contains("route chat text"));
    }
}
