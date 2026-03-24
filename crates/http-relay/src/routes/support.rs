use crate::{RelayBillingRepoAdapter, RelayRequestBillingSnapshot, RelayRouteState};
use axum::{
    body::Body,
    http::{HeaderMap, HeaderValue, Response, StatusCode, Uri},
    response::IntoResponse,
};
use domain_billing::{
    BillingPreference, BillingService, BillingServiceDeps, BillingSession, BillingSource,
    BillingStartInput, RequestKey, SimpleBillingService,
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
    pub auth_error_code: Option<String>,
    pub selection_error: Option<String>,
    pub selection_error_status: Option<u16>,
    pub selection_error_code: Option<String>,
}

fn billing_preference_from_headers(headers: &HeaderMap) -> BillingPreference {
    let value = headers
        .get("x-billing-preference")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("subscription_first")
        .trim()
        .to_ascii_lowercase();
    match value.as_str() {
        "subscription_only" | "subscription-only" => BillingPreference::SubscriptionOnly,
        "wallet_only" | "wallet-only" => BillingPreference::WalletOnly,
        "wallet_first" | "wallet-first" => BillingPreference::WalletFirst,
        _ => BillingPreference::SubscriptionFirst,
    }
}

fn billing_preference_from_headers_opt(headers: &HeaderMap) -> Option<BillingPreference> {
    if headers.contains_key("x-billing-preference") {
        Some(billing_preference_from_headers(headers))
    } else {
        None
    }
}

fn session_actor_from_headers(headers: &HeaderMap) -> Option<SessionActor> {
    let actor_id = headers
        .get("x-user-id")?
        .to_str()
        .ok()?
        .parse::<i64>()
        .ok()?;
    let username = headers.get("x-user-name")?.to_str().ok()?.to_string();
    let role = headers.get("x-user-role")?.to_str().ok()?.to_string();
    Some(SessionActor {
        actor_id,
        username,
        role,
    })
}

fn request_client_ip(headers: &HeaderMap) -> Option<String> {
    for header_name in ["cf-connecting-ip", "x-real-ip", "x-forwarded-for"] {
        let Some(value) = headers
            .get(header_name)
            .and_then(|value| value.to_str().ok())
        else {
            continue;
        };
        let candidate = if header_name == "x-forwarded-for" {
            value.split(',').next().unwrap_or_default().trim()
        } else {
            value.trim()
        };
        if !candidate.is_empty() {
            return Some(candidate.to_string());
        }
    }
    None
}

async fn effective_billing_preference(
    state: &RelayRouteState,
    headers: &HeaderMap,
    session_actor: Option<&SessionActor>,
) -> (BillingPreference, &'static str) {
    if let Some(preference) = billing_preference_from_headers_opt(headers) {
        return (preference, "header");
    }
    if let (Some(repo), Some(session_actor)) = (&state.user_billing_preference_repo, session_actor)
    {
        if let Ok(Some(preference)) = repo
            .billing_preference_for_user(session_actor.actor_id)
            .await
        {
            return (preference, "user");
        }
    }
    (BillingPreference::SubscriptionFirst, "default")
}

fn billing_preference_to_str(preference: BillingPreference) -> &'static str {
    match preference {
        BillingPreference::SubscriptionOnly => "subscription_only",
        BillingPreference::WalletOnly => "wallet_only",
        BillingPreference::WalletFirst => "wallet_first",
        BillingPreference::SubscriptionFirst => "subscription_first",
    }
}

fn billing_preference_from_context(billing: &BillingContext) -> BillingPreference {
    match billing
        .preference
        .as_deref()
        .unwrap_or("subscription_first")
    {
        "subscription_only" => BillingPreference::SubscriptionOnly,
        "wallet_only" => BillingPreference::WalletOnly,
        "wallet_first" => BillingPreference::WalletFirst,
        _ => BillingPreference::SubscriptionFirst,
    }
}

fn sync_billing_context_from_session(billing: &mut BillingContext, session: &BillingSession) {
    billing.funding_source = Some(session.source.as_str().to_string());
    billing.request_key = Some(session.request_key.to_string());
    billing.reserved_amount = Some(session.reserved_amount);
    billing.settled_amount = session.settled_amount;
    billing.state = Some(
        match session.state {
            domain_billing::BillingSessionState::Reserved => "reserved",
            domain_billing::BillingSessionState::Settled => "settled",
            domain_billing::BillingSessionState::Refunded => "refunded",
            domain_billing::BillingSessionState::Failed => "failed",
        }
        .to_string(),
    );
    billing.terminal = Some(session.is_terminal());
}

