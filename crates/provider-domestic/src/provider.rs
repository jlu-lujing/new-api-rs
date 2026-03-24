use crate::patches::{DomesticVendorPatch, NoopDomesticPatch};
use async_trait::async_trait;
use kernel::RequestContext;
use provider_core::{
    OperationKind, Provider, ProviderError, ProviderKind, ProviderRequest, ProviderResponse,
    ProviderResult, UsageSummary,
};
use serde_json::{Value, json};
use std::sync::Arc;

pub struct DomesticProvider {
    patches: Vec<Arc<dyn DomesticVendorPatch>>,
}

impl Default for DomesticProvider {
    fn default() -> Self {
        Self {
            patches: vec![Arc::new(NoopDomesticPatch)],
        }
    }
}

impl DomesticProvider {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_patch(mut self, patch: Arc<dyn DomesticVendorPatch>) -> Self {
        self.patches.push(patch);
        self
    }

    pub fn patch_names(&self) -> Vec<&'static str> {
        self.patches.iter().map(|patch| patch.name()).collect()
    }
}

#[async_trait]
impl Provider for DomesticProvider {
    fn kind(&self) -> ProviderKind {
        ProviderKind::Domestic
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
                let mut error = ProviderError::not_implemented("domestic provider skeleton");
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
            ],
            "vendor": vendor_name(request)
        }),
        Some(UsageSummary::default()),
    )
}

fn retrieve_model_response(request: &ProviderRequest) -> provider_core::JsonResponse {
    json_response(
        json!({
            "id": request.model.upstream,
            "object": "model",
            "vendor": vendor_name(request),
            "owned_by": "domestic"
        }),
        Some(UsageSummary::default()),
    )
}

fn chat_completion_response(request: &ProviderRequest) -> provider_core::JsonResponse {
    let prompt = extract_body_text(request).unwrap_or_else(|| "domestic prompt".to_string());
    let reply = format!("domestic completion for {}", prompt);
    json_response(
        json!({
            "id": format!("domestic-chat-{}", request.model.upstream),
            "object": "chat.completion",
            "vendor": vendor_name(request),
            "choices": [{
                "index": 0,
                "message": {
                    "role": "assistant",
                    "content": reply
                },
                "finish_reason": "stop"
            }]
        }),
        Some(UsageSummary {
            prompt_tokens: Some(prompt.len() as u64),
            completion_tokens: Some(reply.len() as u64),
            total_tokens: Some((prompt.len() + reply.len()) as u64),
        }),
    )
}

fn responses_response(request: &ProviderRequest) -> provider_core::JsonResponse {
    let summary = extract_body_text(request).unwrap_or_else(|| "domestic response".to_string());
    json_response(
        json!({
            "responseId": format!("domestic-{}", request.model.upstream),
            "status": "completed",
            "vendor": vendor_name(request),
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
                    request.channel.channel_id as f32,
                    request.model.upstream.len() as f32 / 10.0,
                    input.len() as f32 / 10.0
                ]
            },
            "vendor": vendor_name(request)
        }),
        Some(UsageSummary {
            prompt_tokens: Some(input.len() as u64),
            completion_tokens: Some(0),
            total_tokens: Some(input.len() as u64),
        }),
    )
}

fn vendor_name(request: &ProviderRequest) -> String {
    request
        .channel
        .base_url
        .clone()
        .unwrap_or_else(|| format!("domestic-{}", request.channel.channel_id))
}

fn json_response(payload: Value, usage: Option<UsageSummary>) -> provider_core::JsonResponse {
    provider_core::JsonResponse {
        status: 200,
        payload: payload.to_string(),
        usage,
        provider_request_id: None,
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
                .or_else(|| value.get("prompt").cloned())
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
            .remove("text")
            .and_then(value_to_string)
            .or_else(|| map.remove("content").and_then(value_to_string)),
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
                channel_id: 15,
                provider_kind: ProviderKind::Domestic,
                base_url: Some("https://domestic.invalid".into()),
                credential: None,
            },
            model: ResolvedModel {
                requested: "glm-4".into(),
                upstream: "glm-4".into(),
            },
            headers: HashMap::new(),
            body: RequestPayload::Json(
                json!({
                    "input": "hello"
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
            request_id: RequestId("domestic-test".into()),
            route_tag: RouteTag::Relay,
            method: "POST".into(),
            path: "/v1/chat/completions".into(),
            client_ip: None,
            language: None,
        })
    }

    #[tokio::test]
    async fn invoke_returns_json_for_supported_operations() {
        let provider = DomesticProvider::default();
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
        let provider = DomesticProvider::default();
        let request = dummy_request(OperationKind::Messages);
        let err = provider
            .invoke(&dummy_context(), request)
            .await
            .unwrap_err();
        assert!(err.message.contains("domestic provider skeleton"));
    }
}
