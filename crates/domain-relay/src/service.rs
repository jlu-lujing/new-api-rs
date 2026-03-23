use domain_billing::BillingSource;
use domain_channel::{RetryState, SelectionPolicy};
use kernel::{RequestContext, StreamMode};
use provider_core::{
    OperationKind, ProviderError, ProviderRegistry, ProviderRequest, ProviderResponse,
    RequestPayload, ResolvedChannel,
};
use serde::Serialize;

use crate::meta::{provider_headers, provider_options};
use crate::{RelayAttempt, RelayExecutionPlan, RelayOutcome, ResolvedModel};

#[derive(Debug, Clone)]
pub struct RelayExecutionContext {
    pub request: RequestContext,
    pub operation: OperationKind,
    pub model: ResolvedModel,
    pub selection_policy: SelectionPolicy,
    pub stream_mode: StreamMode,
}

#[derive(Debug, Clone)]
pub struct PreparedProviderCall {
    pub plan: RelayExecutionPlan,
    pub attempt: RelayAttempt,
    pub request: ProviderRequest,
}

#[derive(Default)]
pub struct RelayService;

impl RelayService {
    pub fn build_execution_plan(&self, ctx: &RelayExecutionContext) -> RelayExecutionPlan {
        RelayExecutionPlan {
            operation: ctx.operation,
            model: ctx.model.clone(),
            selection_policy: ctx.selection_policy.clone(),
            stream_mode: ctx.stream_mode,
        }
    }

    pub fn start_attempt(&self) -> RelayAttempt {
        RelayAttempt {
            retry: RetryState::default(),
            selected_channel: None,
        }
    }

    pub fn build_provider_request(
        &self,
        ctx: &RelayExecutionContext,
        channel: ResolvedChannel,
        body: RequestPayload,
    ) -> ProviderRequest {
        ProviderRequest {
            operation: ctx.operation,
            channel,
            model: provider_core::ResolvedModel {
                requested: ctx.model.requested.clone(),
                upstream: ctx.model.upstream.clone(),
            },
            headers: provider_headers(ctx.operation, &ctx.model),
            body,
            options: provider_core::ProviderInvokeOptions {
                ..provider_options(ctx.stream_mode)
            },
        }
    }

    pub async fn execute_with_registry(
        &self,
        ctx: &RelayExecutionContext,
        registry: &ProviderRegistry,
        request: ProviderRequest,
    ) -> Result<ProviderResponse, ProviderError> {
        let provider = registry
            .get(request.channel.provider_kind)
            .ok_or_else(|| ProviderError::not_implemented("provider not registered"))?;

        provider.invoke(&ctx.request, request).await
    }

    pub fn build_json_provider_request<T: Serialize>(
        &self,
        ctx: &RelayExecutionContext,
        channel: ResolvedChannel,
        payload: &T,
    ) -> Result<ProviderRequest, ProviderError> {
        let body = serde_json::to_string(payload).map_err(|err| provider_error_from(err))?;
        Ok(self.build_provider_request(ctx, channel, RequestPayload::Json(body)))
    }

    pub async fn execute_json<T: Serialize>(
        &self,
        ctx: &RelayExecutionContext,
        registry: &ProviderRegistry,
        channel: ResolvedChannel,
        payload: &T,
    ) -> Result<ProviderResponse, ProviderError> {
        let request = self.build_json_provider_request(ctx, channel, payload)?;
        self.execute_with_registry(ctx, registry, request).await
    }

    pub fn prepare_call(
        &self,
        ctx: &RelayExecutionContext,
        channel: ResolvedChannel,
        body: RequestPayload,
    ) -> PreparedProviderCall {
        let plan = self.build_execution_plan(ctx);
        let request = self.build_provider_request(ctx, channel, body);
        PreparedProviderCall {
            plan,
            attempt: self.start_attempt(),
            request,
        }
    }

    pub fn record_selected_channel(
        &self,
        attempt: RelayAttempt,
        selected_channel: Option<domain_channel::SelectedChannel>,
    ) -> RelayAttempt {
        attempt.with_selected_channel(selected_channel)
    }

    pub fn outcome_from_response(
        &self,
        response: &ProviderResponse,
        consumed_quota: Option<i64>,
        billing_source: Option<BillingSource>,
    ) -> RelayOutcome {
        let usage = match response {
            ProviderResponse::Json(resp) => resp.usage.clone(),
            ProviderResponse::Stream(resp) => resp.usage.clone(),
            ProviderResponse::Binary(_) | ProviderResponse::Realtime(_) => None,
        };
        RelayOutcome::success(consumed_quota, billing_source, usage)
    }

