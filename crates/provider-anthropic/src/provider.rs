use crate::patches::{AnthropicVendorPatch, NoopPatch};
use async_trait::async_trait;
use kernel::{RequestContext, StreamMode};
use provider_core::{
    OperationKind, Provider, ProviderError, ProviderKind, ProviderRequest, ProviderResponse,
    ProviderResult, UsageSummary,
};
use serde_json::{Value, json};
use std::sync::Arc;

pub struct AnthropicProvider {
    patches: Vec<Arc<dyn AnthropicVendorPatch>>,
}

impl Default for AnthropicProvider {
    fn default() -> Self {
        Self {
            patches: vec![Arc::new(NoopPatch)],
        }
    }
}

impl AnthropicProvider {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_patch(mut self, patch: Arc<dyn AnthropicVendorPatch>) -> Self {
        self.patches.push(patch);
        self
    }

    pub fn patch_names(&self) -> Vec<&'static str> {
        self.patches.iter().map(|patch| patch.name()).collect()
    }
}

#[async_trait]
impl Provider for AnthropicProvider {
    fn kind(&self) -> ProviderKind {
        ProviderKind::Anthropic
    }

    async fn invoke(
        &self,
        _ctx: &RequestContext,
        mut request: ProviderRequest,
    ) -> ProviderResult<ProviderResponse> {
        for patch in &self.patches {
            patch.rewrite_request(&mut request);
        }

        if should_fail_primary(&request) {
            let mut error = ProviderError::upstream_failure(
                "simulated_primary_failure",
                "simulated primary channel failure",
            )
            .with_provider_type("server_error")
            .with_provider_request_id("anth_retry_primary");
            for patch in &self.patches {
                patch.rewrite_error(&mut error);
            }
            return Err(error);
        }

        if let Some(mut error) = simulated_status_error(&request) {
            for patch in &self.patches {
                patch.rewrite_error(&mut error);
            }
            return Err(error);
        }

        let response = match request.operation {
            OperationKind::Messages => messages_response(&request),
            OperationKind::ListModels => ProviderResponse::Json(list_models_response(&request)),
            OperationKind::RetrieveModel => {
                ProviderResponse::Json(retrieve_model_response(&request))
            }
            _ => {
                let mut error = ProviderError::not_implemented("anthropic provider skeleton");
                for patch in &self.patches {
                    patch.rewrite_error(&mut error);
                }
                return Err(error);
            }
        };

        Ok(response)
    }
}

fn should_fail_primary(request: &ProviderRequest) -> bool {
    request.channel.channel_id == 1 && request.model.requested.contains("retry-fail-primary")
}

fn simulated_status_error(request: &ProviderRequest) -> Option<ProviderError> {
    let model = request.model.requested.as_str();
    if model.contains("status-401") {
        return Some(
            ProviderError::authentication_error(
                "invalid_api_key",
                "simulated anthropic unauthorized",
            )
            .with_provider_type("authentication_error")
            .with_provider_param("x-api-key")
            .with_provider_request_id("anth_req_401")
            .with_upstream_error(json!({
                "type": "error",
                "error": {
                    "type": "authentication_error",
                    "message": "simulated anthropic unauthorized"
                },
                "request_id": "anth_req_401"
            })),
        );
    }
    if model.contains("status-400") {
        return Some(
            ProviderError::bad_request("invalid_request", "simulated anthropic bad request")
                .with_provider_type("invalid_request_error")
                .with_provider_param("messages")
                .with_provider_request_id("anth_req_400")
                .with_upstream_error(json!({
                    "type": "error",
                    "error": {
                        "type": "invalid_request_error",
                        "message": "simulated anthropic bad request"
                    },
                    "request_id": "anth_req_400",
                    "parameter": "messages"
                })),
        );
    }
    if model.contains("status-429") {
        return Some(
            ProviderError::rate_limited("rate_limit_error", "simulated anthropic rate limit")
                .with_provider_type("rate_limit_error")
                .with_provider_request_id("anth_req_429")
                .with_upstream_error(json!({
                    "type": "error",
                    "error": {
                        "type": "rate_limit_error",
                        "message": "simulated anthropic rate limit"
                    },
                    "request_id": "anth_req_429"
                })),
        );
    }
    if model.contains("status-500") {
        return Some(
            ProviderError::upstream_status(
                500,
                "upstream_5xx",
                "simulated anthropic upstream failure",
            )
            .with_provider_type("server_error")
            .with_provider_request_id("anth_req_500")
            .with_upstream_error(json!({
                "type": "error",
                "error": {
                    "type": "server_error",
                    "message": "simulated anthropic upstream failure"
                },
                "request_id": "anth_req_500"
            })),
        );
    }
    if model.contains("status-404") {
        return Some(
            ProviderError::not_found("model_not_found", "simulated anthropic model missing")
                .with_provider_type("not_found_error")
                .with_provider_param("model")
                .with_provider_request_id("anth_req_404")
                .with_upstream_error(json!({
                    "type": "error",
                    "error": {
                        "type": "not_found_error",
                        "message": "simulated anthropic model missing"
                    },
                    "request_id": "anth_req_404",
                    "parameter": "model"
                })),
        );
    }
    None
}

