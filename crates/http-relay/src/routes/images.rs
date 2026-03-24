use super::support::execute_json_operation;
use crate::RelayRouteState;
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, Uri},
    response::Response,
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
    execute_json_operation(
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
    use serde_json::Value;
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
        assert_eq!(
            response.headers().get("x-relay-route").unwrap(),
            "/v1/images/generations"
        );
        assert_eq!(
            response.headers().get("x-provider-kind").unwrap(),
            "openai_compatible"
        );
        assert_eq!(
            response.headers().get("x-newapi-operation").unwrap(),
            "images"
        );
        assert_eq!(
            response.headers().get("x-newapi-model-requested").unwrap(),
            "gpt-image-1"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["created"], 1);
        assert_eq!(
            payload["data"][0]["url"],
            "https://primary.invalid/images/gpt-image-1.png"
        );
    }
}
