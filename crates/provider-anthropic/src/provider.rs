use crate::patches::{AnthropicVendorPatch, NoopPatch};
use async_trait::async_trait;
use kernel::RequestContext;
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

        let response = match request.operation {
            OperationKind::Messages => messages_response(&request),
            OperationKind::ListModels => list_models_response(&request),
            OperationKind::RetrieveModel => retrieve_model_response(&request),
            _ => {
                let mut error = ProviderError::not_implemented("anthropic provider skeleton");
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
            "provider": "anthropic",
            "owned_by": "anthropic"
        }),
        Some(UsageSummary::default()),
    )
}

fn messages_response(request: &ProviderRequest) -> provider_core::JsonResponse {
    let content = extract_body_text(request).unwrap_or_else(|| "stub message".to_string());
    let reply = format!("anthropic reply for {}", content);
    json_response(
        json!({
            "id": format!("msg_{}", request.model.upstream),
            "type": "message",
            "role": "assistant",
            "model": request.model.upstream,
            "content": [{
                "type": "text",
                "text": reply
            }],
            "stop_reason": "end_turn",
            "usage": {
                "input_tokens": content.len(),
                "output_tokens": reply.len()
            }
        }),
        Some(UsageSummary {
            prompt_tokens: Some(content.len() as u64),
            completion_tokens: Some(reply.len() as u64),
            total_tokens: Some((content.len() + reply.len()) as u64),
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
    async fn invoke_returns_error_for_unsupported_operation() {
        let provider = AnthropicProvider::default();
        let request = dummy_request(OperationKind::Embeddings);
        let err = provider
            .invoke(&dummy_context(), request)
            .await
            .unwrap_err();
        assert!(err.message.contains("anthropic provider skeleton"));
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
        assert!(json.payload.contains("anthropic provider text"));
    }
}
