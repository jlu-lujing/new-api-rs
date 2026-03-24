mod routes;
use async_trait::async_trait;
use axum::Router;
use domain_billing::{
    BillingLogRepository, SubscriptionFundingRepository, TokenQuotaRepository, UserQuotaRepository,
};
use domain_channel::{ChannelRepository, ChannelSelectionService, ChannelSnapshot};
use domain_relay::RelayService;
use domain_user::{TokenIdentity, TokenPolicy, TokenRepository};
use infra_cache::StringCache;
use infra_db::{DbPools, QueryKey};
use infra_observability::{ObservabilityComponents, RequestIdGenerator};
use kernel::{ActorId, AppResult, BillingContext, ChannelId, TokenId};
use provider_core::ProviderRegistry;
use serde::de::DeserializeOwned;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

#[async_trait]
pub trait UserBillingPreferencePort: Send + Sync {
    async fn billing_preference_for_user(
        &self,
        actor_id: ActorId,
    ) -> AppResult<Option<domain_billing::BillingPreference>>;
}

#[derive(Clone, Default)]
pub struct RelayAuthStore {
    pub token_identities: Arc<HashMap<String, TokenIdentity>>,
    pub token_policies: Arc<HashMap<String, TokenPolicy>>,
}

#[derive(Debug, Clone, Default)]
pub struct TokenSnapshot {
    pub identities: HashMap<String, TokenIdentity>,
    pub policies: HashMap<String, TokenPolicy>,
}

#[derive(Clone, Default)]
pub struct StubChannelRepository;

pub const ADMIN_CHANNELS_LIST_QUERY: QueryKey = QueryKey::new("admin.channels.list");
pub const ADMIN_TOKENS_LIST_QUERY: QueryKey = QueryKey::new("admin.tokens.list");

impl StubChannelRepository {
    pub fn channels_for_model(model: &str) -> Vec<ChannelSnapshot> {
        vec![
            ChannelSnapshot {
                channel_id: 1,
                name: format!("{model}-primary"),
                groups: vec!["default".into()],
                models: vec![model.to_string()],
                priority: 10,
                weight: 100,
                base_url: Some("https://primary.invalid".into()),
                credentials: vec![],
                credential: None,
            },
            ChannelSnapshot {
                channel_id: 2,
                name: format!("{model}-default-fallback"),
                groups: vec!["default".into()],
                models: vec![model.to_string()],
                priority: 8,
                weight: 80,
                base_url: Some("https://default.invalid".into()),
                credentials: vec![],
                credential: None,
            },
            ChannelSnapshot {
                channel_id: 3,
                name: format!("{model}-fallback"),
                groups: vec!["fallback".into()],
                models: vec![model.to_string()],
                priority: 5,
                weight: 50,
                base_url: Some("https://fallback.invalid".into()),
                credentials: vec![],
                credential: None,
            },
        ]
    }
}

#[async_trait]
impl ChannelRepository for StubChannelRepository {
    async fn find_by_id(&self, channel_id: ChannelId) -> AppResult<Option<ChannelSnapshot>> {
        Ok(Self::channels_for_model("gpt-4.1")
            .into_iter()
            .find(|snapshot| snapshot.channel_id == channel_id))
    }

    async fn list_enabled(&self) -> AppResult<Vec<ChannelSnapshot>> {
        Ok(Self::channels_for_model("gpt-4.1"))
    }

    async fn list_by_model(&self, model: &str) -> AppResult<Vec<ChannelSnapshot>> {
        Ok(Self::channels_for_model(model))
    }
}

#[async_trait]
pub trait ChannelSnapshotLoader: Send + Sync {
    async fn load_snapshots(&self) -> AppResult<Vec<ChannelSnapshot>>;
}

#[async_trait]
impl ChannelSnapshotLoader for StubChannelRepository {
    async fn load_snapshots(&self) -> AppResult<Vec<ChannelSnapshot>> {
        Ok(Self::channels_for_model("gpt-4.1"))
    }
}

#[derive(Clone)]
pub struct DbChannelSnapshotLoader {
    pools: DbPools,
}

impl DbChannelSnapshotLoader {
    pub fn new(pools: DbPools) -> Self {
        Self { pools }
    }

    pub fn load_snapshots_sync(&self) -> AppResult<Vec<ChannelSnapshot>> {
        let rows = match self.load_channel_rows() {
            Ok(rows) => rows,
            Err(_) => return Ok(StubChannelRepository::channels_for_model("gpt-4.1")),
        };
        let snapshots = rows
            .into_iter()
            .filter(|row| row.status == "enabled")
            .map(Self::to_snapshot)
            .collect::<Vec<_>>();

        if snapshots.is_empty() {
            Ok(StubChannelRepository::channels_for_model("gpt-4.1"))
        } else {
            Ok(snapshots)
        }
    }

    fn load_channel_rows(&self) -> Result<Vec<RelayAdminChannelRow>, String> {
        self.pools
            .query_rows_as::<RelayAdminChannelRow>(ADMIN_CHANNELS_LIST_QUERY.as_str())
    }

