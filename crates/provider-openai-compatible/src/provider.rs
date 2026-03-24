use crate::patches::{NoopPatch, OpenAiVendorPatch};
use async_trait::async_trait;
use kernel::RequestContext;
use provider_core::{
    OperationKind, Provider, ProviderError, ProviderKind, ProviderRequest, ProviderResponse,
    ProviderResult, StreamResponse, UsageSummary,
};
use relay_support::{chat_completion_payload, embeddings_payload, responses_payload};
use serde_json::{Value, json};
use std::sync::Arc;

pub struct OpenAiCompatibleProvider {
    patches: Vec<Arc<dyn OpenAiVendorPatch>>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use kernel::{RequestContext, RequestId, RequestMeta, RetryClass, RouteTag, StreamMode};
    use provider_core::{
        OperationKind, ProviderRequest, RequestPayload, ResolvedChannel, ResolvedModel,
    };
    use std::collections::HashMap;

    fn dummy_request(operation: OperationKind) -> ProviderRequest {
        ProviderRequest {
            operation,
            channel: ResolvedChannel {
                channel_id: 1,
                provider_kind: ProviderKind::OpenAiCompatible,
                base_url: None,
                credential: None,
            },
            model: ResolvedModel {
                requested: "gpt-4.1".into(),
                upstream: "gpt-4.1".into(),
            },
            headers: HashMap::new(),
            body: RequestPayload::Empty,
            options: provider_core::ProviderInvokeOptions {
                stream_mode: StreamMode::None,
                timeout_ms: None,
                retry_hint: RetryClass::Never,
            },
        }
    }

    fn dummy_context() -> RequestContext {
        RequestContext::with_meta(RequestMeta {
            request_id: RequestId("provider-test".into()),
            route_tag: RouteTag::Relay,
            method: "POST".into(),
            path: "/v1/test".into(),
            client_ip: None,
            language: None,
        })
    }

    #[tokio::test]
    async fn invoke_returns_json_for_supported_operations() {
        let provider = OpenAiCompatibleProvider::default();
        for operation in [
            OperationKind::ListModels,
            OperationKind::RetrieveModel,
            OperationKind::ChatCompletions,
            OperationKind::LegacyCompletions,
            OperationKind::Responses,
            OperationKind::Embeddings,
            OperationKind::Images,
            OperationKind::AudioTranscription,
            OperationKind::AudioSpeech,
            OperationKind::Rerank,
        ] {
            let request = dummy_request(operation);
            let response = provider.invoke(&dummy_context(), request).await.unwrap();
            match response {
                ProviderResponse::Json(json) => {
                    assert_eq!(json.status, 200);
                    let payload: Value = serde_json::from_str(&json.payload).unwrap();
                    assert!(
                        payload
                            .as_object()
                            .map(|object| !object.is_empty())
                            .unwrap_or(false)
                    );
                }
                _ => panic!("expected Json response"),
            }
        }
    }

    #[tokio::test]
    async fn invoke_returns_error_for_unknown_operation() {
        let provider = OpenAiCompatibleProvider::default();
        let request = dummy_request(OperationKind::Moderation);
        let err = provider
            .invoke(&dummy_context(), request)
            .await
            .unwrap_err();
        assert!(err.message.contains("openai-compatible provider skeleton"));
    }

    #[tokio::test]
    async fn chat_completion_uses_messages_content_from_request_body() {
        let provider = OpenAiCompatibleProvider::default();
        let mut request = dummy_request(OperationKind::ChatCompletions);
        request.body = RequestPayload::Json(
            serde_json::json!({
                "messages": [{"role": "user", "content": "provider chat text"}]
            })
            .to_string(),
        );

        let response = provider.invoke(&dummy_context(), request).await.unwrap();
        let ProviderResponse::Json(json) = response else {
            panic!("expected json response");
        };
        assert!(json.payload.contains("provider chat text"));
    }

