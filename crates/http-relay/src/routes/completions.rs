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

#[derive(Debug, Deserialize)]
pub struct CompletionRequest {
    pub model: String,
    pub prompt: String,
}

pub async fn create_completion(
    State(state): State<RelayRouteState>,
    headers: HeaderMap,
    uri: Uri,
    Json(body): Json<CompletionRequest>,
) -> Response {
    execute_stub_json_operation(
        &state,
        OperationKind::LegacyCompletions,
        &body.model,
        StreamMode::None,
        "/v1/completions",
        &headers,
        &uri,
        &serde_json::json!({
            "model": body.model,
            "prompt": body.prompt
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
    async fn completions_route_present() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1/completions")
            .header("authorization", "Bearer sk-test")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "model": "gpt-4.1",
                    "prompt": "hi"
                })
                .to_string(),
            ))
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }
}
