use super::support::{
    execute_json_operation_for_provider, invalid_request_response, stream_mode_from_json_body,
};
use crate::RelayRouteState;
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, Uri},
    response::Response,
};
use provider_core::{OperationKind, ProviderKind};
use serde_json::Value;

pub async fn create_message(
    State(state): State<RelayRouteState>,
    headers: HeaderMap,
    uri: Uri,
    Json(body): Json<Value>,
) -> Response {
    let Some(model) = body.get("model").and_then(Value::as_str) else {
        return invalid_request_response(&state, "/v1/messages", "missing `model`");
    };
    execute_json_operation_for_provider(
        &state,
        ProviderKind::Anthropic,
        OperationKind::Messages,
        model,
        stream_mode_from_json_body(&body),
        "/v1/messages",
        &headers,
        &uri,
        &body,
    )
    .await
}

#[cfg(test)]
mod tests {
    use crate::routes::support;
    use async_trait::async_trait;
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use domain_billing::SubscriptionFundingRepository;
    use serde_json::Value;
    use tower::ServiceExt;

    fn sse_event_json(payload: &str, event_name: &str) -> Value {
        let mut current_event = None::<String>;
        for block in payload.split("\n\n") {
            let mut event = None;
            let mut data = None;
            for line in block.lines() {
                if let Some(value) = line.strip_prefix("event: ") {
                    event = Some(value.to_string());
                } else if let Some(value) = line.strip_prefix("data: ") {
                    data = Some(value);
                }
            }
            if let Some(found) = event {
                current_event = Some(found.clone());
                if found == event_name {
                    if let Some(data) = data {
                        return serde_json::from_str(data).unwrap();
                    }
                }
            } else if current_event.as_deref() == Some(event_name) {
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
    async fn messages_route_passes_messages_payload_to_provider() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1/messages")
            .header("content-type", "application/json")
            .header("x-api-key", "anthropic-key")
            .body(Body::from(
                serde_json::json!({
                    "model": "claude-3",
                    "messages": [{"role": "user", "content": "anthropic route text"}]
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
        assert_eq!(payload["type"], "message");
        assert_eq!(payload["role"], "assistant");
        assert_eq!(payload["model"], "claude-3");
        assert_eq!(payload["stop_reason"], "end_turn");
        assert_eq!(payload["content"][0]["type"], "text");
        assert_eq!(
            payload["content"][0]["text"],
            "anthropic reply for anthropic route text"
        );
        assert_eq!(
            payload["usage"]["input_tokens"].as_u64(),
            Some("anthropic route text".len() as u64)
        );
        assert!(
            payload["usage"]["output_tokens"]
                .as_u64()
                .unwrap_or_default()
                > 0
        );
    }

    #[tokio::test]
    async fn messages_route_success_includes_billing_and_context_headers() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1/messages")
            .header("authorization", "Bearer sk-test")
            .header("content-type", "application/json")
            .header("x-api-key", "anthropic-key")
            .body(Body::from(
                serde_json::json!({
                    "model": "claude-3",
                    "messages": [{"role": "user", "content": "anthropic route text"}]
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers().get("x-relay-route").unwrap(),
            "/v1/messages"
        );
        assert_eq!(response.headers().get("x-stream-mode").unwrap(), "none");
        assert_eq!(
            response.headers().get("x-provider-kind").unwrap(),
            "anthropic"
        );
        assert_eq!(
            response.headers().get("x-newapi-operation").unwrap(),
            "messages"
        );
        assert_eq!(
            response.headers().get("x-newapi-model-requested").unwrap(),
            "claude-3"
        );
        assert_eq!(
            response.headers().get("x-newapi-model-upstream").unwrap(),
            "claude-3"
        );
        assert_eq!(
            response.headers().get("x-provider-request-id").unwrap(),
            "anth_ok_claude-3_1"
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
        assert_eq!(payload["type"], "message");
        assert_eq!(payload["role"], "assistant");
        assert_eq!(payload["model"], "claude-3");
        assert_eq!(payload["stop_reason"], "end_turn");
        assert_eq!(payload["content"][0]["type"], "text");
        assert_eq!(
            payload["content"][0]["text"],
            "anthropic reply for anthropic route text"
        );
        assert_eq!(
            payload["usage"]["input_tokens"].as_u64(),
            Some("anthropic route text".len() as u64)
        );
        assert!(
            payload["usage"]["output_tokens"]
                .as_u64()
                .unwrap_or_default()
                > 0
        );
    }

    #[tokio::test]
    async fn messages_route_streams_when_requested() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1/messages")
            .header("content-type", "application/json")
            .header("x-api-key", "anthropic-key")
            .body(Body::from(
                serde_json::json!({
                    "model": "claude-3",
                    "messages": [{"role": "user", "content": "anthropic route text"}],
                    "stream": true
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
        let start = sse_event_json(&payload, "message_start");
        assert_eq!(start["type"], "message_start");
        assert_eq!(start["message"]["model"], "claude-3");
        let delta = sse_event_json(&payload, "content_block_delta");
        assert_eq!(delta["type"], "content_block_delta");
        assert_eq!(
            delta["delta"]["text"],
            "anthropic reply for anthropic route text"
        );
        let usage = sse_event_json(&payload, "message_delta");
        assert_eq!(usage["type"], "message_delta");
        assert!(usage["usage"]["output_tokens"].as_u64().unwrap_or_default() > 0);
    }

    #[tokio::test]
    async fn messages_route_stream_success_includes_billing_and_context_headers() {
        let app = crate::router_with_state(crate::RelayRouteState {
            subscription_funding_repo: Some(std::sync::Arc::new(MockSubscriptionFunding)),
            ..support::test_state()
        });
        let request = Request::builder()
            .method("POST")
            .uri("/v1/messages")
            .header("authorization", "Bearer sk-test")
            .header("x-billing-preference", "subscription_only")
            .header("content-type", "application/json")
            .header("x-api-key", "anthropic-key")
            .body(Body::from(
                serde_json::json!({
                    "model": "claude-3",
                    "messages": [{"role": "user", "content": "anthropic route text"}],
                    "stream": true
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers().get("x-relay-route").unwrap(),
            "/v1/messages"
        );
        assert_eq!(response.headers().get("x-stream-mode").unwrap(), "sse");
        assert_eq!(
            response.headers().get("x-provider-kind").unwrap(),
            "anthropic"
        );
        assert_eq!(
            response.headers().get("x-newapi-operation").unwrap(),
            "messages"
        );
        assert_eq!(
            response.headers().get("x-newapi-model-requested").unwrap(),
            "claude-3"
        );
        assert_eq!(
            response.headers().get("x-newapi-model-upstream").unwrap(),
            "claude-3"
        );
        assert_eq!(
            response.headers().get("x-provider-request-id").unwrap(),
            "anth_ok_claude-3_1"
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
        let start = sse_event_json(&payload, "message_start");
        assert_eq!(start["message"]["model"], "claude-3");
        let usage = sse_event_json(&payload, "message_delta");
        assert!(usage["usage"]["output_tokens"].as_u64().unwrap_or_default() > 0);
        let stop = sse_event_json(&payload, "message_stop");
        assert_eq!(stop["type"], "message_stop");
        assert!(sse_has_done(&payload));
    }

    #[tokio::test]
    async fn messages_route_maps_anthropic_provider_errors_into_stable_contract() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1/messages")
            .header("content-type", "application/json")
            .header("x-api-key", "anthropic-key")
            .body(Body::from(
                serde_json::json!({
                    "model": "claude-3-status-401",
                    "messages": [{"role": "user", "content": "anthropic route text"}]
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(
            response.headers().get("x-provider-type").unwrap(),
            "authentication_error"
        );
        assert_eq!(
            response.headers().get("x-provider-message").unwrap(),
            "simulated anthropic unauthorized"
        );
        assert_eq!(
            response.headers().get("x-provider-param").unwrap(),
            "x-api-key"
        );
        assert_eq!(response.headers().get("x-upstream-status").unwrap(), "401");
        assert_eq!(
            response.headers().get("x-provider-request-id").unwrap(),
            "anth_req_401"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1/messages");
        assert_eq!(payload["error"]["stream_mode"], "none");
        assert_eq!(payload["error"]["type"], "authentication_error");
        assert_eq!(payload["error"]["code"], "invalid_api_key");
        assert_eq!(payload["error"]["provider_kind"], "anthropic");
        assert_eq!(payload["error"]["provider_type"], "authentication_error");
        assert_eq!(
            payload["error"]["provider_message"],
            "simulated anthropic unauthorized"
        );
        assert_eq!(payload["error"]["provider_param"], "x-api-key");
        assert_eq!(payload["error"]["provider_request_id"], "anth_req_401");
        assert_eq!(payload["error"]["provider_error"]["type"], "error");
        assert_eq!(
            payload["error"]["provider_error"]["error"]["type"],
            "authentication_error"
        );
        assert_eq!(
            payload["error"]["provider_error"]["error"]["message"],
            "simulated anthropic unauthorized"
        );
        assert_eq!(
            payload["error"]["provider_error"]["request_id"],
            "anth_req_401"
        );
        assert_eq!(
            payload["error"]["provider_error"]["error"]["type"],
            "authentication_error"
        );
        assert_eq!(
            payload["error"]["provider_error"]["request_id"],
            "anth_req_401"
        );
    }

    #[tokio::test]
    async fn messages_route_maps_anthropic_not_found_error_into_stable_contract() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1/messages")
            .header("content-type", "application/json")
            .header("x-api-key", "anthropic-key")
            .body(Body::from(
                serde_json::json!({
                    "model": "claude-3-status-404",
                    "messages": [{"role": "user", "content": "anthropic route text"}]
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        assert_eq!(
            response.headers().get("x-provider-request-id").unwrap(),
            "anth_req_404"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1/messages");
        assert_eq!(payload["error"]["stream_mode"], "none");
        assert_eq!(payload["error"]["type"], "not_found_error");
        assert_eq!(payload["error"]["code"], "model_not_found");
        assert_eq!(payload["error"]["provider_kind"], "anthropic");
        assert_eq!(payload["error"]["provider_type"], "not_found_error");
        assert_eq!(
            payload["error"]["provider_message"],
            "simulated anthropic model missing"
        );
        assert_eq!(payload["error"]["provider_param"], "model");
        assert_eq!(payload["error"]["provider_request_id"], "anth_req_404");
        assert_eq!(
            payload["error"]["provider_error"]["error"]["type"],
            "not_found_error"
        );
        assert_eq!(payload["error"]["provider_error"]["parameter"], "model");
    }

    #[tokio::test]
    async fn messages_route_maps_anthropic_rate_limit_error_into_stable_contract() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1/messages")
            .header("content-type", "application/json")
            .header("x-api-key", "anthropic-key")
            .body(Body::from(
                serde_json::json!({
                    "model": "claude-3-status-429",
                    "messages": [{"role": "user", "content": "anthropic route text"}]
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(
            response.headers().get("x-provider-request-id").unwrap(),
            "anth_req_429"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1/messages");
        assert_eq!(payload["error"]["stream_mode"], "none");
        assert_eq!(payload["error"]["type"], "rate_limit_error");
        assert_eq!(payload["error"]["code"], "rate_limit_error");
        assert_eq!(payload["error"]["provider_kind"], "anthropic");
        assert_eq!(payload["error"]["provider_type"], "rate_limit_error");
        assert_eq!(
            payload["error"]["provider_message"],
            "simulated anthropic rate limit"
        );
        assert_eq!(payload["error"]["provider_request_id"], "anth_req_429");
        assert_eq!(
            payload["error"]["provider_error"]["error"]["type"],
            "rate_limit_error"
        );
    }

    #[tokio::test]
    async fn messages_route_maps_anthropic_upstream_failure_into_stable_contract() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1/messages")
            .header("content-type", "application/json")
            .header("x-api-key", "anthropic-key")
            .body(Body::from(
                serde_json::json!({
                    "model": "claude-3-status-500",
                    "messages": [{"role": "user", "content": "anthropic route text"}]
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
            "simulated anthropic upstream failure"
        );
        assert_eq!(response.headers().get("x-upstream-status").unwrap(), "500");
        assert_eq!(
            response.headers().get("x-provider-request-id").unwrap(),
            "anth_req_500"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1/messages");
        assert_eq!(payload["error"]["stream_mode"], "none");
        assert_eq!(payload["error"]["type"], "server_error");
        assert_eq!(payload["error"]["code"], "upstream_5xx");
        assert_eq!(payload["error"]["provider_kind"], "anthropic");
        assert_eq!(payload["error"]["provider_type"], "server_error");
        assert_eq!(
            payload["error"]["provider_message"],
            "simulated anthropic upstream failure"
        );
        assert_eq!(payload["error"]["provider_request_id"], "anth_req_500");
        assert_eq!(payload["error"]["provider_error"]["type"], "error");
        assert_eq!(
            payload["error"]["provider_error"]["error"]["type"],
            "server_error"
        );
        assert_eq!(
            payload["error"]["provider_error"]["error"]["message"],
            "simulated anthropic upstream failure"
        );
        assert_eq!(
            payload["error"]["provider_error"]["request_id"],
            "anth_req_500"
        );
        assert_eq!(
            payload["error"]["provider_error"]["error"]["type"],
            "server_error"
        );
    }

    #[tokio::test]
    async fn messages_route_maps_anthropic_bad_request_into_stable_contract() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1/messages")
            .header("content-type", "application/json")
            .header("x-api-key", "anthropic-key")
            .body(Body::from(
                serde_json::json!({
                    "model": "claude-3-status-400",
                    "messages": [{"role": "user", "content": "anthropic route text"}]
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        assert_eq!(
            response.headers().get("x-provider-param").unwrap(),
            "messages"
        );
        assert_eq!(
            response.headers().get("x-provider-request-id").unwrap(),
            "anth_req_400"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1/messages");
        assert_eq!(payload["error"]["stream_mode"], "none");
        assert_eq!(payload["error"]["type"], "invalid_request_error");
        assert_eq!(payload["error"]["code"], "invalid_request");
        assert_eq!(payload["error"]["provider_kind"], "anthropic");
        assert_eq!(payload["error"]["provider_type"], "invalid_request_error");
        assert_eq!(
            payload["error"]["provider_message"],
            "simulated anthropic bad request"
        );
        assert_eq!(payload["error"]["provider_param"], "messages");
        assert_eq!(payload["error"]["provider_request_id"], "anth_req_400");
        assert_eq!(
            payload["error"]["provider_error"]["error"]["type"],
            "invalid_request_error"
        );
        assert_eq!(payload["error"]["provider_error"]["parameter"], "messages");
    }

    #[tokio::test]
    async fn messages_route_stream_interrupts_with_error_event() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1/messages")
            .header("content-type", "application/json")
            .header("x-api-key", "anthropic-key")
            .body(Body::from(
                serde_json::json!({
                    "model": "claude-3-stream-interrupted",
                    "messages": [{"role": "user", "content": "anthropic route text"}],
                    "stream": true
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
        let start = sse_event_json(&payload, "message_start");
        assert_eq!(start["message"]["model"], "claude-3-stream-interrupted");
        let usage = sse_event_json(&payload, "message_delta");
        assert!(usage["usage"]["output_tokens"].as_u64().unwrap_or_default() > 0);
        let error = sse_event_json(&payload, "error");
        assert_eq!(error["type"], "error");
        assert_eq!(error["error"]["type"], "api_error");
        assert_eq!(error["error"]["message"], "upstream stream interrupted");
        assert_eq!(error["request_id"], "anth_ok_claude-3-stream-interrupted_1");
    }

    #[tokio::test]
    async fn messages_route_stream_bad_request_returns_json_error_contract() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1/messages")
            .header("content-type", "application/json")
            .header("x-api-key", "anthropic-key")
            .body(Body::from(
                serde_json::json!({
                    "model": "claude-3-status-400",
                    "messages": [{"role": "user", "content": "anthropic route text"}],
                    "stream": true
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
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
        assert_eq!(payload["error"]["route"], "/v1/messages");
        assert_eq!(payload["error"]["stream_mode"], "sse");
        assert_eq!(payload["error"]["type"], "invalid_request_error");
        assert_eq!(payload["error"]["code"], "invalid_request");
        assert_eq!(payload["error"]["provider_kind"], "anthropic");
        assert_eq!(payload["error"]["provider_request_id"], "anth_req_400");
        assert_eq!(payload["error"]["provider_error"]["type"], "error");
        assert_eq!(
            payload["error"]["provider_error"]["error"]["type"],
            "invalid_request_error"
        );
        assert_eq!(payload["error"]["provider_error"]["parameter"], "messages");
    }

    #[tokio::test]
    async fn messages_route_stream_upstream_failure_returns_json_error_contract() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1/messages")
            .header("content-type", "application/json")
            .header("x-api-key", "anthropic-key")
            .body(Body::from(
                serde_json::json!({
                    "model": "claude-3-status-500",
                    "messages": [{"role": "user", "content": "anthropic route text"}],
                    "stream": true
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
        assert_eq!(payload["error"]["route"], "/v1/messages");
        assert_eq!(payload["error"]["stream_mode"], "sse");
        assert_eq!(payload["error"]["type"], "server_error");
        assert_eq!(payload["error"]["code"], "upstream_5xx");
        assert_eq!(payload["error"]["provider_kind"], "anthropic");
        assert_eq!(payload["error"]["provider_request_id"], "anth_req_500");
        assert_eq!(payload["error"]["provider_error"]["type"], "error");
        assert_eq!(
            payload["error"]["provider_error"]["error"]["type"],
            "server_error"
        );
    }

    #[tokio::test]
    async fn messages_route_stream_bad_request_includes_wallet_billing_headers() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1/messages")
            .header("authorization", "Bearer sk-test")
            .header("content-type", "application/json")
            .header("x-api-key", "anthropic-key")
            .body(Body::from(
                serde_json::json!({
                    "model": "claude-3-status-400",
                    "messages": [{"role": "user", "content": "anthropic route text"}],
                    "stream": true
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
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
        assert_eq!(payload["error"]["route"], "/v1/messages");
        assert_eq!(payload["error"]["stream_mode"], "sse");
        assert_eq!(payload["error"]["provider_request_id"], "anth_req_400");
        assert_eq!(payload["error"]["provider_error"]["type"], "error");
        assert_eq!(
            payload["error"]["provider_error"]["error"]["type"],
            "invalid_request_error"
        );
        assert_eq!(payload["error"]["provider_error"]["parameter"], "messages");
    }

    #[tokio::test]
    async fn messages_route_stream_bad_request_includes_subscription_billing_headers() {
        let app = crate::router_with_state(crate::RelayRouteState {
            subscription_funding_repo: Some(std::sync::Arc::new(MockSubscriptionFunding)),
            ..support::test_state()
        });
        let request = Request::builder()
            .method("POST")
            .uri("/v1/messages")
            .header("authorization", "Bearer sk-test")
            .header("x-billing-preference", "subscription_only")
            .header("content-type", "application/json")
            .header("x-api-key", "anthropic-key")
            .body(Body::from(
                serde_json::json!({
                    "model": "claude-3-status-400",
                    "messages": [{"role": "user", "content": "anthropic route text"}],
                    "stream": true
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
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
        assert_eq!(payload["error"]["route"], "/v1/messages");
        assert_eq!(payload["error"]["stream_mode"], "sse");
        assert_eq!(payload["error"]["provider_request_id"], "anth_req_400");
        assert_eq!(payload["error"]["provider_error"]["type"], "error");
        assert_eq!(
            payload["error"]["provider_error"]["error"]["type"],
            "invalid_request_error"
        );
        assert_eq!(payload["error"]["provider_error"]["parameter"], "messages");
    }

    #[tokio::test]
    async fn messages_route_stream_upstream_failure_includes_wallet_billing_headers() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1/messages")
            .header("authorization", "Bearer sk-test")
            .header("content-type", "application/json")
            .header("x-api-key", "anthropic-key")
            .body(Body::from(
                serde_json::json!({
                    "model": "claude-3-status-500",
                    "messages": [{"role": "user", "content": "anthropic route text"}],
                    "stream": true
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
        assert_eq!(payload["error"]["route"], "/v1/messages");
        assert_eq!(payload["error"]["stream_mode"], "sse");
        assert_eq!(payload["error"]["provider_request_id"], "anth_req_500");
        assert_eq!(payload["error"]["provider_error"]["type"], "error");
        assert_eq!(
            payload["error"]["provider_error"]["error"]["type"],
            "server_error"
        );
        assert_eq!(payload["error"]["provider_error"]["type"], "error");
        assert_eq!(
            payload["error"]["provider_error"]["error"]["type"],
            "server_error"
        );
    }

    #[tokio::test]
    async fn messages_route_stream_upstream_failure_includes_subscription_billing_headers() {
        let app = crate::router_with_state(crate::RelayRouteState {
            subscription_funding_repo: Some(std::sync::Arc::new(MockSubscriptionFunding)),
            ..support::test_state()
        });
        let request = Request::builder()
            .method("POST")
            .uri("/v1/messages")
            .header("authorization", "Bearer sk-test")
            .header("x-billing-preference", "subscription_only")
            .header("content-type", "application/json")
            .header("x-api-key", "anthropic-key")
            .body(Body::from(
                serde_json::json!({
                    "model": "claude-3-status-500",
                    "messages": [{"role": "user", "content": "anthropic route text"}],
                    "stream": true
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
        assert_eq!(payload["error"]["route"], "/v1/messages");
        assert_eq!(payload["error"]["stream_mode"], "sse");
        assert_eq!(payload["error"]["provider_request_id"], "anth_req_500");
    }
}