    #[tokio::test]
    async fn responses_uses_input_content_from_request_body() {
        let provider = OpenAiCompatibleProvider::default();
        let mut request = dummy_request(OperationKind::Responses);
        request.body = RequestPayload::Json(
            serde_json::json!({
                "input": [{"role": "user", "content": "provider response text"}]
            })
            .to_string(),
        );

        let response = provider.invoke(&dummy_context(), request).await.unwrap();
        let ProviderResponse::Json(json) = response else {
            panic!("expected json response");
        };
        assert!(json.payload.contains("provider response text"));
    }

    #[tokio::test]
    async fn embeddings_uses_input_length_from_request_body() {
        let provider = OpenAiCompatibleProvider::default();
        let mut request = dummy_request(OperationKind::Embeddings);
        request.body = RequestPayload::Json(
            serde_json::json!({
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

    #[tokio::test]
    async fn legacy_completion_uses_prompt_from_request_body() {
        let provider = OpenAiCompatibleProvider::default();
        let mut request = dummy_request(OperationKind::LegacyCompletions);
        request.body = RequestPayload::Json(
            serde_json::json!({
                "prompt": "provider prompt text"
            })
            .to_string(),
        );

        let response = provider.invoke(&dummy_context(), request).await.unwrap();
        let ProviderResponse::Json(json) = response else {
            panic!("expected json response");
        };
        let payload: Value = serde_json::from_str(&json.payload).unwrap();
        assert!(
            payload["choices"][0]["text"]
                .as_str()
                .unwrap_or_default()
                .contains("provider prompt text")
        );
    }
}

impl Default for OpenAiCompatibleProvider {
    fn default() -> Self {
        Self {
            patches: vec![Arc::new(NoopPatch)],
        }
    }
}

impl OpenAiCompatibleProvider {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_patch(mut self, patch: Arc<dyn OpenAiVendorPatch>) -> Self {
        self.patches.push(patch);
        self
    }

    pub fn patch_names(&self) -> Vec<&'static str> {
        self.patches.iter().map(|patch| patch.name()).collect()
    }
}

#[async_trait]
impl Provider for OpenAiCompatibleProvider {
    fn kind(&self) -> ProviderKind {
        ProviderKind::OpenAiCompatible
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
            );
            for patch in &self.patches {
                patch.rewrite_error(&mut error);
            }
            return Err(error);
        }

        let response = match request.operation {
            OperationKind::ListModels => list_models_response(&request),
            OperationKind::RetrieveModel => retrieve_model_response(&request),
            OperationKind::ChatCompletions => {
                if matches!(request.options.stream_mode, kernel::StreamMode::Sse) {
                    return Ok(ProviderResponse::Stream(chat_completion_stream_response(
                        &request,
                    )));
                }
                chat_completion_response(&request)
            }
            OperationKind::LegacyCompletions => legacy_completion_response(&request),
            OperationKind::Responses | OperationKind::ResponsesCompact => {
                if matches!(request.options.stream_mode, kernel::StreamMode::Sse) {
                    return Ok(ProviderResponse::Stream(responses_stream_response(
                        &request,
                    )));
                }
                responses_response(&request)
            }
            OperationKind::Embeddings => embeddings_response(&request),
            OperationKind::Images => images_response(&request),
            OperationKind::AudioTranscription | OperationKind::AudioTranslation => {
                audio_transcription_response(&request)
            }
            OperationKind::AudioSpeech => audio_speech_response(&request),
            OperationKind::Rerank => rerank_response(&request),
            OperationKind::Realtime => {
                return Ok(ProviderResponse::Realtime(
                    provider_core::RealtimeResponse {
                        protocol: "websocket".into(),
                        target: format!("wss://realtime.invalid/{}", request.model.upstream),
                        session_id: Some(format!("rt-{}", request.model.upstream)),
                    },
                ));
            }
            _ => {
                let mut error =
                    ProviderError::not_implemented("openai-compatible provider skeleton");
                for patch in &self.patches {
                    patch.rewrite_error(&mut error);
                }
                return Err(error);
            }
        };

        Ok(ProviderResponse::Json(response))
    }
}

fn should_fail_primary(request: &ProviderRequest) -> bool {
    request.channel.channel_id == 1
        && (matches!(
            request.headers.get("x-newapi-fail-primary"),
            Some(value) if value == "true"
        ) || request.model.requested.contains("retry-fail-primary"))
}

fn list_models_response(request: &ProviderRequest) -> provider_core::JsonResponse {
    let requested = request.model.requested.clone();
    let upstream = request.model.upstream.clone();
    json_response(
        json!({
            "object": "list",
            "data": [
                {"id": requested, "object": "model"},
                {"id": upstream, "object": "model"}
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
            "root": request.model.requested,
            "owned_by": "openai",
            "metadata": {
                "channel": channel_label(request),
                "provider_kind": format!("{:?}", request.channel.provider_kind),
                "credential_present": request.channel.credential.is_some(),
                "key_index": request.channel.channel_id.min(request.channel.channel_id) - request.channel.channel_id + 0
            }
        }),
        Some(UsageSummary::default()),
    )
}

fn chat_completion_response(request: &ProviderRequest) -> provider_core::JsonResponse {
    let prompt = extract_body_text(request).unwrap_or_else(|| "stub reply".to_string());
    let text = format!("stub chat completion for {}", prompt);
    let mut payload = chat_completion_payload(&request.model.upstream, &channel_label(request), &text);
    payload["choices"][0]["message"]["metadata"]["credential_present"] = Value::Bool(request.channel.credential.is_some());
    payload["choices"][0]["message"]["metadata"]["key_index"] = match request.channel.credential {
        Some(_) => Value::from(0),
        None => Value::Null,
    };
    json_response(payload, Some(usage_for_text(&text)))
}

fn chat_completion_stream_response(request: &ProviderRequest) -> StreamResponse {
    let prompt = extract_body_text(request).unwrap_or_else(|| "stub reply".to_string());
    let text = format!("stub chat completion for {}", prompt);
    let interrupted = request.model.requested.contains("stream-interrupted");
    StreamResponse {
        content_type: "text/event-stream".into(),
        usage: if request.model.requested.contains("unknown-usage") {
            None
        } else {
            Some(usage_for_text(&text))
        },
        body: Some(if interrupted {
            format!(
                "event: message\ndata: {{\"delta\":\"{}\"}}\n\nevent: error\ndata: {{\"message\":\"upstream stream interrupted\"}}\n\n",
                text
            )
        } else {
            format!(
                "event: message\ndata: {{\"delta\":\"{}\"}}\n\ndata: [DONE]\n\n",
                text
            )
        }),
        completed: !interrupted,
        finish_reason: Some(if interrupted { "error" } else { "stop" }.into()),
    }
}

fn legacy_completion_response(request: &ProviderRequest) -> provider_core::JsonResponse {
    let prompt = extract_body_field(request, "prompt").unwrap_or_else(|| "stub".to_string());
    let text = format!("legacy completion for {}", prompt);
    json_response(
        json!({
            "id": format!("cmpl-{}", request.model.upstream),
            "object": "text_completion",
            "model": request.model.upstream,
            "choices": [{"text": text, "index": 0, "finish_reason": "stop"}],
            "usage": {
                "prompt_tokens": prompt.len(),
                "completion_tokens": text.len(),
                "total_tokens": prompt.len() + text.len()
            }
        }),
        Some(usage_for_prompt_and_text(&prompt, &text)),
    )
}

fn responses_response(request: &ProviderRequest) -> provider_core::JsonResponse {
    let summary = extract_body_text(request).unwrap_or_else(|| "stub response".to_string());
    let mut payload = responses_payload(&request.model.upstream, &channel_label(request), &summary);
    payload["metadata"]["credential_present"] = Value::Bool(request.channel.credential.is_some());
    payload["metadata"]["key_index"] = match request.channel.credential {
        Some(_) => Value::from(0),
        None => Value::Null,
    };
    json_response(payload, Some(usage_for_text(&summary)))
}

fn responses_stream_response(request: &ProviderRequest) -> StreamResponse {
    let summary = extract_body_text(request).unwrap_or_else(|| "stub response".to_string());
    let interrupted = request.model.requested.contains("stream-interrupted");
    StreamResponse {
        content_type: "text/event-stream".into(),
        usage: if request.model.requested.contains("unknown-usage") {
            None
        } else {
            Some(usage_for_text(&summary))
        },
        body: Some(if interrupted {
            format!(
                "event: response.output_text.delta\ndata: {{\"delta\":\"{}\"}}\n\nevent: error\ndata: {{\"message\":\"upstream stream interrupted\"}}\n\n",
                summary
            )
        } else {
            format!(
                "event: response.output_text.delta\ndata: {{\"delta\":\"{}\"}}\n\ndata: [DONE]\n\n",
                summary
            )
        }),
        completed: !interrupted,
        finish_reason: Some(if interrupted { "error" } else { "stop" }.into()),
    }
}

fn embeddings_response(request: &ProviderRequest) -> provider_core::JsonResponse {
    let input = extract_body_text(request).unwrap_or_else(|| "embedding".to_string());
    let vector = vec![
        input.len() as f32 / 10.0,
        request.model.upstream.len() as f32 / 10.0,
        request.channel.channel_id as f32,
    ];
    let payload = embeddings_payload(&request.model.upstream, &vector);
    json_response(
        payload,
        Some(UsageSummary {
            prompt_tokens: Some(input.len() as u64),
            completion_tokens: Some(0),
            total_tokens: Some(input.len() as u64),
        }),
    )
}

fn images_response(request: &ProviderRequest) -> provider_core::JsonResponse {
    json_response(
        json!({
            "created": 1,
            "data": [{
                "url": format!("{}/images/{}.png", channel_label(request), request.model.upstream)
            }]
        }),
        Some(UsageSummary::default()),
    )
}

fn audio_transcription_response(request: &ProviderRequest) -> provider_core::JsonResponse {
    let text = extract_body_text(request).unwrap_or_else(|| "audio transcription".to_string());
    json_response(
        json!({
            "text": format!("transcribed: {}", text),
            "language": "en"
        }),
        Some(usage_for_text(&text)),
    )
}

fn audio_speech_response(request: &ProviderRequest) -> provider_core::JsonResponse {
    let text = extract_body_text(request).unwrap_or_else(|| "audio speech".to_string());
    json_response(
        json!({
            "object": "audio.speech",
            "format": "mp3",
            "url": format!("{}/audio/{}.mp3", channel_label(request), request.model.upstream),
            "text": text
        }),
        Some(usage_for_text(request.model.upstream.as_str())),
    )
}

fn rerank_response(request: &ProviderRequest) -> provider_core::JsonResponse {
    json_response(
        json!({
            "results": [{
                "index": 0,
                "relevance_score": 0.99
            }],
            "model": request.model.upstream
        }),
        Some(UsageSummary::default()),
    )
}

fn json_response(payload: Value, usage: Option<UsageSummary>) -> provider_core::JsonResponse {
    provider_core::JsonResponse {
        status: 200,
        payload: payload.to_string(),
        usage,
    }
}

fn channel_label(request: &ProviderRequest) -> String {
    request
        .channel
        .base_url
        .clone()
        .unwrap_or_else(|| format!("channel-{}", request.channel.channel_id))
}

fn extract_body_field(request: &ProviderRequest, key: &str) -> Option<String> {
    request
        .body
        .as_json_value()
        .ok()
        .flatten()
        .and_then(|value| value.get(key).cloned())
        .and_then(value_to_string)
}

fn extract_body_text(request: &ProviderRequest) -> Option<String> {
    extract_body_field(request, "input")
        .or_else(|| extract_body_field(request, "prompt"))
        .or_else(|| extract_body_field(request, "messages"))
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

fn usage_for_text(text: &str) -> UsageSummary {
    UsageSummary {
        prompt_tokens: Some(0),
        completion_tokens: Some(text.len() as u64),
        total_tokens: Some(text.len() as u64),
    }
}

fn usage_for_prompt_and_text(prompt: &str, text: &str) -> UsageSummary {
    UsageSummary {
        prompt_tokens: Some(prompt.len() as u64),
        completion_tokens: Some(text.len() as u64),
        total_tokens: Some((prompt.len() + text.len()) as u64),
    }
}