    fn to_snapshot(row: RelayAdminChannelRow) -> ChannelSnapshot {
        let credentials = if row.credentials.is_empty() {
            row.credential.clone().into_iter().collect()
        } else {
            row.credentials
        };
        ChannelSnapshot {
            channel_id: row.id,
            name: row.name,
            groups: vec![row.group],
            models: row.models,
            priority: row.priority,
            weight: row.weight,
            base_url: row.base_url,
            credentials: credentials.clone(),
            credential: credentials.first().cloned().or(row.credential),
        }
    }
}

#[derive(Debug, Clone, serde::Deserialize)]
struct RelayAdminChannelRow {
    id: i64,
    name: String,
    group: String,
    status: String,
    models: Vec<String>,
    priority: i64,
    weight: u32,
    base_url: Option<String>,
    credential: Option<String>,
    #[serde(default)]
    credentials: Vec<String>,
}

#[async_trait]
impl ChannelSnapshotLoader for DbChannelSnapshotLoader {
    async fn load_snapshots(&self) -> AppResult<Vec<ChannelSnapshot>> {
        self.load_snapshots_sync()
    }
}

#[derive(Clone, Default)]
pub struct RefreshableChannelSnapshotRepository {
    snapshots: Arc<RwLock<Vec<ChannelSnapshot>>>,
}

impl RefreshableChannelSnapshotRepository {
    pub fn new(initial: Vec<ChannelSnapshot>) -> Self {
        Self {
            snapshots: Arc::new(RwLock::new(initial)),
        }
    }

    pub async fn replace_snapshots(&self, snapshots: Vec<ChannelSnapshot>) {
        *self.snapshots.write().await = snapshots;
    }

    pub async fn snapshot(&self) -> Vec<ChannelSnapshot> {
        self.snapshots.read().await.clone()
    }
}

#[derive(Clone)]
pub struct ChannelSnapshotRefreshService {
    repo: RefreshableChannelSnapshotRepository,
    loader: Arc<dyn ChannelSnapshotLoader>,
}

impl ChannelSnapshotRefreshService {
    pub fn new(
        repo: RefreshableChannelSnapshotRepository,
        loader: Arc<dyn ChannelSnapshotLoader>,
    ) -> Self {
        Self { repo, loader }
    }

    pub async fn refresh(&self) -> AppResult<Vec<ChannelSnapshot>> {
        let snapshots = self.loader.load_snapshots().await?;
        self.repo.replace_snapshots(snapshots.clone()).await;
        Ok(snapshots)
    }

    pub fn repository(&self) -> RefreshableChannelSnapshotRepository {
        self.repo.clone()
    }
}

#[async_trait]
impl ChannelRepository for RefreshableChannelSnapshotRepository {
    async fn find_by_id(&self, channel_id: ChannelId) -> AppResult<Option<ChannelSnapshot>> {
        Ok(self
            .snapshots
            .read()
            .await
            .iter()
            .find(|snapshot| snapshot.channel_id == channel_id)
            .cloned())
    }

    async fn list_enabled(&self) -> AppResult<Vec<ChannelSnapshot>> {
        Ok(self.snapshots.read().await.clone())
    }

    async fn list_by_model(&self, model: &str) -> AppResult<Vec<ChannelSnapshot>> {
        let matched: Vec<ChannelSnapshot> = self
            .snapshots
            .read()
            .await
            .iter()
            .filter(|snapshot| snapshot.supports_model(model))
            .cloned()
            .collect();
        if matched.is_empty() {
            Ok(StubChannelRepository::channels_for_model(model))
        } else {
            Ok(matched)
        }
    }
}

#[derive(Clone)]
pub struct CacheBackedChannelRepository {
    inner: Arc<dyn ChannelRepository>,
    snapshot_cache: StringCache,
}

impl CacheBackedChannelRepository {
    pub fn new(inner: Arc<dyn ChannelRepository>, snapshot_cache: StringCache) -> Self {
        Self {
            inner,
            snapshot_cache,
        }
    }

    fn all_channels_key() -> &'static str {
        "relay:channels:enabled"
    }

    fn model_channels_key(model: &str) -> String {
        format!("relay:channels:model:{model}")
    }

    fn channel_key(channel_id: ChannelId) -> String {
        format!("relay:channel:id:{channel_id}")
    }
}

#[async_trait]
impl ChannelRepository for CacheBackedChannelRepository {
    async fn find_by_id(&self, channel_id: ChannelId) -> AppResult<Option<ChannelSnapshot>> {
        let cache_key = Self::channel_key(channel_id);
        if let Some(cached) = self.snapshot_cache.get(&cache_key).await {
            return deserialize_cached(&cached).map(Some);
        }
        let channel = self.inner.find_by_id(channel_id).await?;
        if let Some(channel) = &channel {
            self.snapshot_cache
                .insert(cache_key, serialize_cached(channel)?)
                .await;
        }
        Ok(channel)
    }

    async fn list_enabled(&self) -> AppResult<Vec<ChannelSnapshot>> {
        if let Some(cached) = self.snapshot_cache.get(Self::all_channels_key()).await {
            return deserialize_cached(&cached);
        }
        let channels = self.inner.list_enabled().await?;
        self.snapshot_cache
            .insert(Self::all_channels_key(), serialize_cached(&channels)?)
            .await;
        Ok(channels)
    }