fn list_models_response(request: &ProviderRequest) -> provider_core::JsonResponse {
    let requested = request.model.requested.clone();
    let upstream = request.model.upstream.clone();
    let data = if requested == upstream {
        vec![json!({"id": requested, "object": "model"})]
    } else {
        vec![
            json!({"id": requested, "object": "model"}),
            json!({"id": upstream, "object": "model"}),
        ]
    };
    json_response(
        request,
        json!({
            "object": "list",
            "data": data
        }),
        Some(UsageSummary::default()),
    )
}

fn retrieve_model_response(request: &ProviderRequest) -> provider_core::JsonResponse {
    json_response(
        request,
        json!({
            "id": request.model.upstream,
            "object": "model",
            "provider": "anthropic",
            "owned_by": "anthropic"
        }),
        Some(UsageSummary::default()),
    )
}

fn messages_response(request: &ProviderRequest) -> ProviderResponse {
    let content = extract_body_text(request).unwrap_or_else(|| "stub message".to_string());
    let reply = format!("anthropic reply for {}", content);
    let interrupted = request.model.requested.contains("stream-interrupted");
    let usage = if request.model.requested.contains("unknown-usage") {
        None
    } else {
        Some(UsageSummary {
            prompt_tokens: Some(content.len() as u64),
            completion_tokens: Some(reply.len() as u64),
            total_tokens: Some((content.len() + reply.len()) as u64),
        })
    };
    if matches!(request.options.stream_mode, StreamMode::Sse) {
        let message_delta = if let Some(ref usage) = usage {
            json!({
                "type": "message_delta",
                "usage": {
                    "output_tokens": usage.completion_tokens.unwrap_or_default()
                }
            })
        } else {
            json!({
                "type": "message_delta"
            })
        };
        ProviderResponse::Stream(provider_core::StreamResponse {
            content_type: "text/event-stream".into(),
            usage,
            body: Some(if interrupted {
                format!(
                    "event: message_start\ndata: {{\"type\":\"message_start\",\"message\":{{\"model\":\"{}\"}}}}\n\nevent: content_block_delta\ndata: {{\"type\":\"content_block_delta\",\"delta\":{{\"text\":\"{}\"}}}}\n\nevent: message_delta\ndata: {}\n\nevent: error\ndata: {{\"type\":\"error\",\"error\":{{\"type\":\"api_error\",\"message\":\"upstream stream interrupted\"}},\"request_id\":\"{}\"}}\n\n",
                    request.model.upstream,
                    reply,
                    message_delta,
                    provider_success_request_id(request)
                )
            } else {
                format!(
                    "event: message_start\ndata: {{\"type\":\"message_start\",\"message\":{{\"model\":\"{}\"}}}}\n\nevent: content_block_delta\ndata: {{\"type\":\"content_block_delta\",\"delta\":{{\"text\":\"{}\"}}}}\n\nevent: message_delta\ndata: {}\n\nevent: message_stop\ndata: {{\"type\":\"message_stop\"}}\n\n",
                    request.model.upstream, reply, message_delta
                )
            }),
            completed: !interrupted,
            finish_reason: Some(if interrupted { "error" } else { "end_turn" }.into()),
            provider_request_id: Some(provider_success_request_id(request)),
        })
    } else {
        let mut payload = json!({
            "id": format!("msg_{}", request.model.upstream),
            "type": "message",
            "role": "assistant",
            "model": request.model.upstream,
            "content": [{
                "type": "text",
                "text": reply
            }],
            "stop_reason": "end_turn"
        });
        if let Some(ref usage) = usage {
            payload["usage"] = json!({
                "input_tokens": usage.prompt_tokens.unwrap_or_default(),
                "output_tokens": usage.completion_tokens.unwrap_or_default()
            });
        }
        ProviderResponse::Json(json_response(request, payload, usage))
    }
}

