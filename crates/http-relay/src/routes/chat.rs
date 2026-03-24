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

pub async fn chat_completions(
    State(state): State<RelayRouteState>,
    headers: HeaderMap,
    uri: Uri,
    Json(body): Json<Value>,
) -> Response {
    let model = match model_from_json_body(&body, "model") {
        Ok(model) => model,
        Err(message) => return invalid_request_response(&state, "/v1/chat/completions", &message),
    };
    execute_json_operation(
        &state,
        OperationKind::ChatCompletions,
        model,
        stream_mode_from_json_body(&body),
        "/v1/chat/completions",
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

    #[tokio::test]
    async fn chat_completions_passes_messages_payload_to_provider() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1/chat/completions")
            .header("authorization", "Bearer sk-test")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "model": "gpt-4.1",
                    "messages": [{"role": "user", "content": "route chat text"}],
                    "stream": false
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
        assert_eq!(payload["object"], "chat.completion");
        assert_eq!(payload["model"], "gpt-4.1");
        assert_eq!(payload["choices"][0]["finish_reason"], "stop");
        assert_eq!(payload["choices"][0]["message"]["role"], "assistant");
        assert_eq!(
            payload["choices"][0]["message"]["content"][0]["type"],
            "output_text"
        );
        assert_eq!(
            payload["choices"][0]["message"]["content"][0]["text"],
            "stub chat completion for route chat text"
        );
        assert!(
            payload["usage"]["total_tokens"]
                .as_u64()
                .unwrap_or_default()
                > 0
        );
    }

    #[tokio::test]
    async fn chat_completions_success_exposes_openai_context_headers() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1/chat/completions")
            .header("authorization", "Bearer sk-test")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "model": "gpt-4.1",
                    "messages": [{"role": "user", "content": "route chat text"}],
                    "stream": false
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers().get("x-relay-route").unwrap(),
            "/v1/chat/completions"
        );
        assert_eq!(response.headers().get("x-stream-mode").unwrap(), "none");
        assert_eq!(
            response.headers().get("x-provider-kind").unwrap(),
            "openai_compatible"
        );
        assert_eq!(
            response.headers().get("x-newapi-operation").unwrap(),
            "chatcompletions"
        );
        assert_eq!(
            response.headers().get("x-newapi-model-requested").unwrap(),
            "gpt-4.1"
        );
        assert_eq!(
            response.headers().get("x-newapi-model-upstream").unwrap(),
            "gpt-4.1"
        );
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
        assert_eq!(response.headers().get("x-upstream-status").unwrap(), "200");
    }

    #[tokio::test]
    async fn chat_completions_stream_success_exposes_openai_context_headers() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1/chat/completions")
            .header("authorization", "Bearer sk-test")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "model": "gpt-4.1",
                    "messages": [{"role": "user", "content": "route chat text"}],
                    "stream": true
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers().get("x-relay-route").unwrap(),
            "/v1/chat/completions"
        );
        assert_eq!(response.headers().get("x-stream-mode").unwrap(), "sse");
        assert_eq!(
            response.headers().get("x-provider-kind").unwrap(),
            "openai_compatible"
        );
        assert_eq!(
            response.headers().get("x-newapi-operation").unwrap(),
            "chatcompletions"
        );
        assert_eq!(
            response.headers().get("x-newapi-model-requested").unwrap(),
            "gpt-4.1"
        );
        assert_eq!(
            response.headers().get("x-newapi-model-upstream").unwrap(),
            "gpt-4.1"
        );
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
        assert_eq!(response.headers().get("x-upstream-status").unwrap(), "200");
        assert_eq!(
            response.headers().get("x-provider-request-id").unwrap(),
            "oai_ok_chat_1"
        );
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
        assert_eq!(message["delta"], "stub chat completion for route chat text");
        assert!(sse_has_done(&payload));
    }

    #[tokio::test]
    async fn chat_completions_provider_error_preserves_openai_error_payload() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1/chat/completions")
            .header("authorization", "Bearer sk-test")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "model": "gpt-4.1-status-429",
                    "messages": [{"role": "user", "content": "route chat text"}]
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(
            response.headers().get("x-provider-code").unwrap(),
            "rate_limit_exceeded"
        );
        assert_eq!(
            response.headers().get("x-provider-type").unwrap(),
            "insufficient_quota"
        );
        assert_eq!(response.headers().get("x-upstream-status").unwrap(), "429");
        assert_eq!(
            response.headers().get("x-provider-request-id").unwrap(),
            "oai_req_429"
        );

        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1/chat/completions");
        assert_eq!(payload["error"]["stream_mode"], "none");
        assert_eq!(payload["error"]["type"], "rate_limit_error");
        assert_eq!(payload["error"]["code"], "rate_limit_exceeded");
        assert_eq!(payload["error"]["provider_kind"], "openai_compatible");
        assert_eq!(payload["error"]["provider_request_id"], "oai_req_429");
        assert_eq!(
            payload["error"]["provider_error"]["error"]["type"],
            "insufficient_quota"
        );
        assert_eq!(
            payload["error"]["provider_error"]["error"]["code"],
            "rate_limit_exceeded"
        );
        assert_eq!(
            payload["error"]["provider_error"]["request_id"],
            "oai_req_429"
        );
    }

    #[tokio::test]
    async fn chat_completions_stream_provider_error_returns_json_contract() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1/chat/completions")
            .header("authorization", "Bearer sk-test")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "model": "gpt-4.1-status-529",
                    "messages": [{"role": "user", "content": "route chat text"}],
                    "stream": true
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(
            response
                .headers()
                .get(axum::http::header::CONTENT_TYPE)
                .unwrap(),
            "application/json"
        );
        assert_eq!(response.headers().get("x-stream-mode").unwrap(), "sse");
        assert_eq!(
            response.headers().get("x-provider-request-id").unwrap(),
            "oai_req_529"
        );

        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1/chat/completions");
        assert_eq!(payload["error"]["stream_mode"], "sse");
        assert_eq!(payload["error"]["type"], "server_error");
        assert_eq!(payload["error"]["code"], "overloaded");
        assert_eq!(
            payload["error"]["provider_error"]["error"]["type"],
            "server_error"
        );
        assert_eq!(
            payload["error"]["provider_error"]["request_id"],
            "oai_req_529"
        );
    }
}