    async fn list_by_model(&self, model: &str) -> AppResult<Vec<ChannelSnapshot>> {
        let cache_key = Self::model_channels_key(model);
        if let Some(cached) = self.snapshot_cache.get(&cache_key).await {
            return deserialize_cached(&cached);
        }
        let channels = self.inner.list_by_model(model).await?;
        self.snapshot_cache
            .insert(cache_key, serialize_cached(&channels)?)
            .await;
        Ok(channels)
    }
}

impl RelayAuthStore {
    pub fn with_defaults() -> Self {
        let snapshot = Self::default_snapshot();
        Self {
            token_identities: Arc::new(snapshot.identities),
            token_policies: Arc::new(snapshot.policies),
        }
    }

    pub fn default_snapshot() -> TokenSnapshot {
        let mut identities = HashMap::new();
        let mut policies = HashMap::new();

        for token in ["sk-test", "anthropic-key", "gemini-key"] {
            identities.insert(
                token.to_string(),
                TokenIdentity {
                    token_id: 1,
                    token_name: Some(token.to_string()),
                    token_group: Some("default".into()),
                    specific_channel_id: None,
                },
            );
            policies.insert(token.to_string(), TokenPolicy::default());
        }

        TokenSnapshot {
            identities,
            policies,
        }
    }
}

#[async_trait]
pub trait TokenSnapshotLoader: Send + Sync {
    async fn load_snapshot(&self) -> AppResult<TokenSnapshot>;
}

#[async_trait]
impl TokenSnapshotLoader for RelayAuthStore {
    async fn load_snapshot(&self) -> AppResult<TokenSnapshot> {
        Ok(TokenSnapshot {
            identities: self.token_identities.as_ref().clone(),
            policies: self.token_policies.as_ref().clone(),
        })
    }
}

#[derive(Clone)]
pub struct DbTokenSnapshotLoader {
    pools: DbPools,
}

impl DbTokenSnapshotLoader {
    pub fn new(pools: DbPools) -> Self {
        Self { pools }
    }

    pub fn load_snapshot_sync(&self) -> AppResult<TokenSnapshot> {
        let rows = match self
            .pools
            .query_rows_as::<RelayAdminTokenRow>(ADMIN_TOKENS_LIST_QUERY.as_str())
        {
            Ok(rows) => rows,
            Err(_) => return Ok(RelayAuthStore::default_snapshot()),
        };

        let enabled_rows = rows
            .into_iter()
            .filter(|row| row.status == "enabled")
            .collect::<Vec<_>>();

        if enabled_rows.is_empty() {
            return Ok(RelayAuthStore::default_snapshot());
        }

        let mut identities = HashMap::new();
        let mut policies = HashMap::new();

        for row in enabled_rows {
            identities.insert(
                row.key.clone(),
                TokenIdentity {
                    token_id: row.id,
                    token_name: Some(row.name.clone()),
                    token_group: Some(row.group.clone()),
                    specific_channel_id: None,
                },
            );
            policies.insert(
                row.key,
                TokenPolicy {
                    cross_group_retry: row.group == "fallback",
                    model_limits: Vec::new(),
                    allowed_ips: Vec::new(),
                },
            );
        }

        Ok(TokenSnapshot {
            identities,
            policies,
        })
    }
}

#[derive(Debug, Clone, serde::Deserialize)]
struct RelayAdminTokenRow {
    id: i64,
    name: String,
    key: String,
    group: String,
    status: String,
}

#[async_trait]
impl TokenSnapshotLoader for DbTokenSnapshotLoader {
    async fn load_snapshot(&self) -> AppResult<TokenSnapshot> {
        self.load_snapshot_sync()
    }
}

#[derive(Clone, Default)]
pub struct RefreshableTokenRepository {
    snapshot: Arc<RwLock<TokenSnapshot>>,
}

impl RefreshableTokenRepository {
    pub fn new(initial: TokenSnapshot) -> Self {
        Self {
            snapshot: Arc::new(RwLock::new(initial)),
        }
    }

    pub async fn replace_snapshot(&self, snapshot: TokenSnapshot) {
        *self.snapshot.write().await = snapshot;
    }

    pub async fn snapshot(&self) -> TokenSnapshot {
        self.snapshot.read().await.clone()
    }
}

#[async_trait]
impl TokenRepository for RefreshableTokenRepository {
    async fn find_token_policy(&self, token_id: TokenId) -> AppResult<Option<TokenPolicy>> {
        let guard = self.snapshot.read().await;
        Ok(guard
            .identities
            .values()
            .find(|identity| identity.token_id == token_id)
            .and_then(|identity| identity.token_name.as_ref())
            .and_then(|name| guard.policies.get(name))
            .cloned())
    }

    async fn find_token_identity_by_value(
        &self,
        token_value: &str,
    ) -> AppResult<Option<TokenIdentity>> {
        Ok(self
            .snapshot
            .read()
            .await
            .identities
            .get(token_value)
            .cloned())
    }

