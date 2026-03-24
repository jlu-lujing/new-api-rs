use super::support::{execute_json_operation, invalid_request_response, model_from_json_body};
use crate::RelayRouteState;
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, Uri},
    response::Response,
};
use provider_core::OperationKind;
use serde_json::Value;

pub async fn create_embedding(
    State(state): State<RelayRouteState>,
    headers: HeaderMap,
    uri: Uri,
    Json(body): Json<Value>,
) -> Response {
    let model = match model_from_json_body(&body, "model") {
        Ok(model) => model,
        Err(message) => return invalid_request_response(&state, "/v1/embeddings", &message),
    };
    execute_json_operation(
        &state,
        OperationKind::Embeddings,
        model,
        kernel::StreamMode::None,
        "/v1/embeddings",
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
    async fn create_embedding_passes_input_payload_to_provider() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1/embeddings")
            .header("authorization", "Bearer sk-test")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "model": "text-embedding-3-large",
                    "input": "embed me"
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers().get("x-relay-route").unwrap(),
            "/v1/embeddings"
        );
        assert_eq!(
            response.headers().get("x-provider-kind").unwrap(),
            "openai_compatible"
        );
        assert_eq!(
            response.headers().get("x-newapi-operation").unwrap(),
            "embeddings"
        );
        assert_eq!(
            response.headers().get("x-newapi-model-requested").unwrap(),
            "text-embedding-3-large"
        );
        assert_eq!(
            response.headers().get("x-newapi-model-upstream").unwrap(),
            "text-embedding-3-large"
        );
        assert!(response.headers().get("x-provider-request-id").is_some());
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["object"], "list");
        assert_eq!(payload["model"], "text-embedding-3-large");
        assert_eq!(payload["data"][0]["object"], "embedding");
        assert!(payload["data"][0]["embedding"].is_array());
        let first = payload["data"][0]["embedding"][0].as_f64().unwrap();
        assert!(first > 0.79 && first < 0.81);
        assert_eq!(payload["usage"]["prompt_tokens"].as_u64(), Some(3));
        assert_eq!(payload["usage"]["total_tokens"].as_u64(), Some(3));
    }
}
