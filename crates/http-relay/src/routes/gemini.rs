use super::support::execute_json_operation_for_provider;
use crate::RelayRouteState;
use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, Uri},
    response::Response,
};
use kernel::StreamMode;
use provider_core::{OperationKind, ProviderKind};
use serde_json::Value;

pub async fn list_gemini_models(
    State(state): State<RelayRouteState>,
    headers: HeaderMap,
    uri: Uri,
) -> Response {
    execute_json_operation_for_provider(
        &state,
        ProviderKind::Gemini,
        OperationKind::ListModels,
        "gemini-2.5-pro",
        StreamMode::None,
        "/v1beta/models",
        &headers,
        &uri,
        &serde_json::json!({}),
    )
    .await
}

pub async fn relay_gemini_model_path(
    State(state): State<RelayRouteState>,
    headers: HeaderMap,
    uri: Uri,
    Path(path): Path<String>,
    Json(body): Json<Value>,
) -> Response {
    let model = path
        .split(':')
        .next()
        .unwrap_or("gemini-2.5-pro")
        .trim_start_matches("models/")
        .to_string();
    let operation = gemini_operation_for_path(&path);
    let stream_mode = gemini_stream_mode_for_path(&path);

    execute_json_operation_for_provider(
        &state,
        ProviderKind::Gemini,
        operation,
        &model,
        stream_mode,
        "/v1beta/models/*path",
        &headers,
        &uri,
        &body,
    )
    .await
}

fn gemini_operation_for_path(path: &str) -> OperationKind {
    let suffix = path.split(':').nth(1).unwrap_or_default();
    match suffix {
        "generateContent" | "streamGenerateContent" => OperationKind::ChatCompletions,
        "embedContent" => OperationKind::Embeddings,
        _ => OperationKind::Responses,
    }
}

fn gemini_stream_mode_for_path(path: &str) -> StreamMode {
    let suffix = path.split(':').nth(1).unwrap_or_default();
    if suffix == "streamGenerateContent" {
        StreamMode::Sse
    } else {
        StreamMode::None
    }
}

#[cfg(test)]
mod tests {
    use super::{gemini_operation_for_path, gemini_stream_mode_for_path};
    use crate::routes::support;
    use async_trait::async_trait;
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use domain_billing::SubscriptionFundingRepository;
    use kernel::StreamMode;
    use provider_core::OperationKind;
    use serde_json::Value;
    use std::sync::Arc;
    use tower::ServiceExt;

    fn sse_event_json(payload: &str, event_name: &str) -> Value {
        for block in payload.split("\n\n") {
            let mut event = None;
            let mut data = None;
            for line in block.lines() {
                if let Some(value) = line.strip_prefix("event: ") {
                    event = Some(value);
                } else if let Some(value) = line.strip_prefix("data: ") {
                    data = Some(value);
                }
            }
            if event == Some(event_name) {
                if let Some(data) = data {
                    return serde_json::from_str(data).unwrap();
                }
            }
        }
        panic!("event not found: {event_name}");
    }

    fn sse_has_done(payload: &str) -> bool {
        payload
            .split("\n\n")
            .any(|block| block.lines().any(|line| line.trim() == "data: [DONE]"))
    }

    #[derive(Default)]
    struct MockSubscriptionFunding;

    #[async_trait]
    impl SubscriptionFundingRepository for MockSubscriptionFunding {
        async fn reserve_subscription(
            &self,
            _actor_id: kernel::ActorId,
            _request_id: &str,
            amount: i64,
        ) -> kernel::AppResult<Option<i64>> {
            Ok(Some(amount))
        }

        async fn settle_subscription_delta(
            &self,
            _actor_id: kernel::ActorId,
            _request_id: &str,
            _delta: i64,
        ) -> kernel::AppResult<()> {
            Ok(())
        }

        async fn refund_subscription(
            &self,
            _actor_id: kernel::ActorId,
            _request_id: &str,
        ) -> kernel::AppResult<()> {
            Ok(())
        }
    }

