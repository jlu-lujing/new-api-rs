use crate::patches::{NoopTaskPatch, TaskVendorPatch};
use async_trait::async_trait;
use kernel::RequestContext;
use provider_core::{
    ProviderRequest, ProviderResponse, ProviderResult, TaskProvider, UsageSummary,
};
use serde_json::{Value, json};
use std::sync::Arc;

pub struct TaskPlatformProvider {
    patches: Vec<Arc<dyn TaskVendorPatch>>,
}

impl Default for TaskPlatformProvider {
    fn default() -> Self {
        Self {
            patches: vec![Arc::new(NoopTaskPatch)],
        }
    }
}

impl TaskPlatformProvider {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_patch(mut self, patch: Arc<dyn TaskVendorPatch>) -> Self {
        self.patches.push(patch);
        self
    }

    pub fn patch_names(&self) -> Vec<&'static str> {
        self.patches.iter().map(|patch| patch.name()).collect()
    }
}

#[async_trait]
impl TaskProvider for TaskPlatformProvider {
    async fn submit_task(
        &self,
        _ctx: &RequestContext,
        mut req: ProviderRequest,
    ) -> ProviderResult<ProviderResponse> {
        for patch in &self.patches {
            patch.rewrite_submit_request(&mut req);
        }
        Ok(ProviderResponse::Json(submit_response(&req)))
    }

    async fn fetch_task(
        &self,
        _ctx: &RequestContext,
        mut req: ProviderRequest,
    ) -> ProviderResult<ProviderResponse> {
        for patch in &self.patches {
            patch.rewrite_fetch_request(&mut req);
        }
        Ok(ProviderResponse::Json(fetch_response(&req)))
    }
}

fn submit_response(request: &ProviderRequest) -> provider_core::JsonResponse {
    let platform = task_platform_label(request);
    let upstream_id = format!(
        "{}_{}_{}",
        platform, request.channel.channel_id, request.model.upstream
    );
    json_response(
        json!({
            "object": "task.submit",
            "platform": platform,
            "status": "submitted",
            "task_id": format!("task-{}", request.channel.channel_id),
            "upstream_id": upstream_id,
            "model": request.model.upstream,
            "channel": channel_label(request),
            "echo": request.body.as_json_value().ok().flatten().unwrap_or_else(|| json!({}))
        }),
        usage_for_request(request),
    )
}

fn fetch_response(request: &ProviderRequest) -> provider_core::JsonResponse {
    let platform = task_platform_label(request);
    let upstream_id = extract_body_field(request, "upstream_id").unwrap_or_else(|| {
        format!(
            "{}_{}_{}",
            platform, request.channel.channel_id, request.model.upstream
        )
    });
    json_response(
        json!({
            "object": "task.fetch",
            "platform": platform,
            "status": "running",
            "task_id": format!("task-{}", request.channel.channel_id),
            "upstream_id": upstream_id,
            "progress": "50%",
            "model": request.model.upstream,
            "channel": channel_label(request)
        }),
        usage_for_request(request),
    )
}

fn json_response(payload: Value, usage: Option<UsageSummary>) -> provider_core::JsonResponse {
    provider_core::JsonResponse {
        status: 200,
        payload: payload.to_string(),
        usage,
        provider_request_id: None,
    }
}

fn usage_for_request(request: &ProviderRequest) -> Option<UsageSummary> {
    let size = request
        .body
        .as_json_str()
        .map(|body| body.len() as u64)
        .unwrap_or_default();
    Some(UsageSummary {
        prompt_tokens: Some(size),
        completion_tokens: Some(0),
        total_tokens: Some(size),
    })
}

fn task_platform_label(request: &ProviderRequest) -> &'static str {
    match extract_body_field(request, "platform").as_deref() {
        Some("suno") => "suno",
        Some("midjourney") => "midjourney",
        Some("video") => "video",
        _ => "task",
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

fn value_to_string(value: Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(flag) => Some(flag.to_string()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kernel::{RequestId, RequestMeta, RetryClass, RouteTag, StreamMode};
    use provider_core::{ProviderKind, RequestPayload, ResolvedChannel, ResolvedModel};
    use std::collections::HashMap;

    fn dummy_request() -> ProviderRequest {
        ProviderRequest {
            operation: provider_core::OperationKind::AsyncTaskSubmit,
            channel: ResolvedChannel {
                channel_id: 7,
                provider_kind: ProviderKind::Task,
                base_url: Some("https://task.invalid".into()),
                credential: None,
            },
            model: ResolvedModel {
                requested: "music-gen".into(),
                upstream: "music-gen".into(),
            },
            headers: HashMap::new(),
            body: RequestPayload::Json(
                json!({
                    "platform": "suno",
                    "prompt": "make a song"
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
            request_id: RequestId("task-provider".into()),
            route_tag: RouteTag::Relay,
            method: "POST".into(),
            path: "/tasks".into(),
            client_ip: None,
            language: None,
        })
    }

    #[tokio::test]
    async fn submit_returns_json_stub() {
        let provider = TaskPlatformProvider::default();
        let response = provider
            .submit_task(&dummy_context(), dummy_request())
            .await
            .unwrap();
        match response {
            ProviderResponse::Json(resp) => {
                assert_eq!(resp.status, 200);
                assert!(resp.payload.contains("\"task.submit\""));
                assert!(resp.payload.contains("\"suno\""));
            }
            _ => panic!("expected json response"),
        }
    }

    #[tokio::test]
    async fn fetch_returns_json_stub() {
        let provider = TaskPlatformProvider::default();
        let mut request = dummy_request();
        request.operation = provider_core::OperationKind::AsyncTaskFetch;
        request.body = RequestPayload::Json(
            json!({
                "platform": "video",
                "upstream_id": "video-123"
            })
            .to_string(),
        );

        let response = provider
            .fetch_task(&dummy_context(), request)
            .await
            .unwrap();
        match response {
            ProviderResponse::Json(resp) => {
                assert_eq!(resp.status, 200);
                assert!(resp.payload.contains("\"task.fetch\""));
                assert!(resp.payload.contains("\"video-123\""));
            }
            _ => panic!("expected json response"),
        }
    }
}
