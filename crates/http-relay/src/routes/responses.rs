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
use serde_json::Value;

#[derive(Debug, Deserialize)]
pub struct ResponsesRequest {
    pub model: String,
    #[serde(default)]
    pub input: Option<Value>,
    #[serde(default)]
    pub stream: bool,
}

pub async fn create_response(
    State(state): State<RelayRouteState>,
    headers: HeaderMap,
    uri: Uri,
    Json(body): Json<ResponsesRequest>,
) -> Response {
    let stream_mode = if body.stream {
        StreamMode::Sse
    } else {
        StreamMode::None
    };
    execute_stub_json_operation(
        &state,
        OperationKind::Responses,
        &body.model,
        stream_mode,
        "/v1/responses",
        &headers,
        &uri,
        &serde_json::json!({
            "model": body.model,
            "input": body.input,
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
    async fn create_response_returns_openai_style_shape() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1/responses")
            .header("authorization", "Bearer sk-test")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "model": "gpt-4.1",
                    "input": "hello"
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }
}
