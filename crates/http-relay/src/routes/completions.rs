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

pub async fn create_completion(
    State(state): State<RelayRouteState>,
    headers: HeaderMap,
    uri: Uri,
    Json(body): Json<Value>,
) -> Response {
    let model = match model_from_json_body(&body, "model") {
        Ok(model) => model,
        Err(message) => return invalid_request_response(&state, "/v1/completions", &message),
    };
    execute_json_operation(
        &state,
        OperationKind::LegacyCompletions,
        model,
        stream_mode_from_json_body(&body),
        "/v1/completions",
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
    async fn completions_route_passes_prompt_to_provider() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1/completions")
            .header("authorization", "Bearer sk-test")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "model": "gpt-4.1",
                    "prompt": "legacy prompt text"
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
        assert!(
            payload["choices"][0]["text"]
                .as_str()
                .unwrap_or_default()
                .contains("legacy prompt text")
        );
    }
}
