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
    use crate::patches::OpenAiVendorPatch;
    use kernel::{RequestContext, RequestId, RequestMeta, RetryClass, RouteTag, StreamMode};
    use provider_core::{
        OperationKind, ProviderRequest, RequestPayload, ResolvedChannel, ResolvedModel,
    };
    use std::collections::HashMap;
    use std::sync::Arc;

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

    struct TestPatch;

    impl OpenAiVendorPatch for TestPatch {
        fn name(&self) -> &'static str {
            "test"
        }

        fn rewrite_request(&self, request: &mut ProviderRequest) {
            if request.model.requested.contains("status-404") {
                return;
            }
            request.model.requested = "gpt-4.1-patched".into();
            request.model.upstream = "gpt-4.1-patched-upstream".into();
        }

        fn rewrite_error(&self, error: &mut ProviderError) {
            error.provider_code = Some("patched_error".into());
            error.provider_type = Some("patched_type".into());
        }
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
    async fn list_models_returns_openai_model_list() {
        let provider = OpenAiCompatibleProvider::default();
        let request = dummy_request(OperationKind::ListModels);

        let response = provider.invoke(&dummy_context(), request).await.unwrap();
        let ProviderResponse::Json(json) = response else {
            panic!("expected json response");
        };
        assert_eq!(json.provider_request_id.as_deref(), Some("oai_ok_list_1"));
        let payload: Value = serde_json::from_str(&json.payload).unwrap();
        assert_eq!(payload["object"], "list");
        assert_eq!(payload["data"][0]["object"], "model");
        assert_eq!(payload["data"][0]["id"], "gpt-4.1");
        assert_eq!(payload["data"].as_array().map(Vec::len), Some(1));
    }

    #[tokio::test]
    async fn retrieve_model_returns_openai_owned_metadata() {
        let provider = OpenAiCompatibleProvider::default();
        let request = dummy_request(OperationKind::RetrieveModel);

        let response = provider.invoke(&dummy_context(), request).await.unwrap();
        let ProviderResponse::Json(json) = response else {
            panic!("expected json response");
        };
        assert_eq!(json.provider_request_id.as_deref(), Some("oai_ok_retrieve_1"));
        let payload: Value = serde_json::from_str(&json.payload).unwrap();
        assert_eq!(payload["id"], "gpt-4.1");
        assert_eq!(payload["object"], "model");
        assert_eq!(payload["root"], "gpt-4.1");
        assert_eq!(payload["owned_by"], "openai");
        assert_eq!(
            payload["metadata"]["provider_kind"],
            "OpenAiCompatible"
        );
    }

    #[tokio::test]
    async fn simulated_status_error_preserves_openai_error_envelope() {
        let provider = OpenAiCompatibleProvider::default();
        let mut request = dummy_request(OperationKind::RetrieveModel);
        request.model.requested = "gpt-4.1-status-404".into();
        request.model.upstream = "gpt-4.1-status-404".into();

        let err = provider
            .invoke(&dummy_context(), request)
            .await
            .unwrap_err();
        assert_eq!(err.http_status, Some(404));
        assert_eq!(err.provider_code.as_deref(), Some("model_not_found"));
        assert_eq!(err.provider_type.as_deref(), Some("invalid_request_error"));
        assert_eq!(err.provider_param.as_deref(), Some("model"));
        assert_eq!(err.provider_request_id.as_deref(), Some("oai_req_404"));
        let upstream = err.upstream_error.as_ref().unwrap();
        assert_eq!(upstream["request_id"], "oai_req_404");
        assert_eq!(upstream["error"]["type"], "invalid_request_error");
        assert_eq!(upstream["error"]["code"], "model_not_found");
        assert_eq!(upstream["error"]["param"], "model");
    }

    #[tokio::test]
    async fn invoke_returns_error_for_unknown_operation() {
        let provider = OpenAiCompatibleProvider::default();
        let request = dummy_request(OperationKind::Moderation);
        let err = provider
            .invoke(&dummy_context(), request)
            .await
            .unwrap_err();
        assert_eq!(err.message, "openai-compatible provider skeleton");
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
        let payload: Value = serde_json::from_str(&json.payload).unwrap();
        assert_eq!(payload["object"], "chat.completion");
        assert_eq!(payload["model"], "gpt-4.1");
        assert_eq!(payload["choices"][0]["message"]["role"], "assistant");
        assert_eq!(
            payload["choices"][0]["message"]["content"][0]["type"],
            "output_text"
        );
        assert_eq!(
            payload["choices"][0]["message"]["content"][0]["text"],
            "stub chat completion for provider chat text"
        );
    }

    #[tokio::test]
    async fn chat_completion_returns_stream_for_sse_mode() {
        let provider = OpenAiCompatibleProvider::default();
        let mut request = dummy_request(OperationKind::ChatCompletions);
        request.options.stream_mode = StreamMode::Sse;
        request.body = RequestPayload::Json(
            serde_json::json!({
                "messages": [{"role": "user", "content": "provider chat text"}]
            })
            .to_string(),
        );

        let response = provider.invoke(&dummy_context(), request).await.unwrap();
        let ProviderResponse::Stream(stream) = response else {
            panic!("expected stream response");
        };
        assert_eq!(stream.content_type, "text/event-stream");
        assert_eq!(stream.provider_request_id.as_deref(), Some("oai_ok_chat_1"));
        let body = stream.body.as_deref().unwrap_or_default();
        let message = sse_event_json(body, "message");
        assert_eq!(message["delta"], "stub chat completion for provider chat text");
        assert!(sse_has_done(body));
        assert!(stream.completed);
    }

    #[tokio::test]
    async fn chat_completion_interrupted_stream_returns_error_event() {
        let provider = OpenAiCompatibleProvider::default();
        let mut request = dummy_request(OperationKind::ChatCompletions);
        request.options.stream_mode = StreamMode::Sse;
        request.model.requested = "gpt-4.1-stream-interrupted".into();
        request.body = RequestPayload::Json(
            serde_json::json!({
                "messages": [{"role": "user", "content": "provider chat text"}]
            })
            .to_string(),
        );

        let response = provider.invoke(&dummy_context(), request).await.unwrap();
        let ProviderResponse::Stream(stream) = response else {
            panic!("expected stream response");
        };
        assert!(!stream.completed);
        assert_eq!(stream.finish_reason.as_deref(), Some("error"));
        let body = stream.body.as_deref().unwrap_or_default();
        let message = sse_event_json(body, "message");
        assert_eq!(message["delta"], "stub chat completion for provider chat text");
        let error = sse_event_json(body, "error");
        assert_eq!(error["message"], "upstream stream interrupted");
        assert!(!sse_has_done(body));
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
        let payload: Value = serde_json::from_str(&json.payload).unwrap();
        assert_eq!(payload["object"], "response");
        assert_eq!(payload["status"], "completed");
        assert_eq!(payload["model"], "gpt-4.1");
        assert_eq!(payload["output"][0]["type"], "message");
        assert_eq!(payload["output"][0]["content"][0]["type"], "output_text");
        assert_eq!(payload["output"][0]["content"][0]["text"], "provider response text");
        assert!(payload["usage"]["total_tokens"].as_u64().unwrap_or_default() > 0);
    }

    #[tokio::test]
    async fn responses_returns_stream_for_sse_mode() {
        let provider = OpenAiCompatibleProvider::default();
        let mut request = dummy_request(OperationKind::Responses);
        request.options.stream_mode = StreamMode::Sse;
        request.body = RequestPayload::Json(
            serde_json::json!({
                "input": [{"role": "user", "content": "provider response text"}]
            })
            .to_string(),
        );

        let response = provider.invoke(&dummy_context(), request).await.unwrap();
        let ProviderResponse::Stream(stream) = response else {
            panic!("expected stream response");
        };
        assert_eq!(stream.content_type, "text/event-stream");
        assert_eq!(stream.provider_request_id.as_deref(), Some("oai_ok_responses_1"));
        let body = stream.body.as_deref().unwrap_or_default();
        let delta = sse_event_json(body, "response.output_text.delta");
        assert_eq!(delta["delta"], "provider response text");
        assert!(sse_has_done(body));
        assert!(stream.completed);
    }

    #[tokio::test]
    async fn responses_interrupted_stream_returns_error_event() {
        let provider = OpenAiCompatibleProvider::default();
        let mut request = dummy_request(OperationKind::Responses);
        request.options.stream_mode = StreamMode::Sse;
        request.model.requested = "gpt-4.1-stream-interrupted".into();
        request.body = RequestPayload::Json(
            serde_json::json!({
                "input": [{"role": "user", "content": "provider response text"}]
            })
            .to_string(),
        );

        let response = provider.invoke(&dummy_context(), request).await.unwrap();
        let ProviderResponse::Stream(stream) = response else {
            panic!("expected stream response");
        };
        assert!(!stream.completed);
        assert_eq!(stream.finish_reason.as_deref(), Some("error"));
        let body = stream.body.as_deref().unwrap_or_default();
        let delta = sse_event_json(body, "response.output_text.delta");
        assert_eq!(delta["delta"], "provider response text");
        let error = sse_event_json(body, "error");
        assert_eq!(error["message"], "upstream stream interrupted");
        assert!(!sse_has_done(body));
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
        assert_eq!(payload["object"], "text_completion");
        assert_eq!(payload["model"], "gpt-4.1");
        assert_eq!(payload["choices"][0]["finish_reason"], "stop");
        assert_eq!(payload["choices"][0]["text"], "legacy completion for provider prompt text");
        assert!(payload["usage"]["total_tokens"].as_u64().unwrap_or_default() > 0);
    }

    #[tokio::test]
    async fn legacy_completion_returns_stream_for_sse_mode() {
        let provider = OpenAiCompatibleProvider::default();
        let mut request = dummy_request(OperationKind::LegacyCompletions);
        request.options.stream_mode = StreamMode::Sse;
        request.body = RequestPayload::Json(
            serde_json::json!({
                "prompt": "provider prompt text"
            })
            .to_string(),
        );

        let response = provider.invoke(&dummy_context(), request).await.unwrap();
        let ProviderResponse::Stream(stream) = response else {
            panic!("expected stream response");
        };
        assert_eq!(stream.content_type, "text/event-stream");
        assert_eq!(stream.provider_request_id.as_deref(), Some("oai_ok_completion_1"));
        let body = stream.body.as_deref().unwrap_or_default();
        let completion = sse_event_json(body, "completion");
        assert_eq!(completion["text"], "legacy completion for provider prompt text");
        assert!(sse_has_done(body));
        assert!(stream.completed);
    }

    #[tokio::test]
    async fn legacy_completion_interrupted_stream_returns_error_event() {
        let provider = OpenAiCompatibleProvider::default();
        let mut request = dummy_request(OperationKind::LegacyCompletions);
        request.options.stream_mode = StreamMode::Sse;
        request.model.requested = "gpt-4.1-stream-interrupted".into();
        request.body = RequestPayload::Json(
            serde_json::json!({
                "prompt": "provider prompt text"
            })
            .to_string(),
        );

        let response = provider.invoke(&dummy_context(), request).await.unwrap();
        let ProviderResponse::Stream(stream) = response else {
            panic!("expected stream response");
        };
        assert!(!stream.completed);
        assert_eq!(stream.finish_reason.as_deref(), Some("error"));
        let body = stream.body.as_deref().unwrap_or_default();
        let completion = sse_event_json(body, "completion");
        assert_eq!(completion["text"], "legacy completion for provider prompt text");
        let error = sse_event_json(body, "error");
        assert_eq!(error["message"], "upstream stream interrupted");
        assert!(!sse_has_done(body));
    }

    #[tokio::test]
    async fn unknown_usage_stream_suppresses_usage_summary() {
        let provider = OpenAiCompatibleProvider::default();

        let mut chat = dummy_request(OperationKind::ChatCompletions);
        chat.options.stream_mode = StreamMode::Sse;
        chat.model.requested = "gpt-4.1-stream-interrupted-unknown-usage".into();
        let response = provider.invoke(&dummy_context(), chat).await.unwrap();
        let ProviderResponse::Stream(chat_stream) = response else {
            panic!("expected stream response");
        };
        assert!(chat_stream.usage.is_none());

        let mut responses = dummy_request(OperationKind::Responses);
        responses.options.stream_mode = StreamMode::Sse;
        responses.model.requested = "gpt-4.1-stream-interrupted-unknown-usage".into();
        let response = provider.invoke(&dummy_context(), responses).await.unwrap();
        let ProviderResponse::Stream(responses_stream) = response else {
            panic!("expected stream response");
        };
        assert!(responses_stream.usage.is_none());

        let mut completions = dummy_request(OperationKind::LegacyCompletions);
        completions.options.stream_mode = StreamMode::Sse;
        completions.model.requested = "gpt-4.1-stream-interrupted-unknown-usage".into();
        let response = provider
            .invoke(&dummy_context(), completions)
            .await
            .unwrap();
        let ProviderResponse::Stream(completion_stream) = response else {
            panic!("expected stream response");
        };
        assert!(completion_stream.usage.is_none());
    }

    #[tokio::test]
    async fn realtime_returns_websocket_target_and_request_id() {
        let provider = OpenAiCompatibleProvider::default();
        let mut request = dummy_request(OperationKind::Realtime);
        request.model = ResolvedModel {
            requested: "gpt-realtime".into(),
            upstream: "gpt-realtime".into(),
        };

        let response = provider.invoke(&dummy_context(), request).await.unwrap();
        let ProviderResponse::Realtime(realtime) = response else {
            panic!("expected realtime response");
        };
        assert_eq!(realtime.protocol, "websocket");
        assert_eq!(realtime.target, "wss://realtime.invalid/gpt-realtime");
        assert_eq!(realtime.session_id.as_deref(), Some("rt-gpt-realtime"));
        assert_eq!(realtime.provider_request_id.as_deref(), Some("oai_ok_realtime_1"));
    }

    #[tokio::test]
    async fn vendor_patch_rewrites_request_and_error() {
        let provider = OpenAiCompatibleProvider::new().with_patch(Arc::new(TestPatch));

        let response = provider
            .invoke(&dummy_context(), dummy_request(OperationKind::RetrieveModel))
            .await
            .unwrap();
        let ProviderResponse::Json(json) = response else {
            panic!("expected json response");
        };
        let payload: Value = serde_json::from_str(&json.payload).unwrap();
        assert_eq!(payload["id"], "gpt-4.1-patched-upstream");
        assert_eq!(payload["root"], "gpt-4.1-patched");

        let mut error_request = dummy_request(OperationKind::RetrieveModel);
        error_request.model.requested = "gpt-4.1-status-404".into();
        error_request.model.upstream = "gpt-4.1-status-404".into();
        let err = provider
            .invoke(&dummy_context(), error_request)
            .await
            .unwrap_err();
        assert_eq!(err.provider_code.as_deref(), Some("patched_error"));
        assert_eq!(err.provider_type.as_deref(), Some("patched_type"));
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

        if let Some(mut error) = simulated_status_error(&request) {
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
            OperationKind::LegacyCompletions => {
                if matches!(request.options.stream_mode, kernel::StreamMode::Sse) {
                    return Ok(ProviderResponse::Stream(legacy_completion_stream_response(
                        &request,
                    )));
                }
                legacy_completion_response(&request)
            }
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
                        provider_request_id: Some(provider_success_request_id(&request)),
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

fn simulated_status_error(request: &ProviderRequest) -> Option<ProviderError> {
    let model = request.model.requested.as_str();
    if model.contains("status-401") {
        return Some(
            ProviderError::authentication_error(
                "invalid_api_key",
                "simulated upstream unauthorized",
            )
            .with_provider_type("invalid_request_error")
            .with_provider_param("api_key")
            .with_provider_request_id("oai_req_401")
            .with_upstream_error(json!({
                "error": {
                    "message": "simulated upstream unauthorized",
                    "type": "invalid_request_error",
                    "param": "api_key",
                    "code": "invalid_api_key"
                },
                "request_id": "oai_req_401"
            })),
        );
    }
    if model.contains("status-403") {
        return Some(
            ProviderError::permission_error("permission_denied", "simulated upstream forbidden")
                .with_provider_type("permission_error")
                .with_provider_param("organization")
                .with_provider_request_id("oai_req_403")
                .with_upstream_error(json!({
                    "error": {
                        "message": "simulated upstream forbidden",
                        "type": "permission_error",
                        "param": "organization",
                        "code": "permission_denied"
                    },
                    "request_id": "oai_req_403"
                })),
        );
    }
    if model.contains("status-404") {
        return Some(
            ProviderError::not_found("model_not_found", "simulated upstream not found")
                .with_provider_type("invalid_request_error")
                .with_provider_param("model")
                .with_provider_request_id("oai_req_404")
                .with_upstream_error(json!({
                    "error": {
                        "message": "simulated upstream not found",
                        "type": "invalid_request_error",
                        "param": "model",
                        "code": "model_not_found"
                    },
                    "request_id": "oai_req_404"
                })),
        );
    }
    if model.contains("status-429") {
        return Some(
            ProviderError::rate_limited("rate_limit_exceeded", "simulated upstream rate limit")
                .with_provider_type("insufficient_quota")
                .with_provider_request_id("oai_req_429")
                .with_upstream_error(json!({
                    "error": {
                        "message": "simulated upstream rate limit",
                        "type": "insufficient_quota",
                        "param": null,
                        "code": "rate_limit_exceeded"
                    },
                    "request_id": "oai_req_429"
                })),
        );
    }
    if model.contains("status-529") {
        return Some(
            ProviderError::upstream_status(529, "overloaded", "simulated upstream overload")
                .with_provider_type("server_error")
                .with_provider_request_id("oai_req_529")
                .with_upstream_error(json!({
                    "error": {
                        "message": "simulated upstream overload",
                        "type": "server_error",
                        "param": null,
                        "code": "overloaded"
                    },
                    "request_id": "oai_req_529"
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
            "root": request.model.requested,
            "owned_by": "openai",
            "metadata": {
                "channel": channel_label(request),
                "provider_kind": format!("{:?}", request.channel.provider_kind)
            }
        }),
        Some(UsageSummary::default()),
    )
}

fn chat_completion_response(request: &ProviderRequest) -> provider_core::JsonResponse {
    let prompt = extract_body_text(request).unwrap_or_else(|| "stub reply".to_string());
    let text = format!("stub chat completion for {}", prompt);
    let payload = chat_completion_payload(&request.model.upstream, &channel_label(request), &text);
    json_response(request, payload, Some(usage_for_text(&text)))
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
        provider_request_id: Some(provider_success_request_id(request)),
    }
}

fn legacy_completion_response(request: &ProviderRequest) -> provider_core::JsonResponse {
    let prompt = extract_body_field(request, "prompt").unwrap_or_else(|| "stub".to_string());
    let text = format!("legacy completion for {}", prompt);
    json_response(
        request,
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

fn legacy_completion_stream_response(request: &ProviderRequest) -> StreamResponse {
    let prompt = extract_body_field(request, "prompt").unwrap_or_else(|| "stub".to_string());
    let text = format!("legacy completion for {}", prompt);
    let interrupted = request.model.requested.contains("stream-interrupted");
    StreamResponse {
        content_type: "text/event-stream".into(),
        usage: if request.model.requested.contains("unknown-usage") {
            None
        } else {
            Some(usage_for_prompt_and_text(&prompt, &text))
        },
        body: Some(if interrupted {
            format!(
                "event: completion\ndata: {{\"text\":\"{}\"}}\n\nevent: error\ndata: {{\"message\":\"upstream stream interrupted\"}}\n\n",
                text
            )
        } else {
            format!(
                "event: completion\ndata: {{\"text\":\"{}\"}}\n\ndata: [DONE]\n\n",
                text
            )
        }),
        completed: !interrupted,
        finish_reason: Some(if interrupted { "error" } else { "stop" }.into()),
        provider_request_id: Some(provider_success_request_id(request)),
    }
}

fn responses_response(request: &ProviderRequest) -> provider_core::JsonResponse {
    let summary = extract_body_text(request).unwrap_or_else(|| "stub response".to_string());
    let payload = responses_payload(&request.model.upstream, &channel_label(request), &summary);
    json_response(request, payload, Some(usage_for_text(&summary)))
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
        provider_request_id: Some(provider_success_request_id(request)),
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
        request,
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
        request,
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
        request,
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
        request,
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
        request,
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
        "oai_ok_{}_{}",
        operation_suffix(request.operation),
        request.channel.channel_id
    )
}

fn operation_suffix(operation: OperationKind) -> &'static str {
    match operation {
        OperationKind::ListModels => "list",
        OperationKind::RetrieveModel => "retrieve",
        OperationKind::ChatCompletions => "chat",
        OperationKind::LegacyCompletions => "completion",
        OperationKind::Responses | OperationKind::ResponsesCompact => "responses",
        OperationKind::Embeddings => "embeddings",
        OperationKind::Images => "images",
        OperationKind::AudioTranscription | OperationKind::AudioTranslation => "audio_text",
        OperationKind::AudioSpeech => "speech",
        OperationKind::Rerank => "rerank",
        OperationKind::Moderation => "moderation",
        OperationKind::Messages => "messages",
        OperationKind::Realtime => "realtime",
        OperationKind::AsyncTaskSubmit => "task_submit",
        OperationKind::AsyncTaskFetch => "task_fetch",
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
