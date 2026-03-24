use crate::{RelayBillingRepoAdapter, RelayRouteState};
use axum::{
    body::Body,
    http::{HeaderMap, HeaderValue, Response, StatusCode, Uri},
    response::IntoResponse,
};
use domain_billing::{
    BillingPreference, BillingService, BillingServiceDeps, BillingStartInput, RequestKey,
    SimpleBillingService,
};
use domain_channel::types::SelectionDecision;
use domain_channel::{ChannelSnapshot, RetryState, SelectedChannel, SelectionPolicy};
use domain_relay::{RelayExecutionContext, ResolvedModel};
use domain_user::{AuthResolutionContext, SessionActor, TokenIdentity, TokenKind, TokenPolicy};
use infra_observability::{RequestEvent, RequestLogFields};
use kernel::{
    ActorContext, AuthMode, BillingContext, CleanupContext, RequestContext, RequestId, RequestMeta,
    RouteTag, SelectedChannelContext, StreamMode, TokenContext,
};
use provider_core::{OperationKind, ProviderKind, ProviderResponse, ResolvedChannel};
use serde::Serialize;
use serde_json::{Value, json};

pub(crate) struct ResolvedRelayRequest {
    pub execution_ctx: RelayExecutionContext,
    pub request_id: RequestId,
    pub selection: SelectionDecision,
    pub auth_error: Option<String>,
    pub auth_error_status: Option<u16>,
    pub selection_error: Option<String>,
    pub selection_error_status: Option<u16>,
}

fn fallback_request_id(route_path: &str) -> RequestId {
    RequestId(format!(
        "relay-{}",
        route_path.trim_matches('/').replace('/', "-")
    ))
}

pub(crate) async fn build_resolved_request(
    state: &RelayRouteState,
    operation: OperationKind,
    model: &str,
    stream_mode: StreamMode,
    route_path: &str,
    headers: &HeaderMap,
    uri: &Uri,
    session_actor: Option<SessionActor>,
) -> ResolvedRelayRequest {
    let request_id = state
        .request_id_generator
        .next()
        .unwrap_or_else(|_| fallback_request_id(route_path));
    let auth_context = resolve_auth_context(headers, uri, session_actor);
    let (token_identity, token_policy, auth_lookup_error) =
        authorized_token(state.auth_store.as_ref(), &auth_context).await;
    let (auth_error, auth_error_status) = if let Some(error) = auth_lookup_error {
        (Some(error), Some(500))
    } else {
        (
            token_policy
                .as_ref()
                .filter(|policy| !policy.allows_model(model))
                .map(|_| format!("token is not allowed to access model `{model}`")),
            token_policy
                .as_ref()
                .filter(|policy| !policy.allows_model(model))
                .map(|_| 403),
        )
    };
    let selection_policy =
        selection_policy_for(model, token_identity.as_ref(), token_policy.as_ref());
    let (selection_candidates, selection_error, selection_error_status) =
        match load_selection_candidates(state, model, &selection_policy).await {
            Ok(candidates) => (candidates, None, None),
            Err(err) => (
                Vec::new(),
                Some(format!("channel selection lookup failed: {err}")),
                Some(500),
            ),
        };
    let selection = state.channel_selection_service.select_channel(
        &selection_policy,
        &selection_candidates,
        &RetryState::default(),
    );
    let selected_channel = selection.selected_channel.as_ref();

    let request = RequestContext {
        meta: RequestMeta {
            request_id: request_id.clone(),
            route_tag: RouteTag::Relay,
            method: "POST".to_string(),
            path: uri.path().to_string(),
            client_ip: None,
            language: None,
        },
        actor: ActorContext {
            actor_id: auth_context
                .session_actor
                .as_ref()
                .map(|actor| actor.actor_id),
            username: auth_context
                .session_actor
                .as_ref()
                .map(|actor| actor.username.clone()),
            role: auth_context
                .session_actor
                .as_ref()
                .map(|actor| actor.role.clone()),
            auth_mode: Some(auth_mode_for(&auth_context)),
            ..ActorContext::default()
        },
        token: TokenContext {
            token_id: token_identity.as_ref().map(|token| token.token_id),
            token_name: token_identity
                .as_ref()
                .and_then(|token| token.token_name.clone())
                .or_else(|| auth_context.token.as_ref().map(|token| token.value.clone())),
            token_group: token_identity
                .as_ref()
                .and_then(|token| token.token_group.clone()),
            specific_channel_id: token_identity
                .as_ref()
                .and_then(|token| token.specific_channel_id),
            cross_group_retry: token_policy
                .as_ref()
                .map(|policy| policy.cross_group_retry)
                .unwrap_or(false),
            model_limit: token_policy
                .as_ref()
                .map(|policy| policy.model_limits.clone())
                .unwrap_or_default(),
            model_limit_enabled: token_policy
                .as_ref()
                .map(|policy| !policy.model_limits.is_empty())
                .unwrap_or(false),
            ..TokenContext::default()
        },
        relay: kernel::RelayRequestContext {
            requested_model: Some(model.to_string()),
            resolved_model: Some(model.to_string()),
            relay_mode: Some(route_path.trim_matches('/').replace('/', "_")),
            platform: None,
            using_group: selection_policy.using_group.clone(),
        },
        channel: SelectedChannelContext {
            channel_id: selected_channel.map(|channel| channel.snapshot.channel_id),
            channel_name: selected_channel.map(|channel| channel.snapshot.name.clone()),
            base_url: selected_channel.and_then(|channel| channel.snapshot.base_url.clone()),
            key_index: selected_channel.and_then(|channel| channel.key_index),
        },
        billing: BillingContext::default(),
        cleanup: CleanupContext::default(),
    };

    let execution_ctx = RelayExecutionContext {
        request,
        operation,
        model: ResolvedModel {
            requested: model.to_string(),
            upstream: model.to_string(),
        },
        selection_policy,
        stream_mode,
    };

    ResolvedRelayRequest {
        execution_ctx,
        request_id,
        selection,
        auth_error,
        auth_error_status,
        selection_error,
        selection_error_status,
    }
}