    async fn find_token_policy_by_value(
        &self,
        token_value: &str,
    ) -> AppResult<Option<TokenPolicy>> {
        Ok(self
            .snapshot
            .read()
            .await
            .policies
            .get(token_value)
            .cloned())
    }
}

#[derive(Clone)]
pub struct TokenSnapshotRefreshService {
    repo: RefreshableTokenRepository,
    loader: Arc<dyn TokenSnapshotLoader>,
}

impl TokenSnapshotRefreshService {
    pub fn new(repo: RefreshableTokenRepository, loader: Arc<dyn TokenSnapshotLoader>) -> Self {
        Self { repo, loader }
    }

    pub async fn refresh(&self) -> AppResult<TokenSnapshot> {
        let snapshot = self.loader.load_snapshot().await?;
        self.repo.replace_snapshot(snapshot.clone()).await;
        Ok(snapshot)
    }

    pub fn repository(&self) -> RefreshableTokenRepository {
        self.repo.clone()
    }
}

#[async_trait]
impl TokenRepository for RelayAuthStore {
    async fn find_token_policy(&self, token_id: TokenId) -> AppResult<Option<TokenPolicy>> {
        Ok(self
            .token_identities
            .values()
            .find(|identity| identity.token_id == token_id)
            .and_then(|identity| identity.token_name.as_ref())
            .and_then(|name| self.token_policies.get(name))
            .cloned())
    }

    async fn find_token_identity_by_value(
        &self,
        token_value: &str,
    ) -> AppResult<Option<TokenIdentity>> {
        Ok(self.token_identities.get(token_value).cloned())
    }

    async fn find_token_policy_by_value(
        &self,
        token_value: &str,
    ) -> AppResult<Option<TokenPolicy>> {
        Ok(self.token_policies.get(token_value).cloned())
    }
}

#[derive(Clone)]
pub struct CacheBackedTokenRepository {
    inner: Arc<dyn TokenRepository>,
    identity_cache: StringCache,
    policy_cache: StringCache,
}

impl CacheBackedTokenRepository {
    pub fn new(
        inner: Arc<dyn TokenRepository>,
        identity_cache: StringCache,
        policy_cache: StringCache,
    ) -> Self {
        Self {
            inner,
            identity_cache,
            policy_cache,
        }
    }

    fn identity_key(token_value: &str) -> String {
        format!("relay:token-identity:{token_value}")
    }

    fn policy_value_key(token_value: &str) -> String {
        format!("relay:token-policy:value:{token_value}")
    }

    fn policy_id_key(token_id: TokenId) -> String {
        format!("relay:token-policy:id:{token_id}")
    }
}

fn serialize_cached<T: serde::Serialize>(value: &T) -> AppResult<String> {
    serde_json::to_string(value)
        .map_err(|err| kernel::AppError::Internal(format!("cache encode failed: {err}")))
}

fn deserialize_cached<T: DeserializeOwned>(value: &str) -> AppResult<T> {
    serde_json::from_str(value)
        .map_err(|err| kernel::AppError::Internal(format!("cache decode failed: {err}")))
}

#[async_trait]
impl TokenRepository for CacheBackedTokenRepository {
    async fn find_token_policy(&self, token_id: TokenId) -> AppResult<Option<TokenPolicy>> {
        let cache_key = Self::policy_id_key(token_id);
        if let Some(cached) = self.policy_cache.get(&cache_key).await {
            return deserialize_cached(&cached).map(Some);
        }
        let policy = self.inner.find_token_policy(token_id).await?;
        if let Some(policy) = &policy {
            self.policy_cache
                .insert(cache_key, serialize_cached(policy)?)
                .await;
        }
        Ok(policy)
    }

    async fn find_token_identity_by_value(
        &self,
        token_value: &str,
    ) -> AppResult<Option<TokenIdentity>> {
        let cache_key = Self::identity_key(token_value);
        if let Some(cached) = self.identity_cache.get(&cache_key).await {
            return deserialize_cached(&cached).map(Some);
        }
        let identity = self.inner.find_token_identity_by_value(token_value).await?;
        if let Some(identity) = &identity {
            self.identity_cache
                .insert(cache_key, serialize_cached(identity)?)
                .await;
        }
        Ok(identity)
    }

    async fn find_token_policy_by_value(
        &self,
        token_value: &str,
    ) -> AppResult<Option<TokenPolicy>> {
        let cache_key = Self::policy_value_key(token_value);
        if let Some(cached) = self.policy_cache.get(&cache_key).await {
            return deserialize_cached(&cached).map(Some);
        }
        let policy = self.inner.find_token_policy_by_value(token_value).await?;
        if let Some(policy) = &policy {
            self.policy_cache
                .insert(cache_key, serialize_cached(policy)?)
                .await;
        }
        Ok(policy)
    }
}

#[derive(Clone, Default)]
pub struct RelayBillingStore {
    pub user_quotas: Arc<RwLock<HashMap<ActorId, i64>>>,
    pub token_quotas: Arc<RwLock<HashMap<TokenId, i64>>>,
    pub billing_events: Arc<RwLock<Vec<String>>>,
    pub request_snapshots: Arc<RwLock<HashMap<String, RelayRequestBillingSnapshot>>>,
}