    pub fn outcome_from_error(&self, error: &ProviderError) -> RelayOutcome {
        RelayOutcome::failure(error.message.clone())
    }
}

fn provider_error_from(err: serde_json::Error) -> ProviderError {
    ProviderError {
        http_status: Some(400),
        provider_code: Some("invalid_payload".to_string()),
        provider_type: None,
        provider_param: None,
        provider_request_id: None,
        upstream_error: None,
        message: format!("json serialization failed: {err}"),
        retry_class: kernel::RetryClass::SameChannel,
        should_mark_channel_unhealthy: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use kernel::{RequestContext, RequestId, RequestMeta, RouteTag};
    use provider_core::{ProviderKind, ProviderResponse, ProviderResult};
    use std::sync::Arc;

    struct DummyProvider;

    #[async_trait]
    impl provider_core::Provider for DummyProvider {
        fn kind(&self) -> ProviderKind {
            ProviderKind::OpenAiCompatible
        }

        async fn invoke(
            &self,
            _ctx: &RequestContext,
            request: ProviderRequest,
        ) -> ProviderResult<ProviderResponse> {
            Ok(ProviderResponse::Json(provider_core::JsonResponse {
                status: 200,
                payload: format!("{:?}", request.body),
                usage: None,
                provider_request_id: None,
            }))
        }
    }

    fn make_ctx(model: &str) -> RelayExecutionContext {
        let request = RequestContext::with_meta(RequestMeta {
            request_id: RequestId("test".into()),
            route_tag: RouteTag::Relay,
            method: "POST".into(),
            path: "/v1/chat".into(),
            client_ip: None,
            language: None,
        });
        RelayExecutionContext {
            request,
            operation: OperationKind::ChatCompletions,
            model: ResolvedModel {
                requested: model.into(),
                upstream: model.into(),
            },
            selection_policy: SelectionPolicy::default(),
            stream_mode: StreamMode::None,
        }
    }

    #[tokio::test]
    async fn execute_json_calls_provider() {
        let service = RelayService::default();
        let ctx = make_ctx("gpt-4.1");
        let channel = ResolvedChannel {
            channel_id: 1,
            provider_kind: ProviderKind::OpenAiCompatible,
            base_url: None,
            credential: None,
        };
        let mut registry = ProviderRegistry::new();
        registry.register(Arc::new(DummyProvider));
        let response = service
            .execute_json(&ctx, &registry, channel, &serde_json::json!({"foo": "bar"}))
            .await
            .unwrap();
        if let ProviderResponse::Json(json) = response {
            assert_eq!(json.status, 200);
        } else {
            panic!("expected json response");
        }
    }

    #[test]
    fn prepare_call_builds_plan_attempt_and_request() {
        let service = RelayService::default();
        let ctx = make_ctx("gpt-4.1");
        let prepared = service.prepare_call(
            &ctx,
            ResolvedChannel {
                channel_id: 1,
                provider_kind: ProviderKind::OpenAiCompatible,
                base_url: Some("https://example.invalid".into()),
                credential: None,
            },
            RequestPayload::Empty,
        );
        assert_eq!(prepared.plan.model.upstream, "gpt-4.1");
        assert_eq!(prepared.request.channel.channel_id, 1);
        assert_eq!(prepared.attempt.retry.attempt, 0);
    }

    #[test]
    fn outcome_helpers_capture_success_and_failure() {
        let service = RelayService::default();
        let success = service.outcome_from_response(
            &ProviderResponse::Json(provider_core::JsonResponse {
                status: 200,
                payload: "{}".into(),
                usage: Some(provider_core::UsageSummary {
                    total_tokens: Some(42),
                    ..provider_core::UsageSummary::default()
                }),
                provider_request_id: None,
            }),
            Some(100),
            Some(BillingSource::Wallet),
        );
        assert!(success.succeeded);
        assert_eq!(success.consumed_quota, Some(100));
        assert_eq!(success.usage.unwrap().total_tokens, Some(42));

        let failure = service.outcome_from_error(&ProviderError::bad_request("bad", "invalid"));
        assert!(!failure.succeeded);
        assert_eq!(failure.failure_message.as_deref(), Some("invalid"));
    }
}
