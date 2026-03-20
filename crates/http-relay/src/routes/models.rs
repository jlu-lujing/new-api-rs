use super::support::{execute_stub_json_operation_for_provider, infer_provider_kind};
use crate::RelayRouteState;
use axum::{
    extract::{Path, State},
    http::{HeaderMap, Uri},
    response::Response,
};
use kernel::StreamMode;
use provider_core::OperationKind;

pub async fn list_models(
    State(state): State<RelayRouteState>,
    headers: HeaderMap,
    uri: Uri,
) -> Response {
    let provider_kind = infer_provider_kind(&headers, &uri);
    execute_stub_json_operation_for_provider(
        &state,
        provider_kind,
        OperationKind::ListModels,
        "gpt-4.1",
        StreamMode::None,
        "/v1/models",
        &headers,
        &uri,
        &serde_json::json!({}),
    )
    .await
}

pub async fn get_model(
    State(state): State<RelayRouteState>,
    headers: HeaderMap,
    uri: Uri,
    Path(model_id): Path<String>,
) -> Response {
    let provider_kind = infer_provider_kind(&headers, &uri);
    execute_stub_json_operation_for_provider(
        &state,
        provider_kind,
        OperationKind::RetrieveModel,
        &model_id,
        StreamMode::None,
        "/v1/models/:model",
        &headers,
        &uri,
        &serde_json::json!({
            "model": model_id
        }),
    )
    .await
}

#[cfg(test)]
mod tests {
    use crate::routes::support;
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt;

    #[tokio::test]
    async fn list_models_is_openai_shape() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .uri("/v1/models")
            .header("authorization", "Bearer sk-test")
            .body(axum::body::Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn routers_expose_models_endpoints() {
        let app = crate::router_with_state(support::test_state());
        let list_req = Request::builder()
            .uri("/v1/models")
            .header("authorization", "Bearer sk-test")
            .body(axum::body::Body::empty())
            .unwrap();
        let list_resp = app.clone().oneshot(list_req).await.unwrap();
        assert_eq!(list_resp.status(), StatusCode::OK);

        let detail_req = Request::builder()
            .uri("/v1/models/gpt-4.1")
            .header("authorization", "Bearer sk-test")
            .body(axum::body::Body::empty())
            .unwrap();
        let detail_resp = app.oneshot(detail_req).await.unwrap();
        assert_eq!(detail_resp.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn list_models_supports_anthropic_headers() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .uri("/v1/models")
            .header("x-api-key", "anthropic-key")
            .body(axum::body::Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }
}