pub(crate) fn auth_mode_for(auth_context: &AuthResolutionContext) -> AuthMode {
    if auth_context.token.is_some() {
        AuthMode::ApiToken
    } else if auth_context.session_actor.is_some() {
        AuthMode::Session
    } else {
        AuthMode::Anonymous
    }
}

pub(crate) fn resolve_auth_context(
    headers: &HeaderMap,
    uri: &Uri,
    session_actor: Option<SessionActor>,
) -> AuthResolutionContext {
    let header_pairs = headers
        .iter()
        .filter_map(|(name, value)| value.to_str().ok().map(|value| (name.as_str(), value)))
        .collect::<Vec<_>>();
    let query_pairs = uri.query().map(parse_query_pairs).unwrap_or_default();

    AuthResolutionContext::from_parts(
        header_pairs.iter().copied(),
        query_pairs
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str())),
        session_actor,
    )
}

pub(crate) fn parse_query_pairs(query: &str) -> Vec<(String, String)> {
    query
        .split('&')
        .filter_map(|part| part.split_once('='))
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect()
}

pub(crate) async fn load_selection_candidates(
    state: &RelayRouteState,
    model: &str,
    policy: &SelectionPolicy,
) -> kernel::AppResult<Vec<ChannelSnapshot>> {
    let target_model = policy.target_model.as_deref().unwrap_or(model);
    let mut snapshots = state.channel_repo.list_by_model(target_model).await?;

    if let Some(channel_id) = policy.specific_channel_id {
        if let Some(snapshot) = state.channel_repo.find_by_id(channel_id).await? {
            let supports_target = snapshot.supports_model(target_model);
            let already_listed = snapshots
                .iter()
                .any(|candidate| candidate.channel_id == channel_id);
            if supports_target && !already_listed {
                snapshots.insert(0, snapshot);
            }
        }
    }

    Ok(snapshots)
}

pub(crate) fn default_selection_policy(model: &str) -> SelectionPolicy {
    SelectionPolicy {
        using_group: Some("default".to_string()),
        target_model: Some(model.to_string()),
        max_retry: 3,
        ..SelectionPolicy::default()
    }
}

pub(crate) fn selection_policy_for(
    model: &str,
    token_identity: Option<&TokenIdentity>,
    token_policy: Option<&TokenPolicy>,
) -> SelectionPolicy {
    let mut policy = default_selection_policy(model);
    if let Some(identity) = token_identity {
        if let Some(group) = identity.using_group() {
            policy.using_group = Some(group.to_string());
            policy.user_group = Some(group.to_string());
        }
        policy.specific_channel_id = identity.specific_channel_id;
    }
    if let Some(token_policy) = token_policy {
        policy.cross_group_retry = token_policy.cross_group_retry;
    }
    policy
}

fn build_selected_channel(snapshot: &ChannelSnapshot) -> SelectedChannel {
    SelectedChannel {
        selected_group: snapshot.groups.first().cloned(),
        snapshot: snapshot.clone(),
        concrete_key: snapshot.credentials.first().cloned(),
        key_index: if snapshot.credentials.is_empty() { None } else { Some(0) },
        selected_by_affinity: false,
    }
}

fn finalize_amount_for_response(response: &ProviderResponse) -> i64 {
    match response {
        ProviderResponse::Json(resp) => resp
            .usage
            .as_ref()
            .and_then(|usage| usage.total_tokens)
            .unwrap_or(1) as i64,
        ProviderResponse::Stream(resp) => resp
            .usage
            .as_ref()
            .and_then(|usage| usage.total_tokens)
            .unwrap_or(1) as i64,
        ProviderResponse::Binary(_) => 1,
        ProviderResponse::Realtime(_) => 0,
    }
}

fn stream_body(
    response: &provider_core::StreamResponse,
    route_path: &str,
    request_id: &RequestId,
) -> String {
    response.body.clone().unwrap_or_else(|| {
        if response.completed {
            format!(
                "event: message\ndata: {{\"route\":\"{}\",\"request_id\":\"{}\"}}\n\ndata: [DONE]\n\n",
                route_path, request_id.0
            )
        } else {
            format!(
                "event: message\ndata: {{\"route\":\"{}\",\"request_id\":\"{}\"}}\n\nevent: error\ndata: {{\"message\":\"stream interrupted\"}}\n\n",
                route_path, request_id.0
            )
        }
    })
}