    #[tokio::test]
    async fn gemini_generate_content_route_passes_contents_payload_to_provider() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1beta/models/gemini-2.5-pro:generateContent")
            .header("x-goog-api-key", "gemini-key")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "contents": [{"parts": [{"text": "gemini route text"}]}]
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
        assert_eq!(payload["modelVersion"], "gemini-2.5-pro");
        assert_eq!(payload["candidates"][0]["finishReason"], "STOP");
        assert_eq!(
            payload["candidates"][0]["content"]["parts"][0]["text"],
            "gemini completion for gemini route text"
        );
        assert_eq!(
            payload["usageMetadata"]["promptTokenCount"].as_u64(),
            Some("gemini route text".len() as u64)
        );
        assert!(
            payload["usageMetadata"]["candidatesTokenCount"]
                .as_u64()
                .unwrap_or_default()
                > 0
        );
    }

    #[tokio::test]
    async fn gemini_generate_content_success_includes_billing_and_context_headers() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1beta/models/gemini-2.5-pro:generateContent")
            .header("authorization", "Bearer sk-test")
            .header("x-goog-api-key", "gemini-key")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "contents": [{"parts": [{"text": "gemini route text"}]}]
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers().get("x-relay-route").unwrap(),
            "/v1beta/models/*path"
        );
        assert_eq!(response.headers().get("x-stream-mode").unwrap(), "none");
        assert_eq!(response.headers().get("x-provider-kind").unwrap(), "gemini");
        assert_eq!(
            response.headers().get("x-newapi-operation").unwrap(),
            "chatcompletions"
        );
        assert_eq!(
            response.headers().get("x-newapi-model-requested").unwrap(),
            "gemini-2.5-pro"
        );
        assert_eq!(
            response.headers().get("x-newapi-model-upstream").unwrap(),
            "gemini-2.5-pro"
        );
        assert_eq!(
            response.headers().get("x-provider-request-id").unwrap(),
            "gem_ok_gemini-2.5-pro_1"
        );
        assert_eq!(
            response.headers().get("x-channel-base-url").unwrap(),
            "https://primary.invalid"
        );
        assert_eq!(
            response.headers().get("x-billing-source").unwrap(),
            "wallet"
        );
        assert_eq!(
            response.headers().get("x-billing-state").unwrap(),
            "settled"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["modelVersion"], "gemini-2.5-pro");
        assert_eq!(payload["candidates"][0]["finishReason"], "STOP");
        assert_eq!(
            payload["candidates"][0]["content"]["parts"][0]["text"],
            "gemini completion for gemini route text"
        );
        assert_eq!(
            payload["usageMetadata"]["promptTokenCount"].as_u64(),
            Some("gemini route text".len() as u64)
        );
        assert!(
            payload["usageMetadata"]["candidatesTokenCount"]
                .as_u64()
                .unwrap_or_default()
                > 0
        );
    }

    #[tokio::test]
    async fn gemini_embed_content_route_passes_input_payload_to_provider() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1beta/models/text-embedding-004:embedContent")
            .header("x-goog-api-key", "gemini-key")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "input": "embed me"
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
        assert_eq!(
            payload["embedding"]["values"][0].as_f64(),
            Some(0.800000011920929)
        );
    }

    #[tokio::test]
    async fn gemini_list_route_returns_success() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("GET")
            .uri("/v1beta/models?key=gemini-key")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers().get("x-relay-route").unwrap(),
            "/v1beta/models"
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
        assert_eq!(
            response.headers().get("x-provider-request-id").unwrap(),
            "gem_ok_gemini-2.5-pro_1"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["object"], "list");
        assert_eq!(payload["data"][0]["object"], "model");
        assert_eq!(payload["data"][0]["id"], "gemini-2.5-pro");
        assert_eq!(payload["data"].as_array().map(Vec::len), Some(1));
    }

    #[tokio::test]
    async fn gemini_stream_generate_content_route_returns_event_stream() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1beta/models/gemini-2.5-pro:streamGenerateContent")
            .header("x-goog-api-key", "gemini-key")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "contents": [{"parts": [{"text": "gemini stream text"}]}]
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response
                .headers()
                .get(axum::http::header::CONTENT_TYPE)
                .unwrap(),
            "text/event-stream"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload = String::from_utf8(body.to_vec()).unwrap();
        let message = sse_event_json(&payload, "message");
        assert_eq!(
            message["candidates"][0]["content"]["parts"][0]["text"],
            "gemini completion for gemini stream text"
        );
        assert_eq!(
            message["usageMetadata"]["promptTokenCount"].as_u64(),
            Some("gemini stream text".len() as u64)
        );
        assert!(
            message["usageMetadata"]["totalTokenCount"]
                .as_u64()
                .unwrap_or_default()
                > 0
        );
        assert!(sse_has_done(&payload));
    }

    #[tokio::test]
    async fn gemini_stream_success_includes_billing_and_context_headers() {
        let app = crate::router_with_state(crate::RelayRouteState {
            subscription_funding_repo: Some(Arc::new(MockSubscriptionFunding)),
            ..support::test_state()
        });
        let request = Request::builder()
            .method("POST")
            .uri("/v1beta/models/gemini-2.5-pro:streamGenerateContent")
            .header("authorization", "Bearer sk-test")
            .header("x-billing-preference", "subscription_only")
            .header("x-goog-api-key", "gemini-key")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "contents": [{"parts": [{"text": "gemini stream text"}]}]
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers().get("x-relay-route").unwrap(),
            "/v1beta/models/*path"
        );
        assert_eq!(response.headers().get("x-stream-mode").unwrap(), "sse");
        assert_eq!(response.headers().get("x-provider-kind").unwrap(), "gemini");
        assert_eq!(
            response.headers().get("x-newapi-operation").unwrap(),
            "chatcompletions"
        );
        assert_eq!(
            response.headers().get("x-newapi-model-requested").unwrap(),
            "gemini-2.5-pro"
        );
        assert_eq!(
            response.headers().get("x-newapi-model-upstream").unwrap(),
            "gemini-2.5-pro"
        );
        assert_eq!(
            response.headers().get("x-provider-request-id").unwrap(),
            "gem_ok_gemini-2.5-pro_1"
        );
        assert_eq!(
            response.headers().get("x-channel-base-url").unwrap(),
            "https://primary.invalid"
        );
        assert_eq!(
            response.headers().get("x-billing-source").unwrap(),
            "subscription"
        );
        assert_eq!(
            response.headers().get("x-billing-state").unwrap(),
            "settled"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload = String::from_utf8(body.to_vec()).unwrap();
        let message = sse_event_json(&payload, "message");
        assert_eq!(
            message["candidates"][0]["content"]["parts"][0]["text"],
            "gemini completion for gemini stream text"
        );
        assert_eq!(
            message["usageMetadata"]["promptTokenCount"].as_u64(),
            Some("gemini stream text".len() as u64)
        );
        assert!(
            message["usageMetadata"]["totalTokenCount"]
                .as_u64()
                .unwrap_or_default()
                > 0
        );
        assert!(sse_has_done(&payload));
    }

    #[tokio::test]
    async fn gemini_route_maps_provider_errors_into_stable_contract() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1beta/models/gemini-2.5-pro-status-403:generateContent")
            .header("x-goog-api-key", "gemini-key")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "contents": [{"parts": [{"text": "gemini route text"}]}]
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        assert_eq!(
            response.headers().get("x-provider-type").unwrap(),
            "permission_error"
        );
        assert_eq!(response.headers().get("x-provider-param").unwrap(), "key");
        assert_eq!(response.headers().get("x-upstream-status").unwrap(), "403");
        assert_eq!(
            response.headers().get("x-provider-request-id").unwrap(),
            "gem_req_403"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1beta/models/*path");
        assert_eq!(payload["error"]["stream_mode"], "none");
        assert_eq!(payload["error"]["type"], "permission_error");
        assert_eq!(payload["error"]["code"], "permission_denied");
        assert_eq!(payload["error"]["provider_kind"], "gemini");
        assert_eq!(payload["error"]["provider_type"], "permission_error");
        assert_eq!(
            payload["error"]["provider_message"],
            "simulated gemini forbidden"
        );
        assert_eq!(payload["error"]["provider_param"], "key");
        assert_eq!(payload["error"]["provider_request_id"], "gem_req_403");
        assert_eq!(payload["error"]["provider_error"]["error"]["code"], 403);
        assert_eq!(
            payload["error"]["provider_error"]["error"]["status"],
            "PERMISSION_DENIED"
        );
        assert_eq!(
            payload["error"]["provider_error"]["error"]["details"][0]["metadata"]["parameter"],
            "key"
        );
        assert_eq!(
            payload["error"]["provider_error"]["request_id"],
            "gem_req_403"
        );
        assert_eq!(
            payload["error"]["provider_error"]["error"]["status"],
            "PERMISSION_DENIED"
        );
        assert_eq!(
            payload["error"]["provider_error"]["error"]["details"][0]["metadata"]["parameter"],
            "key"
        );
    }

    #[tokio::test]
    async fn gemini_route_maps_rate_limit_errors_into_stable_contract() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1beta/models/gemini-2.5-pro-status-429:generateContent")
            .header("x-goog-api-key", "gemini-key")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "contents": [{"parts": [{"text": "gemini route text"}]}]
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(
            response.headers().get("x-provider-type").unwrap(),
            "resource_exhausted"
        );
        assert_eq!(
            response.headers().get("x-provider-message").unwrap(),
            "simulated gemini rate limit"
        );
        assert_eq!(response.headers().get("x-provider-param").unwrap(), "key");
        assert_eq!(response.headers().get("x-upstream-status").unwrap(), "429");
        assert_eq!(
            response.headers().get("x-provider-request-id").unwrap(),
            "gem_req_429"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1beta/models/*path");
        assert_eq!(payload["error"]["stream_mode"], "none");
        assert_eq!(payload["error"]["type"], "rate_limit_error");
        assert_eq!(payload["error"]["code"], "rate_limit_exceeded");
        assert_eq!(payload["error"]["provider_kind"], "gemini");
        assert_eq!(payload["error"]["provider_type"], "resource_exhausted");
        assert_eq!(
            payload["error"]["provider_message"],
            "simulated gemini rate limit"
        );
        assert_eq!(payload["error"]["provider_param"], "key");
        assert_eq!(payload["error"]["provider_request_id"], "gem_req_429");
        assert_eq!(
            payload["error"]["provider_error"]["error"]["status"],
            "RESOURCE_EXHAUSTED"
        );
    }

    #[tokio::test]
    async fn gemini_route_maps_upstream_failure_into_stable_contract() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1beta/models/gemini-2.5-pro-status-500:generateContent")
            .header("x-goog-api-key", "gemini-key")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "contents": [{"parts": [{"text": "gemini route text"}]}]
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(
            response.headers().get("x-provider-type").unwrap(),
            "server_error"
        );
        assert_eq!(
            response.headers().get("x-provider-message").unwrap(),
            "simulated gemini upstream failure"
        );
        assert_eq!(response.headers().get("x-upstream-status").unwrap(), "500");
        assert_eq!(
            response.headers().get("x-provider-request-id").unwrap(),
            "gem_req_500"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1beta/models/*path");
        assert_eq!(payload["error"]["stream_mode"], "none");
        assert_eq!(payload["error"]["type"], "server_error");
        assert_eq!(payload["error"]["code"], "upstream_5xx");
        assert_eq!(payload["error"]["provider_kind"], "gemini");
        assert_eq!(payload["error"]["provider_type"], "server_error");
        assert_eq!(
            payload["error"]["provider_message"],
            "simulated gemini upstream failure"
        );
        assert_eq!(payload["error"]["provider_request_id"], "gem_req_500");
        assert_eq!(
            payload["error"]["provider_error"]["error"]["status"],
            "INTERNAL"
        );
    }

    #[tokio::test]
    async fn gemini_route_maps_bad_request_errors_into_stable_contract() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1beta/models/gemini-2.5-pro-status-400:generateContent")
            .header("x-goog-api-key", "gemini-key")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "contents": [{"parts": [{"text": "gemini route text"}]}]
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        assert_eq!(
            response.headers().get("x-provider-request-id").unwrap(),
            "gem_req_400"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1beta/models/*path");
        assert_eq!(payload["error"]["stream_mode"], "none");
        assert_eq!(payload["error"]["type"], "invalid_request_error");
        assert_eq!(payload["error"]["code"], "invalid_request");
        assert_eq!(payload["error"]["provider_kind"], "gemini");
        assert_eq!(payload["error"]["provider_type"], "invalid_argument");
        assert_eq!(
            payload["error"]["provider_message"],
            "simulated gemini bad request"
        );
        assert_eq!(payload["error"]["provider_param"], "contents");
        assert_eq!(payload["error"]["provider_request_id"], "gem_req_400");
        assert_eq!(payload["error"]["provider_error"]["error"]["code"], 400);
        assert_eq!(
            payload["error"]["provider_error"]["error"]["status"],
            "INVALID_ARGUMENT"
        );
        assert_eq!(
            payload["error"]["provider_error"]["error"]["details"][0]["fieldViolations"][0]["field"],
            "contents"
        );
        assert_eq!(
            payload["error"]["provider_error"]["error"]["status"],
            "INVALID_ARGUMENT"
        );
        assert_eq!(
            payload["error"]["provider_error"]["error"]["details"][0]["fieldViolations"][0]["field"],
            "contents"
        );
    }

    #[tokio::test]
    async fn gemini_route_maps_not_found_errors_into_stable_contract() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1beta/models/gemini-2.5-pro-status-404:generateContent")
            .header("x-goog-api-key", "gemini-key")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "contents": [{"parts": [{"text": "gemini route text"}]}]
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        assert_eq!(
            response.headers().get("x-provider-request-id").unwrap(),
            "gem_req_404"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1beta/models/*path");
        assert_eq!(payload["error"]["stream_mode"], "none");
        assert_eq!(payload["error"]["type"], "not_found_error");
        assert_eq!(payload["error"]["code"], "model_not_found");
        assert_eq!(payload["error"]["provider_kind"], "gemini");
        assert_eq!(payload["error"]["provider_type"], "not_found");
        assert_eq!(
            payload["error"]["provider_message"],
            "simulated gemini model missing"
        );
        assert_eq!(payload["error"]["provider_request_id"], "gem_req_404");
        assert_eq!(
            payload["error"]["provider_error"]["error"]["status"],
            "NOT_FOUND"
        );
    }

    #[tokio::test]
    async fn gemini_stream_route_interrupts_with_error_event() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1beta/models/gemini-2.5-pro-stream-interrupted:streamGenerateContent")
            .header("x-goog-api-key", "gemini-key")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "contents": [{"parts": [{"text": "gemini stream text"}]}]
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload = String::from_utf8(body.to_vec()).unwrap();
        let message = sse_event_json(&payload, "message");
        assert!(
            message["usageMetadata"]["totalTokenCount"]
                .as_u64()
                .unwrap_or_default()
                > 0
        );
        let error = sse_event_json(&payload, "error");
        assert_eq!(error["error"]["status"], "INTERNAL");
        assert_eq!(error["error"]["message"], "upstream stream interrupted");
        assert_eq!(error["error"]["details"][0]["reason"], "STREAM_INTERRUPTED");
        assert_eq!(
            error["request_id"],
            "gem_ok_gemini-2.5-pro-stream-interrupted_1"
        );
    }

    #[tokio::test]
    async fn gemini_stream_permission_error_returns_json_error_contract() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1beta/models/gemini-2.5-pro-status-403:streamGenerateContent")
            .header("x-goog-api-key", "gemini-key")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "contents": [{"parts": [{"text": "gemini route text"}]}]
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        assert_eq!(
            response
                .headers()
                .get(axum::http::header::CONTENT_TYPE)
                .unwrap(),
            "application/json"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1beta/models/*path");
        assert_eq!(payload["error"]["stream_mode"], "sse");
        assert_eq!(payload["error"]["type"], "permission_error");
        assert_eq!(payload["error"]["code"], "permission_denied");
        assert_eq!(payload["error"]["provider_kind"], "gemini");
        assert_eq!(payload["error"]["provider_request_id"], "gem_req_403");
        assert_eq!(payload["error"]["provider_error"]["error"]["code"], 403);
        assert_eq!(
            payload["error"]["provider_error"]["error"]["status"],
            "PERMISSION_DENIED"
        );
    }

    #[tokio::test]
    async fn gemini_stream_upstream_failure_returns_json_error_contract() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1beta/models/gemini-2.5-pro-status-500:streamGenerateContent")
            .header("x-goog-api-key", "gemini-key")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "contents": [{"parts": [{"text": "gemini route text"}]}]
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(
            response
                .headers()
                .get(axum::http::header::CONTENT_TYPE)
                .unwrap(),
            "application/json"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1beta/models/*path");
        assert_eq!(payload["error"]["stream_mode"], "sse");
        assert_eq!(payload["error"]["type"], "server_error");
        assert_eq!(payload["error"]["code"], "upstream_5xx");
        assert_eq!(payload["error"]["provider_kind"], "gemini");
        assert_eq!(payload["error"]["provider_request_id"], "gem_req_500");
        assert_eq!(payload["error"]["provider_error"]["error"]["code"], 500);
        assert_eq!(
            payload["error"]["provider_error"]["error"]["status"],
            "INTERNAL"
        );
    }

    #[tokio::test]
    async fn gemini_stream_permission_error_includes_subscription_billing_headers() {
        let app = crate::router_with_state(crate::RelayRouteState {
            subscription_funding_repo: Some(Arc::new(MockSubscriptionFunding)),
            ..support::test_state()
        });
        let request = Request::builder()
            .method("POST")
            .uri("/v1beta/models/gemini-2.5-pro-status-403:streamGenerateContent")
            .header("authorization", "Bearer sk-test")
            .header("x-billing-preference", "subscription_only")
            .header("x-goog-api-key", "gemini-key")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "contents": [{"parts": [{"text": "gemini route text"}]}]
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        assert_eq!(
            response
                .headers()
                .get(axum::http::header::CONTENT_TYPE)
                .unwrap(),
            "application/json"
        );
        assert_eq!(
            response.headers().get("x-billing-source").unwrap(),
            "subscription"
        );
        assert_eq!(
            response.headers().get("x-billing-state").unwrap(),
            "refunded"
        );
        assert_eq!(
            response.headers().get("x-billing-terminal").unwrap(),
            "true"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1beta/models/*path");
        assert_eq!(payload["error"]["stream_mode"], "sse");
        assert_eq!(payload["error"]["provider_request_id"], "gem_req_403");
        assert_eq!(payload["error"]["provider_error"]["error"]["code"], 403);
        assert_eq!(
            payload["error"]["provider_error"]["error"]["status"],
            "PERMISSION_DENIED"
        );
        assert_eq!(
            payload["error"]["provider_error"]["error"]["details"][0]["metadata"]["parameter"],
            "key"
        );
    }

    #[tokio::test]
    async fn gemini_stream_permission_error_includes_wallet_billing_headers() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1beta/models/gemini-2.5-pro-status-403:streamGenerateContent")
            .header("authorization", "Bearer sk-test")
            .header("x-goog-api-key", "gemini-key")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "contents": [{"parts": [{"text": "gemini route text"}]}]
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        assert_eq!(
            response
                .headers()
                .get(axum::http::header::CONTENT_TYPE)
                .unwrap(),
            "application/json"
        );
        assert_eq!(
            response.headers().get("x-billing-source").unwrap(),
            "wallet"
        );
        assert_eq!(
            response.headers().get("x-billing-state").unwrap(),
            "refunded"
        );
        assert_eq!(
            response.headers().get("x-billing-terminal").unwrap(),
            "true"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1beta/models/*path");
        assert_eq!(payload["error"]["stream_mode"], "sse");
        assert_eq!(payload["error"]["provider_request_id"], "gem_req_403");
        assert_eq!(payload["error"]["provider_error"]["error"]["code"], 403);
        assert_eq!(
            payload["error"]["provider_error"]["error"]["status"],
            "PERMISSION_DENIED"
        );
        assert_eq!(
            payload["error"]["provider_error"]["error"]["details"][0]["metadata"]["parameter"],
            "key"
        );
    }

    #[tokio::test]
    async fn gemini_stream_upstream_failure_includes_subscription_billing_headers() {
        let app = crate::router_with_state(crate::RelayRouteState {
            subscription_funding_repo: Some(Arc::new(MockSubscriptionFunding)),
            ..support::test_state()
        });
        let request = Request::builder()
            .method("POST")
            .uri("/v1beta/models/gemini-2.5-pro-status-500:streamGenerateContent")
            .header("authorization", "Bearer sk-test")
            .header("x-billing-preference", "subscription_only")
            .header("x-goog-api-key", "gemini-key")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "contents": [{"parts": [{"text": "gemini route text"}]}]
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(
            response
                .headers()
                .get(axum::http::header::CONTENT_TYPE)
                .unwrap(),
            "application/json"
        );
        assert_eq!(
            response.headers().get("x-billing-source").unwrap(),
            "subscription"
        );
        assert_eq!(
            response.headers().get("x-billing-state").unwrap(),
            "refunded"
        );
        assert_eq!(
            response.headers().get("x-billing-terminal").unwrap(),
            "true"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1beta/models/*path");
        assert_eq!(payload["error"]["stream_mode"], "sse");
        assert_eq!(payload["error"]["provider_request_id"], "gem_req_500");
        assert_eq!(payload["error"]["provider_error"]["error"]["code"], 500);
        assert_eq!(
            payload["error"]["provider_error"]["error"]["status"],
            "INTERNAL"
        );
    }

    #[tokio::test]
    async fn gemini_stream_upstream_failure_includes_wallet_billing_headers() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1beta/models/gemini-2.5-pro-status-500:streamGenerateContent")
            .header("authorization", "Bearer sk-test")
            .header("x-goog-api-key", "gemini-key")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "contents": [{"parts": [{"text": "gemini route text"}]}]
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(
            response
                .headers()
                .get(axum::http::header::CONTENT_TYPE)
                .unwrap(),
            "application/json"
        );
        assert_eq!(
            response.headers().get("x-billing-source").unwrap(),
            "wallet"
        );
        assert_eq!(
            response.headers().get("x-billing-state").unwrap(),
            "refunded"
        );
        assert_eq!(
            response.headers().get("x-billing-terminal").unwrap(),
            "true"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1beta/models/*path");
        assert_eq!(payload["error"]["stream_mode"], "sse");
        assert_eq!(payload["error"]["provider_request_id"], "gem_req_500");
        assert_eq!(payload["error"]["provider_error"]["error"]["code"], 500);
        assert_eq!(
            payload["error"]["provider_error"]["error"]["status"],
            "INTERNAL"
        );
    }

    #[test]
    fn gemini_path_maps_to_operation_kind() {
        assert_eq!(
            gemini_operation_for_path("gemini-2.5-pro:generateContent"),
            OperationKind::ChatCompletions
        );
        assert_eq!(
            gemini_operation_for_path("gemini-2.5-pro:streamGenerateContent"),
            OperationKind::ChatCompletions
        );
        assert_eq!(
            gemini_operation_for_path("text-embedding-004:embedContent"),
            OperationKind::Embeddings
        );
        assert_eq!(
            gemini_operation_for_path("gemini-2.5-pro:anythingElse"),
            OperationKind::Responses
        );
    }

    #[test]
    fn gemini_path_maps_stream_mode() {
        assert_eq!(
            gemini_stream_mode_for_path("gemini-2.5-pro:streamGenerateContent"),
            StreamMode::Sse
        );
        assert_eq!(
            gemini_stream_mode_for_path("gemini-2.5-pro:generateContent"),
            StreamMode::None
        );
    }
}