#[derive(Debug, Clone, Default)]
pub struct RelayRequestBillingSnapshot {
    pub actor_id: Option<ActorId>,
    pub token_id: Option<TokenId>,
    pub actor_quota: Option<i64>,
    pub token_quota: Option<i64>,
    pub channel_id: Option<ChannelId>,
    pub channel_name: Option<String>,
    pub attempt_count: Option<usize>,
    pub status_code: Option<u16>,
    pub last_error: Option<String>,
    pub billing: BillingContext,
}

impl RelayBillingStore {
    pub fn with_defaults() -> Self {
        let mut user_quotas = HashMap::new();
        user_quotas.insert(1, 10_000);

        let mut token_quotas = HashMap::new();
        token_quotas.insert(1, 1_000);

        Self {
            user_quotas: Arc::new(RwLock::new(user_quotas)),
            token_quotas: Arc::new(RwLock::new(token_quotas)),
            billing_events: Arc::new(RwLock::new(Vec::new())),
            request_snapshots: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub async fn snapshot_billing_events(&self) -> Vec<String> {
        self.billing_events.read().await.clone()
    }

    pub async fn current_user_quota_value(&self, actor_id: ActorId) -> i64 {
        *self.user_quotas.read().await.get(&actor_id).unwrap_or(&0)
    }

    pub async fn current_token_quota_value(&self, token_id: TokenId) -> i64 {
        *self.token_quotas.read().await.get(&token_id).unwrap_or(&0)
    }

    pub async fn store_request_snapshot(&self, snapshot: RelayRequestBillingSnapshot) {
        let Some(request_key) = snapshot.billing.request_key.clone() else {
            return;
        };
        self.request_snapshots
            .write()
            .await
            .insert(request_key, snapshot);
    }

    pub async fn request_snapshot(&self, request_key: &str) -> Option<RelayRequestBillingSnapshot> {
        self.request_snapshots
            .read()
            .await
            .get(request_key)
            .cloned()
    }
}

#[async_trait]
pub trait RelayBillingPort: Send + Sync {
    async fn current_quota(&self, actor_id: ActorId) -> AppResult<i64>;
    async fn decrease_quota(&self, actor_id: ActorId, amount: i64) -> AppResult<()>;
    async fn increase_quota(&self, actor_id: ActorId, amount: i64) -> AppResult<()>;
    async fn decrease_token_quota(&self, token_id: TokenId, amount: i64) -> AppResult<()>;
    async fn increase_token_quota(&self, token_id: TokenId, amount: i64) -> AppResult<()>;
    async fn record_consume(
        &self,
        actor_id: ActorId,
        request_id: &str,
        source: &str,
        amount: i64,
    ) -> AppResult<()>;
    async fn record_refund(
        &self,
        actor_id: ActorId,
        request_id: &str,
        source: &str,
        amount: i64,
    ) -> AppResult<()>;
    async fn snapshot_billing_events(&self) -> Vec<String>;
    async fn current_user_quota_value(&self, actor_id: ActorId) -> i64;
    async fn current_token_quota_value(&self, token_id: TokenId) -> i64;
    async fn store_request_snapshot(&self, snapshot: RelayRequestBillingSnapshot);
    async fn request_snapshot(&self, request_key: &str) -> Option<RelayRequestBillingSnapshot>;
}

#[async_trait]
impl RelayBillingPort for RelayBillingStore {
    async fn current_quota(&self, actor_id: ActorId) -> AppResult<i64> {
        Ok(*self.user_quotas.read().await.get(&actor_id).unwrap_or(&0))
    }

    async fn decrease_quota(&self, actor_id: ActorId, amount: i64) -> AppResult<()> {
        let mut guard = self.user_quotas.write().await;
        *guard.entry(actor_id).or_insert(0) -= amount;
        Ok(())
    }

    async fn increase_quota(&self, actor_id: ActorId, amount: i64) -> AppResult<()> {
        let mut guard = self.user_quotas.write().await;
        *guard.entry(actor_id).or_insert(0) += amount;
        Ok(())
    }

    async fn decrease_token_quota(&self, token_id: TokenId, amount: i64) -> AppResult<()> {
        let mut guard = self.token_quotas.write().await;
        *guard.entry(token_id).or_insert(0) -= amount;
        Ok(())
    }

    async fn increase_token_quota(&self, token_id: TokenId, amount: i64) -> AppResult<()> {
        let mut guard = self.token_quotas.write().await;
        *guard.entry(token_id).or_insert(0) += amount;
        Ok(())
    }

    async fn record_consume(
        &self,
        actor_id: ActorId,
        request_id: &str,
        source: &str,
        amount: i64,
    ) -> AppResult<()> {
        self.billing_events
            .write()
            .await
            .push(format!("consume:{actor_id}:{request_id}:{source}:{amount}"));
        Ok(())
    }

    async fn record_refund(
        &self,
        actor_id: ActorId,
        request_id: &str,
        source: &str,
        amount: i64,
    ) -> AppResult<()> {
        self.billing_events
            .write()
            .await
            .push(format!("refund:{actor_id}:{request_id}:{source}:{amount}"));
        Ok(())
    }

    async fn snapshot_billing_events(&self) -> Vec<String> {
        self.snapshot_billing_events().await
    }

    async fn current_user_quota_value(&self, actor_id: ActorId) -> i64 {
        self.current_user_quota_value(actor_id).await
    }

    async fn current_token_quota_value(&self, token_id: TokenId) -> i64 {
        self.current_token_quota_value(token_id).await
    }

    async fn store_request_snapshot(&self, snapshot: RelayRequestBillingSnapshot) {
        self.store_request_snapshot(snapshot).await
    }

    async fn request_snapshot(&self, request_key: &str) -> Option<RelayRequestBillingSnapshot> {
        self.request_snapshot(request_key).await
    }
}

#[derive(Clone)]
pub struct RelayBillingRepoAdapter {
    inner: Arc<dyn RelayBillingPort>,
}

impl RelayBillingRepoAdapter {
    pub fn new(inner: Arc<dyn RelayBillingPort>) -> Self {
        Self { inner }
    }
}

#[async_trait]
impl UserQuotaRepository for RelayBillingRepoAdapter {
    async fn current_quota(&self, actor_id: ActorId) -> AppResult<i64> {
        self.inner.current_quota(actor_id).await
    }

    async fn decrease_quota(&self, actor_id: ActorId, amount: i64) -> AppResult<()> {
        self.inner.decrease_quota(actor_id, amount).await
    }

    async fn increase_quota(&self, actor_id: ActorId, amount: i64) -> AppResult<()> {
        self.inner.increase_quota(actor_id, amount).await
    }
}

#[async_trait]
impl TokenQuotaRepository for RelayBillingRepoAdapter {
    async fn decrease_token_quota(&self, token_id: TokenId, amount: i64) -> AppResult<()> {
        self.inner.decrease_token_quota(token_id, amount).await
    }

    async fn increase_token_quota(&self, token_id: TokenId, amount: i64) -> AppResult<()> {
        self.inner.increase_token_quota(token_id, amount).await
    }
}

#[async_trait]
impl BillingLogRepository for RelayBillingRepoAdapter {
    async fn record_consume(
        &self,
        actor_id: ActorId,
        request_id: &str,
        source: &str,
        amount: i64,
    ) -> AppResult<()> {
        self.inner
            .record_consume(actor_id, request_id, source, amount)
            .await
    }

    async fn record_refund(
        &self,
        actor_id: ActorId,
        request_id: &str,
        source: &str,
        amount: i64,
    ) -> AppResult<()> {
        self.inner
            .record_refund(actor_id, request_id, source, amount)
            .await
    }
}

#[async_trait]
pub trait RelayChannelHealthPort: Send + Sync {
    async fn mark_unhealthy(&self, channel_id: i64, reason: String);
    async fn is_unhealthy(&self, channel_id: i64) -> bool;
    async fn snapshot(&self) -> HashMap<i64, String>;
}

#[derive(Clone, Default)]
pub struct RelayChannelHealthStore {
    pub unhealthy_channels: Arc<RwLock<HashMap<i64, String>>>,
}

#[async_trait]
impl RelayChannelHealthPort for RelayChannelHealthStore {
    async fn mark_unhealthy(&self, channel_id: i64, reason: String) {
        self.unhealthy_channels
            .write()
            .await
            .insert(channel_id, reason);
    }

    async fn is_unhealthy(&self, channel_id: i64) -> bool {
        self.unhealthy_channels
            .read()
            .await
            .contains_key(&channel_id)
    }

    async fn snapshot(&self) -> HashMap<i64, String> {
        self.unhealthy_channels.read().await.clone()
    }
}

#[derive(Clone, Default)]
pub struct CacheBackedRelayChannelHealthStore {
    cache: StringCache,
}

impl CacheBackedRelayChannelHealthStore {
    pub fn new(cache: StringCache) -> Self {
        Self { cache }
    }

    fn cache_key(channel_id: i64) -> String {
        format!("relay:channel-health:{channel_id}")
    }
}

#[async_trait]
impl RelayChannelHealthPort for CacheBackedRelayChannelHealthStore {
    async fn mark_unhealthy(&self, channel_id: i64, reason: String) {
        self.cache.insert(Self::cache_key(channel_id), reason).await;
    }

    async fn is_unhealthy(&self, channel_id: i64) -> bool {
        self.cache.get(&Self::cache_key(channel_id)).await.is_some()
    }

    async fn snapshot(&self) -> HashMap<i64, String> {
        self.cache
            .snapshot()
            .await
            .into_iter()
            .filter_map(|(key, value)| {
                key.strip_prefix("relay:channel-health:")
                    .and_then(|id| id.parse::<i64>().ok())
                    .map(|channel_id| (channel_id, value))
            })
            .collect()
    }
}

#[derive(Clone)]
pub struct RelayRouteState {
    pub auth_store: Arc<dyn TokenRepository>,
    pub channel_repo: Arc<dyn ChannelRepository>,
    pub billing_store: Arc<dyn RelayBillingPort>,
    pub subscription_funding_repo: Option<Arc<dyn SubscriptionFundingRepository>>,
    pub user_billing_preference_repo: Option<Arc<dyn UserBillingPreferencePort>>,
    pub channel_health_store: Arc<dyn RelayChannelHealthPort>,
    pub channel_selection_service: Arc<ChannelSelectionService>,
    pub observability: Arc<ObservabilityComponents>,
    pub request_id_generator: Arc<RequestIdGenerator>,
    pub relay_service: Arc<RelayService>,
    pub provider_registry: Arc<ProviderRegistry>,
}

impl Default for RelayRouteState {
    fn default() -> Self {
        let token_repo = Arc::new(RefreshableTokenRepository::new(
            RelayAuthStore::default_snapshot(),
        ));
        let channel_repo = Arc::new(RefreshableChannelSnapshotRepository::new(
            StubChannelRepository::channels_for_model("gpt-4.1"),
        ));
        Self {
            auth_store: Arc::new(CacheBackedTokenRepository::new(
                token_repo,
                StringCache::default(),
                StringCache::default(),
            )),
            channel_repo: Arc::new(CacheBackedChannelRepository::new(
                channel_repo,
                StringCache::default(),
            )),
            billing_store: Arc::new(RelayBillingStore::with_defaults()),
            subscription_funding_repo: None,
            user_billing_preference_repo: None,
            channel_health_store: Arc::new(CacheBackedRelayChannelHealthStore::new(
                StringCache::default(),
            )),
            channel_selection_service: Arc::new(ChannelSelectionService),
            observability: Arc::new(ObservabilityComponents::named("http-relay")),
            request_id_generator: Arc::new(RequestIdGenerator::new("relay")),
            relay_service: Arc::new(RelayService),
            provider_registry: Arc::new(ProviderRegistry::new()),
        }
    }
}

pub fn router() -> Router {
    routes::default_router()
}

pub fn router_with_state(state: RelayRouteState) -> Router {
    routes::router(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[tokio::test]
    async fn cache_backed_channel_health_store_round_trips() {
        let store = CacheBackedRelayChannelHealthStore::new(StringCache::default());
        assert!(!store.is_unhealthy(7).await);

        store.mark_unhealthy(7, "timeout".into()).await;

        assert!(store.is_unhealthy(7).await);
        let snapshot = store.snapshot().await;
        assert_eq!(snapshot.get(&7).map(String::as_str), Some("timeout"));
    }

    #[derive(Default)]
    struct CountingTokenRepo {
        identity_hits: AtomicUsize,
        policy_hits: AtomicUsize,
    }

    #[derive(Default)]
    struct CountingChannelRepo {
        model_hits: AtomicUsize,
    }

    struct LoaderOnce {
        snapshots: Vec<ChannelSnapshot>,
    }

    struct TokenLoaderOnce {
        snapshot: TokenSnapshot,
    }

    #[async_trait]
    impl TokenRepository for CountingTokenRepo {
        async fn find_token_policy(&self, _token_id: TokenId) -> AppResult<Option<TokenPolicy>> {
            self.policy_hits.fetch_add(1, Ordering::SeqCst);
            Ok(Some(TokenPolicy::default()))
        }

        async fn find_token_identity_by_value(
            &self,
            token_value: &str,
        ) -> AppResult<Option<TokenIdentity>> {
            self.identity_hits.fetch_add(1, Ordering::SeqCst);
            Ok(Some(TokenIdentity {
                token_id: 1,
                token_name: Some(token_value.to_string()),
                token_group: Some("default".into()),
                specific_channel_id: None,
            }))
        }

        async fn find_token_policy_by_value(
            &self,
            _token_value: &str,
        ) -> AppResult<Option<TokenPolicy>> {
            self.policy_hits.fetch_add(1, Ordering::SeqCst);
            Ok(Some(TokenPolicy::default()))
        }
    }

    #[async_trait]
    impl ChannelRepository for CountingChannelRepo {
        async fn find_by_id(&self, channel_id: ChannelId) -> AppResult<Option<ChannelSnapshot>> {
            Ok(Some(ChannelSnapshot {
                channel_id,
                name: format!("channel-{channel_id}"),
                groups: vec!["default".into()],
                models: vec!["gpt-4.1".into()],
                priority: 1,
                weight: 1,
                base_url: None,
                credentials: vec![],
                credential: None,
            }))
        }

        async fn list_enabled(&self) -> AppResult<Vec<ChannelSnapshot>> {
            self.list_by_model("gpt-4.1").await
        }

        async fn list_by_model(&self, model: &str) -> AppResult<Vec<ChannelSnapshot>> {
            self.model_hits.fetch_add(1, Ordering::SeqCst);
            Ok(vec![ChannelSnapshot {
                channel_id: 1,
                name: format!("{model}-primary"),
                groups: vec!["default".into()],
                models: vec![model.into()],
                priority: 10,
                weight: 100,
                base_url: Some("https://primary.invalid".into()),
                credentials: vec!["primary-credential".into()],
                credential: Some("primary-credential".into()),
            }])
        }
    }

    #[async_trait]
    impl ChannelSnapshotLoader for LoaderOnce {
        async fn load_snapshots(&self) -> AppResult<Vec<ChannelSnapshot>> {
            Ok(self.snapshots.clone())
        }
    }

    #[async_trait]
    impl TokenSnapshotLoader for TokenLoaderOnce {
        async fn load_snapshot(&self) -> AppResult<TokenSnapshot> {
            Ok(self.snapshot.clone())
        }
    }

    #[tokio::test]
    async fn cache_backed_token_repository_uses_cache_after_first_lookup() {
        let inner = Arc::new(CountingTokenRepo::default());
        let repo = CacheBackedTokenRepository::new(
            inner.clone(),
            StringCache::default(),
            StringCache::default(),
        );

        let first_identity = repo.find_token_identity_by_value("sk-test").await.unwrap();
        let second_identity = repo.find_token_identity_by_value("sk-test").await.unwrap();
        let first_policy = repo.find_token_policy_by_value("sk-test").await.unwrap();
        let second_policy = repo.find_token_policy_by_value("sk-test").await.unwrap();

        assert_eq!(
            first_identity
                .as_ref()
                .and_then(|identity| identity.token_name.as_deref()),
            Some("sk-test")
        );
        assert_eq!(
            second_identity
                .as_ref()
                .and_then(|identity| identity.token_name.as_deref()),
            Some("sk-test")
        );
        assert!(first_policy.is_some());
        assert_eq!(
            first_policy.as_ref().map(|policy| policy.cross_group_retry),
            Some(false)
        );
        assert_eq!(
            second_policy
                .as_ref()
                .map(|policy| policy.cross_group_retry),
            Some(false)
        );
        assert_eq!(inner.identity_hits.load(Ordering::SeqCst), 1);
        assert_eq!(inner.policy_hits.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn token_snapshot_refresh_service_updates_repository() {
        let repo = RefreshableTokenRepository::new(TokenSnapshot::default());
        let loader = Arc::new(TokenLoaderOnce {
            snapshot: RelayAuthStore::default_snapshot(),
        });
        let service = TokenSnapshotRefreshService::new(repo.clone(), loader);

        let refreshed = service.refresh().await.unwrap();
        let stored = repo.snapshot().await;

        assert!(refreshed.identities.contains_key("sk-test"));
        assert!(stored.identities.contains_key("sk-test"));
        assert!(stored.policies.contains_key("sk-test"));
    }

    #[tokio::test]
    async fn stub_channel_repository_lists_requested_model() {
        let repo = StubChannelRepository;
        let channels = repo.list_by_model("claude-3").await.unwrap();
        assert_eq!(channels.len(), 3);
        assert!(
            channels
                .iter()
                .all(|snapshot| snapshot.models.iter().any(|model| model == "claude-3"))
        );
    }

    #[tokio::test]
    async fn refreshable_channel_snapshot_repository_replaces_snapshots() {
        let repo = RefreshableChannelSnapshotRepository::new(
            StubChannelRepository::channels_for_model("gpt-4.1"),
        );
        assert_eq!(repo.list_by_model("gpt-4.1").await.unwrap().len(), 3);

        repo.replace_snapshots(StubChannelRepository::channels_for_model("claude-3"))
            .await;

        let gpt = repo.list_by_model("gpt-4.1").await.unwrap();
        let claude = repo.list_by_model("claude-3").await.unwrap();
        assert_eq!(gpt.len(), 3);
        assert_eq!(claude.len(), 3);
    }

    #[tokio::test]
    async fn refreshable_channel_snapshot_repository_falls_back_for_unknown_model() {
        let repo = RefreshableChannelSnapshotRepository::new(Vec::new());
        let channels = repo.list_by_model("gpt-realtime").await.unwrap();
        assert_eq!(channels.len(), 3);
        assert!(
            channels
                .iter()
                .all(|snapshot| snapshot.models.iter().any(|model| model == "gpt-realtime"))
        );
    }

    #[tokio::test]
    async fn channel_snapshot_refresh_service_updates_repository() {
        let repo = RefreshableChannelSnapshotRepository::new(Vec::new());
        let loader = Arc::new(LoaderOnce {
            snapshots: StubChannelRepository::channels_for_model("claude-3"),
        });
        let service = ChannelSnapshotRefreshService::new(repo.clone(), loader);

        let refreshed = service.refresh().await.unwrap();
        let stored = repo.snapshot().await;

        assert_eq!(refreshed.len(), 3);
        assert_eq!(stored.len(), 3);
        assert!(
            stored
                .iter()
                .all(|snapshot| snapshot.models.iter().any(|model| model == "claude-3"))
        );
    }

    #[tokio::test]
    async fn cache_backed_channel_repository_uses_cache_after_first_lookup() {
        let inner = Arc::new(CountingChannelRepo::default());
        let repo = CacheBackedChannelRepository::new(inner.clone(), StringCache::default());

        let first = repo.list_by_model("gpt-4.1").await.unwrap();
        let second = repo.list_by_model("gpt-4.1").await.unwrap();

        assert_eq!(first.len(), 1);
        assert_eq!(second.len(), 1);
        assert_eq!(inner.model_hits.load(Ordering::SeqCst), 1);
    }
}
