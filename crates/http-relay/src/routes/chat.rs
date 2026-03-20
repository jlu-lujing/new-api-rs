use super::support::execute_stub_json_operation;
use crate::RelayRouteState;
use axum::{
    extract::State,
    response::Response,
    http::{HeaderMap, Uri},
    Json,
};
use kernel::StreamMode;
use provider_core::OperationKind;
use serde::Deserialize;
use serde_json::json;

#[derive(Debug, Deserialize)]
pub struct ChatCompletionsRequest {
    pub model: String,
    #[serde(default)]
    pub stream: bool,
}

pub async fn chat_completions(
    State(state): State<RelayRouteState>,
    headers: HeaderMap,
    uri: Uri,
    Json(body): Json<ChatCompletionsRequest>,
) -> Response {
    let stream_mode = if body.stream {
        StreamMode::Sse
    } else {
        StreamMode::None
    };
    execute_stub_json_operation(
        &state,
        OperationKind::ChatCompletions,
        &body.model,
        stream_mode,
        "/v1/chat/completions",
        &headers,
        &uri,
        &json!({
            "model": body.model,
            "stream": body.stream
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
    async fn chat_completions_stub_returns_provider_result() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1/chat/completions")
            .header("authorization", "Bearer sk-test")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "model": "gpt-4.1",
                    "stream": false
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }
}
