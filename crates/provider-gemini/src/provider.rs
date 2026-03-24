use crate::patches::{GeminiVendorPatch, NoopPatch};
use async_trait::async_trait;
use kernel::{RequestContext, StreamMode};
use provider_core::{
    OperationKind, Provider, ProviderError, ProviderKind, ProviderRequest, ProviderResponse,
    ProviderResult, UsageSummary,
};
use serde_json::{Value, json};
use std::sync::Arc;

pub struct GeminiProvider {
    patches: Vec<Arc<dyn GeminiVendorPatch>>,
}

impl Default for GeminiProvider {
    fn default() -> Self {
        Self {
            patches: vec![Arc::new(NoopPatch)],
        }
    }
}

impl GeminiProvider {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_patch(mut self, patch: Arc<dyn GeminiVendorPatch>) -> Self {
        self.patches.push(patch);
        self
    }

    pub fn patch_names(&self) -> Vec<&'static str> {
        self.patches.iter().map(|patch| patch.name()).collect()
    }
}

#[async_trait]
impl Provider for GeminiProvider {
    fn kind(&self) -> ProviderKind {
        ProviderKind::Gemini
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
            .with_provider_request_id("gem_retry_primary");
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
            OperationKind::ChatCompletions => chat_completion_response(&request),
            OperationKind::Responses | OperationKind::ResponsesCompact => {
                ProviderResponse::Json(responses_response(&request))
            }
            OperationKind::Embeddings => ProviderResponse::Json(embeddings_response(&request)),
            OperationKind::ListModels => ProviderResponse::Json(list_models_response(&request)),
            OperationKind::RetrieveModel => {
                ProviderResponse::Json(retrieve_model_response(&request))
            }
            _ => {
                let mut error = ProviderError::not_implemented("gemini provider skeleton");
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
    if model.contains("status-403") {
        return Some(
            ProviderError::permission_error("permission_denied", "simulated gemini forbidden")
                .with_provider_type("permission_error")
                .with_provider_param("key")
                .with_provider_request_id("gem_req_403")
                .with_upstream_error(json!({
                    "error": {
                        "code": 403,
                        "message": "simulated gemini forbidden",
                        "status": "PERMISSION_DENIED",
                        "details": [{
                            "@type": "type.googleapis.com/google.rpc.ErrorInfo",
                            "reason": "API_KEY_INVALID",
                            "metadata": {
                                "parameter": "key"
                            }
                        }]
                    },
                    "request_id": "gem_req_403"
                })),
        );
    }
    if model.contains("status-400") {
        return Some(
            ProviderError::bad_request("invalid_request", "simulated gemini bad request")
                .with_provider_type("invalid_argument")
                .with_provider_param("contents")
                .with_provider_request_id("gem_req_400")
                .with_upstream_error(json!({
                    "error": {
                        "code": 400,
                        "message": "simulated gemini bad request",
                        "status": "INVALID_ARGUMENT",
                        "details": [{
                            "@type": "type.googleapis.com/google.rpc.BadRequest",
                            "fieldViolations": [{
                                "field": "contents",
                                "description": "invalid contents payload"
                            }]
                        }]
                    },
                    "request_id": "gem_req_400"
                })),
        );
    }
    if model.contains("status-404") {
        return Some(
            ProviderError::not_found("model_not_found", "simulated gemini model missing")
                .with_provider_type("not_found")
                .with_provider_request_id("gem_req_404")
                .with_upstream_error(json!({
                    "error": {
                        "code": 404,
                        "message": "simulated gemini model missing",
                        "status": "NOT_FOUND",
                        "details": [{
                            "@type": "type.googleapis.com/google.rpc.ResourceInfo",
                            "resourceType": "model",
                            "resourceName": request.model.upstream
                        }]
                    },
                    "request_id": "gem_req_404"
                })),
        );
    }
    if model.contains("status-429") {
        return Some(
            ProviderError::rate_limited("rate_limit_exceeded", "simulated gemini rate limit")
                .with_provider_type("resource_exhausted")
                .with_provider_param("key")
                .with_provider_request_id("gem_req_429")
                .with_upstream_error(json!({
                    "error": {
                        "code": 429,
                        "message": "simulated gemini rate limit",
                        "status": "RESOURCE_EXHAUSTED",
                        "details": [{
                            "@type": "type.googleapis.com/google.rpc.QuotaFailure",
                            "violations": [{
                                "subject": "key",
                                "description": "quota exhausted"
                            }]
                        }]
                    },
                    "request_id": "gem_req_429"
                })),
        );
    }
    if model.contains("status-500") {
        return Some(
            ProviderError::upstream_status(
                500,
                "upstream_5xx",
                "simulated gemini upstream failure",
            )
            .with_provider_type("server_error")
            .with_provider_request_id("gem_req_500")
            .with_upstream_error(json!({
                "error": {
                    "code": 500,
                    "message": "simulated gemini upstream failure",
                    "status": "INTERNAL",
                    "details": [{
                        "@type": "type.googleapis.com/google.rpc.DebugInfo",
                        "detail": "simulated upstream failure"
                    }]
                },
                "request_id": "gem_req_500"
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
            "provider": "gemini",
            "owned_by": "google"
        }),
        Some(UsageSummary::default()),
    )
}

fn chat_completion_response(request: &ProviderRequest) -> ProviderResponse {
    let prompt = extract_body_text(request).unwrap_or_else(|| "gemini prompt".to_string());
    let reply = format!("gemini completion for {}", prompt);
    let interrupted = request.model.requested.contains("stream-interrupted");
    let usage = if request.model.requested.contains("unknown-usage") {
        None
    } else {
        Some(UsageSummary {
            prompt_tokens: Some(prompt.len() as u64),
            completion_tokens: Some(reply.len() as u64),
            total_tokens: Some((prompt.len() + reply.len()) as u64),
        })
    };
    if matches!(request.options.stream_mode, StreamMode::Sse) {
        let mut message = json!({
            "candidates": [{
                "content": {
                    "parts": [{"text": reply}]
                }
            }]
        });
        if let Some(ref usage) = usage {
            message["usageMetadata"] = json!({
                "promptTokenCount": usage.prompt_tokens.unwrap_or_default(),
                "candidatesTokenCount": usage.completion_tokens.unwrap_or_default(),
                "totalTokenCount": usage.total_tokens.unwrap_or_default()
            });
        }
        ProviderResponse::Stream(provider_core::StreamResponse {
            content_type: "text/event-stream".into(),
            usage,
            body: Some(if interrupted {
                format!(
                    "event: message\ndata: {}\n\nevent: error\ndata: {{\"error\":{{\"code\":500,\"message\":\"upstream stream interrupted\",\"status\":\"INTERNAL\",\"details\":[{{\"@type\":\"type.googleapis.com/google.rpc.ErrorInfo\",\"reason\":\"STREAM_INTERRUPTED\"}}]}},\"request_id\":\"{}\"}}\n\n",
                    message,
                    provider_success_request_id(request)
                )
            } else {
                format!("event: message\ndata: {}\n\ndata: [DONE]\n\n", message)
            }),
            completed: !interrupted,
            finish_reason: Some(if interrupted { "ERROR" } else { "STOP" }.into()),
            provider_request_id: Some(provider_success_request_id(request)),
        })
    } else {
        let mut payload = json!({
            "candidates": [{
                "content": {
                    "parts": [{"text": reply}]
                },
                "finishReason": "STOP"
            }],
            "modelVersion": request.model.upstream
        });
        if let Some(ref usage) = usage {
            payload["usageMetadata"] = json!({
                "promptTokenCount": usage.prompt_tokens.unwrap_or_default(),
                "candidatesTokenCount": usage.completion_tokens.unwrap_or_default(),
                "totalTokenCount": usage.total_tokens.unwrap_or_default()
            });
        }
        ProviderResponse::Json(json_response(request, payload, usage))
    }
}

fn responses_response(request: &ProviderRequest) -> provider_core::JsonResponse {
    let summary = extract_body_text(request).unwrap_or_else(|| "gemini response".to_string());
    json_response(
        request,
        json!({
            "responseId": format!("gemini-{}", request.model.upstream),
            "model": request.model.upstream,
            "status": "completed",
            "output": [{
                "type": "text",
                "text": summary
            }],
            "usageMetadata": {
                "promptTokenCount": 0,
                "candidatesTokenCount": summary.len(),
                "totalTokenCount": summary.len()
            }
        }),
        Some(UsageSummary {
            prompt_tokens: Some(0),
            completion_tokens: Some(summary.len() as u64),
            total_tokens: Some(summary.len() as u64),
        }),
    )
}

fn embeddings_response(request: &ProviderRequest) -> provider_core::JsonResponse {
    let input = extract_body_text(request).unwrap_or_else(|| "embedding".to_string());
    json_response(
        request,
        json!({
            "embedding": {
                "values": [
                    input.len() as f32 / 10.0,
                    request.model.upstream.len() as f32 / 10.0,
                    request.channel.channel_id as f32
                ]
            }
        }),
        Some(UsageSummary {
            prompt_tokens: Some(input.len() as u64),
            completion_tokens: Some(0),
            total_tokens: Some(input.len() as u64),
        }),
    )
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
        "gem_ok_{}_{}",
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
                .get("input")
                .cloned()
                .or_else(|| value.get("contents").cloned())
                .or_else(|| value.get("prompt").cloned())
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
            .remove("text")
            .and_then(value_to_string)
            .or_else(|| map.remove("content").and_then(value_to_string))
            .or_else(|| map.remove("parts").and_then(value_to_string)),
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

    fn sse_has_done(payload: &str) -> bool {
        payload
            .split("\n\n")
            .any(|block| block.lines().any(|line| line.trim() == "data: [DONE]"))
    }

    fn dummy_request(operation: OperationKind) -> ProviderRequest {
        ProviderRequest {
            operation,
            channel: ResolvedChannel {
                channel_id: 9,
                provider_kind: ProviderKind::Gemini,
                base_url: None,
                credential: None,
            },
            model: ResolvedModel {
                requested: "gemini-2.5-pro".into(),
                upstream: "gemini-2.5-pro".into(),
            },
            headers: HashMap::new(),
            body: RequestPayload::Json(
                json!({
                    "input": "say hi"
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
            request_id: RequestId("gemini-test".into()),
            route_tag: RouteTag::Relay,
            method: "POST".into(),
            path: "/v1beta/models".into(),
            client_ip: None,
            language: None,
        })
    }

    #[tokio::test]
    async fn invoke_returns_json_for_supported_operations() {
        let provider = GeminiProvider::default();
        for operation in [
            OperationKind::ChatCompletions,
            OperationKind::Responses,
            OperationKind::Embeddings,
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
    async fn retrieve_model_returns_google_owned_metadata() {
        let provider = GeminiProvider::default();
        let request = dummy_request(OperationKind::RetrieveModel);

        let response = provider.invoke(&dummy_context(), request).await.unwrap();
        let ProviderResponse::Json(json) = response else {
            panic!("expected json response");
        };
        assert_eq!(
            json.provider_request_id.as_deref(),
            Some("gem_ok_gemini-2.5-pro_9")
        );
        let payload: Value = serde_json::from_str(&json.payload).unwrap();
        assert_eq!(payload["id"], "gemini-2.5-pro");
        assert_eq!(payload["object"], "model");
        assert_eq!(payload["provider"], "gemini");
        assert_eq!(payload["owned_by"], "google");
    }

    #[tokio::test]
    async fn list_models_returns_gemini_model_list() {
        let provider = GeminiProvider::default();
        let request = dummy_request(OperationKind::ListModels);

        let response = provider.invoke(&dummy_context(), request).await.unwrap();
        let ProviderResponse::Json(json) = response else {
            panic!("expected json response");
        };
        assert_eq!(
            json.provider_request_id.as_deref(),
            Some("gem_ok_gemini-2.5-pro_9")
        );
        let payload: Value = serde_json::from_str(&json.payload).unwrap();
        assert_eq!(payload["object"], "list");
        assert_eq!(payload["data"][0]["object"], "model");
        assert_eq!(payload["data"][0]["id"], "gemini-2.5-pro");
    }

    #[tokio::test]
    async fn invoke_returns_error_for_unsupported_operation() {
        let provider = GeminiProvider::default();
        let request = dummy_request(OperationKind::Messages);
        let err = provider
            .invoke(&dummy_context(), request)
            .await
            .unwrap_err();
        assert_eq!(err.message, "gemini provider skeleton");
    }

    #[tokio::test]
    async fn chat_completion_uses_contents_from_request_body() {
        let provider = GeminiProvider::default();
        let mut request = dummy_request(OperationKind::ChatCompletions);
        request.body = RequestPayload::Json(
            json!({
                "contents": [{"parts": [{"text": "gemini provider text"}]}]
            })
            .to_string(),
        );

        let response = provider.invoke(&dummy_context(), request).await.unwrap();
        let ProviderResponse::Json(json) = response else {
            panic!("expected json response");
        };
        let payload: Value = serde_json::from_str(&json.payload).unwrap();
        assert_eq!(payload["modelVersion"], "gemini-2.5-pro");
        assert_eq!(payload["candidates"][0]["finishReason"], "STOP");
        assert_eq!(
            payload["candidates"][0]["content"]["parts"][0]["text"],
            "gemini completion for gemini provider text"
        );
        assert_eq!(
            payload["usageMetadata"]["promptTokenCount"].as_u64(),
            Some("gemini provider text".len() as u64)
        );
        assert!(
            payload["usageMetadata"]["candidatesTokenCount"]
                .as_u64()
                .unwrap_or_default()
                > 0
        );
    }

    #[tokio::test]
    async fn chat_completion_returns_stream_for_sse_mode() {
        let provider = GeminiProvider::default();
        let mut request = dummy_request(OperationKind::ChatCompletions);
        request.options.stream_mode = StreamMode::Sse;

        let response = provider.invoke(&dummy_context(), request).await.unwrap();
        let ProviderResponse::Stream(stream) = response else {
            panic!("expected stream response");
        };
        assert_eq!(stream.content_type, "text/event-stream");
        let body = stream.body.as_deref().unwrap_or_default();
        let message = sse_event_json(body, "message");
        assert_eq!(
            message["candidates"][0]["content"]["parts"][0]["text"],
            "gemini completion for say hi"
        );
        assert_eq!(
            message["usageMetadata"]["promptTokenCount"].as_u64(),
            Some(6)
        );
        assert!(
            message["usageMetadata"]["totalTokenCount"]
                .as_u64()
                .unwrap_or_default()
                > 0
        );
        assert!(sse_has_done(body));
        assert!(stream.completed);
    }

    #[tokio::test]
    async fn list_models_omits_duplicate_ids_when_requested_matches_upstream() {
        let provider = GeminiProvider::default();
        let request = dummy_request(OperationKind::ListModels);

        let response = provider.invoke(&dummy_context(), request).await.unwrap();
        let ProviderResponse::Json(json) = response else {
            panic!("expected json response");
        };
        let payload: Value = serde_json::from_str(&json.payload).unwrap();
        let data = payload["data"].as_array().unwrap();
        assert_eq!(data.len(), 1);
        assert_eq!(data[0]["id"], "gemini-2.5-pro");
    }

    #[tokio::test]
    async fn chat_completion_unknown_usage_omits_usage_metadata() {
        let provider = GeminiProvider::default();
        let mut json_request = dummy_request(OperationKind::ChatCompletions);
        json_request.model.requested = "gemini-2.5-pro-unknown-usage".into();

        let response = provider
            .invoke(&dummy_context(), json_request)
            .await
            .unwrap();
        let ProviderResponse::Json(json) = response else {
            panic!("expected json response");
        };
        assert!(json.usage.is_none());
        let payload: Value = serde_json::from_str(&json.payload).unwrap();
        assert!(payload.get("usageMetadata").is_none());

        let mut stream_request = dummy_request(OperationKind::ChatCompletions);
        stream_request.model.requested = "gemini-2.5-pro-stream-interrupted-unknown-usage".into();
        stream_request.options.stream_mode = StreamMode::Sse;

        let response = provider
            .invoke(&dummy_context(), stream_request)
            .await
            .unwrap();
        let ProviderResponse::Stream(stream) = response else {
            panic!("expected stream response");
        };
        assert!(stream.usage.is_none());
        let message = sse_event_json(stream.body.as_deref().unwrap_or_default(), "message");
        assert!(message.get("usageMetadata").is_none());
    }

    #[tokio::test]
    async fn responses_include_usage_metadata() {
        let provider = GeminiProvider::default();
        let mut request = dummy_request(OperationKind::Responses);
        request.body = RequestPayload::Json(
            json!({
                "input": [{"role": "user", "content": "gemini response text"}]
            })
            .to_string(),
        );

        let response = provider.invoke(&dummy_context(), request).await.unwrap();
        let ProviderResponse::Json(json) = response else {
            panic!("expected json response");
        };
        let payload: Value = serde_json::from_str(&json.payload).unwrap();
        assert_eq!(payload["status"], "completed");
        assert_eq!(payload["model"], "gemini-2.5-pro");
        assert_eq!(payload["output"][0]["type"], "text");
        assert_eq!(payload["output"][0]["text"], "gemini response text");
        assert!(
            payload["usageMetadata"]["totalTokenCount"]
                .as_u64()
                .unwrap_or_default()
                > 0
        );
    }

    #[tokio::test]
    async fn embeddings_uses_input_from_request_body() {
        let provider = GeminiProvider::default();
        let mut request = dummy_request(OperationKind::Embeddings);
        request.body = RequestPayload::Json(
            json!({
                "input": "embed me"
            })
            .to_string(),
        );

        let response = provider.invoke(&dummy_context(), request).await.unwrap();
        let ProviderResponse::Json(json) = response else {
            panic!("expected json response");
        };
        assert_eq!(json.usage.and_then(|usage| usage.total_tokens), Some(8));
    }
}