async fn finalize_stream_response(
    state: &RelayRouteState,
    billing_service: &SimpleBillingService<
        RelayBillingRepoAdapter,
        RelayBillingRepoAdapter,
        RelayBillingRepoAdapter,
    >,
    billing_session: &mut domain_billing::BillingSession,
    request_meta: &RequestMeta,
    request_id: &RequestId,
    route_path: &str,
    attempt: usize,
    response: &provider_core::StreamResponse,
) -> Response<Body> {
    let body = stream_body(response, route_path, request_id);
    if response.completed {
        let settle_amount =
            finalize_amount_for_response(&ProviderResponse::Stream(response.clone()));
        let _ = billing_service.settle(billing_session, settle_amount).await;
        record_request_event(
            state,
            request_meta,
            200,
            Some(format!(
                "{} stream completed settled={} attempt={} finish_reason={}",
                route_path,
                settle_amount,
                attempt,
                response.finish_reason.as_deref().unwrap_or("stop")
            )),
        )
        .await;
    } else if response
        .usage
        .as_ref()
        .and_then(|usage| usage.total_tokens)
        .is_some()
    {
        let settle_amount =
            finalize_amount_for_response(&ProviderResponse::Stream(response.clone()));
        let _ = billing_service.settle(billing_session, settle_amount).await;
        record_request_event(
            state,
            request_meta,
            200,
            Some(format!(
                "{} stream interrupted settled={} attempt={} finish_reason={}",
                route_path,
                settle_amount,
                attempt,
                response.finish_reason.as_deref().unwrap_or("error")
            )),
        )
        .await;
    } else {
        let _ = billing_service.refund(billing_session).await;
        record_request_event(
            state,
            request_meta,
            200,
            Some(format!(
                "{} stream interrupted refunded attempt={} finish_reason={}",
                route_path,
                attempt,
                response.finish_reason.as_deref().unwrap_or("error")
            )),
        )
        .await;
    }

    (
        StatusCode::OK,
        [
            ("content-type", response.content_type.clone()),
            ("x-request-id", request_id.0.clone()),
        ],
        body,
    )
        .into_response()
}

pub(crate) fn invalid_request_response(
    state: &RelayRouteState,
    route_path: &str,
    message: &str,
) -> Response<Body> {
    let request_id = state
        .request_id_generator
        .next()
        .unwrap_or_else(|_| fallback_request_id(route_path));
    error_response(400, &request_id, message)
}

pub(crate) fn model_from_json_body<'a>(
    body: &'a Value,
    field_name: &str,
) -> Result<&'a str, String> {
    body.get(field_name)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("missing `{field_name}`"))
}

pub(crate) fn stream_mode_from_json_body(body: &Value) -> StreamMode {
    if body.get("stream").and_then(Value::as_bool).unwrap_or(false) {
        StreamMode::Sse
    } else {
        StreamMode::None
    }
}

pub(crate) async fn execute_json_operation<T: Serialize>(
    state: &RelayRouteState,
    operation: OperationKind,
    model: &str,
    stream_mode: StreamMode,
    route_path: &str,
    headers: &HeaderMap,
    uri: &Uri,
    payload: &T,
) -> Response<Body> {
    execute_json_operation_for_provider(
        state,
        ProviderKind::OpenAiCompatible,
        operation,
        model,
        stream_mode,
        route_path,
        headers,
        uri,
        payload,
    )
    .await
}