fn json_response(
    request: &ProviderRequest,
    payload: Value,
    usage: Option<UsageSummary>,
) -> provider_core::JsonResponse {
    provider_core::JsonResponse {
        status: 200,
        payload: payload.to_string(),
        usage,
        provider_request_id: Some(provider_success_request_id(request)),
    }
}

fn provider_success_request_id(request: &ProviderRequest) -> String {
    format!(
        "anth_ok_{}_{}",
        request.model.upstream, request.channel.channel_id
    )
}

fn extract_body_text(request: &ProviderRequest) -> Option<String> {
    request
        .body
        .as_json_value()
        .ok()
        .flatten()
        .and_then(|value| {
            value
                .get("instructions")
                .cloned()
                .or_else(|| value.get("messages").cloned())
        })
        .and_then(value_to_string)
}

fn value_to_string(value: Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text),
        Value::Array(items) => Some(
            items
                .into_iter()
                .filter_map(value_to_string)
                .collect::<Vec<_>>()
                .join(" "),
        ),
        Value::Object(mut map) => map
            .remove("content")
            .and_then(value_to_string)
            .or_else(|| map.remove("text").and_then(value_to_string)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kernel::{RequestContext, RequestId, RequestMeta, RetryClass, RouteTag, StreamMode};
    use provider_core::{ProviderRequest, RequestPayload, ResolvedChannel, ResolvedModel};
    use std::collections::HashMap;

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

    fn dummy_request(operation: OperationKind) -> ProviderRequest {
        ProviderRequest {
            operation,
            channel: ResolvedChannel {
                channel_id: 1,
                provider_kind: ProviderKind::Anthropic,
                base_url: None,
                credential: None,
            },
            model: ResolvedModel {
                requested: "claude-3-7-sonnet".into(),
                upstream: "claude-3-7-sonnet".into(),
            },
            headers: HashMap::new(),
            body: RequestPayload::Json(
                json!({
                    "instructions": "say hi"
                })
                .to_string(),
            ),
            options: provider_core::ProviderInvokeOptions {
                stream_mode: StreamMode::None,
                timeout_ms: None,
                retry_hint: RetryClass::Never,
            },
        }
    }

    fn dummy_context() -> RequestContext {
        RequestContext::with_meta(RequestMeta {
            request_id: RequestId("anthropic-test".into()),
            route_tag: RouteTag::Relay,
            method: "POST".into(),
            path: "/v1/messages".into(),
            client_ip: None,
            language: None,
        })
    }

    #[tokio::test]
    async fn invoke_returns_json_for_supported_operations() {
        let provider = AnthropicProvider::default();
        for operation in [
            OperationKind::Messages,
            OperationKind::ListModels,
            OperationKind::RetrieveModel,
        ] {
            let request = dummy_request(operation);
            let response = provider.invoke(&dummy_context(), request).await.unwrap();
            match response {
                ProviderResponse::Json(resp) => assert_eq!(resp.status, 200),
                _ => panic!("expected json response"),
            }
        }
    }

    #[tokio::test]
    async fn list_models_returns_anthropic_model_list() {
        let provider = AnthropicProvider::default();
        let request = dummy_request(OperationKind::ListModels);

        let response = provider.invoke(&dummy_context(), request).await.unwrap();
        let ProviderResponse::Json(json) = response else {
            panic!("expected json response");
        };
        assert_eq!(
            json.provider_request_id.as_deref(),
            Some("anth_ok_claude-3-7-sonnet_1")
        );
        let payload: Value = serde_json::from_str(&json.payload).unwrap();
        assert_eq!(payload["object"], "list");
        assert_eq!(payload["data"][0]["object"], "model");
        assert_eq!(payload["data"][0]["id"], "claude-3-7-sonnet");
    }

    #[tokio::test]
    async fn retrieve_model_returns_anthropic_owned_metadata() {
        let provider = AnthropicProvider::default();
        let request = dummy_request(OperationKind::RetrieveModel);

        let response = provider.invoke(&dummy_context(), request).await.unwrap();
        let ProviderResponse::Json(json) = response else {
            panic!("expected json response");
        };
        assert_eq!(
            json.provider_request_id.as_deref(),
            Some("anth_ok_claude-3-7-sonnet_1")
        );
        let payload: Value = serde_json::from_str(&json.payload).unwrap();
        assert_eq!(payload["id"], "claude-3-7-sonnet");
        assert_eq!(payload["object"], "model");
        assert_eq!(payload["provider"], "anthropic");
        assert_eq!(payload["owned_by"], "anthropic");
    }

    #[tokio::test]
    async fn invoke_returns_error_for_unsupported_operation() {
        let provider = AnthropicProvider::default();
        let request = dummy_request(OperationKind::Embeddings);
        let err = provider
            .invoke(&dummy_context(), request)
            .await
            .unwrap_err();
        assert_eq!(err.message, "anthropic provider skeleton");
    }

    #[tokio::test]
    async fn messages_uses_messages_content_from_request_body() {
        let provider = AnthropicProvider::default();
        let mut request = dummy_request(OperationKind::Messages);
        request.body = RequestPayload::Json(
            json!({
                "messages": [{"role": "user", "content": "anthropic provider text"}]
            })
            .to_string(),
        );

        let response = provider.invoke(&dummy_context(), request).await.unwrap();
        let ProviderResponse::Json(json) = response else {
            panic!("expected json response");
        };
        let payload: Value = serde_json::from_str(&json.payload).unwrap();
        assert_eq!(payload["type"], "message");
        assert_eq!(payload["role"], "assistant");
        assert_eq!(payload["model"], "claude-3-7-sonnet");
        assert_eq!(payload["stop_reason"], "end_turn");
        assert_eq!(payload["content"][0]["type"], "text");
        assert_eq!(
            payload["content"][0]["text"],
            "anthropic reply for anthropic provider text"
        );
        assert!(
            payload["usage"]["output_tokens"]
                .as_u64()
                .unwrap_or_default()
                > 0
        );
    }

    #[tokio::test]
    async fn messages_returns_stream_for_sse_mode() {
        let provider = AnthropicProvider::default();
        let mut request = dummy_request(OperationKind::Messages);
        request.options.stream_mode = StreamMode::Sse;

        let response = provider.invoke(&dummy_context(), request).await.unwrap();
        let ProviderResponse::Stream(stream) = response else {
            panic!("expected stream response");
        };
        assert_eq!(stream.content_type, "text/event-stream");
        let body = stream.body.as_deref().unwrap_or_default();
        let start = sse_event_json(body, "message_start");
        assert_eq!(start["type"], "message_start");
        assert_eq!(start["message"]["model"], "claude-3-7-sonnet");
        let delta = sse_event_json(body, "content_block_delta");
        assert_eq!(delta["type"], "content_block_delta");
        assert_eq!(delta["delta"]["text"], "anthropic reply for say hi");
        assert!(stream.completed);
    }

    #[tokio::test]
    async fn list_models_omits_duplicate_ids_when_requested_matches_upstream() {
        let provider = AnthropicProvider::default();
        let request = dummy_request(OperationKind::ListModels);

        let response = provider.invoke(&dummy_context(), request).await.unwrap();
        let ProviderResponse::Json(json) = response else {
            panic!("expected json response");
        };
        let payload: Value = serde_json::from_str(&json.payload).unwrap();
        let data = payload["data"].as_array().unwrap();
        assert_eq!(data.len(), 1);
        assert_eq!(data[0]["id"], "claude-3-7-sonnet");
    }

    #[tokio::test]
    async fn messages_unknown_usage_omits_usage_fields() {
        let provider = AnthropicProvider::default();
        let mut json_request = dummy_request(OperationKind::Messages);
        json_request.model.requested = "claude-3-7-sonnet-unknown-usage".into();

        let response = provider
            .invoke(&dummy_context(), json_request)
            .await
            .unwrap();
        let ProviderResponse::Json(json) = response else {
            panic!("expected json response");
        };
        assert!(json.usage.is_none());
        let payload: Value = serde_json::from_str(&json.payload).unwrap();
        assert!(payload.get("usage").is_none());

        let mut stream_request = dummy_request(OperationKind::Messages);
        stream_request.model.requested =
            "claude-3-7-sonnet-stream-interrupted-unknown-usage".into();
        stream_request.options.stream_mode = StreamMode::Sse;

        let response = provider
            .invoke(&dummy_context(), stream_request)
            .await
            .unwrap();
        let ProviderResponse::Stream(stream) = response else {
            panic!("expected stream response");
        };
        assert!(stream.usage.is_none());
        let message_delta =
            sse_event_json(stream.body.as_deref().unwrap_or_default(), "message_delta");
        assert!(message_delta.get("usage").is_none());
    }
}
