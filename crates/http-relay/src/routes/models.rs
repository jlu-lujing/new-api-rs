use super::support::{execute_json_operation_for_provider, infer_provider_kind};
use crate::RelayRouteState;
use axum::{
    extract::{Path, State},
    http::{HeaderMap, Uri},
    response::Response,
};
use kernel::StreamMode;
use provider_core::{OperationKind, ProviderKind};

pub async fn list_models(
    State(state): State<RelayRouteState>,
    headers: HeaderMap,
    uri: Uri,
) -> Response {
    let provider_kind = infer_provider_kind(&headers, &uri);
    execute_json_operation_for_provider(
        &state,
        provider_kind,
        OperationKind::ListModels,
        default_model_for_provider(provider_kind),
        StreamMode::None,
        "/v1/models",
        &headers,
        &uri,
        &serde_json::json!({}),
    )
    .await
}

fn default_model_for_provider(provider_kind: ProviderKind) -> &'static str {
    match provider_kind {
        ProviderKind::Anthropic => "claude-3-7-sonnet",
        ProviderKind::Gemini => "gemini-2.5-pro",
        _ => "gpt-4.1",
    }
}

pub async fn get_model(
    State(state): State<RelayRouteState>,
    headers: HeaderMap,
    uri: Uri,
    Path(model_id): Path<String>,
) -> Response {
    let provider_kind = infer_provider_kind(&headers, &uri);
    execute_json_operation_for_provider(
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
    use serde_json::Value;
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
        assert_eq!(
            response.headers().get("x-relay-route").unwrap(),
            "/v1/models"
        );
        assert_eq!(response.headers().get("x-stream-mode").unwrap(), "none");
        assert_eq!(
            response.headers().get("x-provider-kind").unwrap(),
            "openai_compatible"
        );
        assert_eq!(
            response.headers().get("x-newapi-operation").unwrap(),
            "listmodels"
        );
        assert_eq!(
            response.headers().get("x-newapi-model-requested").unwrap(),
            "gpt-4.1"
        );
        assert_eq!(
            response.headers().get("x-newapi-model-upstream").unwrap(),
            "gpt-4.1"
        );
        assert_eq!(response.headers().get("x-upstream-status").unwrap(), "200");
        assert_eq!(response.headers().get("x-channel-attempt").unwrap(), "1");
        assert_eq!(response.headers().get("x-channel-id").unwrap(), "1");
        assert_eq!(
            response.headers().get("x-channel-name").unwrap(),
            "gpt-4.1-primary"
        );
        assert_eq!(
            response.headers().get("x-channel-base-url").unwrap(),
            "https://primary.invalid"
        );
        assert_eq!(
            response.headers().get("x-provider-request-id").unwrap(),
            "oai_ok_list_1"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["object"], "list");
        assert_eq!(payload["data"][0]["object"], "model");
        assert_eq!(payload["data"][0]["id"], "gpt-4.1");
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
        assert_eq!(
            detail_resp.headers().get("x-relay-route").unwrap(),
            "/v1/models/:model"
        );
        assert_eq!(detail_resp.headers().get("x-stream-mode").unwrap(), "none");
        assert_eq!(
            detail_resp.headers().get("x-provider-kind").unwrap(),
            "openai_compatible"
        );
        assert_eq!(
            detail_resp.headers().get("x-newapi-operation").unwrap(),
            "retrievemodel"
        );
        assert_eq!(
            detail_resp
                .headers()
                .get("x-newapi-model-requested")
                .unwrap(),
            "gpt-4.1"
        );
        assert_eq!(
            detail_resp
                .headers()
                .get("x-newapi-model-upstream")
                .unwrap(),
            "gpt-4.1"
        );
        assert_eq!(
            detail_resp.headers().get("x-provider-request-id").unwrap(),
            "oai_ok_retrieve_1"
        );
        let body = axum::body::to_bytes(detail_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["id"], "gpt-4.1");
        assert_eq!(payload["object"], "model");
        assert_eq!(payload["root"], "gpt-4.1");
        assert_eq!(payload["owned_by"], "openai");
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
        assert_eq!(
            response.headers().get("x-relay-route").unwrap(),
            "/v1/models"
        );
        assert_eq!(response.headers().get("x-stream-mode").unwrap(), "none");
        assert_eq!(
            response.headers().get("x-provider-kind").unwrap(),
            "anthropic"
        );
        assert_eq!(
            response.headers().get("x-newapi-operation").unwrap(),
            "listmodels"
        );
        assert_eq!(
            response.headers().get("x-newapi-model-requested").unwrap(),
            "claude-3-7-sonnet"
        );
        assert_eq!(
            response.headers().get("x-newapi-model-upstream").unwrap(),
            "claude-3-7-sonnet"
        );
        assert_eq!(response.headers().get("x-upstream-status").unwrap(), "200");
        assert_eq!(response.headers().get("x-channel-attempt").unwrap(), "1");
        assert_eq!(response.headers().get("x-channel-id").unwrap(), "1");
        assert_eq!(
            response.headers().get("x-channel-name").unwrap(),
            "claude-3-7-sonnet-primary"
        );
        assert_eq!(
            response.headers().get("x-channel-base-url").unwrap(),
            "https://primary.invalid"
        );
        assert_eq!(
            response.headers().get("x-provider-request-id").unwrap(),
            "anth_ok_claude-3-7-sonnet_1"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["object"], "list");
        assert_eq!(payload["data"][0]["id"], "claude-3-7-sonnet");
    }

    #[tokio::test]
    async fn list_models_supports_gemini_headers() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .uri("/v1/models")
            .header("x-goog-api-key", "gemini-key")
            .body(axum::body::Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers().get("x-relay-route").unwrap(),
            "/v1/models"
        );
        assert_eq!(response.headers().get("x-stream-mode").unwrap(), "none");
        assert_eq!(response.headers().get("x-provider-kind").unwrap(), "gemini");
        assert_eq!(
            response.headers().get("x-newapi-operation").unwrap(),
            "listmodels"
        );
        assert_eq!(
            response.headers().get("x-newapi-model-requested").unwrap(),
            "gemini-2.5-pro"
        );
        assert_eq!(
            response.headers().get("x-newapi-model-upstream").unwrap(),
            "gemini-2.5-pro"
        );
        assert_eq!(response.headers().get("x-upstream-status").unwrap(), "200");
        assert_eq!(response.headers().get("x-channel-attempt").unwrap(), "1");
        assert_eq!(response.headers().get("x-channel-id").unwrap(), "1");
        assert_eq!(
            response.headers().get("x-channel-name").unwrap(),
            "gemini-2.5-pro-primary"
        );
        assert_eq!(
            response.headers().get("x-channel-base-url").unwrap(),
            "https://primary.invalid"
        );
        assert_eq!(
            response.headers().get("x-provider-request-id").unwrap(),
            "gem_ok_gemini-2.5-pro_1"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["object"], "list");
        assert_eq!(payload["data"][0]["id"], "gemini-2.5-pro");
        assert_eq!(payload["data"].as_array().map(Vec::len), Some(1));
    }

    #[tokio::test]
    async fn model_detail_supports_anthropic_headers() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .uri("/v1/models/claude-3-7-sonnet")
            .header("x-api-key", "anthropic-key")
            .body(axum::body::Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers().get("x-relay-route").unwrap(),
            "/v1/models/:model"
        );
        assert_eq!(response.headers().get("x-stream-mode").unwrap(), "none");
        assert_eq!(
            response.headers().get("x-provider-kind").unwrap(),
            "anthropic"
        );
        assert_eq!(response.headers().get("x-upstream-status").unwrap(), "200");
        assert_eq!(
            response.headers().get("x-newapi-operation").unwrap(),
            "retrievemodel"
        );
        assert_eq!(
            response.headers().get("x-newapi-model-requested").unwrap(),
            "claude-3-7-sonnet"
        );
        assert_eq!(
            response.headers().get("x-newapi-model-upstream").unwrap(),
            "claude-3-7-sonnet"
        );
        assert_eq!(response.headers().get("x-channel-attempt").unwrap(), "1");
        assert_eq!(response.headers().get("x-channel-id").unwrap(), "1");
        assert_eq!(
            response.headers().get("x-channel-name").unwrap(),
            "claude-3-7-sonnet-primary"
        );
        assert_eq!(
            response.headers().get("x-channel-base-url").unwrap(),
            "https://primary.invalid"
        );
        assert_eq!(
            response.headers().get("x-provider-request-id").unwrap(),
            "anth_ok_claude-3-7-sonnet_1"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["id"], "claude-3-7-sonnet");
        assert_eq!(payload["object"], "model");
        assert_eq!(payload["provider"], "anthropic");
        assert_eq!(payload["owned_by"], "anthropic");
    }

    #[tokio::test]
    async fn model_detail_supports_gemini_headers() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .uri("/v1/models/gemini-2.5-pro")
            .header("x-goog-api-key", "gemini-key")
            .body(axum::body::Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers().get("x-relay-route").unwrap(),
            "/v1/models/:model"
        );
        assert_eq!(response.headers().get("x-stream-mode").unwrap(), "none");
        assert_eq!(response.headers().get("x-provider-kind").unwrap(), "gemini");
        assert_eq!(response.headers().get("x-upstream-status").unwrap(), "200");
        assert_eq!(
            response.headers().get("x-newapi-operation").unwrap(),
            "retrievemodel"
        );
        assert_eq!(
            response.headers().get("x-newapi-model-requested").unwrap(),
            "gemini-2.5-pro"
        );
        assert_eq!(
            response.headers().get("x-newapi-model-upstream").unwrap(),
            "gemini-2.5-pro"
        );
        assert_eq!(response.headers().get("x-channel-attempt").unwrap(), "1");
        assert_eq!(response.headers().get("x-channel-id").unwrap(), "1");
        assert_eq!(
            response.headers().get("x-channel-name").unwrap(),
            "gemini-2.5-pro-primary"
        );
        assert_eq!(
            response.headers().get("x-channel-base-url").unwrap(),
            "https://primary.invalid"
        );
        assert_eq!(
            response.headers().get("x-provider-request-id").unwrap(),
            "gem_ok_gemini-2.5-pro_1"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["id"], "gemini-2.5-pro");
        assert_eq!(payload["object"], "model");
        assert_eq!(payload["provider"], "gemini");
        assert_eq!(payload["owned_by"], "google");
    }

    #[tokio::test]
    async fn model_detail_openai_not_found_preserves_error_contract() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .uri("/v1/models/gpt-4.1-status-404")
            .header("authorization", "Bearer sk-test")
            .body(axum::body::Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        assert_eq!(
            response.headers().get("x-relay-route").unwrap(),
            "/v1/models/:model"
        );
        assert_eq!(response.headers().get("x-stream-mode").unwrap(), "none");
        assert_eq!(
            response.headers().get("x-provider-kind").unwrap(),
            "openai_compatible"
        );
        assert_eq!(
            response.headers().get("x-provider-code").unwrap(),
            "model_not_found"
        );
        assert_eq!(
            response.headers().get("x-provider-type").unwrap(),
            "invalid_request_error"
        );
        assert_eq!(response.headers().get("x-provider-param").unwrap(), "model");
        assert_eq!(response.headers().get("x-upstream-status").unwrap(), "404");
        assert_eq!(
            response.headers().get("x-provider-request-id").unwrap(),
            "oai_req_404"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1/models/:model");
        assert_eq!(payload["error"]["stream_mode"], "none");
        assert_eq!(payload["error"]["type"], "not_found_error");
        assert_eq!(payload["error"]["code"], "model_not_found");
        assert_eq!(payload["error"]["provider_kind"], "openai_compatible");
        assert_eq!(payload["error"]["provider_type"], "invalid_request_error");
        assert_eq!(payload["error"]["provider_param"], "model");
        assert_eq!(payload["error"]["provider_request_id"], "oai_req_404");
        assert_eq!(payload["error"]["upstream_status"], 404);
        assert_eq!(
            payload["error"]["provider_error"]["error"]["type"],
            "invalid_request_error"
        );
        assert_eq!(
            payload["error"]["provider_error"]["error"]["code"],
            "model_not_found"
        );
    }

    #[tokio::test]
    async fn model_detail_anthropic_not_found_preserves_error_contract() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .uri("/v1/models/claude-3-status-404")
            .header("x-api-key", "anthropic-key")
            .body(axum::body::Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        assert_eq!(
            response.headers().get("x-relay-route").unwrap(),
            "/v1/models/:model"
        );
        assert_eq!(response.headers().get("x-stream-mode").unwrap(), "none");
        assert_eq!(
            response.headers().get("x-provider-kind").unwrap(),
            "anthropic"
        );
        assert_eq!(
            response.headers().get("x-provider-code").unwrap(),
            "model_not_found"
        );
        assert_eq!(
            response.headers().get("x-provider-type").unwrap(),
            "not_found_error"
        );
        assert_eq!(response.headers().get("x-provider-param").unwrap(), "model");
        assert_eq!(response.headers().get("x-upstream-status").unwrap(), "404");
        assert_eq!(
            response.headers().get("x-provider-request-id").unwrap(),
            "anth_req_404"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1/models/:model");
        assert_eq!(payload["error"]["stream_mode"], "none");
        assert_eq!(payload["error"]["type"], "not_found_error");
        assert_eq!(payload["error"]["code"], "model_not_found");
        assert_eq!(payload["error"]["provider_kind"], "anthropic");
        assert_eq!(payload["error"]["provider_type"], "not_found_error");
        assert_eq!(payload["error"]["provider_param"], "model");
        assert_eq!(payload["error"]["provider_request_id"], "anth_req_404");
        assert_eq!(payload["error"]["upstream_status"], 404);
        assert_eq!(
            payload["error"]["provider_error"]["error"]["type"],
            "not_found_error"
        );
    }

    #[tokio::test]
    async fn model_detail_gemini_not_found_preserves_error_contract() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .uri("/v1/models/gemini-2.5-pro-status-404")
            .header("x-goog-api-key", "gemini-key")
            .body(axum::body::Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        assert_eq!(
            response.headers().get("x-relay-route").unwrap(),
            "/v1/models/:model"
        );
        assert_eq!(response.headers().get("x-stream-mode").unwrap(), "none");
        assert_eq!(response.headers().get("x-provider-kind").unwrap(), "gemini");
        assert_eq!(
            response.headers().get("x-provider-code").unwrap(),
            "model_not_found"
        );
        assert_eq!(
            response.headers().get("x-provider-type").unwrap(),
            "not_found"
        );
        assert_eq!(response.headers().get("x-upstream-status").unwrap(), "404");
        assert_eq!(
            response.headers().get("x-provider-request-id").unwrap(),
            "gem_req_404"
        );
        assert!(response.headers().get("x-provider-param").is_none());
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1/models/:model");
        assert_eq!(payload["error"]["stream_mode"], "none");
        assert_eq!(payload["error"]["type"], "not_found_error");
        assert_eq!(payload["error"]["code"], "model_not_found");
        assert_eq!(payload["error"]["provider_kind"], "gemini");
        assert_eq!(payload["error"]["provider_type"], "not_found");
        assert!(payload["error"]["provider_param"].is_null());
        assert_eq!(payload["error"]["provider_request_id"], "gem_req_404");
        assert_eq!(payload["error"]["upstream_status"], 404);
        assert_eq!(
            payload["error"]["provider_error"]["error"]["status"],
            "NOT_FOUND"
        );
        assert_eq!(
            payload["error"]["provider_error"]["error"]["details"][0]["resourceType"],
            "model"
        );
    }
}
