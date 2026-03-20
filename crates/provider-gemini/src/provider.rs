use crate::patches::{GeminiVendorPatch, NoopPatch};
use async_trait::async_trait;
use kernel::RequestContext;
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

        let response = match request.operation {
            OperationKind::ChatCompletions => chat_completion_response(&request),
            OperationKind::Responses | OperationKind::ResponsesCompact => {
                responses_response(&request)
            }
            OperationKind::Embeddings => embeddings_response(&request),
            OperationKind::ListModels => list_models_response(&request),
            OperationKind::RetrieveModel => retrieve_model_response(&request),
            _ => {
                let mut error = ProviderError::not_implemented("gemini provider skeleton");
                for patch in &self.patches {
                    patch.rewrite_error(&mut error);
                }
                return Err(error);
            }
        };

        Ok(ProviderResponse::Json(response))
    }
}

fn list_models_response(request: &ProviderRequest) -> provider_core::JsonResponse {
    json_response(
        json!({
            "object": "list",
            "data": [
                {"id": request.model.requested, "object": "model"},
                {"id": request.model.upstream, "object": "model"}
            ]
        }),
        Some(UsageSummary::default()),
    )
}

fn retrieve_model_response(request: &ProviderRequest) -> provider_core::JsonResponse {
    json_response(
        json!({
            "id": request.model.upstream,
            "object": "model",
            "provider": "gemini",
            "owned_by": "google"
        }),
        Some(UsageSummary::default()),
    )
}

fn chat_completion_response(request: &ProviderRequest) -> provider_core::JsonResponse {
    let prompt = extract_body_text(request).unwrap_or_else(|| "gemini prompt".to_string());
    let reply = format!("gemini completion for {}", prompt);
    json_response(
        json!({
            "candidates": [{
                "content": {
                    "parts": [{"text": reply}]
                },
                "finishReason": "STOP"
            }],
            "modelVersion": request.model.upstream
        }),
        Some(UsageSummary {
            prompt_tokens: Some(prompt.len() as u64),
            completion_tokens: Some(reply.len() as u64),
            total_tokens: Some((prompt.len() + reply.len()) as u64),
        }),
    )
}

fn responses_response(request: &ProviderRequest) -> provider_core::JsonResponse {
    let summary = extract_body_text(request).unwrap_or_else(|| "gemini response".to_string());
    json_response(
        json!({
            "responseId": format!("gemini-{}", request.model.upstream),
            "model": request.model.upstream,
            "status": "completed",
            "output": [{
                "type": "text",
                "text": summary
            }]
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

fn json_response(payload: Value, usage: Option<UsageSummary>) -> provider_core::JsonResponse {
    provider_core::JsonResponse {
        status: 200,
        payload: payload.to_string(),
        usage,
    }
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
    async fn invoke_returns_error_for_unsupported_operation() {
        let provider = GeminiProvider::default();
        let request = dummy_request(OperationKind::Messages);
        let err = provider
            .invoke(&dummy_context(), request)
            .await
            .unwrap_err();
        assert!(err.message.contains("gemini provider skeleton"));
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
        assert!(json.payload.contains("gemini provider text"));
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
