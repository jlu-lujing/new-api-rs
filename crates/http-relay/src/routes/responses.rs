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

pub async fn create_response(
    State(state): State<RelayRouteState>,
    headers: HeaderMap,
    uri: Uri,
    Json(body): Json<Value>,
) -> Response {
    let model = match model_from_json_body(&body, "model") {
        Ok(model) => model,
        Err(message) => return invalid_request_response(&state, "/v1/responses", &message),
    };
    execute_json_operation(
        &state,
        OperationKind::Responses,
        model,
        stream_mode_from_json_body(&body),
        "/v1/responses",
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
    async fn create_response_passes_input_payload_to_provider() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1/responses")
            .header("authorization", "Bearer sk-test")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "model": "gpt-4.1",
                    "input": [{"role": "user", "content": "route response text"}]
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
        assert_eq!(payload["status"], "completed");
        assert_eq!(payload["model"], "gpt-4.1");
        assert_eq!(payload["output"][0]["type"], "message");
        assert_eq!(payload["output"][0]["role"], "assistant");
        assert_eq!(payload["output"][0]["content"][0]["type"], "output_text");
        assert_eq!(
            payload["output"][0]["content"][0]["text"],
            "route response text"
        );
        assert!(
            payload["usage"]["output_tokens"]
                .as_u64()
                .unwrap_or_default()
                > 0
        );
    }

    #[tokio::test]
    async fn create_response_exposes_openai_success_headers() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1/responses")
            .header("authorization", "Bearer sk-test")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "model": "gpt-4.1",
                    "input": [{"role": "user", "content": "route response text"}]
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers().get("x-relay-route").unwrap(),
            "/v1/responses"
        );
        assert_eq!(response.headers().get("x-stream-mode").unwrap(), "none");
        assert_eq!(
            response.headers().get("x-provider-kind").unwrap(),
            "openai_compatible"
        );
        assert_eq!(
            response.headers().get("x-newapi-operation").unwrap(),
            "responses"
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
            "oai_ok_responses_1"
        );
    }

    #[tokio::test]
    async fn create_response_stream_success_exposes_openai_context_headers() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1/responses")
            .header("authorization", "Bearer sk-test")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "model": "gpt-4.1",
                    "input": [{"role": "user", "content": "route response text"}],
                    "stream": true
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers().get("x-relay-route").unwrap(),
            "/v1/responses"
        );
        assert_eq!(response.headers().get("x-stream-mode").unwrap(), "sse");
        assert_eq!(
            response.headers().get("x-provider-kind").unwrap(),
            "openai_compatible"
        );
        assert_eq!(
            response.headers().get("x-newapi-operation").unwrap(),
            "responses"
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
            "oai_ok_responses_1"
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
        let delta = sse_event_json(&payload, "response.output_text.delta");
        assert_eq!(delta["delta"], "route response text");
        assert!(sse_has_done(&payload));
    }

    #[tokio::test]
    async fn create_response_stream_interrupts_with_error_event() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1/responses")
            .header("authorization", "Bearer sk-test")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "model": "gpt-4.1-stream-interrupted",
                    "input": [{"role": "user", "content": "route response text"}],
                    "stream": true
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers().get("x-relay-route").unwrap(),
            "/v1/responses"
        );
        assert_eq!(response.headers().get("x-stream-mode").unwrap(), "sse");
        assert_eq!(
            response.headers().get("x-provider-kind").unwrap(),
            "openai_compatible"
        );
        assert_eq!(
            response.headers().get("x-newapi-operation").unwrap(),
            "responses"
        );
        assert_eq!(
            response.headers().get("x-newapi-model-requested").unwrap(),
            "gpt-4.1-stream-interrupted"
        );
        assert_eq!(
            response.headers().get("x-newapi-model-upstream").unwrap(),
            "gpt-4.1-stream-interrupted"
        );
        assert_eq!(response.headers().get("x-channel-attempt").unwrap(), "1");
        assert_eq!(response.headers().get("x-channel-id").unwrap(), "1");
        assert_eq!(
            response.headers().get("x-channel-name").unwrap(),
            "gpt-4.1-stream-interrupted-primary"
        );
        assert_eq!(
            response.headers().get("x-channel-base-url").unwrap(),
            "https://primary.invalid"
        );
        assert_eq!(response.headers().get("x-upstream-status").unwrap(), "200");
        assert_eq!(
            response.headers().get("x-provider-request-id").unwrap(),
            "oai_ok_responses_1"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload = String::from_utf8(body.to_vec()).unwrap();
        let delta = sse_event_json(&payload, "response.output_text.delta");
        assert_eq!(delta["delta"], "route response text");
        let error = sse_event_json(&payload, "error");
        assert_eq!(error["message"], "upstream stream interrupted");
        assert!(!sse_has_done(&payload));
    }

    #[tokio::test]
    async fn create_response_provider_error_preserves_openai_error_payload() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1/responses")
            .header("authorization", "Bearer sk-test")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "model": "gpt-4.1-status-401",
                    "input": [{"role": "user", "content": "route response text"}]
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(
            response.headers().get("x-provider-code").unwrap(),
            "invalid_api_key"
        );
        assert_eq!(
            response.headers().get("x-provider-type").unwrap(),
            "invalid_request_error"
        );
        assert_eq!(
            response.headers().get("x-provider-param").unwrap(),
            "api_key"
        );
        assert_eq!(
            response.headers().get("x-provider-request-id").unwrap(),
            "oai_req_401"
        );

        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1/responses");
        assert_eq!(payload["error"]["stream_mode"], "none");
        assert_eq!(payload["error"]["type"], "authentication_error");
        assert_eq!(payload["error"]["code"], "invalid_api_key");
        assert_eq!(payload["error"]["provider_kind"], "openai_compatible");
        assert_eq!(
            payload["error"]["provider_error"]["error"]["type"],
            "invalid_request_error"
        );
        assert_eq!(
            payload["error"]["provider_error"]["error"]["param"],
            "api_key"
        );
        assert_eq!(
            payload["error"]["provider_error"]["request_id"],
            "oai_req_401"
        );
    }

    #[tokio::test]
    async fn create_response_stream_provider_error_returns_json_contract() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1/responses")
            .header("authorization", "Bearer sk-test")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "model": "gpt-4.1-status-403",
                    "input": [{"role": "user", "content": "route response text"}],
                    "stream": true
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
        assert_eq!(response.headers().get("x-stream-mode").unwrap(), "sse");
        assert_eq!(
            response.headers().get("x-provider-request-id").unwrap(),
            "oai_req_403"
        );

        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1/responses");
        assert_eq!(payload["error"]["stream_mode"], "sse");
        assert_eq!(payload["error"]["type"], "permission_error");
        assert_eq!(payload["error"]["code"], "permission_denied");
        assert_eq!(
            payload["error"]["provider_error"]["error"]["type"],
            "permission_error"
        );
        assert_eq!(
            payload["error"]["provider_error"]["error"]["param"],
            "organization"
        );
        assert_eq!(
            payload["error"]["provider_error"]["request_id"],
            "oai_req_403"
        );
    }
}
