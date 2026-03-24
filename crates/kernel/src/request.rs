use crate::enums::{AuthMode, RouteTag};
use crate::ids::{ActorId, ChannelId, RequestId, TokenId};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RequestMeta {
    pub request_id: RequestId,
    pub route_tag: RouteTag,
    pub method: String,
    pub path: String,
    pub client_ip: Option<String>,
    pub language: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ActorContext {
    pub actor_id: Option<ActorId>,
    pub username: Option<String>,
    pub role: Option<String>,
    pub user_group: Option<String>,
    pub auth_mode: Option<AuthMode>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TokenContext {
    pub token_id: Option<TokenId>,
    pub token_name: Option<String>,
    pub token_group: Option<String>,
    pub specific_channel_id: Option<ChannelId>,
    pub model_limit_enabled: bool,
    pub model_limit: Vec<String>,
    pub cross_group_retry: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RelayRequestContext {
    pub requested_model: Option<String>,
    pub resolved_model: Option<String>,
    pub relay_mode: Option<String>,
    pub platform: Option<String>,
    pub using_group: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SelectedChannelContext {
    pub channel_id: Option<ChannelId>,
    pub channel_name: Option<String>,
    pub base_url: Option<String>,
    pub key_index: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BillingContext {
    pub preference: Option<String>,
    pub preference_source: Option<String>,
    pub funding_source: Option<String>,
    pub request_key: Option<String>,
    pub reserved_amount: Option<i64>,
    pub settled_amount: Option<i64>,
    pub state: Option<String>,
    pub terminal: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CleanupContext {
    pub temporary_paths: Vec<PathBuf>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RequestContext {
    pub meta: RequestMeta,
    pub actor: ActorContext,
    pub token: TokenContext,
    pub relay: RelayRequestContext,
    pub channel: SelectedChannelContext,
    pub billing: BillingContext,
    pub cleanup: CleanupContext,
}

impl RequestContext {
    pub fn with_meta(meta: RequestMeta) -> Self {
        Self {
            meta,
            actor: ActorContext::default(),
            token: TokenContext::default(),
            relay: RelayRequestContext::default(),
            channel: SelectedChannelContext::default(),
            billing: BillingContext::default(),
            cleanup: CleanupContext::default(),
        }
    }
}