async fn persist_request_billing_snapshot(
    state: &RelayRouteState,
    actor_id: Option<i64>,
    token_id: Option<kernel::TokenId>,
    channel_id: Option<i64>,
    channel_name: Option<&str>,
    attempt_count: Option<usize>,
    status_code: Option<u16>,
    last_error: Option<&str>,
    billing: &BillingContext,
) {
    let actor_quota = match actor_id {
        Some(actor_id) => Some(state.billing_store.current_user_quota_value(actor_id).await),
        None => None,
    };
    let token_quota = match token_id {
        Some(token_id) => Some(
            state
                .billing_store
                .current_token_quota_value(token_id)
                .await,
        ),
        None => None,
    };
    state
        .billing_store
        .store_request_snapshot(RelayRequestBillingSnapshot {
            actor_id,
            token_id,
            actor_quota,
            token_quota,
            channel_id,
            channel_name: channel_name.map(ToOwned::to_owned),
            attempt_count,
            status_code,
            last_error: last_error.map(ToOwned::to_owned),
            billing: billing.clone(),
        })
        .await;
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
    let (billing_preference, billing_preference_source) =
        effective_billing_preference(state, headers, session_actor.as_ref()).await;
    let request_id = state
        .request_id_generator
        .next()
        .unwrap_or_else(|_| fallback_request_id(route_path));
    let auth_context = resolve_auth_context(headers, uri, session_actor);
    let (token_identity, token_policy, auth_lookup_error) =
        authorized_token(state.auth_store.as_ref(), &auth_context).await;
    let client_ip = request_client_ip(headers);
    let (auth_error, auth_error_status, auth_error_code) = if let Some(error) = auth_lookup_error {
        (
            Some(error),
            Some(500),
            Some("token_lookup_failed".to_string()),
        )
    } else if token_policy
        .as_ref()
        .is_some_and(|policy| !policy.allows_client_ip(client_ip.as_deref()))
    {
        (
            Some("token is not allowed to access from this IP".to_string()),
            Some(403),
            Some("ip_not_allowed".to_string()),
        )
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
            token_policy
                .as_ref()
                .filter(|policy| !policy.allows_model(model))
                .map(|_| "model_not_allowed".to_string()),
        )
    };
    let selection_policy =
        selection_policy_for(model, token_identity.as_ref(), token_policy.as_ref());
    let (selection_candidates, selection_error, selection_error_status, selection_error_code) =
        match load_selection_candidates(state, model, &selection_policy).await {
            Ok(candidates) => (candidates, None, None, None),
            Err(err) => (
                Vec::new(),
                Some(format!("channel selection lookup failed: {err}")),
                Some(500),
                Some("channel_selection_lookup_failed".to_string()),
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
            client_ip,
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
        billing: BillingContext {
            preference: Some(billing_preference_to_str(billing_preference).to_string()),
            preference_source: Some(billing_preference_source.to_string()),
            ..BillingContext::default()
        },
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
        auth_error_code,
        selection_error,
        selection_error_status,
        selection_error_code,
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
        concrete_key: snapshot.primary_credential(),
        key_index: snapshot.primary_key_index(),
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

fn stream_usage_total_tokens(response: &provider_core::StreamResponse) -> Option<i64> {
    response
        .usage
        .as_ref()
        .and_then(|usage| usage.total_tokens)
        .map(|value| value as i64)
}

fn stream_terminal_comment(
    response: &provider_core::StreamResponse,
    request_id: &RequestId,
    attempt: usize,
) -> String {
    format!(
        ": relay request_id={} attempt={} completed={} finish_reason={} total_tokens={}\n\n",
        request_id.0,
        attempt,
        response.completed,
        response
            .finish_reason
            .as_deref()
            .unwrap_or(if response.completed { "stop" } else { "error" }),
        stream_usage_total_tokens(response)
            .map(|value| value.to_string())
            .unwrap_or_else(|| "unknown".to_string())
    )
}

fn sse_body_has_done(body: &str) -> bool {
    body.split("\n\n")
        .any(|block| block.lines().any(|line| line.trim() == "data: [DONE]"))
}

fn sse_body_has_error_event(body: &str) -> bool {
    body.split("\n\n")
        .any(|block| block.lines().any(|line| line.trim() == "event: error"))
}

fn stream_body(
    response: &provider_core::StreamResponse,
    route_path: &str,
    request_id: &RequestId,
    attempt: usize,
) -> String {
    let mut body = response.body.clone().unwrap_or_else(|| {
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
    });
    if !body.ends_with("\n\n") {
        body.push_str("\n\n");
    }
    body.push_str(&stream_terminal_comment(response, request_id, attempt));
    if response.completed {
        if !sse_body_has_done(&body) {
            body.push_str("data: [DONE]\n\n");
        }
    } else if !sse_body_has_error_event(&body) {
        body.push_str(&format!(
            "event: error\ndata: {{\"message\":\"stream interrupted\",\"request_id\":\"{}\",\"finish_reason\":\"{}\"}}\n\n",
            request_id.0,
            response.finish_reason.as_deref().unwrap_or("error")
        ));
    }
    body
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
    actor_id: Option<i64>,
    token_id: Option<kernel::TokenId>,
    channel_id: Option<i64>,
    channel_name: Option<&str>,
    channel_base_url: Option<&str>,
    provider_kind: ProviderKind,
    operation: OperationKind,
    requested_model: Option<&str>,
    resolved_model: Option<&str>,
    billing_preference: Option<&str>,
    route_path: &str,
    attempt: usize,
    response: &provider_core::StreamResponse,
) -> Response<Body> {
    let body = stream_body(response, route_path, request_id, attempt);
    if response.completed {
        let settle_amount =
            finalize_amount_for_response(&ProviderResponse::Stream(response.clone()));
        let _ =
            settle_billing_session(state, billing_service, billing_session, settle_amount).await;
        record_request_event(
            state,
            request_meta,
            200,
            Some(format!(
                "{} stream completed source={} settled={} attempt={} finish_reason={}",
                route_path,
                billing_session.source.as_str(),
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
        let _ =
            settle_billing_session(state, billing_service, billing_session, settle_amount).await;
        record_request_event(
            state,
            request_meta,
            200,
            Some(format!(
                "{} stream interrupted source={} settled={} attempt={} finish_reason={}",
                route_path,
                billing_session.source.as_str(),
                settle_amount,
                attempt,
                response.finish_reason.as_deref().unwrap_or("error")
            )),
        )
        .await;
    } else {
        let _ = refund_billing_session(state, billing_service, billing_session).await;
        record_request_event(
            state,
            request_meta,
            200,
            Some(format!(
                "{} stream interrupted source={} refunded attempt={} finish_reason={}",
                route_path,
                billing_session.source.as_str(),
                attempt,
                response.finish_reason.as_deref().unwrap_or("error")
            )),
        )
        .await;
    }

    let mut relay_response = (
        StatusCode::OK,
        [
            ("content-type", response.content_type.clone()),
            ("x-request-id", request_id.0.clone()),
        ],
        body,
    )
        .into_response();
    attach_error_context_headers(
        &mut relay_response,
        Some(route_path),
        Some(StreamMode::Sse),
        Some(provider_kind),
        Some(200),
    );
    attach_channel_context_headers(
        &mut relay_response,
        Some(attempt),
        channel_id,
        channel_name,
        channel_base_url,
    );
    attach_model_context_headers(
        &mut relay_response,
        operation,
        requested_model,
        resolved_model,
    );
    attach_provider_success_headers(&mut relay_response, response.provider_request_id.as_deref());
    attach_billing_headers(
        &mut relay_response,
        billing_session,
        billing_preference,
        None,
    );
    let mut billing = BillingContext {
        preference: billing_preference.map(ToOwned::to_owned),
        ..BillingContext::default()
    };
    sync_billing_context_from_session(&mut billing, billing_session);
    persist_request_billing_snapshot(
        state,
        actor_id,
        token_id,
        channel_id,
        channel_name,
        Some(attempt),
        Some(200),
        (!response.completed).then_some("stream interrupted"),
        &billing,
    )
    .await;
    relay_response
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
    error_response_with_code(
        400,
        &request_id,
        Some(route_path),
        None,
        message,
        Some("invalid_request"),
        None,
    )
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
    let session_actor = session_actor_from_headers(headers);
    let mut prepared = build_resolved_request(
        state,
        operation,
        model,
        stream_mode,
        route_path,
        headers,
        uri,
        session_actor,
    )
    .await;
    if let Some(message) = prepared.auth_error.as_deref() {
        return error_response_with_context(
            prepared.auth_error_status.unwrap_or(403),
            &prepared.request_id,
            Some(route_path),
            Some(stream_mode),
            message,
            prepared.auth_error_code.as_deref(),
            None,
            Some(prepared.selection.ordered_candidates.len()),
            prepared.execution_ctx.request.relay.using_group.as_deref(),
            Some(provider_kind),
        );
    }
    if let Some(message) = prepared.selection_error.as_deref() {
        return error_response_with_context(
            prepared.selection_error_status.unwrap_or(500),
            &prepared.request_id,
            Some(route_path),
            Some(stream_mode),
            message,
            prepared.selection_error_code.as_deref(),
            None,
            Some(prepared.selection.ordered_candidates.len()),
            prepared.execution_ctx.request.relay.using_group.as_deref(),
            Some(provider_kind),
        );
    }
    if prepared.execution_ctx.request.token.token_id.is_none() {
        return error_response_with_context(
            401,
            &prepared.request_id,
            Some(route_path),
            Some(stream_mode),
            "missing API token",
            Some("missing_api_token"),
            None,
            Some(prepared.selection.ordered_candidates.len()),
            prepared.execution_ctx.request.relay.using_group.as_deref(),
            Some(provider_kind),
        );
    }
    let actor_id = prepared.execution_ctx.request.actor.actor_id.unwrap_or(1);
    let token_id = prepared.execution_ctx.request.token.token_id;
    let billing_repo = RelayBillingRepoAdapter::new(state.billing_store.clone());
    let billing_service = SimpleBillingService::new(BillingServiceDeps {
        user_quota_repo: billing_repo.clone(),
        token_quota_repo: billing_repo.clone(),
        billing_log_repo: billing_repo,
    });
    let mut billing_session = match start_billing_session(
        state,
        &billing_service,
        actor_id,
        token_id,
        RequestKey::new(prepared.request_id.0.clone()),
        billing_preference_from_context(&prepared.execution_ctx.request.billing),
    )
    .await
    {
        Ok(session) => session,
        Err(err) => {
            return error_response_with_billing_start_failure(
                billing_app_error_status(&err),
                &prepared.request_id,
                Some(route_path),
                Some(stream_mode),
                &err.to_string(),
                billing_preference_from_context(&prepared.execution_ctx.request.billing),
                prepared
                    .execution_ctx
                    .request
                    .billing
                    .preference_source
                    .as_deref(),
            );
        }
    };
    sync_billing_context_from_session(
        &mut prepared.execution_ctx.request.billing,
        &billing_session,
    );
    persist_request_billing_snapshot(
        state,
        prepared.execution_ctx.request.actor.actor_id,
        prepared.execution_ctx.request.token.token_id,
        prepared.execution_ctx.request.channel.channel_id,
        prepared
            .execution_ctx
            .request
            .channel
            .channel_name
            .as_deref(),
        None,
        None,
        None,
        &prepared.execution_ctx.request.billing,
    )
    .await;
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
    let mut last_error_attempt: Option<usize> = None;
    let mut last_error_channel_id: Option<i64> = None;
    let mut last_error_channel_name: Option<String> = None;

    for (index, snapshot) in candidates.iter().enumerate() {
        let provider_request = match state.relay_service.build_json_provider_request(
            &prepared.execution_ctx,
            ResolvedChannel {
                channel_id: snapshot.channel_id,
                provider_kind,
                base_url: snapshot.base_url.clone(),
                credential: prepared
                    .selection
                    .selected_channel
                    .as_ref()
                    .and_then(|channel| {
                        (channel.snapshot.channel_id == snapshot.channel_id)
                            .then(|| channel.concrete_key.clone())
                            .flatten()
                    })
                    .or_else(|| snapshot.primary_credential()),
            },
            payload,
        ) {
            Ok(request) => request,
            Err(err) => {
                let _ = refund_billing_session(state, &billing_service, &mut billing_session).await;
                sync_billing_context_from_session(
                    &mut prepared.execution_ctx.request.billing,
                    &billing_session,
                );
                persist_request_billing_snapshot(
                    state,
                    prepared.execution_ctx.request.actor.actor_id,
                    prepared.execution_ctx.request.token.token_id,
                    Some(snapshot.channel_id),
                    Some(snapshot.name.as_str()),
                    Some(index + 1),
                    Some(normalize_provider_error_status(
                        err.http_status.unwrap_or(400),
                    )),
                    Some(err.message.as_str()),
                    &prepared.execution_ctx.request.billing,
                )
                .await;
                return error_response_with_billing(
                    &prepared.request_id,
                    Some(route_path),
                    Some(stream_mode),
                    &err,
                    &billing_session,
                    prepared.execution_ctx.request.billing.preference.as_deref(),
                    prepared
                        .execution_ctx
                        .request
                        .billing
                        .preference_source
                        .as_deref(),
                    Some(index + 1),
                    Some(candidates.len()),
                    prepared.execution_ctx.request.relay.using_group.as_deref(),
                    Some(provider_kind),
                    snapshot.base_url.as_deref(),
                    Some(snapshot.channel_id),
                    Some(snapshot.name.as_str()),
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
                let _ = settle_billing_session(
                    state,
                    &billing_service,
                    &mut billing_session,
                    settle_amount,
                )
                .await;
                sync_billing_context_from_session(
                    &mut prepared.execution_ctx.request.billing,
                    &billing_session,
                );
                persist_request_billing_snapshot(
                    state,
                    prepared.execution_ctx.request.actor.actor_id,
                    prepared.execution_ctx.request.token.token_id,
                    Some(snapshot.channel_id),
                    Some(snapshot.name.as_str()),
                    Some(index + 1),
                    Some(resp.status),
                    None,
                    &prepared.execution_ctx.request.billing,
                )
                .await;
                record_request_event(
                    state,
                    &prepared.execution_ctx.request.meta,
                    resp.status,
                    Some(format!(
                        "{} json source={} settled={} attempt={}",
                        route_path,
                        billing_session.source.as_str(),
                        settle_amount,
                        index + 1
                    )),
                )
                .await;
                let mut response = json_response(resp.status, &prepared.request_id, resp.payload);
                attach_error_context_headers(
                    &mut response,
                    Some(route_path),
                    Some(stream_mode),
                    Some(provider_kind),
                    Some(resp.status),
                );
                attach_channel_context_headers(
                    &mut response,
                    Some(index + 1),
                    Some(snapshot.channel_id),
                    Some(snapshot.name.as_str()),
                    snapshot.base_url.as_deref(),
                );
                attach_model_context_headers(
                    &mut response,
                    operation,
                    prepared
                        .execution_ctx
                        .request
                        .relay
                        .requested_model
                        .as_deref(),
                    prepared
                        .execution_ctx
                        .request
                        .relay
                        .resolved_model
                        .as_deref(),
                );
                attach_provider_success_headers(&mut response, resp.provider_request_id.as_deref());
                attach_billing_headers(
                    &mut response,
                    &billing_session,
                    prepared.execution_ctx.request.billing.preference.as_deref(),
                    prepared
                        .execution_ctx
                        .request
                        .billing
                        .preference_source
                        .as_deref(),
                );
                return response;
            }
            Ok(ProviderResponse::Stream(resp)) => {
                return finalize_stream_response(
                    state,
                    &billing_service,
                    &mut billing_session,
                    &prepared.execution_ctx.request.meta,
                    &prepared.request_id,
                    prepared.execution_ctx.request.actor.actor_id,
                    prepared.execution_ctx.request.token.token_id,
                    Some(snapshot.channel_id),
                    Some(snapshot.name.as_str()),
                    snapshot.base_url.as_deref(),
                    provider_kind,
                    operation,
                    prepared
                        .execution_ctx
                        .request
                        .relay
                        .requested_model
                        .as_deref(),
                    prepared
                        .execution_ctx
                        .request
                        .relay
                        .resolved_model
                        .as_deref(),
                    prepared.execution_ctx.request.billing.preference.as_deref(),
                    route_path,
                    index + 1,
                    &resp,
                )
                .await;
            }
            Ok(ProviderResponse::Binary(resp)) => {
                let settle_amount =
                    finalize_amount_for_response(&ProviderResponse::Binary(resp.clone()));
                let _ = settle_billing_session(
                    state,
                    &billing_service,
                    &mut billing_session,
                    settle_amount,
                )
                .await;
                sync_billing_context_from_session(
                    &mut prepared.execution_ctx.request.billing,
                    &billing_session,
                );
                persist_request_billing_snapshot(
                    state,
                    prepared.execution_ctx.request.actor.actor_id,
                    prepared.execution_ctx.request.token.token_id,
                    Some(snapshot.channel_id),
                    Some(snapshot.name.as_str()),
                    Some(index + 1),
                    Some(200),
                    None,
                    &prepared.execution_ctx.request.billing,
                )
                .await;
                record_request_event(
                    state,
                    &prepared.execution_ctx.request.meta,
                    200,
                    Some(format!(
                        "{} binary source={} settled={} attempt={}",
                        route_path,
                        billing_session.source.as_str(),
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
                attach_error_context_headers(
                    &mut response,
                    Some(route_path),
                    Some(stream_mode),
                    Some(provider_kind),
                    Some(200),
                );
                attach_channel_context_headers(
                    &mut response,
                    Some(index + 1),
                    Some(snapshot.channel_id),
                    Some(snapshot.name.as_str()),
                    snapshot.base_url.as_deref(),
                );
                attach_model_context_headers(
                    &mut response,
                    operation,
                    prepared
                        .execution_ctx
                        .request
                        .relay
                        .requested_model
                        .as_deref(),
                    prepared
                        .execution_ctx
                        .request
                        .relay
                        .resolved_model
                        .as_deref(),
                );
                attach_billing_headers(
                    &mut response,
                    &billing_session,
                    prepared.execution_ctx.request.billing.preference.as_deref(),
                    prepared
                        .execution_ctx
                        .request
                        .billing
                        .preference_source
                        .as_deref(),
                );
                return response;
            }
            Ok(ProviderResponse::Realtime(resp)) => {
                let settle_amount =
                    finalize_amount_for_response(&ProviderResponse::Realtime(resp.clone()));
                let _ = settle_billing_session(
                    state,
                    &billing_service,
                    &mut billing_session,
                    settle_amount,
                )
                .await;
                sync_billing_context_from_session(
                    &mut prepared.execution_ctx.request.billing,
                    &billing_session,
                );
                persist_request_billing_snapshot(
                    state,
                    prepared.execution_ctx.request.actor.actor_id,
                    prepared.execution_ctx.request.token.token_id,
                    Some(snapshot.channel_id),
                    Some(snapshot.name.as_str()),
                    Some(index + 1),
                    Some(200),
                    None,
                    &prepared.execution_ctx.request.billing,
                )
                .await;
                record_request_event(
                    state,
                    &prepared.execution_ctx.request.meta,
                    200,
                    Some(format!(
                        "{} realtime source={} session-created settled={} attempt={} session_id={}",
                        route_path,
                        billing_session.source.as_str(),
                        settle_amount,
                        index + 1,
                        resp.session_id.as_deref().unwrap_or("none")
                    )),
                )
                .await;
                let mut response = json_response(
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
                attach_error_context_headers(
                    &mut response,
                    Some(route_path),
                    Some(stream_mode),
                    Some(provider_kind),
                    Some(200),
                );
                attach_channel_context_headers(
                    &mut response,
                    Some(index + 1),
                    Some(snapshot.channel_id),
                    Some(snapshot.name.as_str()),
                    snapshot.base_url.as_deref(),
                );
                attach_model_context_headers(
                    &mut response,
                    operation,
                    prepared
                        .execution_ctx
                        .request
                        .relay
                        .requested_model
                        .as_deref(),
                    prepared
                        .execution_ctx
                        .request
                        .relay
                        .resolved_model
                        .as_deref(),
                );
                attach_provider_success_headers(&mut response, resp.provider_request_id.as_deref());
                attach_billing_headers(
                    &mut response,
                    &billing_session,
                    prepared.execution_ctx.request.billing.preference.as_deref(),
                    prepared
                        .execution_ctx
                        .request
                        .billing
                        .preference_source
                        .as_deref(),
                );
                return response;
            }
            Err(err) => {
                if err.should_mark_channel_unhealthy {
                    state
                        .channel_health_store
                        .mark_unhealthy(snapshot.channel_id, err.message.clone())
                        .await;
                }
                sync_billing_context_from_session(
                    &mut prepared.execution_ctx.request.billing,
                    &billing_session,
                );
                persist_request_billing_snapshot(
                    state,
                    prepared.execution_ctx.request.actor.actor_id,
                    prepared.execution_ctx.request.token.token_id,
                    Some(snapshot.channel_id),
                    Some(snapshot.name.as_str()),
                    Some(index + 1),
                    Some(normalize_provider_error_status(
                        err.http_status.unwrap_or(500),
                    )),
                    Some(err.message.as_str()),
                    &prepared.execution_ctx.request.billing,
                )
                .await;
                record_request_event(
                    state,
                    &prepared.execution_ctx.request.meta,
                    normalize_provider_error_status(err.http_status.unwrap_or(500)),
                    Some(format!(
                        "{} retry attempt={} failed={} retry_class={:?}",
                        route_path,
                        index + 1,
                        err.message,
                        err.retry_class
                    )),
                )
                .await;
                let retry_class = err.retry_class;
                last_error = Some(err);
                last_error_attempt = Some(index + 1);
                last_error_channel_id = Some(snapshot.channel_id);
                last_error_channel_name = Some(snapshot.name.clone());
                if matches!(
                    retry_class,
                    kernel::RetryClass::Never | kernel::RetryClass::SameChannel
                ) {
                    break;
                }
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

    let _ = refund_billing_session(state, &billing_service, &mut billing_session).await;
    sync_billing_context_from_session(
        &mut prepared.execution_ctx.request.billing,
        &billing_session,
    );
    let err = last_error.unwrap_or_else(|| {
        provider_core::ProviderError::upstream_failure(
            "no_channel_available",
            "all relay attempts failed",
        )
    });
    let status = normalize_provider_error_status(err.http_status.unwrap_or(500));
    persist_request_billing_snapshot(
        state,
        prepared.execution_ctx.request.actor.actor_id,
        prepared.execution_ctx.request.token.token_id,
        prepared.execution_ctx.request.channel.channel_id,
        prepared
            .execution_ctx
            .request
            .channel
            .channel_name
            .as_deref(),
        Some(candidates.len()),
        Some(status),
        Some(err.message.as_str()),
        &prepared.execution_ctx.request.billing,
    )
    .await;
    record_request_event(
        state,
        &prepared.execution_ctx.request.meta,
        status,
        Some(format!(
            "{} source={} failed after retry: {}",
            route_path,
            billing_session.source.as_str(),
            err.message
        )),
    )
    .await;
    error_response_with_billing(
        &prepared.request_id,
        Some(route_path),
        Some(stream_mode),
        &err,
        &billing_session,
        prepared.execution_ctx.request.billing.preference.as_deref(),
        prepared
            .execution_ctx
            .request
            .billing
            .preference_source
            .as_deref(),
        Some(last_error_attempt.unwrap_or(candidates.len())),
        Some(candidates.len()),
        prepared.execution_ctx.request.relay.using_group.as_deref(),
        Some(provider_kind),
        last_error_channel_id.and_then(|channel_id| {
            candidates
                .iter()
                .find(|candidate| candidate.channel_id == channel_id)
                .and_then(|candidate| candidate.base_url.as_deref())
        }),
        last_error_channel_id,
        last_error_channel_name.as_deref(),
    )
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

pub(crate) fn billing_snapshot_value(billing: &BillingContext) -> Value {
    json!({
        "preference": billing.preference,
        "preference_source": billing.preference_source,
        "source": billing.funding_source,
        "request_key": billing.request_key,
        "reserved": billing.reserved_amount,
        "settled": billing.settled_amount,
        "state": billing.state,
        "terminal": billing.terminal,
    })
}

fn attach_billing_headers_from_context(response: &mut Response<Body>, billing: &BillingContext) {
    let snapshot = billing_snapshot_value(billing).to_string();
    if let Some(source) = billing.funding_source.as_deref() {
        response.headers_mut().insert(
            "x-billing-source",
            HeaderValue::from_str(source)
                .unwrap_or_else(|_| HeaderValue::from_static("invalid-source")),
        );
    }
    if let Some(preference) = billing.preference.as_deref() {
        response.headers_mut().insert(
            "x-billing-preference",
            HeaderValue::from_str(preference)
                .unwrap_or_else(|_| HeaderValue::from_static("invalid-preference")),
        );
    }
    if let Some(preference_source) = billing.preference_source.as_deref() {
        response.headers_mut().insert(
            "x-billing-preference-source",
            HeaderValue::from_str(preference_source)
                .unwrap_or_else(|_| HeaderValue::from_static("unknown")),
        );
    }
    if let Some(request_key) = billing.request_key.as_deref() {
        response.headers_mut().insert(
            "x-billing-request-key",
            HeaderValue::from_str(request_key)
                .unwrap_or_else(|_| HeaderValue::from_static("invalid-request-key")),
        );
    }
    response.headers_mut().insert(
        "x-billing-snapshot",
        HeaderValue::from_str(&snapshot).unwrap_or_else(|_| HeaderValue::from_static("{}")),
    );
    if let Some(reserved) = billing.reserved_amount {
        response.headers_mut().insert(
            "x-billing-reserved",
            HeaderValue::from_str(&reserved.to_string())
                .unwrap_or_else(|_| HeaderValue::from_static("0")),
        );
    }
    if let Some(state) = billing.state.as_deref() {
        response.headers_mut().insert(
            "x-billing-state",
            HeaderValue::from_str(state).unwrap_or_else(|_| HeaderValue::from_static("reserved")),
        );
    }
    if let Some(terminal) = billing.terminal {
        response.headers_mut().insert(
            "x-billing-terminal",
            HeaderValue::from_static(if terminal { "true" } else { "false" }),
        );
    }
    if let Some(settled_amount) = billing.settled_amount {
        response.headers_mut().insert(
            "x-billing-settled",
            HeaderValue::from_str(&settled_amount.to_string())
                .unwrap_or_else(|_| HeaderValue::from_static("0")),
        );
    }
}

fn attach_billing_headers(
    response: &mut Response<Body>,
    session: &BillingSession,
    preference: Option<&str>,
    preference_source: Option<&str>,
) {
    let mut billing = BillingContext {
        preference: preference.map(ToOwned::to_owned),
        preference_source: preference_source.map(ToOwned::to_owned),
        ..BillingContext::default()
    };
    sync_billing_context_from_session(&mut billing, session);
    attach_billing_headers_from_context(response, &billing);
}

fn relay_error_type(status: u16) -> &'static str {
    match status {
        400 => "invalid_request_error",
        401 => "authentication_error",
        403 => "permission_error",
        404 => "not_found_error",
        409 => "conflict_error",
        429 => "rate_limit_error",
        500..=599 => "server_error",
        _ => "api_error",
    }
}

fn normalize_provider_error_status(status: u16) -> u16 {
    match status {
        529 => 503,
        100..=599 => status,
        _ => 502,
    }
}

fn retry_class_str(retry_class: kernel::RetryClass) -> &'static str {
    match retry_class {
        kernel::RetryClass::Never => "never",
        kernel::RetryClass::SameChannel => "same_channel",
        kernel::RetryClass::NextChannel => "next_channel",
        kernel::RetryClass::NextGroup => "next_group",
    }
}

fn provider_kind_str(provider_kind: ProviderKind) -> &'static str {
    match provider_kind {
        ProviderKind::OpenAiCompatible => "openai_compatible",
        ProviderKind::Anthropic => "anthropic",
        ProviderKind::Gemini => "gemini",
        ProviderKind::Platform => "platform",
        ProviderKind::Domestic => "domestic",
        ProviderKind::Task => "task",
    }
}

fn operation_str(operation: OperationKind) -> &'static str {
    match operation {
        OperationKind::ListModels => "listmodels",
        OperationKind::RetrieveModel => "retrievemodel",
        OperationKind::ChatCompletions => "chatcompletions",
        OperationKind::LegacyCompletions => "legacycompletions",
        OperationKind::Responses => "responses",
        OperationKind::ResponsesCompact => "responsescompact",
        OperationKind::Messages => "messages",
        OperationKind::Embeddings => "embeddings",
        OperationKind::Images => "images",
        OperationKind::AudioTranscription => "audiotranscription",
        OperationKind::AudioTranslation => "audiotranslation",
        OperationKind::AudioSpeech => "audiospeech",
        OperationKind::Rerank => "rerank",
        OperationKind::Moderation => "moderation",
        OperationKind::Realtime => "realtime",
        OperationKind::AsyncTaskSubmit => "asynctasksubmit",
        OperationKind::AsyncTaskFetch => "asynctaskfetch",
    }
}

fn attach_error_context_headers(
    response: &mut Response<Body>,
    route: Option<&str>,
    stream_mode: Option<StreamMode>,
    provider_kind: Option<ProviderKind>,
    upstream_status: Option<u16>,
) {
    if let Some(route) = route {
        response.headers_mut().insert(
            "x-relay-route",
            HeaderValue::from_str(route)
                .unwrap_or_else(|_| HeaderValue::from_static("invalid-route")),
        );
    }
    if let Some(stream_mode) = stream_mode {
        response.headers_mut().insert(
            "x-stream-mode",
            HeaderValue::from_static(stream_mode_str(stream_mode)),
        );
    }
    if let Some(provider_kind) = provider_kind {
        response.headers_mut().insert(
            "x-provider-kind",
            HeaderValue::from_static(provider_kind_str(provider_kind)),
        );
    }
    if let Some(upstream_status) = upstream_status {
        response.headers_mut().insert(
            "x-upstream-status",
            HeaderValue::from_str(&upstream_status.to_string())
                .unwrap_or_else(|_| HeaderValue::from_static("0")),
        );
    }
}

fn attach_model_context_headers(
    response: &mut Response<Body>,
    operation: OperationKind,
    requested_model: Option<&str>,
    resolved_model: Option<&str>,
) {
    response.headers_mut().insert(
        "x-newapi-operation",
        HeaderValue::from_static(operation_str(operation)),
    );
    if let Some(requested_model) = requested_model {
        response.headers_mut().insert(
            "x-newapi-model-requested",
            HeaderValue::from_str(requested_model)
                .unwrap_or_else(|_| HeaderValue::from_static("invalid-model")),
        );
    }
    if let Some(resolved_model) = resolved_model {
        response.headers_mut().insert(
            "x-newapi-model-upstream",
            HeaderValue::from_str(resolved_model)
                .unwrap_or_else(|_| HeaderValue::from_static("invalid-model")),
        );
    }
}

fn attach_channel_context_headers(
    response: &mut Response<Body>,
    attempt_count: Option<usize>,
    channel_id: Option<i64>,
    channel_name: Option<&str>,
    base_url: Option<&str>,
) {
    if let Some(attempt_count) = attempt_count {
        response.headers_mut().insert(
            "x-channel-attempt",
            HeaderValue::from_str(&attempt_count.to_string())
                .unwrap_or_else(|_| HeaderValue::from_static("0")),
        );
    }
    if let Some(channel_id) = channel_id {
        response.headers_mut().insert(
            "x-channel-id",
            HeaderValue::from_str(&channel_id.to_string())
                .unwrap_or_else(|_| HeaderValue::from_static("0")),
        );
    }
    if let Some(channel_name) = channel_name {
        response.headers_mut().insert(
            "x-channel-name",
            HeaderValue::from_str(channel_name)
                .unwrap_or_else(|_| HeaderValue::from_static("invalid-channel-name")),
        );
    }
    if let Some(base_url) = base_url {
        response.headers_mut().insert(
            "x-channel-base-url",
            HeaderValue::from_str(base_url)
                .unwrap_or_else(|_| HeaderValue::from_static("invalid-base-url")),
        );
    }
}

fn attach_provider_error_headers(
    response: &mut Response<Body>,
    err: &provider_core::ProviderError,
) {
    if let Some(provider_code) = err.provider_code.as_deref() {
        response.headers_mut().insert(
            "x-provider-code",
            HeaderValue::from_str(provider_code)
                .unwrap_or_else(|_| HeaderValue::from_static("invalid-provider-code")),
        );
    }
    if let Some(provider_type) = err.provider_type.as_deref() {
        response.headers_mut().insert(
            "x-provider-type",
            HeaderValue::from_str(provider_type)
                .unwrap_or_else(|_| HeaderValue::from_static("invalid-provider-type")),
        );
    }
    if let Some(provider_message) = err
        .message
        .as_str()
        .strip_prefix("")
        .filter(|m| !m.is_empty())
    {
        response.headers_mut().insert(
            "x-provider-message",
            HeaderValue::from_str(provider_message)
                .unwrap_or_else(|_| HeaderValue::from_static("invalid-provider-message")),
        );
    }
    if let Some(provider_param) = err.provider_param.as_deref() {
        response.headers_mut().insert(
            "x-provider-param",
            HeaderValue::from_str(provider_param)
                .unwrap_or_else(|_| HeaderValue::from_static("invalid-provider-param")),
        );
    }
    if let Some(upstream_status) = err.http_status {
        response.headers_mut().insert(
            "x-upstream-status",
            HeaderValue::from_str(&upstream_status.to_string())
                .unwrap_or_else(|_| HeaderValue::from_static("0")),
        );
    }
    if let Some(provider_request_id) = err.provider_request_id.as_deref() {
        response.headers_mut().insert(
            "x-provider-request-id",
            HeaderValue::from_str(provider_request_id)
                .unwrap_or_else(|_| HeaderValue::from_static("invalid-provider-request-id")),
        );
    }
}

fn attach_provider_success_headers(
    response: &mut Response<Body>,
    provider_request_id: Option<&str>,
) {
    if let Some(provider_request_id) = provider_request_id {
        response.headers_mut().insert(
            "x-provider-request-id",
            HeaderValue::from_str(provider_request_id)
                .unwrap_or_else(|_| HeaderValue::from_static("invalid-provider-request-id")),
        );
    }
}

fn stream_mode_str(stream_mode: StreamMode) -> &'static str {
    match stream_mode {
        StreamMode::None => "none",
        StreamMode::Sse => "sse",
        StreamMode::WebSocket => "websocket",
    }
}

fn relay_error_payload(
    status: u16,
    request_id: &RequestId,
    route: Option<&str>,
    stream_mode: Option<&str>,
    message: &str,
    code: Option<&str>,
    retry_class: Option<kernel::RetryClass>,
    provider_type: Option<&str>,
    provider_message: Option<&str>,
    provider_param: Option<&str>,
    provider_request_id: Option<&str>,
    upstream_status: Option<u16>,
    attempt_count: Option<usize>,
    candidate_count: Option<usize>,
    using_group: Option<&str>,
    provider_kind: Option<&str>,
    base_url: Option<&str>,
    channel_id: Option<i64>,
    channel_name: Option<&str>,
    provider_error: Option<&Value>,
) -> Value {
    json!({
        "error": {
            "message": message,
            "route": route,
            "stream_mode": stream_mode,
            "type": relay_error_type(status),
            "code": code,
            "retry_class": retry_class.map(retry_class_str),
            "provider_type": provider_type,
            "provider_message": provider_message,
            "provider_param": provider_param,
            "provider_request_id": provider_request_id,
            "upstream_error": provider_error,
            "upstream_status": upstream_status,
            "attempt_count": attempt_count,
            "candidate_count": candidate_count,
            "using_group": using_group,
            "provider_kind": provider_kind,
            "base_url": base_url,
            "channel_id": channel_id,
            "channel_name": channel_name,
            "provider_error": provider_error,
            "request_id": request_id.0
        }
    })
}

fn error_response_with_code(
    status: u16,
    request_id: &RequestId,
    route: Option<&str>,
    stream_mode: Option<StreamMode>,
    message: &str,
    code: Option<&str>,
    retry_class: Option<kernel::RetryClass>,
) -> Response<Body> {
    error_response_with_context(
        status,
        request_id,
        route,
        stream_mode,
        message,
        code,
        retry_class,
        None,
        None,
        None,
    )
}

fn error_response_with_context(
    status: u16,
    request_id: &RequestId,
    route: Option<&str>,
    stream_mode: Option<StreamMode>,
    message: &str,
    code: Option<&str>,
    retry_class: Option<kernel::RetryClass>,
    candidate_count: Option<usize>,
    using_group: Option<&str>,
    provider_kind: Option<ProviderKind>,
) -> Response<Body> {
    let mut response = json_response(
        status,
        request_id,
        json!({
            "error": {
                "message": message,
                "route": route,
                "stream_mode": stream_mode.map(stream_mode_str),
                "type": relay_error_type(status),
                "code": code,
                "retry_class": retry_class.map(retry_class_str),
                "provider_type": Value::Null,
                "provider_message": Value::Null,
                "provider_param": Value::Null,
                "provider_request_id": Value::Null,
                "upstream_error": Value::Null,
                "upstream_status": Value::Null,
                "attempt_count": Value::Null,
                "candidate_count": candidate_count,
                "using_group": using_group,
                "provider_kind": provider_kind.map(provider_kind_str),
                "base_url": Value::Null,
                "channel_id": Value::Null,
                "channel_name": Value::Null,
                "provider_error": Value::Null,
                "request_id": request_id.0,
            }
        })
        .to_string(),
    );
    attach_error_context_headers(&mut response, route, stream_mode, provider_kind, None);
    response
}

fn error_response_with_provider_error(
    request_id: &RequestId,
    route: Option<&str>,
    stream_mode: Option<StreamMode>,
    err: &provider_core::ProviderError,
    attempt_count: Option<usize>,
    candidate_count: Option<usize>,
    using_group: Option<&str>,
    provider_kind: Option<ProviderKind>,
    base_url: Option<&str>,
    channel_id: Option<i64>,
    channel_name: Option<&str>,
) -> Response<Body> {
    let status = normalize_provider_error_status(err.http_status.unwrap_or(500));
    let mut response = json_response(
        status,
        request_id,
        relay_error_payload(
            status,
            request_id,
            route,
            stream_mode.map(stream_mode_str),
            &err.message,
            err.provider_code.as_deref(),
            Some(err.retry_class),
            err.provider_type.as_deref(),
            Some(err.message.as_str()),
            err.provider_param.as_deref(),
            err.provider_request_id.as_deref(),
            err.http_status,
            attempt_count,
            candidate_count,
            using_group,
            provider_kind.map(provider_kind_str),
            base_url,
            channel_id,
            channel_name,
            err.upstream_error.as_ref(),
        )
        .to_string(),
    );
    attach_error_context_headers(
        &mut response,
        route,
        stream_mode,
        provider_kind,
        err.http_status,
    );
    attach_channel_context_headers(
        &mut response,
        attempt_count,
        channel_id,
        channel_name,
        base_url,
    );
    attach_provider_error_headers(&mut response, err);
    response
}

fn error_response_with_billing(
    request_id: &RequestId,
    route: Option<&str>,
    stream_mode: Option<StreamMode>,
    err: &provider_core::ProviderError,
    session: &BillingSession,
    preference: Option<&str>,
    preference_source: Option<&str>,
    attempt_count: Option<usize>,
    candidate_count: Option<usize>,
    using_group: Option<&str>,
    provider_kind: Option<ProviderKind>,
    base_url: Option<&str>,
    channel_id: Option<i64>,
    channel_name: Option<&str>,
) -> Response<Body> {
    let mut response = error_response_with_provider_error(
        request_id,
        route,
        stream_mode,
        err,
        attempt_count,
        candidate_count,
        using_group,
        provider_kind,
        base_url,
        channel_id,
        channel_name,
    );
    attach_billing_headers(&mut response, session, preference, preference_source);
    response
}

fn error_response_with_billing_start_failure(
    status: u16,
    request_id: &RequestId,
    route: Option<&str>,
    stream_mode: Option<StreamMode>,
    message: &str,
    preference: BillingPreference,
    preference_source: Option<&str>,
) -> Response<Body> {
    let mut response = json_response(
        status,
        request_id,
        json!({
            "error": {
                "message": message,
                "route": route,
                "stream_mode": stream_mode.map(stream_mode_str),
                "type": relay_error_type(status),
                "code": "billing_start_failed",
                "retry_class": Value::Null,
                "provider_type": Value::Null,
                "provider_message": Value::Null,
                "provider_param": Value::Null,
                "provider_request_id": Value::Null,
                "upstream_error": Value::Null,
                "upstream_status": Value::Null,
                "attempt_count": Value::Null,
                "candidate_count": Value::Null,
                "using_group": Value::Null,
                "provider_kind": Value::Null,
                "base_url": Value::Null,
                "channel_id": Value::Null,
                "channel_name": Value::Null,
                "provider_error": Value::Null,
                "request_id": request_id.0,
            }
        })
        .to_string(),
    );
    let billing = BillingContext {
        preference: Some(billing_preference_to_str(preference).to_string()),
        preference_source: preference_source.map(ToOwned::to_owned),
        state: Some("failed".to_string()),
        terminal: Some(true),
        ..BillingContext::default()
    };
    attach_billing_headers_from_context(&mut response, &billing);
    let snapshot = json!({
        "preference": billing_preference_to_str(preference),
        "preference_source": preference_source,
        "source": null,
        "request_key": null,
        "reserved": null,
        "settled": null,
        "state": "failed",
        "terminal": true,
        "error": message,
    })
    .to_string();
    response.headers_mut().insert(
        "x-billing-snapshot",
        HeaderValue::from_str(&snapshot).unwrap_or_else(|_| HeaderValue::from_static("{}")),
    );
    response
}

fn billing_app_error_status(err: &kernel::AppError) -> u16 {
    match err {
        kernel::AppError::InvalidInput(_) => 400,
        kernel::AppError::NotFound(_) => 404,
        kernel::AppError::Conflict(_) => 409,
        kernel::AppError::Unavailable(_) => 402,
        kernel::AppError::Internal(_) => 500,
    }
}

async fn start_billing_session(
    state: &RelayRouteState,
    billing_service: &impl BillingService,
    actor_id: i64,
    token_id: Option<kernel::TokenId>,
    request_key: RequestKey,
    preference: BillingPreference,
) -> kernel::AppResult<BillingSession> {
    match preference.primary_source() {
        BillingSource::Subscription => {
            if let Some(subscription_repo) = &state.subscription_funding_repo {
                if let Some(reserved_amount) = subscription_repo
                    .reserve_subscription(actor_id, request_key.as_str(), 1)
                    .await?
                {
                    return Ok(BillingSession::new(
                        actor_id,
                        token_id,
                        BillingSource::Subscription,
                        request_key,
                        reserved_amount,
                    ));
                }
            }
            if preference.fallback_source().is_none() {
                return Err(kernel::AppError::Unavailable(
                    "subscription funding unavailable".to_string(),
                ));
            }
        }
        BillingSource::Wallet => {}
    }

    billing_service
        .start_session(BillingStartInput {
            actor_id,
            token_id,
            request_key,
            preference: BillingPreference::WalletOnly,
            reserve_amount: 1,
        })
        .await
}

async fn settle_billing_session(
    state: &RelayRouteState,
    billing_service: &impl BillingService,
    session: &mut BillingSession,
    actual_amount: i64,
) -> kernel::AppResult<()> {
    match session.source {
        BillingSource::Subscription => {
            if let Some(subscription_repo) = &state.subscription_funding_repo {
                let delta = actual_amount - session.reserved_amount;
                subscription_repo
                    .settle_subscription_delta(
                        session.actor_id,
                        session.request_key.as_str(),
                        delta,
                    )
                    .await?;
            }
            billing_service.settle(session, actual_amount).await
        }
        _ => billing_service.settle(session, actual_amount).await,
    }
}

async fn refund_billing_session(
    state: &RelayRouteState,
    billing_service: &impl BillingService,
    session: &mut BillingSession,
) -> kernel::AppResult<()> {
    match session.source {
        BillingSource::Subscription => {
            if let Some(subscription_repo) = &state.subscription_funding_repo {
                subscription_repo
                    .refund_subscription(session.actor_id, session.request_key.as_str())
                    .await?;
            }
            billing_service.refund(session).await
        }
        _ => billing_service.refund(session).await,
    }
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
        subscription_funding_repo: None,
        user_billing_preference_repo: None,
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
    use domain_billing::{BillingPreference, SubscriptionFundingRepository};
    use domain_channel::{ChannelRepository, ChannelSnapshot};
    use domain_user::TokenKind;
    use kernel::AuthMode;
    use std::collections::HashMap;
    use std::sync::Arc;

    fn sse_event_json(payload: &str, event_name: &str) -> serde_json::Value {
        let mut current_event = None::<String>;
        for block in payload.split("\n\n") {
            let mut event = None;
            let mut data = None;
            for line in block.lines() {
                if let Some(value) = line.strip_prefix("event: ") {
                    event = Some(value.to_string());
                } else if let Some(value) = line.strip_prefix("data: ") {
                    data = Some(value);
                }
            }
            if let Some(found) = event {
                current_event = Some(found.clone());
                if found == event_name {
                    if let Some(data) = data {
                        return serde_json::from_str(data).unwrap();
                    }
                }
            } else if current_event.as_deref() == Some(event_name) {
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

    fn billing_snapshot_json(headers: &axum::http::HeaderMap) -> serde_json::Value {
        serde_json::from_str(headers.get("x-billing-snapshot").unwrap().to_str().unwrap()).unwrap()
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    struct BillingEventRecord {
        action: String,
        actor_id: i64,
        request_id: String,
        source: String,
        amount: i64,
    }

    fn parse_billing_event(entry: &str) -> BillingEventRecord {
        let mut parts = entry.split(':');
        BillingEventRecord {
            action: parts.next().unwrap_or_default().to_string(),
            actor_id: parts.next().unwrap_or_default().parse().unwrap_or_default(),
            request_id: parts.next().unwrap_or_default().to_string(),
            source: parts.next().unwrap_or_default().to_string(),
            amount: parts.next().unwrap_or_default().parse().unwrap_or_default(),
        }
    }

    fn billing_events(records: &[String]) -> Vec<BillingEventRecord> {
        records
            .iter()
            .map(|entry| parse_billing_event(entry))
            .collect()
    }

    fn relay_terminal_fields(payload: &str) -> std::collections::HashMap<String, String> {
        let comment_line = payload
            .lines()
            .find(|line| line.starts_with(": relay "))
            .unwrap_or_else(|| panic!("relay terminal comment not found"));
        comment_line
            .trim_start_matches(": relay ")
            .split_whitespace()
            .filter_map(|part| part.split_once('='))
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect()
    }

    fn event_fields(message: &str) -> std::collections::HashMap<String, String> {
        message
            .split_whitespace()
            .filter_map(|part| part.split_once('='))
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect()
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    struct ParsedRequestEvent {
        descriptor: String,
        markers: Vec<String>,
        fields: std::collections::HashMap<String, String>,
    }

    fn parse_request_event(message: &str) -> ParsedRequestEvent {
        let mut descriptor_parts = Vec::new();
        let mut markers = Vec::new();
        let mut seen_field = false;
        for (index, part) in message.split_whitespace().enumerate() {
            if index == 0 {
                continue;
            }
            if part.contains('=') {
                seen_field = true;
                break;
            }
            descriptor_parts.push(part);
        }
        if seen_field {
            for part in message.split_whitespace().skip(1 + descriptor_parts.len()) {
                if !part.contains('=') {
                    markers.push(part.to_string());
                }
            }
        }
        ParsedRequestEvent {
            descriptor: descriptor_parts.join(" "),
            markers,
            fields: event_fields(message),
        }
    }

    fn has_retry_event(events: &[infra_observability::RequestEvent], attempt: &str) -> bool {
        events.iter().any(|event| {
            let parsed = parse_request_event(event.message.as_deref().unwrap_or(""));
            parsed.fields.get("attempt").map(String::as_str) == Some(attempt)
        })
    }

    fn has_retry_failure_event(
        events: &[infra_observability::RequestEvent],
        attempt: &str,
    ) -> bool {
        events.iter().any(|event| {
            let parsed = parse_request_event(event.message.as_deref().unwrap_or(""));
            parsed.descriptor == "retry"
                && parsed.fields.get("attempt").map(String::as_str) == Some(attempt)
                && parsed.fields.contains_key("failed")
        })
    }

    fn has_stream_event(
        events: &[infra_observability::RequestEvent],
        descriptor: &str,
        source: &str,
        key: &str,
    ) -> bool {
        events.iter().any(|event| {
            let parsed = parse_request_event(event.message.as_deref().unwrap_or(""));
            parsed.descriptor == descriptor
                && parsed.fields.get("source").map(String::as_str) == Some(source)
                && (parsed.fields.contains_key(key)
                    || parsed.markers.iter().any(|marker| marker == key))
        })
    }

    fn stream_event_fields(
        events: &[infra_observability::RequestEvent],
        descriptor: &str,
        source: &str,
    ) -> std::collections::HashMap<String, String> {
        events
            .iter()
            .find_map(|event| {
                let parsed = parse_request_event(event.message.as_deref().unwrap_or(""));
                (parsed.descriptor == descriptor
                    && parsed.fields.get("source").map(String::as_str) == Some(source))
                .then_some(parsed.fields)
            })
            .unwrap_or_else(|| {
                panic!("stream event not found: descriptor={descriptor} source={source}")
            })
    }

    fn has_realtime_event(events: &[infra_observability::RequestEvent], source: &str) -> bool {
        events.iter().any(|event| {
            let parsed = parse_request_event(event.message.as_deref().unwrap_or(""));
            parsed.descriptor == "realtime"
                && parsed.fields.get("source").map(String::as_str) == Some(source)
                && parsed.fields.contains_key("session_id")
                && parsed.fields.contains_key("settled")
                && parsed.fields.contains_key("attempt")
        })
    }

    fn realtime_event_fields(
        events: &[infra_observability::RequestEvent],
        source: &str,
    ) -> std::collections::HashMap<String, String> {
        events
            .iter()
            .find_map(|event| {
                let parsed = parse_request_event(event.message.as_deref().unwrap_or(""));
                (parsed.descriptor == "realtime"
                    && parsed.fields.get("source").map(String::as_str) == Some(source)
                    && parsed.fields.contains_key("session_id")
                    && parsed.fields.contains_key("settled")
                    && parsed.fields.contains_key("attempt"))
                .then_some(parsed.fields)
            })
            .unwrap_or_else(|| panic!("realtime event not found for source={source}"))
    }

    fn has_json_event(
        events: &[infra_observability::RequestEvent],
        source: &str,
        attempt: &str,
    ) -> bool {
        events.iter().any(|event| {
            let parsed = parse_request_event(event.message.as_deref().unwrap_or(""));
            parsed.descriptor == "json"
                && parsed.fields.get("source").map(String::as_str) == Some(source)
                && parsed.fields.get("attempt").map(String::as_str) == Some(attempt)
                && parsed.fields.contains_key("settled")
        })
    }

    fn has_billing_event(
        billing: &[BillingEventRecord],
        action: &str,
        source: Option<&str>,
    ) -> bool {
        billing.iter().any(|entry| {
            entry.action == action && source.is_none_or(|expected| entry.source == expected)
        })
    }

    fn assert_retry_path(events: &[infra_observability::RequestEvent]) {
        assert!(has_retry_failure_event(events, "1"));
        assert!(has_retry_event(events, "2"));
    }

    fn assert_billing_terminality(
        billing: &[BillingEventRecord],
        source: &str,
        consumed: bool,
        refunded: bool,
    ) {
        assert_eq!(
            has_billing_event(billing, "consume", Some(source)),
            consumed
        );
        assert_eq!(has_billing_event(billing, "refund", Some(source)), refunded);
    }

    fn assert_stream_terminal_state(
        events: &[infra_observability::RequestEvent],
        source: &str,
        settled: bool,
    ) {
        let fields = stream_event_fields(events, "stream interrupted", source);
        assert_eq!(fields.get("attempt").map(String::as_str), Some("1"));
        if settled {
            assert!(fields.contains_key("settled"));
        } else {
            assert!(!fields.contains_key("settled"));
            assert!(has_stream_event(
                events,
                "stream interrupted",
                source,
                "refunded"
            ));
        }
        assert!(fields.contains_key("finish_reason"));
    }

    fn assert_refunded_error_billing(
        response: &axum::response::Response,
        billing: &[BillingEventRecord],
        source: &str,
    ) {
        assert_eq!(response.headers().get("x-billing-source").unwrap(), source);
        assert_eq!(
            response.headers().get("x-billing-state").unwrap(),
            "refunded"
        );
        assert_billing_terminality(billing, source, false, true);
    }

    fn assert_zero_amount_billing(billing: &[BillingEventRecord], source: &str) {
        assert!(
            billing
                .iter()
                .any(|entry| entry.source == source && entry.amount == 0)
        );
    }

    fn assert_success_billing_source(response: &axum::response::Response, source: &str) {
        assert_eq!(response.headers().get("x-billing-source").unwrap(), source);
    }

    fn expected_openai_request_id(model: &str) -> &'static str {
        if model.contains("status-401") {
            "oai_req_401"
        } else if model.contains("status-403") {
            "oai_req_403"
        } else if model.contains("status-404") {
            "oai_req_404"
        } else if model.contains("status-429") {
            "oai_req_429"
        } else {
            "oai_req_529"
        }
    }

    #[derive(Default)]
    struct EmptyChannelRepo;

    #[derive(Default)]
    struct MockSubscriptionFunding;

    struct MockBillingPreference;

    #[async_trait]
    impl ChannelRepository for EmptyChannelRepo {
        async fn find_by_id(
            &self,
            _channel_id: kernel::ChannelId,
        ) -> kernel::AppResult<Option<ChannelSnapshot>> {
            Ok(None)
        }

        async fn list_enabled(&self) -> kernel::AppResult<Vec<ChannelSnapshot>> {
            Ok(vec![])
        }

        async fn list_by_model(&self, _model: &str) -> kernel::AppResult<Vec<ChannelSnapshot>> {
            Ok(vec![])
        }
    }

    #[async_trait]
    impl SubscriptionFundingRepository for MockSubscriptionFunding {
        async fn reserve_subscription(
            &self,
            _actor_id: kernel::ActorId,
            _request_id: &str,
            amount: i64,
        ) -> kernel::AppResult<Option<i64>> {
            Ok(Some(amount))
        }

        async fn settle_subscription_delta(
            &self,
            _actor_id: kernel::ActorId,
            _request_id: &str,
            _delta: i64,
        ) -> kernel::AppResult<()> {
            Ok(())
        }

        async fn refund_subscription(
            &self,
            _actor_id: kernel::ActorId,
            _request_id: &str,
        ) -> kernel::AppResult<()> {
            Ok(())
        }
    }

    #[async_trait]
    impl crate::UserBillingPreferencePort for MockBillingPreference {
        async fn billing_preference_for_user(
            &self,
            _actor_id: kernel::ActorId,
        ) -> kernel::AppResult<Option<BillingPreference>> {
            Ok(Some(BillingPreference::WalletFirst))
        }
    }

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

    #[tokio::test]
    async fn invalid_request_response_uses_stable_error_code() {
        let state = test_state();
        let response = invalid_request_response(&state, "/v1/chat/completions", "missing `model`");
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        assert_eq!(
            response.headers().get("x-relay-route").unwrap(),
            "/v1/chat/completions"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1/chat/completions");
        assert_eq!(payload["error"]["stream_mode"], Value::Null);
        assert_eq!(payload["error"]["type"], "invalid_request_error");
        assert_eq!(payload["error"]["code"], "invalid_request");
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
            allowed_ips: Vec::new(),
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

        assert_eq!(channels.first().map(|c| c.channel_id), Some(99));
        assert!(channels.iter().any(|c| c.groups.iter().any(|g| g == "vip")));
        assert!(
            channels
                .iter()
                .any(|c| c.groups.iter().any(|g| g == "fallback"))
        );
    }

    #[tokio::test]
    async fn build_resolved_request_captures_billing_preference_from_headers() {
        let state = test_state();
        let mut headers = HeaderMap::new();
        headers.insert(
            "x-billing-preference",
            HeaderValue::from_static("wallet_first"),
        );
        let prepared = build_resolved_request(
            &state,
            OperationKind::ChatCompletions,
            "gpt-4.1",
            StreamMode::None,
            "/v1/chat/completions",
            &headers,
            &Uri::from_static("/v1/chat/completions"),
            Some(SessionActor {
                actor_id: 1000,
                username: "root".into(),
                role: "root".into(),
            }),
        )
        .await;
        assert_eq!(
            prepared.execution_ctx.request.billing.preference.as_deref(),
            Some("wallet_first")
        );
    }

    #[tokio::test]
    async fn build_resolved_request_uses_persisted_billing_preference_without_header_override() {
        let state = RelayRouteState {
            user_billing_preference_repo: Some(Arc::new(MockBillingPreference)),
            ..test_state()
        };
        let mut headers = HeaderMap::new();
        headers.insert("x-user-id", HeaderValue::from_static("1000"));
        headers.insert("x-user-name", HeaderValue::from_static("root"));
        headers.insert("x-user-role", HeaderValue::from_static("root"));
        let prepared = build_resolved_request(
            &state,
            OperationKind::ChatCompletions,
            "gpt-4.1",
            StreamMode::None,
            "/v1/chat/completions",
            &headers,
            &Uri::from_static("/v1/chat/completions"),
            Some(SessionActor {
                actor_id: 1000,
                username: "root".into(),
                role: "root".into(),
            }),
        )
        .await;
        assert_eq!(
            prepared.execution_ctx.request.billing.preference.as_deref(),
            Some("wallet_first")
        );
    }

    #[test]
    fn sync_billing_context_from_session_projects_full_state() {
        let mut billing = BillingContext::default();
        let mut session = BillingSession::new(
            1,
            Some(1),
            BillingSource::Wallet,
            RequestKey::new("req-test"),
            3,
        );
        session.mark_settled(5);
        sync_billing_context_from_session(&mut billing, &session);
        assert_eq!(billing.funding_source.as_deref(), Some("wallet"));
        assert_eq!(billing.request_key.as_deref(), Some("req-test"));
        assert_eq!(billing.reserved_amount, Some(3));
        assert_eq!(billing.settled_amount, Some(5));
        assert_eq!(billing.state.as_deref(), Some("settled"));
        assert_eq!(billing.terminal, Some(true));
    }

    #[test]
    fn billing_snapshot_value_projects_billing_context() {
        let billing = BillingContext {
            preference: Some("subscription_only".into()),
            preference_source: Some("header".into()),
            funding_source: Some("subscription".into()),
            request_key: Some("req-snap".into()),
            reserved_amount: Some(2),
            settled_amount: Some(4),
            state: Some("settled".into()),
            terminal: Some(true),
        };
        let snapshot = billing_snapshot_value(&billing);
        assert_eq!(snapshot["preference"], "subscription_only");
        assert_eq!(snapshot["preference_source"], "header");
        assert_eq!(snapshot["source"], "subscription");
        assert_eq!(snapshot["request_key"], "req-snap");
        assert_eq!(snapshot["reserved"], 2);
        assert_eq!(snapshot["settled"], 4);
        assert_eq!(snapshot["state"], "settled");
        assert_eq!(snapshot["terminal"], true);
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
        assert_eq!(
            response.headers().get("x-relay-route").unwrap(),
            "/v1/chat/completions"
        );
        assert_eq!(response.headers().get("x-stream-mode").unwrap(), "none");
        assert_eq!(
            response.headers().get("x-provider-kind").unwrap(),
            "openai_compatible"
        );
        assert_eq!(response.headers().get("x-upstream-status").unwrap(), "200");
        assert_eq!(
            response.headers().get("x-newapi-operation").unwrap(),
            "chatcompletions"
        );
        assert_eq!(
            response.headers().get("x-newapi-model-requested").unwrap(),
            "gpt-4.1"
        );
        assert_eq!(
            response.headers().get("x-newapi-model-upstream").unwrap(),
            "gpt-4.1"
        );
        assert_eq!(response.headers().get("x-channel-attempt").unwrap(), "1");
        assert_eq!(response.headers().get("x-channel-id").unwrap(), "1");
        assert_eq!(
            response.headers().get("x-channel-name").unwrap(),
            "gpt-4.1-primary"
        );
        assert_eq!(
            response.headers().get("x-channel-base-url").unwrap(),
            "https://primary.invalid"
        );
        assert_eq!(
            response.headers().get("x-billing-source").unwrap(),
            "wallet"
        );
        assert_eq!(
            response.headers().get("x-billing-preference").unwrap(),
            "subscription_first"
        );
        assert_eq!(
            response
                .headers()
                .get("x-billing-preference-source")
                .unwrap(),
            "default"
        );
        assert!(response.headers().get("x-billing-request-key").is_some());
        let snapshot = billing_snapshot_json(response.headers());
        assert_eq!(snapshot["source"], "wallet");
        assert_eq!(response.headers().get("x-billing-reserved").unwrap(), "1");
        assert!(response.headers().get("x-billing-settled").is_some());
        assert_eq!(
            response.headers().get("x-billing-state").unwrap(),
            "settled"
        );
        assert_eq!(
            response.headers().get("x-billing-terminal").unwrap(),
            "true"
        );
        let events = state.observability.snapshot_request_events().await;
        assert!(has_json_event(&events, "wallet", "1"));
    }

    #[tokio::test]
    async fn subscription_source_records_consume_events() {
        let state = RelayRouteState {
            subscription_funding_repo: Some(Arc::new(MockSubscriptionFunding)),
            ..test_state()
        };
        let mut headers = HeaderMap::new();
        headers.insert(
            axum::http::header::AUTHORIZATION,
            HeaderValue::from_static("Bearer sk-test"),
        );
        headers.insert(
            "x-billing-preference",
            HeaderValue::from_static("subscription_only"),
        );
        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::OpenAiCompatible,
            OperationKind::ChatCompletions,
            "gpt-4.1",
            StreamMode::None,
            "/v1/chat/completions",
            &headers,
            &Uri::from_static("/v1/chat/completions"),
            &serde_json::json!({"model":"gpt-4.1"}),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers().get("x-billing-source").unwrap(),
            "subscription"
        );
        let billing = billing_events(&state.billing_store.snapshot_billing_events().await);
        assert!(has_billing_event(&billing, "consume", Some("subscription")));
        let events = state.observability.snapshot_request_events().await;
        assert!(has_json_event(&events, "subscription", "1"));
    }

    #[tokio::test]
    async fn subscription_only_without_funding_returns_402() {
        let state = test_state();
        let mut headers = HeaderMap::new();
        headers.insert(
            axum::http::header::AUTHORIZATION,
            HeaderValue::from_static("Bearer sk-test"),
        );
        headers.insert(
            "x-billing-preference",
            HeaderValue::from_static("subscription_only"),
        );
        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::OpenAiCompatible,
            OperationKind::ChatCompletions,
            "gpt-4.1",
            StreamMode::None,
            "/v1/chat/completions",
            &headers,
            &Uri::from_static("/v1/chat/completions"),
            &serde_json::json!({"model":"gpt-4.1"}),
        )
        .await;
        assert_eq!(response.status(), StatusCode::PAYMENT_REQUIRED);
        assert_eq!(
            response.headers().get("x-billing-preference").unwrap(),
            "subscription_only"
        );
        assert_eq!(
            response
                .headers()
                .get("x-billing-preference-source")
                .unwrap(),
            "header"
        );
        assert_eq!(response.headers().get("x-billing-state").unwrap(), "failed");
        assert_eq!(
            response.headers().get("x-billing-terminal").unwrap(),
            "true"
        );
        let snapshot = billing_snapshot_json(response.headers());
        assert!(snapshot.get("error").is_some());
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
                allowed_ips: Vec::new(),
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
        assert_retry_path(&events);
        let unhealthy = state.channel_health_store.snapshot().await;
        assert!(unhealthy.contains_key(&1));
    }

    #[tokio::test]
    async fn anthropic_retry_falls_back_to_second_candidate_when_primary_fails() {
        let state = test_state();
        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::Anthropic,
            OperationKind::Messages,
            "claude-3-retry-fail-primary",
            StreamMode::None,
            "/v1/messages",
            &HeaderMap::from_iter([(
                axum::http::header::AUTHORIZATION,
                HeaderValue::from_static("Bearer sk-test"),
            )]),
            &Uri::from_static("/v1/messages"),
            &serde_json::json!({
                "model":"claude-3-retry-fail-primary",
                "messages":[{"role":"user","content":"hi"}]
            }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::OK);
        let events = state.observability.snapshot_request_events().await;
        assert_retry_path(&events);
    }

    #[tokio::test]
    async fn gemini_retry_falls_back_to_second_candidate_when_primary_fails() {
        let state = test_state();
        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::Gemini,
            OperationKind::ChatCompletions,
            "gemini-2.5-pro-retry-fail-primary",
            StreamMode::None,
            "/v1beta/models/*path",
            &HeaderMap::from_iter([(
                axum::http::header::AUTHORIZATION,
                HeaderValue::from_static("Bearer sk-test"),
            )]),
            &Uri::from_static("/v1beta/models/gemini-2.5-pro-retry-fail-primary:generateContent"),
            &serde_json::json!({
                "contents":[{"parts":[{"text":"hi"}]}]
            }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::OK);
        let events = state.observability.snapshot_request_events().await;
        assert_retry_path(&events);
    }

    #[tokio::test]
    async fn anthropic_stream_retry_falls_back_to_second_candidate_when_primary_fails() {
        let state = test_state();
        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::Anthropic,
            OperationKind::Messages,
            "claude-3-retry-fail-primary",
            StreamMode::Sse,
            "/v1/messages",
            &HeaderMap::from_iter([(
                axum::http::header::AUTHORIZATION,
                HeaderValue::from_static("Bearer sk-test"),
            )]),
            &Uri::from_static("/v1/messages"),
            &serde_json::json!({
                "model":"claude-3-retry-fail-primary",
                "messages":[{"role":"user","content":"hi"}],
                "stream":true
            }),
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
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let body_text = String::from_utf8(body.to_vec()).unwrap();
        let start = sse_event_json(&body_text, "message_start");
        assert_eq!(start["type"], "message_start");
        let stop = sse_event_json(&body_text, "message_stop");
        assert_eq!(stop["type"], "message_stop");
        let events = state.observability.snapshot_request_events().await;
        assert_retry_path(&events);
        let billing = billing_events(&state.billing_store.snapshot_billing_events().await);
        assert_billing_terminality(&billing, "wallet", true, false);
    }

    #[tokio::test]
    async fn gemini_stream_retry_falls_back_to_second_candidate_when_primary_fails() {
        let state = test_state();
        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::Gemini,
            OperationKind::ChatCompletions,
            "gemini-2.5-pro-retry-fail-primary",
            StreamMode::Sse,
            "/v1beta/models/*path",
            &HeaderMap::from_iter([(
                axum::http::header::AUTHORIZATION,
                HeaderValue::from_static("Bearer sk-test"),
            )]),
            &Uri::from_static(
                "/v1beta/models/gemini-2.5-pro-retry-fail-primary:streamGenerateContent",
            ),
            &serde_json::json!({
                "contents":[{"parts":[{"text":"hi"}]}]
            }),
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
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let body_text = String::from_utf8(body.to_vec()).unwrap();
        let message = sse_event_json(&body_text, "message");
        assert!(
            message["usageMetadata"]["totalTokenCount"]
                .as_u64()
                .unwrap_or_default()
                > 0
        );
        assert!(sse_has_done(&body_text));
        let events = state.observability.snapshot_request_events().await;
        assert_retry_path(&events);
        let billing = billing_events(&state.billing_store.snapshot_billing_events().await);
        assert_billing_terminality(&billing, "wallet", true, false);
    }

    #[tokio::test]
    async fn anthropic_subscription_retry_falls_back_to_second_candidate_when_primary_fails() {
        let state = RelayRouteState {
            subscription_funding_repo: Some(Arc::new(MockSubscriptionFunding)),
            ..test_state()
        };
        let mut headers = HeaderMap::new();
        headers.insert(
            axum::http::header::AUTHORIZATION,
            HeaderValue::from_static("Bearer sk-test"),
        );
        headers.insert(
            "x-billing-preference",
            HeaderValue::from_static("subscription_only"),
        );

        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::Anthropic,
            OperationKind::Messages,
            "claude-3-retry-fail-primary",
            StreamMode::None,
            "/v1/messages",
            &headers,
            &Uri::from_static("/v1/messages"),
            &serde_json::json!({
                "model":"claude-3-retry-fail-primary",
                "messages":[{"role":"user","content":"hi"}]
            }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::OK);
        assert_success_billing_source(&response, "subscription");
        let events = state.observability.snapshot_request_events().await;
        assert_retry_path(&events);
        let billing = billing_events(&state.billing_store.snapshot_billing_events().await);
        assert_billing_terminality(&billing, "subscription", true, false);
    }

    #[tokio::test]
    async fn gemini_subscription_retry_falls_back_to_second_candidate_when_primary_fails() {
        let state = RelayRouteState {
            subscription_funding_repo: Some(Arc::new(MockSubscriptionFunding)),
            ..test_state()
        };
        let mut headers = HeaderMap::new();
        headers.insert(
            axum::http::header::AUTHORIZATION,
            HeaderValue::from_static("Bearer sk-test"),
        );
        headers.insert(
            "x-billing-preference",
            HeaderValue::from_static("subscription_only"),
        );

        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::Gemini,
            OperationKind::ChatCompletions,
            "gemini-2.5-pro-retry-fail-primary",
            StreamMode::None,
            "/v1beta/models/*path",
            &headers,
            &Uri::from_static("/v1beta/models/gemini-2.5-pro-retry-fail-primary:generateContent"),
            &serde_json::json!({
                "contents":[{"parts":[{"text":"hi"}]}]
            }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::OK);
        assert_success_billing_source(&response, "subscription");
        let events = state.observability.snapshot_request_events().await;
        assert_retry_path(&events);
        let billing = billing_events(&state.billing_store.snapshot_billing_events().await);
        assert_billing_terminality(&billing, "subscription", true, false);
    }

    #[tokio::test]
    async fn anthropic_subscription_stream_retry_falls_back_to_second_candidate_when_primary_fails()
    {
        let state = RelayRouteState {
            subscription_funding_repo: Some(Arc::new(MockSubscriptionFunding)),
            ..test_state()
        };
        let mut headers = HeaderMap::new();
        headers.insert(
            axum::http::header::AUTHORIZATION,
            HeaderValue::from_static("Bearer sk-test"),
        );
        headers.insert(
            "x-billing-preference",
            HeaderValue::from_static("subscription_only"),
        );

        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::Anthropic,
            OperationKind::Messages,
            "claude-3-retry-fail-primary",
            StreamMode::Sse,
            "/v1/messages",
            &headers,
            &Uri::from_static("/v1/messages"),
            &serde_json::json!({
                "model":"claude-3-retry-fail-primary",
                "messages":[{"role":"user","content":"hi"}],
                "stream":true
            }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::OK);
        assert_success_billing_source(&response, "subscription");
        assert_eq!(
            response.headers().get("x-billing-state").unwrap(),
            "settled"
        );
        assert_eq!(
            response
                .headers()
                .get(axum::http::header::CONTENT_TYPE)
                .unwrap(),
            "text/event-stream"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let body_text = String::from_utf8(body.to_vec()).unwrap();
        let start = sse_event_json(&body_text, "message_start");
        assert_eq!(start["type"], "message_start");
        let events = state.observability.snapshot_request_events().await;
        assert_retry_path(&events);
        let billing = billing_events(&state.billing_store.snapshot_billing_events().await);
        assert_billing_terminality(&billing, "subscription", true, false);
    }

    #[tokio::test]
    async fn gemini_subscription_stream_retry_falls_back_to_second_candidate_when_primary_fails() {
        let state = RelayRouteState {
            subscription_funding_repo: Some(Arc::new(MockSubscriptionFunding)),
            ..test_state()
        };
        let mut headers = HeaderMap::new();
        headers.insert(
            axum::http::header::AUTHORIZATION,
            HeaderValue::from_static("Bearer sk-test"),
        );
        headers.insert(
            "x-billing-preference",
            HeaderValue::from_static("subscription_only"),
        );

        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::Gemini,
            OperationKind::ChatCompletions,
            "gemini-2.5-pro-retry-fail-primary",
            StreamMode::Sse,
            "/v1beta/models/*path",
            &headers,
            &Uri::from_static(
                "/v1beta/models/gemini-2.5-pro-retry-fail-primary:streamGenerateContent",
            ),
            &serde_json::json!({
                "contents":[{"parts":[{"text":"hi"}]}]
            }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::OK);
        assert_success_billing_source(&response, "subscription");
        assert_eq!(
            response.headers().get("x-billing-state").unwrap(),
            "settled"
        );
        assert_eq!(
            response
                .headers()
                .get(axum::http::header::CONTENT_TYPE)
                .unwrap(),
            "text/event-stream"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let body_text = String::from_utf8(body.to_vec()).unwrap();
        let message = sse_event_json(&body_text, "message");
        assert!(
            message["usageMetadata"]["totalTokenCount"]
                .as_u64()
                .unwrap_or_default()
                > 0
        );
        assert!(sse_has_done(&body_text));
        let events = state.observability.snapshot_request_events().await;
        assert_retry_path(&events);
        let billing = billing_events(&state.billing_store.snapshot_billing_events().await);
        assert_billing_terminality(&billing, "subscription", true, false);
    }

    #[tokio::test]
    async fn anthropic_rate_limit_error_retries_and_fails_on_second_candidate() {
        let state = test_state();
        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::Anthropic,
            OperationKind::Messages,
            "claude-3-status-429",
            StreamMode::None,
            "/v1/messages",
            &HeaderMap::from_iter([(
                axum::http::header::AUTHORIZATION,
                HeaderValue::from_static("Bearer sk-test"),
            )]),
            &Uri::from_static("/v1/messages"),
            &serde_json::json!({
                "model":"claude-3-status-429",
                "messages":[{"role":"user","content":"hi"}]
            }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(
            response.headers().get("x-relay-route").unwrap(),
            "/v1/messages"
        );
        assert_eq!(response.headers().get("x-stream-mode").unwrap(), "none");
        assert_eq!(
            response.headers().get("x-provider-kind").unwrap(),
            "anthropic"
        );
        assert_eq!(
            response.headers().get("x-provider-code").unwrap(),
            "rate_limit_error"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1/messages");
        assert_eq!(payload["error"]["retry_class"], "next_channel");
        assert_eq!(payload["error"]["attempt_count"], 2);
        assert_eq!(payload["error"]["candidate_count"], 2);
        assert_eq!(payload["error"]["provider_kind"], "anthropic");
        assert_eq!(payload["error"]["channel_id"], 2);
        assert_eq!(
            payload["error"]["channel_name"],
            "claude-3-status-429-default-fallback"
        );
    }

    #[tokio::test]
    async fn gemini_permission_error_stops_without_retrying_second_candidate() {
        let state = test_state();
        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::Gemini,
            OperationKind::ChatCompletions,
            "gemini-2.5-pro-status-403",
            StreamMode::None,
            "/v1beta/models/*path",
            &HeaderMap::from_iter([(
                axum::http::header::AUTHORIZATION,
                HeaderValue::from_static("Bearer sk-test"),
            )]),
            &Uri::from_static("/v1beta/models/gemini-2.5-pro-status-403:generateContent"),
            &serde_json::json!({
                "contents":[{"parts":[{"text":"hi"}]}]
            }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        assert_eq!(
            response.headers().get("x-relay-route").unwrap(),
            "/v1beta/models/*path"
        );
        assert_eq!(response.headers().get("x-stream-mode").unwrap(), "none");
        assert_eq!(response.headers().get("x-provider-kind").unwrap(), "gemini");
        assert_eq!(
            response.headers().get("x-provider-code").unwrap(),
            "permission_denied"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1beta/models/*path");
        assert_eq!(payload["error"]["retry_class"], "never");
        assert_eq!(payload["error"]["attempt_count"], 1);
        assert_eq!(payload["error"]["candidate_count"], 2);
        assert_eq!(payload["error"]["provider_kind"], "gemini");
        assert_eq!(payload["error"]["channel_id"], 1);
        assert_eq!(
            payload["error"]["channel_name"],
            "gemini-2.5-pro-status-403-primary"
        );
    }

    #[tokio::test]
    async fn anthropic_bad_request_stops_without_retrying_second_candidate() {
        let state = test_state();
        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::Anthropic,
            OperationKind::Messages,
            "claude-3-status-400",
            StreamMode::None,
            "/v1/messages",
            &HeaderMap::from_iter([(
                axum::http::header::AUTHORIZATION,
                HeaderValue::from_static("Bearer sk-test"),
            )]),
            &Uri::from_static("/v1/messages"),
            &serde_json::json!({
                "model":"claude-3-status-400",
                "messages":[{"role":"user","content":"hi"}]
            }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1/messages");
        assert_eq!(payload["error"]["retry_class"], "same_channel");
        assert_eq!(payload["error"]["attempt_count"], 1);
        assert_eq!(payload["error"]["candidate_count"], 2);
        assert_eq!(payload["error"]["provider_kind"], "anthropic");
        assert_eq!(payload["error"]["channel_id"], 1);
    }

    #[tokio::test]
    async fn gemini_bad_request_stops_without_retrying_second_candidate() {
        let state = test_state();
        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::Gemini,
            OperationKind::ChatCompletions,
            "gemini-2.5-pro-status-400",
            StreamMode::None,
            "/v1beta/models/*path",
            &HeaderMap::from_iter([(
                axum::http::header::AUTHORIZATION,
                HeaderValue::from_static("Bearer sk-test"),
            )]),
            &Uri::from_static("/v1beta/models/gemini-2.5-pro-status-400:generateContent"),
            &serde_json::json!({
                "contents":[{"parts":[{"text":"hi"}]}]
            }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1beta/models/*path");
        assert_eq!(payload["error"]["retry_class"], "same_channel");
        assert_eq!(payload["error"]["attempt_count"], 1);
        assert_eq!(payload["error"]["candidate_count"], 2);
        assert_eq!(payload["error"]["provider_kind"], "gemini");
        assert_eq!(payload["error"]["channel_id"], 1);
    }

    #[tokio::test]
    async fn retry_exhaustion_error_carries_attempt_and_channel_metadata() {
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
                allowed_ips: Vec::new(),
            },
        );
        let state = RelayRouteState {
            provider_registry: Arc::new(provider_core::ProviderRegistry::new()),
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
            "gpt-4.1-retry-fail-primary",
            StreamMode::None,
            "/v1/chat/completions",
            &HeaderMap::from_iter([(
                axum::http::header::AUTHORIZATION,
                HeaderValue::from_static("Bearer sk-retry"),
            )]),
            &Uri::from_static("/v1/chat/completions"),
            &serde_json::json!({"model":"gpt-4.1-retry-fail-primary"}),
        )
        .await;

        assert_eq!(response.status(), StatusCode::NOT_IMPLEMENTED);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1/chat/completions");
        assert_eq!(payload["error"]["attempt_count"], 1);
        assert_eq!(payload["error"]["candidate_count"], 3);
        assert_eq!(payload["error"]["using_group"], "default");
        assert_eq!(payload["error"]["provider_kind"], "openai_compatible");
        assert_eq!(payload["error"]["base_url"], "https://primary.invalid");
        assert_eq!(payload["error"]["channel_id"], 1);
        assert_eq!(
            payload["error"]["channel_name"],
            "gpt-4.1-retry-fail-primary-primary"
        );
    }

    #[tokio::test]
    async fn anthropic_rate_limit_retries_to_next_candidate_before_failing() {
        let state = test_state();
        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::Anthropic,
            OperationKind::Messages,
            "claude-3-status-429",
            StreamMode::None,
            "/v1/messages",
            &HeaderMap::from_iter([(
                axum::http::header::AUTHORIZATION,
                HeaderValue::from_static("Bearer sk-test"),
            )]),
            &Uri::from_static("/v1/messages"),
            &serde_json::json!({
                "model":"claude-3-status-429",
                "messages":[{"role":"user","content":"hi"}]
            }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["retry_class"], "next_channel");
        assert_eq!(payload["error"]["attempt_count"], 2);
        assert_eq!(payload["error"]["candidate_count"], 2);
        assert_eq!(payload["error"]["provider_kind"], "anthropic");
        assert_eq!(payload["error"]["channel_id"], 2);
        assert_eq!(
            payload["error"]["channel_name"],
            "claude-3-status-429-default-fallback"
        );
    }

    #[tokio::test]
    async fn gemini_permission_error_stops_without_retrying_next_candidate() {
        let state = test_state();
        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::Gemini,
            OperationKind::ChatCompletions,
            "gemini-2.5-pro-status-403",
            StreamMode::None,
            "/v1beta/models/*path",
            &HeaderMap::from_iter([(
                axum::http::header::AUTHORIZATION,
                HeaderValue::from_static("Bearer sk-test"),
            )]),
            &Uri::from_static("/v1beta/models/gemini-2.5-pro-status-403:generateContent"),
            &serde_json::json!({
                "contents":[{"parts":[{"text":"hi"}]}]
            }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["retry_class"], "never");
        assert_eq!(payload["error"]["attempt_count"], 1);
        assert_eq!(payload["error"]["candidate_count"], 2);
        assert_eq!(payload["error"]["provider_kind"], "gemini");
        assert_eq!(payload["error"]["channel_id"], 1);
        assert_eq!(
            payload["error"]["channel_name"],
            "gemini-2.5-pro-status-403-primary"
        );
    }

    #[tokio::test]
    async fn no_channel_available_error_carries_zero_attempt_selection_context() {
        let state = RelayRouteState {
            channel_repo: Arc::new(EmptyChannelRepo),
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

        assert_eq!(response.status(), StatusCode::BAD_GATEWAY);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["code"], "no_channel_available");
        assert_eq!(payload["error"]["attempt_count"], 0);
        assert_eq!(payload["error"]["candidate_count"], 0);
        assert_eq!(payload["error"]["using_group"], "default");
        assert_eq!(payload["error"]["provider_kind"], "openai_compatible");
        assert_eq!(payload["error"]["base_url"], Value::Null);
        assert_eq!(payload["error"]["channel_id"], Value::Null);
        assert_eq!(payload["error"]["channel_name"], Value::Null);
        assert_eq!(payload["error"]["route"], "/v1/chat/completions");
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
            provider_request_id: None,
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
            provider_request_id: None,
        });
        assert_eq!(finalize_amount_for_response(&stream), 4);

        let realtime = ProviderResponse::Realtime(provider_core::RealtimeResponse {
            protocol: "websocket".into(),
            target: "wss://example.invalid".into(),
            session_id: Some("rt-1".into()),
            provider_request_id: None,
        });
        assert_eq!(finalize_amount_for_response(&realtime), 0);
    }

    #[tokio::test]
    async fn stream_response_emits_event_stream_and_consume_event() {
        let state = test_state();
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
            response.headers().get("x-relay-route").unwrap(),
            "/v1/chat/completions"
        );
        assert_eq!(response.headers().get("x-stream-mode").unwrap(), "sse");
        assert_eq!(
            response.headers().get("x-provider-kind").unwrap(),
            "openai_compatible"
        );
        assert_eq!(response.headers().get("x-upstream-status").unwrap(), "200");
        assert_eq!(
            response.headers().get("x-newapi-operation").unwrap(),
            "chatcompletions"
        );
        assert_eq!(
            response.headers().get("x-newapi-model-requested").unwrap(),
            "gpt-4.1"
        );
        assert_eq!(
            response.headers().get("x-newapi-model-upstream").unwrap(),
            "gpt-4.1"
        );
        assert_eq!(response.headers().get("x-channel-attempt").unwrap(), "1");
        assert_eq!(response.headers().get("x-channel-id").unwrap(), "1");
        assert_eq!(
            response.headers().get("x-channel-name").unwrap(),
            "gpt-4.1-primary"
        );
        assert_eq!(
            response.headers().get("x-channel-base-url").unwrap(),
            "https://primary.invalid"
        );
        assert_eq!(
            response.headers().get("x-provider-request-id").unwrap(),
            "oai_ok_chat_1"
        );
        assert_eq!(
            response
                .headers()
                .get(axum::http::header::CONTENT_TYPE)
                .unwrap(),
            "text/event-stream"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let body_text = String::from_utf8(body.to_vec()).unwrap();
        let message = sse_event_json(&body_text, "message");
        assert_eq!(message["delta"], "stub chat completion for stub reply");
        let terminal = relay_terminal_fields(&body_text);
        assert_eq!(terminal.get("completed").map(String::as_str), Some("true"));
        assert_eq!(
            terminal.get("finish_reason").map(String::as_str),
            Some("stop")
        );
        assert!(terminal.contains_key("request_id"));
        assert!(sse_has_done(&body_text));

        let events = state.observability.snapshot_request_events().await;
        let fields = stream_event_fields(&events, "stream completed", "wallet");
        assert_eq!(fields.get("settled").map(String::as_str), Some("35"));
        assert_eq!(fields.get("attempt").map(String::as_str), Some("1"));

        let billing = billing_events(&state.billing_store.snapshot_billing_events().await);
        assert_billing_terminality(&billing, "wallet", true, false);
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
        assert_eq!(payload["object"], "chat.completion");
        assert_eq!(payload["model"], "gpt-4.1");
        assert_eq!(payload["choices"][0]["finish_reason"], "stop");
        assert_eq!(payload["choices"][0]["message"]["role"], "assistant");
        assert_eq!(
            payload["choices"][0]["message"]["content"][0]["text"],
            "stub chat completion for support chat text"
        );
        assert!(
            payload["usage"]["total_tokens"]
                .as_u64()
                .unwrap_or_default()
                > 0
        );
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
        assert_eq!(payload["object"], "response");
        assert_eq!(payload["status"], "completed");
        assert_eq!(payload["model"], "gpt-4.1");
        assert_eq!(payload["output"][0]["type"], "message");
        assert_eq!(
            payload["output"][0]["content"][0]["text"],
            "support response text"
        );
        assert!(
            payload["usage"]["total_tokens"]
                .as_u64()
                .unwrap_or_default()
                > 0
        );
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
    async fn build_resolved_request_propagates_selected_channel_credential() {
        let state = RelayRouteState {
            channel_repo: Arc::new(crate::CacheBackedChannelRepository::new(
                Arc::new(crate::RefreshableChannelSnapshotRepository::new(vec![
                    ChannelSnapshot {
                        channel_id: 1,
                        name: "gpt-4.1-primary".into(),
                        groups: vec!["default".into()],
                        models: vec!["gpt-4.1".into()],
                        priority: 10,
                        weight: 100,
                        base_url: Some("https://primary.invalid".into()),
                        credentials: vec!["sk-primary".into()],
                        credential: Some("sk-primary".into()),
                    },
                ])),
                infra_cache::StringCache::default(),
            )),
            ..test_state()
        };
        let prepared = build_resolved_request(
            &state,
            OperationKind::ChatCompletions,
            "gpt-4.1",
            StreamMode::None,
            "/v1/chat/completions",
            &HeaderMap::from_iter([(
                axum::http::header::AUTHORIZATION,
                HeaderValue::from_static("Bearer sk-test"),
            )]),
            &Uri::from_static("/v1/chat/completions"),
            None,
        )
        .await;

        let selected = prepared
            .selection
            .selected_channel
            .expect("selected channel");
        assert_eq!(selected.snapshot.channel_id, 1);
        assert_eq!(selected.concrete_key.as_deref(), Some("sk-primary"));
    }

    #[tokio::test]
    async fn interrupted_stream_with_usage_settles_and_records_interruption() {
        let state = test_state();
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
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let body_text = String::from_utf8(body.to_vec()).unwrap();
        let message = sse_event_json(&body_text, "message");
        assert_eq!(message["delta"], "stub chat completion for stub reply");
        let error = sse_event_json(&body_text, "error");
        assert_eq!(error["message"], "upstream stream interrupted");
        let terminal = relay_terminal_fields(&body_text);
        assert_eq!(terminal.get("completed").map(String::as_str), Some("false"));
        assert_eq!(
            terminal.get("finish_reason").map(String::as_str),
            Some("error")
        );
        assert!(terminal.contains_key("request_id"));
        let events = state.observability.snapshot_request_events().await;
        let fields = stream_event_fields(&events, "stream interrupted", "wallet");
        assert_eq!(fields.get("settled").map(String::as_str), Some("35"));
        assert_eq!(fields.get("attempt").map(String::as_str), Some("1"));
        let billing = billing_events(&state.billing_store.snapshot_billing_events().await);
        assert_billing_terminality(&billing, "wallet", true, false);
    }

    #[tokio::test]
    async fn interrupted_stream_without_usage_refunds_and_records_interruption() {
        let state = test_state();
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
        let headers = response.headers().clone();
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let body_text = String::from_utf8(body.to_vec()).unwrap();
        let message = sse_event_json(&body_text, "message");
        assert_eq!(message["delta"], "stub chat completion for stub reply");
        let error = sse_event_json(&body_text, "error");
        assert_eq!(error["message"], "upstream stream interrupted");
        let terminal = relay_terminal_fields(&body_text);
        assert_eq!(
            terminal.get("total_tokens").map(String::as_str),
            Some("unknown")
        );
        assert!(terminal.contains_key("request_id"));
        let snapshot = billing_snapshot_json(&headers);
        assert_eq!(snapshot["state"], "refunded");
        let events = state.observability.snapshot_request_events().await;
        let fields = stream_event_fields(&events, "stream interrupted", "wallet");
        assert_eq!(fields.get("attempt").map(String::as_str), Some("1"));
        assert!(fields.get("settled").is_none());
        assert!(fields.contains_key("finish_reason"));
        assert!(has_stream_event(
            &events,
            "stream interrupted",
            "wallet",
            "refunded"
        ));
        let billing = billing_events(&state.billing_store.snapshot_billing_events().await);
        assert_billing_terminality(&billing, "wallet", false, true);
    }

    #[tokio::test]
    async fn subscription_interrupted_stream_with_usage_settles_and_records_interruption() {
        let state = RelayRouteState {
            subscription_funding_repo: Some(Arc::new(MockSubscriptionFunding)),
            ..test_state()
        };
        let mut headers = HeaderMap::new();
        headers.insert(
            axum::http::header::AUTHORIZATION,
            HeaderValue::from_static("Bearer sk-test"),
        );
        headers.insert(
            "x-billing-preference",
            HeaderValue::from_static("subscription_only"),
        );
        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::OpenAiCompatible,
            OperationKind::ChatCompletions,
            "gpt-4.1-stream-interrupted",
            StreamMode::Sse,
            "/v1/chat/completions",
            &headers,
            &Uri::from_static("/v1/chat/completions"),
            &serde_json::json!({"model":"gpt-4.1-stream-interrupted","stream":true}),
        )
        .await;

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers().get("x-billing-source").unwrap(),
            "subscription"
        );
        assert_eq!(
            response.headers().get("x-billing-state").unwrap(),
            "settled"
        );
        assert_eq!(
            response.headers().get("x-billing-terminal").unwrap(),
            "true"
        );
        let events = state.observability.snapshot_request_events().await;
        assert_stream_terminal_state(&events, "subscription", true);
        let billing = billing_events(&state.billing_store.snapshot_billing_events().await);
        assert_billing_terminality(&billing, "subscription", true, false);
    }

    #[tokio::test]
    async fn subscription_interrupted_stream_without_usage_refunds_and_records_interruption() {
        let state = RelayRouteState {
            subscription_funding_repo: Some(Arc::new(MockSubscriptionFunding)),
            ..test_state()
        };
        let mut headers = HeaderMap::new();
        headers.insert(
            axum::http::header::AUTHORIZATION,
            HeaderValue::from_static("Bearer sk-test"),
        );
        headers.insert(
            "x-billing-preference",
            HeaderValue::from_static("subscription_only"),
        );
        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::OpenAiCompatible,
            OperationKind::ChatCompletions,
            "gpt-4.1-stream-interrupted-unknown-usage",
            StreamMode::Sse,
            "/v1/chat/completions",
            &headers,
            &Uri::from_static("/v1/chat/completions"),
            &serde_json::json!({"model":"gpt-4.1-stream-interrupted-unknown-usage","stream":true}),
        )
        .await;

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers().get("x-billing-source").unwrap(),
            "subscription"
        );
        assert_eq!(
            response.headers().get("x-billing-state").unwrap(),
            "refunded"
        );
        assert_eq!(
            response.headers().get("x-billing-terminal").unwrap(),
            "true"
        );
        let snapshot = billing_snapshot_json(response.headers());
        assert_eq!(snapshot["state"], "refunded");
        let events = state.observability.snapshot_request_events().await;
        assert!(has_stream_event(
            &events,
            "stream interrupted",
            "subscription",
            "refunded"
        ));
        let billing = billing_events(&state.billing_store.snapshot_billing_events().await);
        assert!(
            billing
                .iter()
                .any(|entry| entry.source == "subscription" && entry.action == "refund")
        );
    }

    #[tokio::test]
    async fn responses_stream_interrupted_with_usage_settles() {
        let state = test_state();
        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::OpenAiCompatible,
            OperationKind::Responses,
            "gpt-4.1-stream-interrupted",
            StreamMode::Sse,
            "/v1/responses",
            &HeaderMap::from_iter([(
                axum::http::header::AUTHORIZATION,
                HeaderValue::from_static("Bearer sk-test"),
            )]),
            &Uri::from_static("/v1/responses"),
            &serde_json::json!({"model":"gpt-4.1-stream-interrupted","input":[{"role":"user","content":"hi"}],"stream":true}),
        )
        .await;

        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let body_text = String::from_utf8(body.to_vec()).unwrap();
        let delta = sse_event_json(&body_text, "response.output_text.delta");
        assert_eq!(delta["delta"], "hi");
        let error = sse_event_json(&body_text, "error");
        assert_eq!(error["message"], "upstream stream interrupted");
        let events = state.observability.snapshot_request_events().await;
        assert!(has_stream_event(
            &events,
            "stream interrupted",
            "wallet",
            "settled"
        ));
        let billing = billing_events(&state.billing_store.snapshot_billing_events().await);
        assert_billing_terminality(&billing, "wallet", true, false);
    }

    #[tokio::test]
    async fn responses_stream_interrupted_without_usage_refunds() {
        let state = test_state();
        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::OpenAiCompatible,
            OperationKind::Responses,
            "gpt-4.1-stream-interrupted-unknown-usage",
            StreamMode::Sse,
            "/v1/responses",
            &HeaderMap::from_iter([(
                axum::http::header::AUTHORIZATION,
                HeaderValue::from_static("Bearer sk-test"),
            )]),
            &Uri::from_static("/v1/responses"),
            &serde_json::json!({"model":"gpt-4.1-stream-interrupted-unknown-usage","input":[{"role":"user","content":"hi"}],"stream":true}),
        )
        .await;

        assert_eq!(response.status(), StatusCode::OK);
        let headers = response.headers().clone();
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let body_text = String::from_utf8(body.to_vec()).unwrap();
        let delta = sse_event_json(&body_text, "response.output_text.delta");
        assert_eq!(delta["delta"], "hi");
        let error = sse_event_json(&body_text, "error");
        assert_eq!(error["message"], "upstream stream interrupted");
        let snapshot = billing_snapshot_json(&headers);
        assert_eq!(snapshot["state"], "refunded");
        let events = state.observability.snapshot_request_events().await;
        assert!(has_stream_event(
            &events,
            "stream interrupted",
            "wallet",
            "refunded"
        ));
        let billing = billing_events(&state.billing_store.snapshot_billing_events().await);
        assert_billing_terminality(&billing, "wallet", false, true);
    }

    #[tokio::test]
    async fn legacy_completion_stream_interrupted_with_usage_settles() {
        let state = RelayRouteState {
            subscription_funding_repo: Some(Arc::new(MockSubscriptionFunding)),
            ..test_state()
        };
        let mut headers = HeaderMap::new();
        headers.insert(
            axum::http::header::AUTHORIZATION,
            HeaderValue::from_static("Bearer sk-test"),
        );
        headers.insert(
            "x-billing-preference",
            HeaderValue::from_static("subscription_only"),
        );
        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::OpenAiCompatible,
            OperationKind::LegacyCompletions,
            "gpt-4.1-stream-interrupted",
            StreamMode::Sse,
            "/v1/completions",
            &headers,
            &Uri::from_static("/v1/completions"),
            &serde_json::json!({"model":"gpt-4.1-stream-interrupted","prompt":"hi","stream":true}),
        )
        .await;

        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let body_text = String::from_utf8(body.to_vec()).unwrap();
        let completion = sse_event_json(&body_text, "completion");
        assert_eq!(completion["text"], "legacy completion for hi");
        let error = sse_event_json(&body_text, "error");
        assert_eq!(error["message"], "upstream stream interrupted");
        let events = state.observability.snapshot_request_events().await;
        assert!(has_stream_event(
            &events,
            "stream interrupted",
            "subscription",
            "settled"
        ));
        let billing = billing_events(&state.billing_store.snapshot_billing_events().await);
        assert_billing_terminality(&billing, "subscription", true, false);
    }

    #[tokio::test]
    async fn legacy_completion_stream_interrupted_without_usage_refunds() {
        let state = RelayRouteState {
            subscription_funding_repo: Some(Arc::new(MockSubscriptionFunding)),
            ..test_state()
        };
        let mut headers = HeaderMap::new();
        headers.insert(
            axum::http::header::AUTHORIZATION,
            HeaderValue::from_static("Bearer sk-test"),
        );
        headers.insert(
            "x-billing-preference",
            HeaderValue::from_static("subscription_only"),
        );
        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::OpenAiCompatible,
            OperationKind::LegacyCompletions,
            "gpt-4.1-stream-interrupted-unknown-usage",
            StreamMode::Sse,
            "/v1/completions",
            &headers,
            &Uri::from_static("/v1/completions"),
            &serde_json::json!({"model":"gpt-4.1-stream-interrupted-unknown-usage","prompt":"hi","stream":true}),
        )
        .await;

        assert_eq!(response.status(), StatusCode::OK);
        let snapshot = billing_snapshot_json(response.headers());
        assert_eq!(snapshot["state"], "refunded");
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let body_text = String::from_utf8(body.to_vec()).unwrap();
        let completion = sse_event_json(&body_text, "completion");
        assert_eq!(completion["text"], "legacy completion for hi");
        let error = sse_event_json(&body_text, "error");
        assert_eq!(error["message"], "upstream stream interrupted");
        let events = state.observability.snapshot_request_events().await;
        assert!(has_stream_event(
            &events,
            "stream interrupted",
            "subscription",
            "refunded"
        ));
        let billing = billing_events(&state.billing_store.snapshot_billing_events().await);
        assert_billing_terminality(&billing, "subscription", false, true);
    }

    #[tokio::test]
    async fn anthropic_interrupted_stream_with_usage_settles_and_records_interruption() {
        let state = test_state();
        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::Anthropic,
            OperationKind::Messages,
            "claude-3-stream-interrupted",
            StreamMode::Sse,
            "/v1/messages",
            &HeaderMap::from_iter([(
                axum::http::header::AUTHORIZATION,
                HeaderValue::from_static("Bearer sk-test"),
            )]),
            &Uri::from_static("/v1/messages"),
            &serde_json::json!({
                "model":"claude-3-stream-interrupted",
                "messages":[{"role":"user","content":"hi"}],
                "stream":true
            }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let body_text = String::from_utf8(body.to_vec()).unwrap();
        let usage = sse_event_json(&body_text, "message_delta");
        assert_eq!(usage["type"], "message_delta");
        assert!(usage["usage"]["output_tokens"].as_u64().unwrap_or_default() > 0);
        let error = sse_event_json(&body_text, "error");
        assert_eq!(error["error"]["type"], "api_error");
        assert_eq!(error["request_id"], "anth_ok_claude-3-stream-interrupted_1");
        let events = state.observability.snapshot_request_events().await;
        assert_stream_terminal_state(&events, "wallet", true);
        let billing = billing_events(&state.billing_store.snapshot_billing_events().await);
        assert_billing_terminality(&billing, "wallet", true, false);
    }

    #[tokio::test]
    async fn gemini_interrupted_stream_without_usage_refunds_and_records_interruption() {
        let state = test_state();
        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::Gemini,
            OperationKind::ChatCompletions,
            "gemini-2.5-pro-stream-interrupted-unknown-usage",
            StreamMode::Sse,
            "/v1beta/models/*path",
            &HeaderMap::from_iter([(
                axum::http::header::AUTHORIZATION,
                HeaderValue::from_static("Bearer sk-test"),
            )]),
            &Uri::from_static("/v1beta/models/gemini-2.5-pro-stream-interrupted-unknown-usage:streamGenerateContent"),
            &serde_json::json!({
                "contents":[{"parts":[{"text":"hi"}]}]
            }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::OK);
        let headers = response.headers().clone();
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let body_text = String::from_utf8(body.to_vec()).unwrap();
        let message = sse_event_json(&body_text, "message");
        assert!(message.get("usageMetadata").is_none());
        let error = sse_event_json(&body_text, "error");
        assert_eq!(error["error"]["status"], "INTERNAL");
        assert_eq!(error["error"]["details"][0]["reason"], "STREAM_INTERRUPTED");
        assert_eq!(
            error["request_id"],
            "gem_ok_gemini-2.5-pro-stream-interrupted-unknown-usage_1"
        );
        let snapshot = billing_snapshot_json(&headers);
        assert_eq!(snapshot["state"], "refunded");
        let events = state.observability.snapshot_request_events().await;
        assert_stream_terminal_state(&events, "wallet", false);
        let billing = billing_events(&state.billing_store.snapshot_billing_events().await);
        assert_billing_terminality(&billing, "wallet", false, true);
    }

    #[tokio::test]
    async fn anthropic_subscription_interrupted_stream_with_usage_settles() {
        let state = RelayRouteState {
            subscription_funding_repo: Some(Arc::new(MockSubscriptionFunding)),
            ..test_state()
        };
        let mut headers = HeaderMap::new();
        headers.insert(
            axum::http::header::AUTHORIZATION,
            HeaderValue::from_static("Bearer sk-test"),
        );
        headers.insert(
            "x-billing-preference",
            HeaderValue::from_static("subscription_only"),
        );
        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::Anthropic,
            OperationKind::Messages,
            "claude-3-stream-interrupted",
            StreamMode::Sse,
            "/v1/messages",
            &headers,
            &Uri::from_static("/v1/messages"),
            &serde_json::json!({
                "model":"claude-3-stream-interrupted",
                "messages":[{"role":"user","content":"hi"}],
                "stream":true
            }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers().get("x-billing-source").unwrap(),
            "subscription"
        );
        assert_eq!(
            response.headers().get("x-billing-state").unwrap(),
            "settled"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let body_text = String::from_utf8(body.to_vec()).unwrap();
        let usage = sse_event_json(&body_text, "message_delta");
        assert!(usage["usage"]["output_tokens"].as_u64().unwrap_or_default() > 0);
        let events = state.observability.snapshot_request_events().await;
        assert_stream_terminal_state(&events, "subscription", true);
        let billing = billing_events(&state.billing_store.snapshot_billing_events().await);
        assert_billing_terminality(&billing, "subscription", true, false);
    }

    #[tokio::test]
    async fn anthropic_subscription_interrupted_stream_without_usage_refunds() {
        let state = RelayRouteState {
            subscription_funding_repo: Some(Arc::new(MockSubscriptionFunding)),
            ..test_state()
        };
        let mut headers = HeaderMap::new();
        headers.insert(
            axum::http::header::AUTHORIZATION,
            HeaderValue::from_static("Bearer sk-test"),
        );
        headers.insert(
            "x-billing-preference",
            HeaderValue::from_static("subscription_only"),
        );
        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::Anthropic,
            OperationKind::Messages,
            "claude-3-stream-interrupted-unknown-usage",
            StreamMode::Sse,
            "/v1/messages",
            &headers,
            &Uri::from_static("/v1/messages"),
            &serde_json::json!({
                "model":"claude-3-stream-interrupted-unknown-usage",
                "messages":[{"role":"user","content":"hi"}],
                "stream":true
            }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::OK);
        let headers = response.headers().clone();
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let body_text = String::from_utf8(body.to_vec()).unwrap();
        let usage = sse_event_json(&body_text, "message_delta");
        assert!(usage.get("usage").is_none());
        assert_eq!(headers.get("x-billing-source").unwrap(), "subscription");
        assert_eq!(headers.get("x-billing-state").unwrap(), "refunded");
        let snapshot = billing_snapshot_json(&headers);
        assert_eq!(snapshot["state"], "refunded");
        let events = state.observability.snapshot_request_events().await;
        assert_stream_terminal_state(&events, "subscription", false);
        let billing = billing_events(&state.billing_store.snapshot_billing_events().await);
        assert_billing_terminality(&billing, "subscription", false, true);
    }

    #[tokio::test]
    async fn gemini_subscription_interrupted_stream_without_usage_refunds() {
        let state = RelayRouteState {
            subscription_funding_repo: Some(Arc::new(MockSubscriptionFunding)),
            ..test_state()
        };
        let mut headers = HeaderMap::new();
        headers.insert(
            axum::http::header::AUTHORIZATION,
            HeaderValue::from_static("Bearer sk-test"),
        );
        headers.insert(
            "x-billing-preference",
            HeaderValue::from_static("subscription_only"),
        );
        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::Gemini,
            OperationKind::ChatCompletions,
            "gemini-2.5-pro-stream-interrupted-unknown-usage",
            StreamMode::Sse,
            "/v1beta/models/*path",
            &headers,
            &Uri::from_static(
                "/v1beta/models/gemini-2.5-pro-stream-interrupted-unknown-usage:streamGenerateContent",
            ),
            &serde_json::json!({
                "contents":[{"parts":[{"text":"hi"}]}]
            }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::OK);
        let headers = response.headers().clone();
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let body_text = String::from_utf8(body.to_vec()).unwrap();
        let message = sse_event_json(&body_text, "message");
        assert!(message.get("usageMetadata").is_none());
        assert_eq!(headers.get("x-billing-source").unwrap(), "subscription");
        assert_eq!(headers.get("x-billing-state").unwrap(), "refunded");
        let snapshot = billing_snapshot_json(&headers);
        assert_eq!(snapshot["state"], "refunded");
        let events = state.observability.snapshot_request_events().await;
        assert_stream_terminal_state(&events, "subscription", false);
        let billing = billing_events(&state.billing_store.snapshot_billing_events().await);
        assert_billing_terminality(&billing, "subscription", false, true);
    }

    #[tokio::test]
    async fn gemini_subscription_interrupted_stream_with_usage_settles() {
        let state = RelayRouteState {
            subscription_funding_repo: Some(Arc::new(MockSubscriptionFunding)),
            ..test_state()
        };
        let mut headers = HeaderMap::new();
        headers.insert(
            axum::http::header::AUTHORIZATION,
            HeaderValue::from_static("Bearer sk-test"),
        );
        headers.insert(
            "x-billing-preference",
            HeaderValue::from_static("subscription_only"),
        );
        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::Gemini,
            OperationKind::ChatCompletions,
            "gemini-2.5-pro-stream-interrupted",
            StreamMode::Sse,
            "/v1beta/models/*path",
            &headers,
            &Uri::from_static(
                "/v1beta/models/gemini-2.5-pro-stream-interrupted:streamGenerateContent",
            ),
            &serde_json::json!({
                "contents":[{"parts":[{"text":"hi"}]}]
            }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers().get("x-billing-source").unwrap(),
            "subscription"
        );
        assert_eq!(
            response.headers().get("x-billing-state").unwrap(),
            "settled"
        );
        let events = state.observability.snapshot_request_events().await;
        assert_stream_terminal_state(&events, "subscription", true);
        let billing = billing_events(&state.billing_store.snapshot_billing_events().await);
        assert_billing_terminality(&billing, "subscription", true, false);
    }

    #[tokio::test]
    async fn anthropic_wallet_stream_rate_limit_retries_and_refunds_after_failure() {
        let state = test_state();
        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::Anthropic,
            OperationKind::Messages,
            "claude-3-status-429",
            StreamMode::Sse,
            "/v1/messages",
            &HeaderMap::from_iter([(
                axum::http::header::AUTHORIZATION,
                HeaderValue::from_static("Bearer sk-test"),
            )]),
            &Uri::from_static("/v1/messages"),
            &serde_json::json!({
                "model":"claude-3-status-429",
                "messages":[{"role":"user","content":"hi"}],
                "stream":true
            }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
        let billing = billing_events(&state.billing_store.snapshot_billing_events().await);
        assert_refunded_error_billing(&response, &billing, "wallet");
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1/messages");
        assert_eq!(payload["error"]["attempt_count"], 2);
        assert_eq!(payload["error"]["retry_class"], "next_channel");
    }

    #[tokio::test]
    async fn gemini_wallet_stream_permission_error_stops_and_refunds() {
        let state = test_state();
        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::Gemini,
            OperationKind::ChatCompletions,
            "gemini-2.5-pro-status-403",
            StreamMode::Sse,
            "/v1beta/models/*path",
            &HeaderMap::from_iter([(
                axum::http::header::AUTHORIZATION,
                HeaderValue::from_static("Bearer sk-test"),
            )]),
            &Uri::from_static("/v1beta/models/gemini-2.5-pro-status-403:streamGenerateContent"),
            &serde_json::json!({
                "contents":[{"parts":[{"text":"hi"}]}]
            }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        let billing = billing_events(&state.billing_store.snapshot_billing_events().await);
        assert_refunded_error_billing(&response, &billing, "wallet");
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1beta/models/*path");
        assert_eq!(payload["error"]["attempt_count"], 1);
        assert_eq!(payload["error"]["retry_class"], "never");
    }

    #[tokio::test]
    async fn anthropic_wallet_stream_bad_request_stops_and_refunds() {
        let state = test_state();
        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::Anthropic,
            OperationKind::Messages,
            "claude-3-status-400",
            StreamMode::Sse,
            "/v1/messages",
            &HeaderMap::from_iter([(
                axum::http::header::AUTHORIZATION,
                HeaderValue::from_static("Bearer sk-test"),
            )]),
            &Uri::from_static("/v1/messages"),
            &serde_json::json!({
                "model":"claude-3-status-400",
                "messages":[{"role":"user","content":"hi"}],
                "stream":true
            }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        let billing = billing_events(&state.billing_store.snapshot_billing_events().await);
        assert_refunded_error_billing(&response, &billing, "wallet");
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1/messages");
        assert_eq!(payload["error"]["attempt_count"], 1);
        assert_eq!(payload["error"]["retry_class"], "same_channel");
    }

    #[tokio::test]
    async fn gemini_wallet_stream_bad_request_stops_and_refunds() {
        let state = test_state();
        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::Gemini,
            OperationKind::ChatCompletions,
            "gemini-2.5-pro-status-400",
            StreamMode::Sse,
            "/v1beta/models/*path",
            &HeaderMap::from_iter([(
                axum::http::header::AUTHORIZATION,
                HeaderValue::from_static("Bearer sk-test"),
            )]),
            &Uri::from_static("/v1beta/models/gemini-2.5-pro-status-400:streamGenerateContent"),
            &serde_json::json!({
                "contents":[{"parts":[{"text":"hi"}]}]
            }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        let billing = billing_events(&state.billing_store.snapshot_billing_events().await);
        assert_refunded_error_billing(&response, &billing, "wallet");
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1beta/models/*path");
        assert_eq!(payload["error"]["attempt_count"], 1);
        assert_eq!(payload["error"]["retry_class"], "same_channel");
    }

    #[tokio::test]
    async fn anthropic_subscription_rate_limit_retries_and_refunds_after_failure() {
        let state = RelayRouteState {
            subscription_funding_repo: Some(Arc::new(MockSubscriptionFunding)),
            ..test_state()
        };
        let mut headers = HeaderMap::new();
        headers.insert(
            axum::http::header::AUTHORIZATION,
            HeaderValue::from_static("Bearer sk-test"),
        );
        headers.insert(
            "x-billing-preference",
            HeaderValue::from_static("subscription_only"),
        );

        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::Anthropic,
            OperationKind::Messages,
            "claude-3-status-429",
            StreamMode::None,
            "/v1/messages",
            &headers,
            &Uri::from_static("/v1/messages"),
            &serde_json::json!({
                "model":"claude-3-status-429",
                "messages":[{"role":"user","content":"hi"}]
            }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
        let billing = billing_events(&state.billing_store.snapshot_billing_events().await);
        assert_refunded_error_billing(&response, &billing, "subscription");
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1/messages");
        assert_eq!(payload["error"]["attempt_count"], 2);
        assert_eq!(payload["error"]["candidate_count"], 2);
        assert_eq!(payload["error"]["provider_kind"], "anthropic");
    }

    #[tokio::test]
    async fn gemini_subscription_permission_error_stops_and_refunds() {
        let state = RelayRouteState {
            subscription_funding_repo: Some(Arc::new(MockSubscriptionFunding)),
            ..test_state()
        };
        let mut headers = HeaderMap::new();
        headers.insert(
            axum::http::header::AUTHORIZATION,
            HeaderValue::from_static("Bearer sk-test"),
        );
        headers.insert(
            "x-billing-preference",
            HeaderValue::from_static("subscription_only"),
        );

        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::Gemini,
            OperationKind::ChatCompletions,
            "gemini-2.5-pro-status-403",
            StreamMode::None,
            "/v1beta/models/*path",
            &headers,
            &Uri::from_static("/v1beta/models/gemini-2.5-pro-status-403:generateContent"),
            &serde_json::json!({
                "contents":[{"parts":[{"text":"hi"}]}]
            }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        let billing = billing_events(&state.billing_store.snapshot_billing_events().await);
        assert_refunded_error_billing(&response, &billing, "subscription");
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1beta/models/*path");
        assert_eq!(payload["error"]["attempt_count"], 1);
        assert_eq!(payload["error"]["candidate_count"], 2);
        assert_eq!(payload["error"]["provider_kind"], "gemini");
    }

    #[tokio::test]
    async fn anthropic_subscription_stream_rate_limit_retries_and_refunds() {
        let state = RelayRouteState {
            subscription_funding_repo: Some(Arc::new(MockSubscriptionFunding)),
            ..test_state()
        };
        let mut headers = HeaderMap::new();
        headers.insert(
            axum::http::header::AUTHORIZATION,
            HeaderValue::from_static("Bearer sk-test"),
        );
        headers.insert(
            "x-billing-preference",
            HeaderValue::from_static("subscription_only"),
        );

        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::Anthropic,
            OperationKind::Messages,
            "claude-3-status-429",
            StreamMode::Sse,
            "/v1/messages",
            &headers,
            &Uri::from_static("/v1/messages"),
            &serde_json::json!({
                "model":"claude-3-status-429",
                "messages":[{"role":"user","content":"hi"}],
                "stream":true
            }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
        let billing = billing_events(&state.billing_store.snapshot_billing_events().await);
        assert_refunded_error_billing(&response, &billing, "subscription");
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1/messages");
        assert_eq!(payload["error"]["attempt_count"], 2);
        assert_eq!(payload["error"]["retry_class"], "next_channel");
    }

    #[tokio::test]
    async fn gemini_subscription_stream_permission_error_stops_and_refunds() {
        let state = RelayRouteState {
            subscription_funding_repo: Some(Arc::new(MockSubscriptionFunding)),
            ..test_state()
        };
        let mut headers = HeaderMap::new();
        headers.insert(
            axum::http::header::AUTHORIZATION,
            HeaderValue::from_static("Bearer sk-test"),
        );
        headers.insert(
            "x-billing-preference",
            HeaderValue::from_static("subscription_only"),
        );

        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::Gemini,
            OperationKind::ChatCompletions,
            "gemini-2.5-pro-status-403",
            StreamMode::Sse,
            "/v1beta/models/*path",
            &headers,
            &Uri::from_static("/v1beta/models/gemini-2.5-pro-status-403:streamGenerateContent"),
            &serde_json::json!({
                "contents":[{"parts":[{"text":"hi"}]}]
            }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        let billing = billing_events(&state.billing_store.snapshot_billing_events().await);
        assert_refunded_error_billing(&response, &billing, "subscription");
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1beta/models/*path");
        assert_eq!(payload["error"]["attempt_count"], 1);
        assert_eq!(payload["error"]["retry_class"], "never");
    }

    #[tokio::test]
    async fn anthropic_subscription_stream_bad_request_stops_and_refunds() {
        let state = RelayRouteState {
            subscription_funding_repo: Some(Arc::new(MockSubscriptionFunding)),
            ..test_state()
        };
        let mut headers = HeaderMap::new();
        headers.insert(
            axum::http::header::AUTHORIZATION,
            HeaderValue::from_static("Bearer sk-test"),
        );
        headers.insert(
            "x-billing-preference",
            HeaderValue::from_static("subscription_only"),
        );

        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::Anthropic,
            OperationKind::Messages,
            "claude-3-status-400",
            StreamMode::Sse,
            "/v1/messages",
            &headers,
            &Uri::from_static("/v1/messages"),
            &serde_json::json!({
                "model":"claude-3-status-400",
                "messages":[{"role":"user","content":"hi"}],
                "stream":true
            }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        let billing = billing_events(&state.billing_store.snapshot_billing_events().await);
        assert_refunded_error_billing(&response, &billing, "subscription");
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1/messages");
        assert_eq!(payload["error"]["retry_class"], "same_channel");
        assert_eq!(payload["error"]["attempt_count"], 1);
    }

    #[tokio::test]
    async fn gemini_subscription_stream_bad_request_stops_and_refunds() {
        let state = RelayRouteState {
            subscription_funding_repo: Some(Arc::new(MockSubscriptionFunding)),
            ..test_state()
        };
        let mut headers = HeaderMap::new();
        headers.insert(
            axum::http::header::AUTHORIZATION,
            HeaderValue::from_static("Bearer sk-test"),
        );
        headers.insert(
            "x-billing-preference",
            HeaderValue::from_static("subscription_only"),
        );

        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::Gemini,
            OperationKind::ChatCompletions,
            "gemini-2.5-pro-status-400",
            StreamMode::Sse,
            "/v1beta/models/*path",
            &headers,
            &Uri::from_static("/v1beta/models/gemini-2.5-pro-status-400:streamGenerateContent"),
            &serde_json::json!({
                "contents":[{"parts":[{"text":"hi"}]}]
            }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        let billing = billing_events(&state.billing_store.snapshot_billing_events().await);
        assert_refunded_error_billing(&response, &billing, "subscription");
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1beta/models/*path");
        assert_eq!(payload["error"]["retry_class"], "same_channel");
        assert_eq!(payload["error"]["attempt_count"], 1);
    }

    #[tokio::test]
    async fn anthropic_subscription_bad_request_stops_and_refunds() {
        let state = RelayRouteState {
            subscription_funding_repo: Some(Arc::new(MockSubscriptionFunding)),
            ..test_state()
        };
        let mut headers = HeaderMap::new();
        headers.insert(
            axum::http::header::AUTHORIZATION,
            HeaderValue::from_static("Bearer sk-test"),
        );
        headers.insert(
            "x-billing-preference",
            HeaderValue::from_static("subscription_only"),
        );

        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::Anthropic,
            OperationKind::Messages,
            "claude-3-status-400",
            StreamMode::None,
            "/v1/messages",
            &headers,
            &Uri::from_static("/v1/messages"),
            &serde_json::json!({
                "model":"claude-3-status-400",
                "messages":[{"role":"user","content":"hi"}]
            }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        let billing = billing_events(&state.billing_store.snapshot_billing_events().await);
        assert_refunded_error_billing(&response, &billing, "subscription");
    }

    #[tokio::test]
    async fn gemini_subscription_bad_request_stops_and_refunds() {
        let state = RelayRouteState {
            subscription_funding_repo: Some(Arc::new(MockSubscriptionFunding)),
            ..test_state()
        };
        let mut headers = HeaderMap::new();
        headers.insert(
            axum::http::header::AUTHORIZATION,
            HeaderValue::from_static("Bearer sk-test"),
        );
        headers.insert(
            "x-billing-preference",
            HeaderValue::from_static("subscription_only"),
        );

        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::Gemini,
            OperationKind::ChatCompletions,
            "gemini-2.5-pro-status-400",
            StreamMode::None,
            "/v1beta/models/*path",
            &headers,
            &Uri::from_static("/v1beta/models/gemini-2.5-pro-status-400:generateContent"),
            &serde_json::json!({
                "contents":[{"parts":[{"text":"hi"}]}]
            }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        let billing = billing_events(&state.billing_store.snapshot_billing_events().await);
        assert_refunded_error_billing(&response, &billing, "subscription");
    }

    #[tokio::test]
    async fn realtime_response_settles_zero_and_records_event() {
        let state = test_state();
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
        assert_eq!(
            response.headers().get("x-relay-route").unwrap(),
            "/v1/realtime"
        );
        assert_eq!(
            response.headers().get("x-stream-mode").unwrap(),
            "websocket"
        );
        assert_eq!(
            response.headers().get("x-provider-kind").unwrap(),
            "openai_compatible"
        );
        assert_eq!(response.headers().get("x-upstream-status").unwrap(), "200");
        assert_eq!(
            response.headers().get("x-newapi-operation").unwrap(),
            "realtime"
        );
        assert_eq!(
            response.headers().get("x-newapi-model-requested").unwrap(),
            "gpt-realtime"
        );
        assert_eq!(
            response.headers().get("x-newapi-model-upstream").unwrap(),
            "gpt-realtime"
        );
        assert_eq!(
            response.headers().get("x-billing-source").unwrap(),
            "wallet"
        );
        assert_eq!(
            response.headers().get("x-billing-state").unwrap(),
            "settled"
        );
        assert_eq!(response.headers().get("x-billing-settled").unwrap(), "0");
        assert_eq!(response.headers().get("x-channel-attempt").unwrap(), "1");
        assert_eq!(response.headers().get("x-channel-id").unwrap(), "1");
        assert_eq!(
            response.headers().get("x-channel-name").unwrap(),
            "gpt-realtime-primary"
        );
        assert_eq!(
            response.headers().get("x-channel-base-url").unwrap(),
            "https://primary.invalid"
        );
        assert_eq!(
            response.headers().get("x-provider-request-id").unwrap(),
            "oai_ok_realtime_1"
        );
        let snapshot = billing_snapshot_json(response.headers());
        assert_eq!(snapshot["source"], "wallet");
        assert_eq!(snapshot["state"], "settled");
        assert_eq!(snapshot["settled"], 0);
        assert_eq!(snapshot["terminal"], true);
        assert!(snapshot["request_key"].is_string());
        assert!(snapshot["reserved"].is_number());
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["object"], "realtime");
        assert_eq!(payload["protocol"], "websocket");
        assert_eq!(payload["target"], "wss://realtime.invalid/gpt-realtime");
        assert_eq!(payload["session_id"], "rt-gpt-realtime");
        let billing = billing_events(&state.billing_store.snapshot_billing_events().await);
        assert_zero_amount_billing(&billing, "wallet");
        let events = state.observability.snapshot_request_events().await;
        assert!(has_realtime_event(&events, "wallet"));
        let fields = realtime_event_fields(&events, "wallet");
        assert_eq!(fields.get("settled").map(String::as_str), Some("0"));
        assert_eq!(fields.get("attempt").map(String::as_str), Some("1"));
        assert_eq!(
            fields.get("session_id").map(String::as_str),
            Some("rt-gpt-realtime")
        );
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
                allowed_ips: Vec::new(),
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
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1/chat/completions");
        assert_eq!(payload["error"]["stream_mode"], "none");
        assert_eq!(payload["error"]["code"], "model_not_allowed");
        assert_eq!(payload["error"]["type"], "permission_error");
        assert_eq!(payload["error"]["candidate_count"], 2);
        assert_eq!(payload["error"]["using_group"], "default");
        assert_eq!(payload["error"]["provider_kind"], "openai_compatible");
        let billing = state.billing_store.snapshot_billing_events().await;
        assert!(billing.is_empty());
    }

    #[tokio::test]
    async fn disallowed_ip_returns_403_before_billing() {
        let mut identities = HashMap::new();
        identities.insert(
            "sk-ip".to_string(),
            TokenIdentity {
                token_id: 8,
                token_name: Some("sk-ip".into()),
                token_group: Some("default".into()),
                specific_channel_id: None,
            },
        );
        let mut policies = HashMap::new();
        policies.insert(
            "sk-ip".to_string(),
            TokenPolicy {
                cross_group_retry: false,
                model_limits: vec![],
                allowed_ips: vec!["127.0.0.1".into()],
            },
        );
        let state = RelayRouteState {
            auth_store: Arc::new(crate::RelayAuthStore {
                token_identities: Arc::new(identities),
                token_policies: Arc::new(policies),
            }),
            ..test_state()
        };
        let headers = HeaderMap::from_iter([
            (
                axum::http::header::AUTHORIZATION,
                HeaderValue::from_static("Bearer sk-ip"),
            ),
            (
                axum::http::header::HeaderName::from_static("x-forwarded-for"),
                HeaderValue::from_static("10.0.0.2"),
            ),
        ]);

        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::OpenAiCompatible,
            OperationKind::ChatCompletions,
            "gpt-4.1",
            StreamMode::None,
            "/v1/chat/completions",
            &headers,
            &Uri::from_static("/v1/chat/completions"),
            &serde_json::json!({"model":"gpt-4.1"}),
        )
        .await;

        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        let billing = state.billing_store.snapshot_billing_events().await;
        assert!(billing.is_empty());
    }

    #[tokio::test]
    async fn allowed_ip_reaches_provider_and_records_client_ip() {
        let mut identities = HashMap::new();
        identities.insert(
            "sk-ip-ok".to_string(),
            TokenIdentity {
                token_id: 9,
                token_name: Some("sk-ip-ok".into()),
                token_group: Some("default".into()),
                specific_channel_id: None,
            },
        );
        let mut policies = HashMap::new();
        policies.insert(
            "sk-ip-ok".to_string(),
            TokenPolicy {
                cross_group_retry: false,
                model_limits: vec![],
                allowed_ips: vec!["127.0.0.1".into()],
            },
        );
        let state = RelayRouteState {
            auth_store: Arc::new(crate::RelayAuthStore {
                token_identities: Arc::new(identities),
                token_policies: Arc::new(policies),
            }),
            ..test_state()
        };
        let headers = HeaderMap::from_iter([
            (
                axum::http::header::AUTHORIZATION,
                HeaderValue::from_static("Bearer sk-ip-ok"),
            ),
            (
                axum::http::header::HeaderName::from_static("x-forwarded-for"),
                HeaderValue::from_static("127.0.0.1, 10.0.0.2"),
            ),
        ]);

        let prepared = build_resolved_request(
            &state,
            OperationKind::ChatCompletions,
            "gpt-4.1",
            StreamMode::None,
            "/v1/chat/completions",
            &headers,
            &Uri::from_static("/v1/chat/completions"),
            None,
        )
        .await;
        assert_eq!(
            prepared.execution_ctx.request.meta.client_ip.as_deref(),
            Some("127.0.0.1")
        );

        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::OpenAiCompatible,
            OperationKind::ChatCompletions,
            "gpt-4.1",
            StreamMode::None,
            "/v1/chat/completions",
            &headers,
            &Uri::from_static("/v1/chat/completions"),
            &serde_json::json!({"model":"gpt-4.1"}),
        )
        .await;

        assert_eq!(response.status(), StatusCode::OK);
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
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1/chat/completions");
        assert_eq!(payload["error"]["stream_mode"], "none");
        assert_eq!(payload["error"]["type"], "server_error");
        assert_eq!(payload["error"]["code"], "token_lookup_failed");
        assert_eq!(payload["error"]["retry_class"], Value::Null);
        assert_eq!(payload["error"]["candidate_count"], 2);
        assert_eq!(payload["error"]["using_group"], "default");
        assert_eq!(payload["error"]["provider_kind"], "openai_compatible");
    }

    #[tokio::test]
    async fn missing_api_token_uses_stable_error_code() {
        let state = test_state();
        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::OpenAiCompatible,
            OperationKind::ChatCompletions,
            "gpt-4.1",
            StreamMode::None,
            "/v1/chat/completions",
            &HeaderMap::new(),
            &Uri::from_static("/v1/chat/completions"),
            &serde_json::json!({"model":"gpt-4.1"}),
        )
        .await;

        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(
            response.headers().get("x-relay-route").unwrap(),
            "/v1/chat/completions"
        );
        assert_eq!(response.headers().get("x-stream-mode").unwrap(), "none");
        assert_eq!(
            response.headers().get("x-provider-kind").unwrap(),
            "openai_compatible"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1/chat/completions");
        assert_eq!(payload["error"]["stream_mode"], "none");
        assert_eq!(payload["error"]["code"], "missing_api_token");
        assert_eq!(payload["error"]["type"], "authentication_error");
        assert_eq!(payload["error"]["candidate_count"], 2);
        assert_eq!(payload["error"]["using_group"], "default");
        assert_eq!(payload["error"]["provider_kind"], "openai_compatible");
    }

    #[tokio::test]
    async fn provider_status_errors_map_to_stable_relay_error_contract() {
        let cases = [
            (
                "gpt-4.1-status-401",
                StatusCode::UNAUTHORIZED,
                "authentication_error",
                "invalid_api_key",
                "never",
                "invalid_request_error",
                serde_json::json!("api_key"),
                401,
            ),
            (
                "gpt-4.1-status-403",
                StatusCode::FORBIDDEN,
                "permission_error",
                "permission_denied",
                "never",
                "permission_error",
                serde_json::json!("organization"),
                403,
            ),
            (
                "gpt-4.1-status-404",
                StatusCode::NOT_FOUND,
                "not_found_error",
                "model_not_found",
                "never",
                "invalid_request_error",
                serde_json::json!("model"),
                404,
            ),
            (
                "gpt-4.1-status-429",
                StatusCode::TOO_MANY_REQUESTS,
                "rate_limit_error",
                "rate_limit_exceeded",
                "next_channel",
                "insufficient_quota",
                Value::Null,
                429,
            ),
            (
                "gpt-4.1-status-529",
                StatusCode::SERVICE_UNAVAILABLE,
                "server_error",
                "overloaded",
                "next_channel",
                "server_error",
                Value::Null,
                529,
            ),
        ];

        for (
            model,
            expected_status,
            expected_type,
            expected_code,
            expected_retry,
            expected_provider_type,
            expected_provider_param,
            expected_upstream_status,
        ) in cases
        {
            let state = test_state();
            let response = execute_json_operation_for_provider(
                &state,
                ProviderKind::OpenAiCompatible,
                OperationKind::ChatCompletions,
                model,
                StreamMode::None,
                "/v1/chat/completions",
                &HeaderMap::from_iter([(
                    axum::http::header::AUTHORIZATION,
                    HeaderValue::from_static("Bearer sk-test"),
                )]),
                &Uri::from_static("/v1/chat/completions"),
                &serde_json::json!({"model":model}),
            )
            .await;

            assert_eq!(response.status(), expected_status);
            assert_eq!(
                response.headers().get("x-relay-route").unwrap(),
                "/v1/chat/completions"
            );
            assert_eq!(response.headers().get("x-stream-mode").unwrap(), "none");
            assert_eq!(
                response.headers().get("x-provider-kind").unwrap(),
                "openai_compatible"
            );
            assert_eq!(
                response.headers().get("x-provider-code").unwrap(),
                expected_code
            );
            assert!(response.headers().get("x-provider-message").is_some());
            if !expected_provider_param.is_null() {
                assert_eq!(
                    response
                        .headers()
                        .get("x-provider-param")
                        .unwrap()
                        .to_str()
                        .unwrap(),
                    expected_provider_param.as_str().unwrap()
                );
            }
            assert_eq!(
                response.headers().get("x-provider-type").unwrap(),
                expected_provider_type
            );
            assert_eq!(
                response
                    .headers()
                    .get("x-upstream-status")
                    .unwrap()
                    .to_str()
                    .unwrap(),
                expected_upstream_status.to_string()
            );
            assert_eq!(
                response.headers().get("x-provider-request-id").unwrap(),
                expected_openai_request_id(model)
            );
            let body = axum::body::to_bytes(response.into_body(), usize::MAX)
                .await
                .unwrap();
            let payload: Value = serde_json::from_slice(&body).unwrap();
            assert_eq!(payload["error"]["route"], "/v1/chat/completions");
            assert_eq!(payload["error"]["stream_mode"], "none");
            assert_eq!(payload["error"]["type"], expected_type);
            assert_eq!(payload["error"]["code"], expected_code);
            assert_eq!(payload["error"]["retry_class"], expected_retry);
            assert_eq!(payload["error"]["provider_type"], expected_provider_type);
            assert!(payload["error"]["provider_message"].is_string());
            assert_eq!(payload["error"]["provider_param"], expected_provider_param);
            assert!(payload["error"]["provider_error"].is_object());
            let expected_request_id = serde_json::json!(expected_openai_request_id(model));
            assert_eq!(payload["error"]["provider_request_id"], expected_request_id);
            assert_eq!(
                payload["error"]["upstream_status"],
                expected_upstream_status
            );
            assert_eq!(
                payload["error"]["provider_error"]["request_id"],
                expected_request_id
            );
            assert_eq!(
                payload["error"]["provider_error"]["error"]["code"],
                expected_code
            );
            assert_eq!(
                payload["error"]["provider_error"]["error"]["type"],
                expected_provider_type
            );
        }
    }

    #[tokio::test]
    async fn relay_failure_after_billing_start_includes_billing_headers() {
        let state = RelayRouteState {
            provider_registry: Arc::new(provider_core::ProviderRegistry::new()),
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

        assert_eq!(response.status(), StatusCode::NOT_IMPLEMENTED);
        assert_eq!(
            response.headers().get("x-billing-source").unwrap(),
            "wallet"
        );
        assert_eq!(
            response.headers().get("x-billing-preference").unwrap(),
            "subscription_first"
        );
        assert!(response.headers().get("x-billing-request-key").is_some());
        let snapshot = billing_snapshot_json(response.headers());
        assert_eq!(snapshot["state"], "refunded");
        assert_eq!(response.headers().get("x-billing-reserved").unwrap(), "1");
        assert_eq!(
            response.headers().get("x-billing-state").unwrap(),
            "refunded"
        );
        assert_eq!(
            response.headers().get("x-billing-terminal").unwrap(),
            "true"
        );
        assert_eq!(response.headers().get("x-channel-attempt").unwrap(), "1");
        assert_eq!(response.headers().get("x-channel-id").unwrap(), "1");
        assert_eq!(
            response.headers().get("x-channel-name").unwrap(),
            "gpt-4.1-primary"
        );
        assert_eq!(
            response.headers().get("x-channel-base-url").unwrap(),
            "https://primary.invalid"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["type"], "server_error");
        assert_eq!(payload["error"]["code"], "skeleton");
        assert_eq!(payload["error"]["retry_class"], "never");
        assert_eq!(payload["error"]["attempt_count"], 1);
        assert_eq!(payload["error"]["candidate_count"], 2);
        assert_eq!(payload["error"]["using_group"], "default");
        assert_eq!(payload["error"]["provider_kind"], "openai_compatible");
        assert_eq!(payload["error"]["base_url"], "https://primary.invalid");
        assert_eq!(payload["error"]["channel_id"], 1);
        assert_eq!(payload["error"]["channel_name"], "gpt-4.1-primary");
    }

    #[tokio::test]
    async fn subscription_relay_failure_after_billing_start_includes_billing_headers() {
        let state = RelayRouteState {
            provider_registry: Arc::new(provider_core::ProviderRegistry::new()),
            subscription_funding_repo: Some(Arc::new(MockSubscriptionFunding)),
            ..test_state()
        };
        let mut headers = HeaderMap::new();
        headers.insert(
            axum::http::header::AUTHORIZATION,
            HeaderValue::from_static("Bearer sk-test"),
        );
        headers.insert(
            "x-billing-preference",
            HeaderValue::from_static("subscription_only"),
        );

        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::OpenAiCompatible,
            OperationKind::ChatCompletions,
            "gpt-4.1",
            StreamMode::None,
            "/v1/chat/completions",
            &headers,
            &Uri::from_static("/v1/chat/completions"),
            &serde_json::json!({"model":"gpt-4.1"}),
        )
        .await;

        assert_eq!(response.status(), StatusCode::NOT_IMPLEMENTED);
        assert_eq!(
            response.headers().get("x-billing-source").unwrap(),
            "subscription"
        );
        assert_eq!(
            response.headers().get("x-billing-preference").unwrap(),
            "subscription_only"
        );
        assert_eq!(
            response
                .headers()
                .get("x-billing-preference-source")
                .unwrap(),
            "header"
        );
        assert!(response.headers().get("x-billing-request-key").is_some());
        let snapshot = billing_snapshot_json(response.headers());
        assert_eq!(snapshot["state"], "refunded");
        assert_eq!(response.headers().get("x-billing-reserved").unwrap(), "1");
        assert_eq!(
            response.headers().get("x-billing-state").unwrap(),
            "refunded"
        );
        assert_eq!(
            response.headers().get("x-billing-terminal").unwrap(),
            "true"
        );
        assert_eq!(response.headers().get("x-channel-attempt").unwrap(), "1");
        assert_eq!(response.headers().get("x-channel-id").unwrap(), "1");
        assert_eq!(
            response.headers().get("x-channel-name").unwrap(),
            "gpt-4.1-primary"
        );
        assert_eq!(
            response.headers().get("x-channel-base-url").unwrap(),
            "https://primary.invalid"
        );
        let billing = billing_events(&state.billing_store.snapshot_billing_events().await);
        assert!(
            billing
                .iter()
                .any(|entry| entry.source == "subscription" && entry.action == "refund")
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["type"], "server_error");
        assert_eq!(payload["error"]["code"], "skeleton");
        assert_eq!(payload["error"]["retry_class"], "never");
        assert_eq!(payload["error"]["attempt_count"], 1);
        assert_eq!(payload["error"]["candidate_count"], 2);
        assert_eq!(payload["error"]["using_group"], "default");
        assert_eq!(payload["error"]["provider_kind"], "openai_compatible");
        assert_eq!(payload["error"]["base_url"], "https://primary.invalid");
        assert_eq!(payload["error"]["channel_id"], 1);
        assert_eq!(payload["error"]["channel_name"], "gpt-4.1-primary");
    }

    #[tokio::test]
    async fn anthropic_failure_after_billing_start_includes_wallet_headers() {
        let state = test_state();

        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::Anthropic,
            OperationKind::Messages,
            "claude-3-status-400",
            StreamMode::None,
            "/v1/messages",
            &HeaderMap::from_iter([(
                axum::http::header::AUTHORIZATION,
                HeaderValue::from_static("Bearer sk-test"),
            )]),
            &Uri::from_static("/v1/messages"),
            &serde_json::json!({
                "model":"claude-3-status-400",
                "messages":[{"role":"user","content":"hi"}]
            }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        assert_eq!(
            response.headers().get("x-billing-source").unwrap(),
            "wallet"
        );
        assert_eq!(
            response.headers().get("x-billing-state").unwrap(),
            "refunded"
        );
        assert_eq!(
            response.headers().get("x-billing-terminal").unwrap(),
            "true"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1/messages");
        assert_eq!(payload["error"]["provider_kind"], "anthropic");
        assert_eq!(payload["error"]["provider_request_id"], "anth_req_400");
        assert_eq!(payload["error"]["retry_class"], "same_channel");
        assert_eq!(payload["error"]["attempt_count"], 1);
        assert_eq!(
            payload["error"]["provider_error"]["error"]["type"],
            "invalid_request_error"
        );
    }

    #[tokio::test]
    async fn gemini_failure_after_billing_start_includes_subscription_headers() {
        let state = RelayRouteState {
            subscription_funding_repo: Some(Arc::new(MockSubscriptionFunding)),
            ..test_state()
        };
        let mut headers = HeaderMap::new();
        headers.insert(
            axum::http::header::AUTHORIZATION,
            HeaderValue::from_static("Bearer sk-test"),
        );
        headers.insert(
            "x-billing-preference",
            HeaderValue::from_static("subscription_only"),
        );

        let response = execute_json_operation_for_provider(
            &state,
            ProviderKind::Gemini,
            OperationKind::ChatCompletions,
            "gemini-2.5-pro-status-403",
            StreamMode::None,
            "/v1beta/models/*path",
            &headers,
            &Uri::from_static("/v1beta/models/gemini-2.5-pro-status-403:generateContent"),
            &serde_json::json!({
                "contents":[{"parts":[{"text":"hi"}]}]
            }),
        )
        .await;

        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        assert_eq!(
            response.headers().get("x-billing-source").unwrap(),
            "subscription"
        );
        assert_eq!(
            response.headers().get("x-billing-preference").unwrap(),
            "subscription_only"
        );
        assert_eq!(
            response.headers().get("x-billing-state").unwrap(),
            "refunded"
        );
        assert_eq!(
            response.headers().get("x-billing-terminal").unwrap(),
            "true"
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["error"]["route"], "/v1beta/models/*path");
        assert_eq!(payload["error"]["provider_kind"], "gemini");
        assert_eq!(payload["error"]["provider_request_id"], "gem_req_403");
        assert_eq!(payload["error"]["retry_class"], "never");
        assert_eq!(payload["error"]["attempt_count"], 1);
        assert_eq!(
            payload["error"]["provider_error"]["error"]["status"],
            "PERMISSION_DENIED"
        );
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
        let payload: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["object"], "chat.completion");
        assert_eq!(payload["choices"][0]["message"]["role"], "assistant");
        assert_eq!(
            payload["choices"][0]["message"]["content"][0]["text"],
            "stub chat completion for preserve me"
        );
    }
}
