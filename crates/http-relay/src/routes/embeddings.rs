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
pub struct EmbeddingsRequest {
    pub model: String,
    pub input: Value,
}

pub async fn create_embedding(
    State(state): State<RelayRouteState>,
    headers: HeaderMap,
    uri: Uri,
    Json(body): Json<EmbeddingsRequest>,
) -> Response {
    execute_stub_json_operation(
        &state,
        OperationKind::Embeddings,
        &body.model,
        StreamMode::None,
        "/v1/embeddings",
        &headers,
        &uri,
        &serde_json::json!({
            "model": body.model,
            "input": body.input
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
    async fn create_embedding_returns_openai_style_shape() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1/embeddings")
            .header("authorization", "Bearer sk-test")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "model": "text-embedding-3-large",
                    "input": "hello"
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }
}
