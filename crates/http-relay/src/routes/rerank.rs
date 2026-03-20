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
use serde_json::Value;

#[derive(Debug, Deserialize)]
pub struct RerankRequest {
    pub model: String,
    #[serde(default)]
    pub documents: Vec<Value>,
}

pub async fn rerank(
    State(state): State<RelayRouteState>,
    headers: HeaderMap,
    uri: Uri,
    Json(body): Json<RerankRequest>,
) -> Response {
    execute_stub_json_operation(
        &state,
        OperationKind::Rerank,
        &body.model,
        StreamMode::None,
        "/v1/rerank",
        &headers,
        &uri,
        &serde_json::json!({
            "model": body.model,
            "documents": body.documents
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
    async fn rerank_route_returns_success() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1/rerank")
            .header("authorization", "Bearer sk-test")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "model":"rerank-v1",
                    "documents":["a","b"]
                })
                .to_string(),
            ))
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }
}
