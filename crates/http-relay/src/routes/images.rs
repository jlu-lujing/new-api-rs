use super::support::execute_stub_json_operation;
use crate::RelayRouteState;
use axum::{
    extract::State,
    http::{HeaderMap, Uri},
    response::Response,
    Json,
};
use kernel::StreamMode;
use provider_core::OperationKind;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct ImageRequest {
    pub model: String,
    #[serde(default)]
    pub prompt: Option<String>,
}

pub async fn generations(
    State(state): State<RelayRouteState>,
    headers: HeaderMap,
    uri: Uri,
    Json(body): Json<ImageRequest>,
) -> Response {
    execute_stub_json_operation(
        &state,
        OperationKind::Images,
        &body.model,
        StreamMode::None,
        "/v1/images/generations",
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
    async fn image_generation_route_returns_success() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1/images/generations")
            .header("authorization", "Bearer sk-test")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "model":"gpt-image-1",
                    "prompt":"draw a cat"
                })
                .to_string(),
            ))
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }
}