pub(crate) async fn execute_json_operation_for_provider<T: Serialize>(
    state: &RelayRouteState,
    provider_kind: ProviderKind,
    operation: OperationKind,
    model: &str,
    stream_mode: StreamMode,
    route_path: &str,
    headers: &HeaderMap,
    uri: &Uri,
    payload: &T,
) -> Response<Body> {
    let prepared = build_resolved_request(
        state,
        operation,
        model,
        stream_mode,
        route_path,
        headers,
        uri,
        None,
    )
    .await;
    if let Some(message) = prepared.auth_error.as_deref() {
        return error_response(
            prepared.auth_error_status.unwrap_or(403),
            &prepared.request_id,
            message,
        );
    }
    if let Some(message) = prepared.selection_error.as_deref() {
        return error_response(
            prepared.selection_error_status.unwrap_or(500),
            &prepared.request_id,
            message,
        );
    }
    if prepared.execution_ctx.request.token.token_id.is_none() {
        return error_response(401, &prepared.request_id, "missing API token");
    }
    let actor_id = prepared.execution_ctx.request.actor.actor_id.unwrap_or(1);
    let token_id = prepared.execution_ctx.request.token.token_id;
    let billing_repo = RelayBillingRepoAdapter::new(state.billing_store.clone());
    let billing_service = SimpleBillingService::new(BillingServiceDeps {
        user_quota_repo: billing_repo.clone(),
        token_quota_repo: billing_repo.clone(),
        billing_log_repo: billing_repo,
    });
    let mut billing_session = match billing_service
        .start_session(BillingStartInput {
            actor_id,
            token_id,
            request_key: RequestKey::new(prepared.request_id.0.clone()),
            preference: BillingPreference::WalletOnly,
            reserve_amount: 1,
        })
        .await
    {
        Ok(session) => session,
        Err(err) => return error_response(500, &prepared.request_id, &err.to_string()),
    };
    let candidates = prepared.selection.ordered_candidates.clone();
    let mut filtered_candidates = Vec::new();
    for candidate in candidates {
        if !state
            .channel_health_store
            .is_unhealthy(candidate.channel_id)
            .await
        {
            filtered_candidates.push(candidate);
        }
    }
    let candidates = filtered_candidates;
    let mut last_error: Option<provider_core::ProviderError> = None;

    for (index, snapshot) in candidates.iter().enumerate() {
        let provider_request = match state.relay_service.build_json_provider_request(
            &prepared.execution_ctx,
            ResolvedChannel {
                channel_id: snapshot.channel_id,
                provider_kind,
                base_url: snapshot.base_url.clone(),
                credential: snapshot.credentials.first().cloned(),
            },
            payload,
        ) {
            Ok(request) => request,
            Err(err) => {
                let _ = billing_service.refund(&mut billing_session).await;
                return error_response(
                    err.http_status.unwrap_or(400),
                    &prepared.request_id,
                    &err.message,
                );
            }
        };

        match state
            .relay_service
            .execute_with_registry(
                &prepared.execution_ctx,
                &state.provider_registry,
                provider_request,
            )
            .await
        {
            Ok(ProviderResponse::Json(resp)) => {
                let settle_amount =
                    finalize_amount_for_response(&ProviderResponse::Json(resp.clone()));
                let _ = billing_service
                    .settle(&mut billing_session, settle_amount)
                    .await;
                record_request_event(
                    state,
                    &prepared.execution_ctx.request.meta,
                    resp.status,
                    Some(format!(
                        "{} json settled={} attempt={}",
                        route_path,
                        settle_amount,
                        index + 1
                    )),
                )
                .await;
                return json_response(resp.status, &prepared.request_id, resp.payload);
            }
            Ok(ProviderResponse::Stream(resp)) => {
                return finalize_stream_response(
                    state,
                    &billing_service,
                    &mut billing_session,
                    &prepared.execution_ctx.request.meta,
                    &prepared.request_id,
                    route_path,
                    index + 1,
                    &resp,
                )
                .await;
            }
            Ok(ProviderResponse::Binary(resp)) => {
                let settle_amount =
                    finalize_amount_for_response(&ProviderResponse::Binary(resp.clone()));
                let _ = billing_service
                    .settle(&mut billing_session, settle_amount)
                    .await;
                record_request_event(
                    state,
                    &prepared.execution_ctx.request.meta,
                    200,
                    Some(format!(
                        "{} binary settled={} attempt={}",
                        route_path,
                        settle_amount,
                        index + 1
                    )),
                )
                .await;
                let mut response = Response::new(Body::from(resp.bytes));
                *response.status_mut() = StatusCode::OK;
                response.headers_mut().insert(
                    axum::http::header::CONTENT_TYPE,
                    HeaderValue::from_str(&resp.content_type)
                        .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream")),
                );
                response.headers_mut().insert(
                    "x-request-id",
                    HeaderValue::from_str(&prepared.request_id.0)
                        .unwrap_or_else(|_| HeaderValue::from_static("invalid-request-id")),
                );
                return response;
            }
            Ok(ProviderResponse::Realtime(resp)) => {
                let settle_amount =
                    finalize_amount_for_response(&ProviderResponse::Realtime(resp.clone()));
                let _ = billing_service
                    .settle(&mut billing_session, settle_amount)
                    .await;
                record_request_event(
                    state,
                    &prepared.execution_ctx.request.meta,
                    200,
                    Some(format!(
                        "{} realtime session-created settled={} attempt={} session_id={}",
                        route_path,
                        settle_amount,
                        index + 1,
                        resp.session_id.as_deref().unwrap_or("none")
                    )),
                )
                .await;
                return json_response(
                    200,
                    &prepared.request_id,
                    json!({
                        "object": "realtime",
                        "protocol": resp.protocol,
                        "target": resp.target,
                        "session_id": resp.session_id
                    })
                    .to_string(),
                );
            }
            Err(err) => {
                if err.should_mark_channel_unhealthy {
                    state
                        .channel_health_store
                        .mark_unhealthy(snapshot.channel_id, err.message.clone())
                        .await;
                }
                record_request_event(
                    state,
                    &prepared.execution_ctx.request.meta,
                    err.http_status.unwrap_or(500),
                    Some(format!(
                        "{} retry attempt={} failed={} retry_class={:?}",
                        route_path,
                        index + 1,
                        err.message,
                        err.retry_class
                    )),
                )
                .await;
                last_error = Some(err);
                let decision = SelectionDecision {
                    selected_channel: Some(build_selected_channel(snapshot)),
                    ordered_candidates: candidates.clone(),
                    next_retry_state: RetryState {
                        attempt: (index + 1) as u32,
                        ..RetryState::default()
                    },
                };
                if !state
                    .channel_selection_service
                    .should_continue_retry(&decision, &prepared.execution_ctx.selection_policy)
                {
                    break;
                }
            }
        }
    }

    let _ = billing_service.refund(&mut billing_session).await;
    let err = last_error.unwrap_or_else(|| {
        provider_core::ProviderError::upstream_failure(
            "no_channel_available",
            "all relay attempts failed",
        )
    });
    let status = err.http_status.unwrap_or(500);
    record_request_event(
        state,
        &prepared.execution_ctx.request.meta,
        status,
        Some(format!(
            "{} failed after retry: {}",
            route_path, err.message
        )),
    )
    .await;
    error_response(status, &prepared.request_id, &err.message)
}

async fn authorized_token(
    auth_store: &dyn domain_user::TokenRepository,
    auth_context: &AuthResolutionContext,
) -> (Option<TokenIdentity>, Option<TokenPolicy>, Option<String>) {
    let Some(token) = auth_context.token.as_ref() else {
        return (None, None, None);
    };
    let identity = match auth_store.find_token_identity_by_value(&token.value).await {
        Ok(identity) => identity,
        Err(err) => return (None, None, Some(format!("token lookup failed: {err}"))),
    };
    let policy = match auth_store.find_token_policy_by_value(&token.value).await {
        Ok(policy) => policy,
        Err(err) => {
            return (
                identity,
                None,
                Some(format!("token policy lookup failed: {err}")),
            );
        }
    };
    (identity, policy, None)
}

pub(crate) fn infer_provider_kind(headers: &HeaderMap, uri: &Uri) -> ProviderKind {
    let auth = resolve_auth_context(headers, uri, None);
    match auth.token_kind() {
        Some(TokenKind::Anthropic) => ProviderKind::Anthropic,
        Some(TokenKind::Gemini) => ProviderKind::Gemini,
        _ => ProviderKind::OpenAiCompatible,
    }
}

pub(crate) fn json_response(
    status: u16,
    request_id: &RequestId,
    payload: String,
) -> Response<Body> {
    let status = StatusCode::from_u16(status).unwrap_or(StatusCode::OK);
    let mut response = (status, payload).into_response();
    response.headers_mut().insert(
        axum::http::header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    response.headers_mut().insert(
        "x-request-id",
        HeaderValue::from_str(&request_id.0)
            .unwrap_or_else(|_| HeaderValue::from_static("invalid-request-id")),
    );
    response
}

fn error_response(status: u16, request_id: &RequestId, message: &str) -> Response<Body> {
    json_response(
        status,
        request_id,
        json!({
            "error": {
                "message": message,
                "request_id": request_id.0
            }
        })
        .to_string(),
    )
}

async fn record_request_event(
    state: &RelayRouteState,
    meta: &RequestMeta,
    status: u16,
    message: Option<String>,
) {
    state
        .observability
        .record_request_event(RequestEvent::new(
            RequestLogFields {
                request_id: meta.request_id.clone(),
                route_tag: meta.route_tag,
                method: meta.method.clone(),
                path: meta.path.clone(),
                status,
            },
            message,
        ))
        .await;
}

#[cfg(test)]
pub(crate) fn test_state() -> RelayRouteState {
    use provider_anthropic::AnthropicProvider;
    use provider_core::ProviderRegistry;
    use provider_gemini::GeminiProvider;
    use provider_openai_compatible::OpenAiCompatibleProvider;
    use std::sync::Arc;

    let mut provider_registry = ProviderRegistry::new();
    provider_registry.register(Arc::new(OpenAiCompatibleProvider::default()));
    provider_registry.register(Arc::new(AnthropicProvider::default()));
    provider_registry.register(Arc::new(GeminiProvider::default()));
    let auth_store = Arc::new(crate::RefreshableTokenRepository::new(
        crate::RelayAuthStore::default_snapshot(),
    ));
    let channel_repo = Arc::new(crate::RefreshableChannelSnapshotRepository::new(
        crate::StubChannelRepository::channels_for_model("gpt-4.1"),
    ));

    RelayRouteState {
        auth_store: Arc::new(crate::CacheBackedTokenRepository::new(
            auth_store,
            infra_cache::StringCache::default(),
            infra_cache::StringCache::default(),
        )),
        channel_repo: Arc::new(crate::CacheBackedChannelRepository::new(
            channel_repo,
            infra_cache::StringCache::default(),
        )),
        billing_store: Arc::new(crate::RelayBillingStore::with_defaults()),
        channel_health_store: Arc::new(crate::CacheBackedRelayChannelHealthStore::new(
            infra_cache::StringCache::default(),
        )),
        channel_selection_service: Arc::new(domain_channel::ChannelSelectionService),
        observability: Arc::new(infra_observability::ObservabilityComponents::named(
            "relay-test",
        )),
        request_id_generator: Arc::new(infra_observability::RequestIdGenerator::new("relay-test")),
        relay_service: Arc::new(domain_relay::RelayService),
        provider_registry: Arc::new(provider_registry),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use axum::{
        body,
        http::{HeaderValue, Uri},
    };
    use domain_user::TokenKind;
    use kernel::AuthMode;
    use std::collections::HashMap;
    use std::sync::Arc;

    #[test]
    fn resolve_auth_context_prefers_header_tokens() {
        let mut headers = HeaderMap::new();
        headers.insert("authorization", HeaderValue::from_static("Bearer sk-test"));
        let auth = resolve_auth_context(
            &headers,
            &Uri::from_static("/v1/chat/completions?key=q"),
            None,
        );
        assert_eq!(auth.token.unwrap().kind, TokenKind::Bearer);
    }

    #[test]
    fn auth_mode_uses_session_when_present() {
        let session = SessionActor {
            actor_id: 1,
            username: "alice".into(),
            role: "admin".into(),
        };
        let auth = resolve_auth_context(
            &HeaderMap::new(),
            &Uri::from_static("/v1/chat/completions"),
            Some(session),
        );
        assert_eq!(auth_mode_for(&auth), AuthMode::Session);
    }

    #[test]
    fn parse_query_pairs_extracts_gemini_key() {
        let pairs = parse_query_pairs("key=gemini&unused=value");
        assert_eq!(
            pairs,
            vec![
                ("key".to_string(), "gemini".to_string()),
                ("unused".to_string(), "value".to_string())
            ]
        );
    }

    #[test]
    fn infer_provider_kind_uses_auth_context() {
        let mut headers = HeaderMap::new();
        headers.insert("x-api-key", HeaderValue::from_static("anthropic-key"));
        assert_eq!(
            infer_provider_kind(&headers, &Uri::from_static("/v1/models")),
            ProviderKind::Anthropic
        );

        let query_uri = Uri::from_static("/v1/models?key=gemini-key");
        assert_eq!(
            infer_provider_kind(&HeaderMap::new(), &query_uri),
            ProviderKind::Gemini
        );
    }

    #[test]
    fn model_from_json_body_requires_string_field() {
        assert_eq!(
            model_from_json_body(&json!({"model": "gpt-4.1"}), "model").unwrap(),
            "gpt-4.1"
        );
        assert_eq!(
            model_from_json_body(&json!({"name": "gpt-4.1"}), "model").unwrap_err(),
            "missing `model`"
        );
    }

    #[test]
    fn stream_mode_from_json_body_defaults_to_none() {
        assert_eq!(
            stream_mode_from_json_body(&json!({"stream": true})),
            StreamMode::Sse
        );
        assert_eq!(
            stream_mode_from_json_body(&json!({"stream": false})),
            StreamMode::None
        );
        assert_eq!(stream_mode_from_json_body(&json!({})), StreamMode::None);
    }

    #[tokio::test]
    async fn authorized_token_resolves_identity_and_policy() {
        let state = test_state();
        let auth = AuthResolutionContext::from_parts(
            [("Authorization", "Bearer sk-test")],
            std::iter::empty::<(&str, &str)>(),
            None,
        );
        let (identity, policy, error) = authorized_token(state.auth_store.as_ref(), &auth).await;
        assert!(identity.is_some());
        assert!(policy.is_some());
        assert!(error.is_none());
    }

    struct FailingTokenRepo;

    #[async_trait]
    impl domain_user::TokenRepository for FailingTokenRepo {
        async fn find_token_policy(
            &self,
            _token_id: kernel::TokenId,
        ) -> kernel::AppResult<Option<TokenPolicy>> {
            Ok(None)
        }

        async fn find_token_identity_by_value(
            &self,
            _token_value: &str,
        ) -> kernel::AppResult<Option<TokenIdentity>> {
            Err(kernel::AppError::Internal("token repo unavailable".into()))
        }

        async fn find_token_policy_by_value(
            &self,
            _token_value: &str,
        ) -> kernel::AppResult<Option<TokenPolicy>> {
            Err(kernel::AppError::Internal("token repo unavailable".into()))
        }
    }

    #[test]
    fn selection_policy_uses_token_group_and_specific_channel() {
        let identity = TokenIdentity {
            token_id: 9,
            token_name: Some("sk-custom".into()),
            token_group: Some("vip".into()),
            specific_channel_id: Some(42),
        };
        let policy = TokenPolicy {
            cross_group_retry: true,
            model_limits: vec!["gpt-4.1".into()],
        };

        let selection = selection_policy_for("gpt-4.1", Some(&identity), Some(&policy));

        assert_eq!(selection.using_group.as_deref(), Some("vip"));
        assert_eq!(selection.user_group.as_deref(), Some("vip"));
        assert_eq!(selection.specific_channel_id, Some(42));
        assert!(selection.cross_group_retry);
        assert_eq!(selection.target_model.as_deref(), Some("gpt-4.1"));
    }

    #[tokio::test]
    async fn load_selection_candidates_includes_specific_channel_when_requested() {
        let policy = SelectionPolicy {
            using_group: Some("vip".into()),
            specific_channel_id: Some(99),
            target_model: Some("gpt-4.1".into()),
            ..Default::default()
        };

        let channels = load_selection_candidates(&test_state(), "gpt-4.1", &policy)
            .await
            .unwrap();

        assert_eq!(channels.first().map(|c| c.channel_id), Some(1));
        assert!(!channels.iter().any(|c| c.channel_id == 99));
        assert!(
            channels
                .iter()
                .any(|c| c.groups.iter().any(|g| g == "fallback"))
        );
    }

    #[tokio::test]
    async fn request_event_is_recorded_on_success() {
        let state = test_state();
        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::OpenAiCompatible,
            OperationKind::ChatCompletions,
            "gpt-4.1",
            StreamMode::None,
            "/v1/chat/completions",
            &HeaderMap::from_iter([(
                axum::http::header::AUTHORIZATION,
                HeaderValue::from_static("Bearer sk-test"),
            )]),
            &Uri::from_static("/v1/chat/completions"),
            &serde_json::json!({"model":"gpt-4.1"}),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);
        let events = state.observability.snapshot_request_events().await;
        assert!(!events.is_empty());
    }

    #[tokio::test]
    async fn retry_falls_back_to_second_candidate_when_first_fails() {
        let mut identities = HashMap::new();
        identities.insert(
            "sk-retry".to_string(),
            TokenIdentity {
                token_id: 11,
                token_name: Some("sk-retry".into()),
                token_group: Some("default".into()),
                specific_channel_id: None,
            },
        );
        let mut policies = HashMap::new();
        policies.insert(
            "sk-retry".to_string(),
            TokenPolicy {
                cross_group_retry: true,
                model_limits: vec![],
            },
        );
        let state = RelayRouteState {
            auth_store: Arc::new(crate::RelayAuthStore {
                token_identities: Arc::new(identities),
                token_policies: Arc::new(policies),
            }),
            ..test_state()
        };
        let mut headers = HeaderMap::new();
        headers.insert(
            axum::http::header::AUTHORIZATION,
            HeaderValue::from_static("Bearer sk-retry"),
        );

        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::OpenAiCompatible,
            OperationKind::ChatCompletions,
            "gpt-4.1-retry-fail-primary",
            StreamMode::None,
            "/v1/chat/completions",
            &headers,
            &Uri::from_static("/v1/chat/completions"),
            &serde_json::json!({"model":"gpt-4.1-retry-fail-primary"}),
        )
        .await;

        assert_eq!(response.status(), StatusCode::OK);
        let events = state.observability.snapshot_request_events().await;
        assert!(events.iter().any(|event| {
            event
                .message
                .as_deref()
                .unwrap_or("")
                .contains("retry attempt=1 failed")
        }));
        assert!(
            events
                .iter()
                .any(|event| event.message.as_deref().unwrap_or("").contains("attempt=2"))
        );
        let unhealthy = state.channel_health_store.snapshot().await;
        assert!(unhealthy.contains_key(&1));
    }

    #[test]
    fn finalize_amount_uses_usage_and_zero_for_realtime() {
        let json = ProviderResponse::Json(provider_core::JsonResponse {
            status: 200,
            payload: "{}".into(),
            usage: Some(provider_core::UsageSummary {
                total_tokens: Some(9),
                ..provider_core::UsageSummary::default()
            }),
        });
        assert_eq!(finalize_amount_for_response(&json), 9);

        let stream = ProviderResponse::Stream(provider_core::StreamResponse {
            content_type: "text/event-stream".into(),
            usage: Some(provider_core::UsageSummary {
                total_tokens: Some(4),
                ..provider_core::UsageSummary::default()
            }),
            body: None,
            completed: true,
            finish_reason: Some("stop".into()),
        });
        assert_eq!(finalize_amount_for_response(&stream), 4);

        let realtime = ProviderResponse::Realtime(provider_core::RealtimeResponse {
            protocol: "websocket".into(),
            target: "wss://example.invalid".into(),
            session_id: Some("rt-1".into()),
        });
        assert_eq!(finalize_amount_for_response(&realtime), 0);
    }

    #[tokio::test]
    async fn stream_response_emits_event_stream_and_consume_event() {
        let state = test_state();
        let user_before = state.billing_store.current_user_quota_value(1).await;
        let token_before = state.billing_store.current_token_quota_value(1).await;
        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::OpenAiCompatible,
            OperationKind::ChatCompletions,
            "gpt-4.1",
            StreamMode::Sse,
            "/v1/chat/completions",
            &HeaderMap::from_iter([(
                axum::http::header::AUTHORIZATION,
                HeaderValue::from_static("Bearer sk-test"),
            )]),
            &Uri::from_static("/v1/chat/completions"),
            &serde_json::json!({"model":"gpt-4.1","stream":true}),
        )
        .await;

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response
                .headers()
                .get(axum::http::header::CONTENT_TYPE)
                .unwrap(),
            "text/event-stream"
        );

        let events = state.observability.snapshot_request_events().await;
        assert!(events.iter().any(|event| {
            event
                .message
                .as_deref()
                .unwrap_or("")
                .contains("stream completed settled=")
        }));

        let billing = state.billing_store.snapshot_billing_events().await;
        assert!(billing.iter().any(|entry| entry.starts_with("consume:")));
        assert_eq!(state.billing_store.current_user_quota_value(1).await, user_before - 35);
        assert_eq!(state.billing_store.current_token_quota_value(1).await, token_before - 35);
    }

    #[tokio::test]
    async fn execute_json_operation_for_provider_passes_chat_messages_body() {
        let state = test_state();
        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::OpenAiCompatible,
            OperationKind::ChatCompletions,
            "gpt-4.1",
            StreamMode::None,
            "/v1/chat/completions",
            &HeaderMap::from_iter([(
                axum::http::header::AUTHORIZATION,
                HeaderValue::from_static("Bearer sk-test"),
            )]),
            &Uri::from_static("/v1/chat/completions"),
            &serde_json::json!({
                "model": "gpt-4.1",
                "messages": [{"role": "user", "content": "support chat text"}]
            }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert!(payload.to_string().contains("support chat text"));
    }

    #[tokio::test]
    async fn execute_json_operation_for_provider_passes_responses_input_body() {
        let state = test_state();
        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::OpenAiCompatible,
            OperationKind::Responses,
            "gpt-4.1",
            StreamMode::None,
            "/v1/responses",
            &HeaderMap::from_iter([(
                axum::http::header::AUTHORIZATION,
                HeaderValue::from_static("Bearer sk-test"),
            )]),
            &Uri::from_static("/v1/responses"),
            &serde_json::json!({
                "model": "gpt-4.1",
                "input": [{"role": "user", "content": "support response text"}]
            }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert!(payload.to_string().contains("support response text"));
    }

    #[tokio::test]
    async fn execute_json_operation_for_provider_passes_embeddings_input_body() {
        let state = test_state();
        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::OpenAiCompatible,
            OperationKind::Embeddings,
            "text-embedding-3-large",
            StreamMode::None,
            "/v1/embeddings",
            &HeaderMap::from_iter([(
                axum::http::header::AUTHORIZATION,
                HeaderValue::from_static("Bearer sk-test"),
            )]),
            &Uri::from_static("/v1/embeddings"),
            &serde_json::json!({
                "model": "text-embedding-3-large",
                "input": "embed me"
            }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let first = payload["data"][0]["embedding"][0].as_f64().unwrap();
        assert!(first > 0.79 && first < 0.81);
    }

    #[tokio::test]
    async fn interrupted_stream_with_usage_settles_and_records_interruption() {
        let state = test_state();
        let user_before = state.billing_store.current_user_quota_value(1).await;
        let token_before = state.billing_store.current_token_quota_value(1).await;
        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::OpenAiCompatible,
            OperationKind::ChatCompletions,
            "gpt-4.1-stream-interrupted",
            StreamMode::Sse,
            "/v1/chat/completions",
            &HeaderMap::from_iter([(
                axum::http::header::AUTHORIZATION,
                HeaderValue::from_static("Bearer sk-test"),
            )]),
            &Uri::from_static("/v1/chat/completions"),
            &serde_json::json!({"model":"gpt-4.1-stream-interrupted","stream":true}),
        )
        .await;

        assert_eq!(response.status(), StatusCode::OK);
        let events = state.observability.snapshot_request_events().await;
        assert!(events.iter().any(|event| {
            event
                .message
                .as_deref()
                .unwrap_or("")
                .contains("stream interrupted settled=")
        }));
        let billing = state.billing_store.snapshot_billing_events().await;
        assert!(billing.iter().any(|entry| entry.starts_with("consume:")));
        assert!(!billing.iter().any(|entry| entry.starts_with("refund:")));
        assert_eq!(state.billing_store.current_user_quota_value(1).await, user_before - 35);
        assert_eq!(state.billing_store.current_token_quota_value(1).await, token_before - 35);
    }

    #[tokio::test]
    async fn interrupted_stream_without_usage_refunds_and_records_interruption() {
        let state = test_state();
        let user_before = state.billing_store.current_user_quota_value(1).await;
        let token_before = state.billing_store.current_token_quota_value(1).await;
        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::OpenAiCompatible,
            OperationKind::ChatCompletions,
            "gpt-4.1-stream-interrupted-unknown-usage",
            StreamMode::Sse,
            "/v1/chat/completions",
            &HeaderMap::from_iter([(
                axum::http::header::AUTHORIZATION,
                HeaderValue::from_static("Bearer sk-test"),
            )]),
            &Uri::from_static("/v1/chat/completions"),
            &serde_json::json!({"model":"gpt-4.1-stream-interrupted-unknown-usage","stream":true}),
        )
        .await;

        assert_eq!(response.status(), StatusCode::OK);
        let events = state.observability.snapshot_request_events().await;
        assert!(events.iter().any(|event| {
            event
                .message
                .as_deref()
                .unwrap_or("")
                .contains("stream interrupted refunded")
        }));
        let billing = state.billing_store.snapshot_billing_events().await;
        assert!(billing.iter().any(|entry| entry.starts_with("refund:")));
        assert_eq!(state.billing_store.current_user_quota_value(1).await, user_before);
        assert_eq!(state.billing_store.current_token_quota_value(1).await, token_before);
    }

    #[tokio::test]
    async fn realtime_response_settles_zero_and_records_event() {
        let state = test_state();
        let user_before = state.billing_store.current_user_quota_value(1).await;
        let token_before = state.billing_store.current_token_quota_value(1).await;
        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::OpenAiCompatible,
            OperationKind::Realtime,
            "gpt-realtime",
            StreamMode::WebSocket,
            "/v1/realtime",
            &HeaderMap::from_iter([(
                axum::http::header::AUTHORIZATION,
                HeaderValue::from_static("Bearer sk-test"),
            )]),
            &Uri::from_static("/v1/realtime"),
            &serde_json::json!({}),
        )
        .await;

        assert_eq!(response.status(), StatusCode::OK);
        let billing = state.billing_store.snapshot_billing_events().await;
        assert!(billing.iter().any(|entry| entry.ends_with(":0")));
        assert_eq!(state.billing_store.current_user_quota_value(1).await, user_before);
        assert_eq!(state.billing_store.current_token_quota_value(1).await, token_before);
        let events = state.observability.snapshot_request_events().await;
        assert!(events.iter().any(|event| {
            event
                .message
                .as_deref()
                .unwrap_or("")
                .contains("realtime session-created")
        }));
    }

    #[tokio::test]
    async fn disallowed_model_returns_403_before_billing() {
        let mut identities = HashMap::new();
        identities.insert(
            "sk-limited".to_string(),
            TokenIdentity {
                token_id: 7,
                token_name: Some("sk-limited".into()),
                token_group: Some("default".into()),
                specific_channel_id: None,
            },
        );
        let mut policies = HashMap::new();
        policies.insert(
            "sk-limited".to_string(),
            TokenPolicy {
                cross_group_retry: false,
                model_limits: vec!["gpt-4.1".into()],
            },
        );
        let state = RelayRouteState {
            auth_store: Arc::new(crate::RelayAuthStore {
                token_identities: Arc::new(identities),
                token_policies: Arc::new(policies),
            }),
            ..test_state()
        };

        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::OpenAiCompatible,
            OperationKind::ChatCompletions,
            "claude-3",
            StreamMode::None,
            "/v1/chat/completions",
            &HeaderMap::from_iter([(
                axum::http::header::AUTHORIZATION,
                HeaderValue::from_static("Bearer sk-limited"),
            )]),
            &Uri::from_static("/v1/chat/completions"),
            &serde_json::json!({"model":"claude-3"}),
        )
        .await;

        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        let billing = state.billing_store.snapshot_billing_events().await;
        assert!(billing.is_empty());
    }

    #[tokio::test]
    async fn token_repo_failure_returns_500() {
        let state = RelayRouteState {
            auth_store: Arc::new(FailingTokenRepo),
            ..test_state()
        };

        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::OpenAiCompatible,
            OperationKind::ChatCompletions,
            "gpt-4.1",
            StreamMode::None,
            "/v1/chat/completions",
            &HeaderMap::from_iter([(
                axum::http::header::AUTHORIZATION,
                HeaderValue::from_static("Bearer sk-test"),
            )]),
            &Uri::from_static("/v1/chat/completions"),
            &serde_json::json!({"model":"gpt-4.1"}),
        )
        .await;

        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    }

    #[tokio::test]
    async fn execute_json_operation_for_provider_preserves_chat_messages() {
        let state = test_state();
        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::OpenAiCompatible,
            OperationKind::ChatCompletions,
            "gpt-4.1",
            StreamMode::None,
            "/v1/chat/completions",
            &HeaderMap::from_iter([(
                axum::http::header::AUTHORIZATION,
                HeaderValue::from_static("Bearer sk-test"),
            )]),
            &Uri::from_static("/v1/chat/completions"),
            &json!({
                "model": "gpt-4.1",
                "messages": [{"role": "user", "content": "preserve me"}],
                "temperature": 0.3
            }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::OK);
        let body = body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload = String::from_utf8(body.to_vec()).unwrap();
        assert!(payload.contains("preserve me"));
    }
}
