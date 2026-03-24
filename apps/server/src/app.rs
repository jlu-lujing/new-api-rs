use async_trait::async_trait;
use domain_billing::{BillingPreference, SubscriptionFundingRepository};
use domain_channel::{ChannelSelectionService, ChannelSnapshot};
use domain_relay::RelayService;
use http_admin::{AdminRuntimeSync, AdminState};
use http_relay::{
    CacheBackedChannelRepository, CacheBackedRelayChannelHealthStore, CacheBackedTokenRepository,
    ChannelSnapshotRefreshService, RefreshableChannelSnapshotRepository,
    RefreshableTokenRepository, RelayAuthStore, RelayBillingStore, RelayRouteState, TokenSnapshot,
    TokenSnapshotRefreshService, UserBillingPreferencePort,
};
use infra_cache::StringCache;
use infra_config::{AdminQueryBackend, ConfigStore, RuntimeConfig, StartupConfig};
use infra_db::{DbPools, InMemoryQueryStore};
use infra_observability::{ObservabilityComponents, RequestIdGenerator};
use integration_codex::{CodexCredentialRefreshService, CodexOAuthService, CodexUsageService};
use provider_anthropic::AnthropicProvider;
use provider_core::{ProviderKind, ProviderRegistry, TaskProviderRegistry};
use provider_domestic::DomesticProvider;
use provider_gemini::GeminiProvider;
use provider_openai_compatible::OpenAiCompatibleProvider;
use provider_platform::PlatformProvider;
use provider_task::{TaskPlatformProvider, register_task_provider};
use std::net::SocketAddr;
#[cfg(test)]
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;
#[cfg(test)]
use std::sync::atomic::{AtomicU64, Ordering};

const SERVICE_NAME: &str = "new-api-rust";

#[derive(Clone)]
struct AdminStateSubscriptionFundingAdapter {
    admin_state: AdminState,
}

#[derive(Clone)]
struct AdminStateBillingPreferenceAdapter {
    admin_state: AdminState,
}

#[derive(Clone)]
struct AdminStateTokenSnapshotLoader {
    admin_state: AdminState,
}

#[derive(Clone)]
struct AdminStateChannelSnapshotLoader {
    admin_state: AdminState,
}

#[async_trait]
impl SubscriptionFundingRepository for AdminStateSubscriptionFundingAdapter {
    async fn reserve_subscription(
        &self,
        actor_id: kernel::ActorId,
        request_id: &str,
        amount: i64,
    ) -> kernel::AppResult<Option<i64>> {
        self.admin_state
            .reserve_subscription_for_request(actor_id, request_id, amount)
            .await
            .map_err(kernel::AppError::Internal)
    }

    async fn settle_subscription_delta(
        &self,
        actor_id: kernel::ActorId,
        request_id: &str,
        delta: i64,
    ) -> kernel::AppResult<()> {
        self.admin_state
            .settle_subscription_request_delta(actor_id, request_id, delta)
            .await
            .map_err(kernel::AppError::Internal)
    }

    async fn refund_subscription(
        &self,
        actor_id: kernel::ActorId,
        request_id: &str,
    ) -> kernel::AppResult<()> {
        self.admin_state
            .refund_subscription_request(actor_id, request_id)
            .await
            .map_err(kernel::AppError::Internal)
    }
}

#[async_trait]
impl UserBillingPreferencePort for AdminStateBillingPreferenceAdapter {
    async fn billing_preference_for_user(
        &self,
        actor_id: kernel::ActorId,
    ) -> kernel::AppResult<Option<BillingPreference>> {
        let value = self
            .admin_state
            .billing_preference_for_user(actor_id)
            .await
            .map_err(kernel::AppError::Internal)?;
        let pref = match value.as_str() {
            "subscription_only" => BillingPreference::SubscriptionOnly,
            "wallet_only" => BillingPreference::WalletOnly,
            "wallet_first" => BillingPreference::WalletFirst,
            _ => BillingPreference::SubscriptionFirst,
        };
        Ok(Some(pref))
    }
}

#[async_trait]
impl http_relay::TokenSnapshotLoader for AdminStateTokenSnapshotLoader {
    async fn load_snapshot(&self) -> kernel::AppResult<TokenSnapshot> {
        let (identities, policies) = self
            .admin_state
            .relay_token_snapshot()
            .await
            .map_err(kernel::AppError::Internal)?;
        Ok(TokenSnapshot {
            identities,
            policies,
        })
    }
}

#[async_trait]
impl http_relay::ChannelSnapshotLoader for AdminStateChannelSnapshotLoader {
    async fn load_snapshots(&self) -> kernel::AppResult<Vec<ChannelSnapshot>> {
        self.admin_state
            .relay_channel_snapshots()
            .await
            .map_err(kernel::AppError::Internal)
    }
}

#[derive(Clone)]
pub struct RuntimeSnapshotRefreshService {
    pub token: Arc<TokenSnapshotRefreshService>,
    pub channel: Arc<ChannelSnapshotRefreshService>,
}

#[derive(Clone)]
struct ServerAdminRuntimeSync {
    runtime_snapshot_refresh_service: Arc<RuntimeSnapshotRefreshService>,
}

#[async_trait]
impl AdminRuntimeSync for ServerAdminRuntimeSync {
    async fn refresh_after_channel_write(&self) -> Result<(), String> {
        self.runtime_snapshot_refresh_service
            .refresh_all()
            .await
            .map(|_| ())
            .map_err(|err| err.to_string())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeSnapshotRefreshResult {
    pub token_identity_count: usize,
    pub token_policy_count: usize,
    pub channel_snapshot_count: usize,
}

impl RuntimeSnapshotRefreshService {
    pub fn new(
        token: Arc<TokenSnapshotRefreshService>,
        channel: Arc<ChannelSnapshotRefreshService>,
    ) -> Self {
        Self { token, channel }
    }

    pub async fn refresh_all(&self) -> anyhow::Result<RuntimeSnapshotRefreshResult> {
        let token: TokenSnapshot = self.token.refresh().await?;
        let channel = self.channel.refresh().await?;
        Ok(RuntimeSnapshotRefreshResult {
            token_identity_count: token.identities.len(),
            token_policy_count: token.policies.len(),
            channel_snapshot_count: channel.len(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkerRuntimeSettings {
    pub runtime_snapshot_refresh_interval_seconds: u64,
    pub runtime_config_reload_interval_seconds: u64,
    pub codex_credential_refresh_interval_seconds: u64,
    pub codex_usage_sync_interval_seconds: u64,
}

impl From<&RuntimeConfig> for WorkerRuntimeSettings {
    fn from(value: &RuntimeConfig) -> Self {
        Self {
            runtime_snapshot_refresh_interval_seconds: value
                .runtime_snapshot_refresh_interval_seconds,
            runtime_config_reload_interval_seconds: value.runtime_config_reload_interval_seconds,
            codex_credential_refresh_interval_seconds: value
                .codex_credential_refresh_interval_seconds,
            codex_usage_sync_interval_seconds: value.codex_usage_sync_interval_seconds,
        }
    }
}

#[derive(Clone)]
pub struct Application {
    pub service_name: Arc<str>,
    pub config_store: Arc<ConfigStore>,
    pub worker_runtime: WorkerRuntimeSettings,
    pub observability: Arc<ObservabilityComponents>,
    pub relay_routes: RelayRouteState,
    pub admin_state: AdminState,
    #[allow(dead_code)]
    pub token_snapshot_refresh_service: Arc<TokenSnapshotRefreshService>,
    #[allow(dead_code)]
    pub channel_snapshot_refresh_service: Arc<ChannelSnapshotRefreshService>,
    #[allow(dead_code)]
    pub runtime_snapshot_refresh_service: Arc<RuntimeSnapshotRefreshService>,
    #[allow(dead_code)]
    pub task_provider_registry: Arc<TaskProviderRegistry>,
    #[allow(dead_code)]
    pub codex_oauth_service: Arc<CodexOAuthService>,
    #[allow(dead_code)]
    pub codex_refresh_service: Arc<CodexCredentialRefreshService>,
    #[allow(dead_code)]
    pub codex_usage_service: Arc<CodexUsageService>,
}

impl Application {
    pub fn listen_addr(&self) -> anyhow::Result<SocketAddr> {
        let startup = &self.config_store.startup;
        let addr = format!("{}:{}", startup.host, startup.port);
        addr.parse::<SocketAddr>()
            .map_err(|err| anyhow::anyhow!("invalid bind address {addr:?}: {err}"))
    }

    #[allow(dead_code)]
    pub fn supports_task_provider(&self, kind: ProviderKind) -> bool {
        self.task_provider_registry.get(kind).is_some()
    }

    #[cfg(test)]
    pub fn supports_provider(&self, kind: ProviderKind) -> bool {
        self.relay_routes.provider_registry.contains(kind)
    }

    pub async fn refresh_runtime_snapshots(&self) -> anyhow::Result<RuntimeSnapshotRefreshResult> {
        self.runtime_snapshot_refresh_service.refresh_all().await
    }
}

fn build_provider_registry() -> ProviderRegistry {
    let mut provider_registry = ProviderRegistry::new();
    provider_registry.register(Arc::new(OpenAiCompatibleProvider::default()));
    provider_registry.register(Arc::new(AnthropicProvider::default()));
    provider_registry.register(Arc::new(GeminiProvider::default()));
    provider_registry.register(Arc::new(PlatformProvider::default()));
    provider_registry.register(Arc::new(DomesticProvider::default()));
    provider_registry
}

fn build_task_provider_registry() -> TaskProviderRegistry {
    let mut task_provider_registry = TaskProviderRegistry::new();
    register_task_provider(
        &mut task_provider_registry,
        Arc::new(TaskPlatformProvider::default()),
    );
    task_provider_registry
}

fn build_service_name() -> Arc<str> {
    Arc::from(SERVICE_NAME)
}

fn build_observability() -> Arc<ObservabilityComponents> {
    Arc::new(ObservabilityComponents::named(SERVICE_NAME))
}

fn build_relay_routes(
    admin_state: &AdminState,
    observability: Arc<ObservabilityComponents>,
    subscription_funding_repo: Option<Arc<dyn SubscriptionFundingRepository>>,
    user_billing_preference_repo: Option<Arc<dyn UserBillingPreferencePort>>,
) -> (
    RelayRouteState,
    Arc<TokenSnapshotRefreshService>,
    Arc<ChannelSnapshotRefreshService>,
) {
    let token_loader = Arc::new(AdminStateTokenSnapshotLoader {
        admin_state: admin_state.clone(),
    });
    let token_repo = RefreshableTokenRepository::new(RelayAuthStore::default_snapshot());
    let token_snapshot_refresh_service = Arc::new(TokenSnapshotRefreshService::new(
        token_repo.clone(),
        token_loader,
    ));
    let channel_repo = RefreshableChannelSnapshotRepository::new(Vec::new());
    let channel_snapshot_refresh_service = Arc::new(ChannelSnapshotRefreshService::new(
        channel_repo.clone(),
        Arc::new(AdminStateChannelSnapshotLoader {
            admin_state: admin_state.clone(),
        }),
    ));
    let relay_routes = RelayRouteState {
        auth_store: Arc::new(CacheBackedTokenRepository::new(
            Arc::new(token_repo),
            StringCache::default(),
            StringCache::default(),
        )),
        channel_repo: Arc::new(CacheBackedChannelRepository::new(
            Arc::new(channel_repo),
            StringCache::default(),
        )),
        billing_store: Arc::new(RelayBillingStore::with_defaults()),
        subscription_funding_repo,
        user_billing_preference_repo,
        channel_health_store: Arc::new(CacheBackedRelayChannelHealthStore::new(
            StringCache::default(),
        )),
        channel_selection_service: Arc::new(ChannelSelectionService),
        observability,
        request_id_generator: Arc::new(RequestIdGenerator::new("relay")),
        relay_service: Arc::new(RelayService),
        provider_registry: Arc::new(build_provider_registry()),
    };
    (
        relay_routes,
        token_snapshot_refresh_service,
        channel_snapshot_refresh_service,
    )
}

fn build_runtime_db_pools(startup: &StartupConfig) -> DbPools {
    let pools = DbPools::from_dsns(startup.primary_dsn.clone(), startup.log_dsn.clone());
    match startup.admin_query_backend {
        AdminQueryBackend::Memory => {
            pools.with_query_store(InMemoryQueryStore::new(http_admin_seed_rows()))
        }
        AdminQueryBackend::File => pools.with_file_query_store(
            build_admin_query_store_path(startup),
            http_admin_seed_rows(),
        ),
        AdminQueryBackend::SqlStub => pools.with_sql_stub_query_backend(http_admin_seed_rows()),
    }
}

fn build_admin_state(startup: &StartupConfig) -> (AdminState, DbPools) {
    let pools = build_runtime_db_pools(startup);
    let admin_state = match startup.admin_query_backend {
        AdminQueryBackend::Memory => AdminState::with_db(pools.clone()),
        AdminQueryBackend::File => AdminState::with_file_db(
            DbPools::from_dsns(startup.primary_dsn.clone(), startup.log_dsn.clone()),
            build_admin_query_store_path(startup),
        ),
        AdminQueryBackend::SqlStub => AdminState::with_sql_stub_db(pools.clone()),
    };

    (admin_state, pools)
}

fn http_admin_seed_rows() -> std::collections::HashMap<String, Vec<serde_json::Value>> {
    use serde_json::json;
    std::collections::HashMap::from([
        (
            "admin.tokens.list".to_string(),
            vec![
                json!({"id": 1, "name": "default-token", "key": "sk-default", "group": "default", "status": "enabled"}),
                json!({"id": 2, "name": "fallback-token", "key": "sk-fallback", "group": "fallback", "status": "enabled"}),
            ],
        ),
        (
            "admin.channels.list".to_string(),
            vec![
                json!({"id": 1, "name": "openai-primary", "group": "default", "status": "enabled", "models": ["gpt-4.1", "gpt-4o"], "priority": 10, "weight": 100, "base_url": "https://channel-1.invalid", "credentials": ["openai-primary-key"]}),
                json!({"id": 2, "name": "anthropic-fallback", "group": "fallback", "status": "enabled", "models": ["claude-3-7-sonnet"], "priority": 5, "weight": 50, "base_url": "https://channel-2.invalid", "credentials": ["anthropic-fallback-key"]}),
            ],
        ),
        (
            "admin.models.list".to_string(),
            vec![
                json!({"id": 1, "name": "gpt-4.1", "vendor_id": 1, "status": "Enabled"}),
                json!({"id": 2, "name": "claude-3-7-sonnet", "vendor_id": 2, "status": "Enabled"}),
                json!({"id": 3, "name": "gemini-2.5-pro", "vendor_id": 3, "status": "Enabled"}),
            ],
        ),
        (
            "admin.vendors.list".to_string(),
            vec![
                json!({"id": 1, "name": "openai", "description": "OpenAI"}),
                json!({"id": 2, "name": "anthropic", "description": "Anthropic"}),
                json!({"id": 3, "name": "google", "description": "Google"}),
            ],
        ),
        (
            "admin.users.list".to_string(),
            vec![
                json!({"id": 1, "username": "admin", "role": "admin", "default_group": "default", "groups": ["default", "fallback"]}),
                json!({"id": 1000, "username": "root", "role": "root", "default_group": "default", "groups": ["default", "fallback"]}),
            ],
        ),
        (
            "admin.subscription_plans.list".to_string(),
            vec![
                json!({"id": 1, "name": "basic", "quota_amount": 100, "status": "Active"}),
                json!({"id": 2, "name": "pro", "quota_amount": 1000, "status": "Draft"}),
            ],
        ),
        (
            "admin.user_subscriptions.list".to_string(),
            vec![
                json!({"id": 1, "user_id": 1000, "plan_id": 1, "state": "Active", "cycle": "Monthly"}),
                json!({"id": 2, "user_id": 1, "plan_id": 1, "state": "Active", "cycle": "Monthly"}),
            ],
        ),
        (
            "admin.options.list".to_string(),
            vec![
                json!({"key": "Notice", "value": "Rust rewrite bootstrap notice"}),
                json!({"key": "SystemName", "value": "new-api-rust"}),
                json!({"key": "AboutTitle", "value": "New API Rust"}),
                json!({"key": "AboutDescription", "value": "Compatibility-oriented backend rewrite bootstrap"}),
                json!({"key": "Initialized", "value": "true"}),
            ],
        ),
        (
            "admin.logs.list".to_string(),
            vec![
                json!({"id": 1, "model": "gpt-4.1", "user": "root", "quota": 42, "status": "success"}),
                json!({"id": 2, "model": "claude-3-7-sonnet", "user": "root", "quota": 18, "status": "success"}),
            ],
        ),
    ])
}

#[cfg(not(test))]
fn build_admin_query_store_path(startup: &StartupConfig) -> PathBuf {
    if let Some(path) = &startup.admin_query_store_path {
        return PathBuf::from(path);
    }
    PathBuf::from(format!("{}.admin-query-store.json", startup.sqlite_path))
}

#[cfg(test)]
fn build_admin_query_store_path(startup: &StartupConfig) -> PathBuf {
    if let Some(path) = &startup.admin_query_store_path {
        return PathBuf::from(path);
    }
    if Path::new(&startup.sqlite_path).is_absolute() {
        return PathBuf::from(format!("{}.admin-query-store.json", startup.sqlite_path));
    }

    static TEST_QUERY_STORE_COUNTER: AtomicU64 = AtomicU64::new(1);
    let counter = TEST_QUERY_STORE_COUNTER.fetch_add(1, Ordering::Relaxed);
    let sanitized = startup
        .sqlite_path
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '-' })
        .collect::<String>();
    std::env::temp_dir().join(format!(
        "new-api-rs-admin-query-store-{sanitized}-{counter}.json"
    ))
}

pub fn build_application() -> anyhow::Result<Application> {
    let startup = StartupConfig::load()?;
    let (admin_state, _relay_pools) = build_admin_state(&startup);
    let runtime = RuntimeConfig::load();
    let worker_runtime = WorkerRuntimeSettings::from(&runtime);
    let config_store = ConfigStore::new(startup.clone(), runtime);
    let service_name = build_service_name();
    let observability = build_observability();
    let subscription_funding_repo: Option<Arc<dyn SubscriptionFundingRepository>> =
        Some(Arc::new(AdminStateSubscriptionFundingAdapter {
            admin_state: admin_state.clone(),
        }));
    let user_billing_preference_repo: Option<Arc<dyn UserBillingPreferencePort>> =
        Some(Arc::new(AdminStateBillingPreferenceAdapter {
            admin_state: admin_state.clone(),
        }));
    let (relay_routes, token_snapshot_refresh_service, channel_snapshot_refresh_service) =
        build_relay_routes(
            &admin_state,
            Arc::clone(&observability),
            subscription_funding_repo,
            user_billing_preference_repo,
        );
    let runtime_snapshot_refresh_service = Arc::new(RuntimeSnapshotRefreshService::new(
        token_snapshot_refresh_service.clone(),
        channel_snapshot_refresh_service.clone(),
    ));
    let admin_state = admin_state.with_runtime_sync(Arc::new(ServerAdminRuntimeSync {
        runtime_snapshot_refresh_service: runtime_snapshot_refresh_service.clone(),
    }));

    Ok(Application {
        service_name: Arc::clone(&service_name),
        config_store: Arc::new(config_store),
        worker_runtime,
        observability,
        relay_routes,
        admin_state,
        token_snapshot_refresh_service,
        channel_snapshot_refresh_service,
        runtime_snapshot_refresh_service,
        task_provider_registry: Arc::new(build_task_provider_registry()),
        codex_oauth_service: Arc::new(CodexOAuthService),
        codex_refresh_service: Arc::new(CodexCredentialRefreshService),
        codex_usage_service: Arc::new(CodexUsageService),
    })
}

#[cfg(test)]
mod tests {
    use super::build_admin_query_store_path;
    use super::{WorkerRuntimeSettings, build_admin_state, build_application};
    use infra_config::{AdminQueryBackend, RuntimeConfig, StartupConfig};
    use infra_db::DbPools;
    use provider_core::ProviderKind;
    use tower::ServiceExt;

    #[test]
    fn build_application_exposes_expected_service_name() {
        let application = build_application().unwrap();
        assert_eq!(&*application.service_name, "new-api-rust");
    }

    #[test]
    fn build_application_registers_task_provider() {
        let application = build_application().unwrap();
        assert!(application.supports_task_provider(ProviderKind::Task));
    }

    #[test]
    fn build_application_registers_core_provider_families() {
        let application = build_application().unwrap();
        for kind in [
            ProviderKind::OpenAiCompatible,
            ProviderKind::Anthropic,
            ProviderKind::Gemini,
            ProviderKind::Platform,
            ProviderKind::Domestic,
        ] {
            assert!(application.supports_provider(kind));
        }
    }

    #[tokio::test]
    async fn build_application_exposes_channel_snapshot_refresh_handle() {
        let application = build_application().unwrap();
        let refreshed = application
            .channel_snapshot_refresh_service
            .refresh()
            .await
            .unwrap();
        assert!(refreshed.iter().any(|snapshot| {
            snapshot.name == "openai-primary"
                && snapshot.base_url.as_deref() == Some("https://api.openai.example")
        }));
        assert!(
            refreshed
                .iter()
                .all(|snapshot| snapshot.base_url.as_deref() != Some("https://primary.invalid"))
        );
    }

    #[tokio::test]
    async fn build_application_exposes_token_snapshot_refresh_handle() {
        let application = build_application().unwrap();
        let refreshed = application
            .token_snapshot_refresh_service
            .refresh()
            .await
            .unwrap();
        assert!(refreshed.identities.contains_key("sk-default"));
        assert!(refreshed.identities.contains_key("sk-fallback"));
    }

    #[tokio::test]
    async fn build_application_exposes_runtime_snapshot_refresh_handle() {
        let application = build_application().unwrap();
        let result = application.refresh_runtime_snapshots().await.unwrap();
        assert!(result.token_identity_count >= 2);
        assert!(result.token_policy_count >= 2);
        assert!(result.channel_snapshot_count >= 2);
    }

    #[test]
    fn build_application_exposes_runtime_snapshot_refresh_interval() {
        let application = build_application().unwrap();
        assert_eq!(
            application
                .worker_runtime
                .runtime_snapshot_refresh_interval_seconds,
            300
        );
    }

    #[test]
    fn worker_runtime_settings_project_from_runtime_config() {
        let runtime = RuntimeConfig {
            retry_times: 9,
            channel_affinity_enabled: false,
            model_request_rate_limit_enabled: true,
            runtime_snapshot_refresh_interval_seconds: 45,
            runtime_config_reload_interval_seconds: 60,
            codex_credential_refresh_interval_seconds: 75,
            codex_usage_sync_interval_seconds: 90,
        };
        let settings = WorkerRuntimeSettings::from(&runtime);
        assert_eq!(
            settings,
            WorkerRuntimeSettings {
                runtime_snapshot_refresh_interval_seconds: 45,
                runtime_config_reload_interval_seconds: 60,
                codex_credential_refresh_interval_seconds: 75,
                codex_usage_sync_interval_seconds: 90,
            }
        );
    }

    #[tokio::test]
    async fn build_admin_state_uses_startup_dsns() {
        let (admin_state, _) = build_admin_state(&StartupConfig {
            admin_query_backend: AdminQueryBackend::File,
            admin_query_store_path: Some("/tmp/custom-admin-query-store.json".into()),
            primary_dsn: "sqlite://custom-admin.db".into(),
            log_dsn: Some("sqlite://custom-log.db".into()),
            ..StartupConfig::default()
        });
        let app = http_admin::router_with_state(admin_state);
        let token_request = axum::http::Request::builder()
            .uri("/api/token")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(axum::body::Body::empty())
            .unwrap();
        let token_response = app.clone().oneshot(token_request).await.unwrap();
        assert_eq!(token_response.status(), axum::http::StatusCode::OK);

        let model_request = axum::http::Request::builder()
            .uri("/api/models")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(axum::body::Body::empty())
            .unwrap();
        let model_response = app.clone().oneshot(model_request).await.unwrap();
        assert_eq!(model_response.status(), axum::http::StatusCode::OK);

        let status_request = axum::http::Request::builder()
            .uri("/api/status")
            .body(axum::body::Body::empty())
            .unwrap();
        let status_response = app.oneshot(status_request).await.unwrap();
        let status_body = axum::body::to_bytes(status_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let status_payload: serde_json::Value = serde_json::from_slice(&status_body).unwrap();
        assert_eq!(
            status_payload["data"]["admin_backend_path"],
            "/tmp/custom-admin-query-store.json"
        );
        assert_eq!(status_payload["data"]["admin_backend"], "file");
        assert_eq!(status_payload["data"]["admin_persistent"], true);
    }

    #[test]
    fn build_admin_query_store_path_prefers_explicit_startup_path() {
        let startup = StartupConfig {
            admin_query_store_path: Some("/tmp/explicit-admin-store.json".into()),
            ..StartupConfig::default()
        };
        assert_eq!(
            build_admin_query_store_path(&startup),
            std::path::PathBuf::from("/tmp/explicit-admin-store.json")
        );
    }

    #[tokio::test]
    async fn build_admin_state_supports_memory_backend() {
        let (admin_state, _) = build_admin_state(&StartupConfig {
            admin_query_backend: AdminQueryBackend::Memory,
            ..StartupConfig::default()
        });
        let app = http_admin::router_with_state(admin_state);
        let token_request = axum::http::Request::builder()
            .uri("/api/token")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(axum::body::Body::empty())
            .unwrap();
        let token_response = app.clone().oneshot(token_request).await.unwrap();
        assert_eq!(token_response.status(), axum::http::StatusCode::OK);

        let status_request = axum::http::Request::builder()
            .uri("/api/status")
            .body(axum::body::Body::empty())
            .unwrap();
        let status_response = app.oneshot(status_request).await.unwrap();
        let status_body = axum::body::to_bytes(status_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let status_payload: serde_json::Value = serde_json::from_slice(&status_body).unwrap();
        assert_eq!(status_payload["data"]["admin_backend"], "memory");
        assert!(status_payload["data"]["admin_backend_path"].is_null());
    }

    #[tokio::test]
    async fn build_admin_state_supports_sql_stub_backend() {
        let (admin_state, _) = build_admin_state(&StartupConfig {
            admin_query_backend: AdminQueryBackend::SqlStub,
            ..StartupConfig::default()
        });
        let app = http_admin::router_with_state(admin_state);
        let token_request = axum::http::Request::builder()
            .uri("/api/token")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(axum::body::Body::empty())
            .unwrap();
        let token_response = app.clone().oneshot(token_request).await.unwrap();
        assert_eq!(token_response.status(), axum::http::StatusCode::OK);

        let status_request = axum::http::Request::builder()
            .uri("/api/status")
            .body(axum::body::Body::empty())
            .unwrap();
        let status_response = app.oneshot(status_request).await.unwrap();
        let status_body = axum::body::to_bytes(status_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let status_payload: serde_json::Value = serde_json::from_slice(&status_body).unwrap();
        assert_eq!(status_payload["data"]["admin_backend"], "sql-stub");
        assert_eq!(status_payload["data"]["admin_persistent"], false);
        assert!(status_payload["data"]["admin_backend_path"].is_null());
    }

    #[tokio::test]
    async fn admin_state_can_be_built_with_file_backed_db() {
        let path = std::env::temp_dir().join(format!(
            "new-api-rs-server-admin-state-{}.json",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        let admin_state = http_admin::AdminState::with_file_db(DbPools::default(), &path);
        let app = http_admin::router_with_state(admin_state);

        let token_request = axum::http::Request::builder()
            .uri("/api/token")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(axum::body::Body::empty())
            .unwrap();
        let token_response = app.clone().oneshot(token_request).await.unwrap();
        assert_eq!(token_response.status(), axum::http::StatusCode::OK);

        let _ = std::fs::remove_file(path);
    }

    #[tokio::test]
    async fn file_backed_admin_state_persists_across_rebuilds() {
        let path = std::env::temp_dir().join(format!(
            "new-api-rs-server-admin-persist-{}.json",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);

        let first_state = http_admin::AdminState::with_file_db(DbPools::default(), &path);
        let first_app = http_admin::router_with_state(first_state);

        let create_token_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/token")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(axum::body::Body::from(
                serde_json::json!({
                    "name": "persisted-token",
                    "group": "ops"
                })
                .to_string(),
            ))
            .unwrap();
        let create_token_response = first_app
            .clone()
            .oneshot(create_token_request)
            .await
            .unwrap();
        assert_eq!(
            create_token_response.status(),
            axum::http::StatusCode::CREATED
        );
        let create_token_body = axum::body::to_bytes(create_token_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let create_token_payload: serde_json::Value =
            serde_json::from_slice(&create_token_body).unwrap();
        assert_eq!(create_token_payload["data"]["name"], "persisted-token");

        let create_vendor_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/vendors")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(axum::body::Body::from(
                serde_json::json!({
                    "name": "persisted-vendor",
                    "description": "Persisted Vendor"
                })
                .to_string(),
            ))
            .unwrap();
        let create_vendor_response = first_app.oneshot(create_vendor_request).await.unwrap();
        assert_eq!(
            create_vendor_response.status(),
            axum::http::StatusCode::CREATED
        );
        let create_vendor_body =
            axum::body::to_bytes(create_vendor_response.into_body(), usize::MAX)
                .await
                .unwrap();
        let create_vendor_payload: serde_json::Value =
            serde_json::from_slice(&create_vendor_body).unwrap();
        assert_eq!(create_vendor_payload["data"]["name"], "persisted-vendor");

        let second_state = http_admin::AdminState::with_file_db(DbPools::default(), &path);
        let second_app = http_admin::router_with_state(second_state);
        let status_request = axum::http::Request::builder()
            .uri("/api/status")
            .body(axum::body::Body::empty())
            .unwrap();
        let status_response = second_app.clone().oneshot(status_request).await.unwrap();
        assert_eq!(status_response.status(), axum::http::StatusCode::OK);
        let status_body = axum::body::to_bytes(status_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let status_payload: serde_json::Value = serde_json::from_slice(&status_body).unwrap();
        assert_eq!(status_payload["data"]["admin_backend"], "file");
        assert_eq!(status_payload["data"]["admin_persistent"], true);

        let token_detail_request = axum::http::Request::builder()
            .uri("/api/token/3")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(axum::body::Body::empty())
            .unwrap();
        let token_detail_response = second_app
            .clone()
            .oneshot(token_detail_request)
            .await
            .unwrap();
        assert_eq!(token_detail_response.status(), axum::http::StatusCode::OK);
        let token_body = axum::body::to_bytes(token_detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let token_payload: serde_json::Value = serde_json::from_slice(&token_body).unwrap();
        assert_eq!(token_payload["data"]["name"], "persisted-token");

        let vendor_detail_request = axum::http::Request::builder()
            .uri("/api/vendors/4")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(axum::body::Body::empty())
            .unwrap();
        let vendor_detail_response = second_app.oneshot(vendor_detail_request).await.unwrap();
        assert_eq!(vendor_detail_response.status(), axum::http::StatusCode::OK);
        let vendor_body = axum::body::to_bytes(vendor_detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let vendor_payload: serde_json::Value = serde_json::from_slice(&vendor_body).unwrap();
        assert_eq!(vendor_payload["data"]["name"], "persisted-vendor");

        let _ = std::fs::remove_file(path);
    }

    #[tokio::test]
    async fn file_backed_admin_state_persists_all_admin_resources_across_rebuilds() {
        let path = std::env::temp_dir().join(format!(
            "new-api-rs-server-admin-full-persist-{}.json",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);

        let first_state = http_admin::AdminState::with_file_db(DbPools::default(), &path);
        let first_app = http_admin::router_with_state(first_state);

        let create_channel_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/channel")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(axum::body::Body::from(
                serde_json::json!({
                    "name": "persisted-channel",
                    "group": "ops",
                    "models": ["gpt-4.1"]
                })
                .to_string(),
            ))
            .unwrap();
        let create_channel_response = first_app
            .clone()
            .oneshot(create_channel_request)
            .await
            .unwrap();
        assert_eq!(
            create_channel_response.status(),
            axum::http::StatusCode::CREATED
        );
        let create_channel_body =
            axum::body::to_bytes(create_channel_response.into_body(), usize::MAX)
                .await
                .unwrap();
        let create_channel_payload: serde_json::Value =
            serde_json::from_slice(&create_channel_body).unwrap();
        assert_eq!(create_channel_payload["data"]["name"], "persisted-channel");

        let create_model_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/models")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(axum::body::Body::from(
                serde_json::json!({
                    "name": "persisted-model",
                    "vendor_id": 1,
                    "enabled": true
                })
                .to_string(),
            ))
            .unwrap();
        let create_model_response = first_app
            .clone()
            .oneshot(create_model_request)
            .await
            .unwrap();
        assert_eq!(
            create_model_response.status(),
            axum::http::StatusCode::CREATED
        );
        let create_model_body = axum::body::to_bytes(create_model_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let create_model_payload: serde_json::Value =
            serde_json::from_slice(&create_model_body).unwrap();
        assert_eq!(create_model_payload["data"]["name"], "persisted-model");

        let create_vendor_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/vendors")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(axum::body::Body::from(
                serde_json::json!({
                    "name": "persisted-vendor",
                    "description": "Persisted Vendor"
                })
                .to_string(),
            ))
            .unwrap();
        let create_vendor_response = first_app.oneshot(create_vendor_request).await.unwrap();
        assert_eq!(
            create_vendor_response.status(),
            axum::http::StatusCode::CREATED
        );
        let create_vendor_body =
            axum::body::to_bytes(create_vendor_response.into_body(), usize::MAX)
                .await
                .unwrap();
        let create_vendor_payload: serde_json::Value =
            serde_json::from_slice(&create_vendor_body).unwrap();
        assert_eq!(create_vendor_payload["data"]["name"], "persisted-vendor");

        let second_state = http_admin::AdminState::with_file_db(DbPools::default(), &path);
        let second_app = http_admin::router_with_state(second_state);

        let channel_detail_request = axum::http::Request::builder()
            .uri("/api/channel/3")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(axum::body::Body::empty())
            .unwrap();
        let channel_detail_response = second_app
            .clone()
            .oneshot(channel_detail_request)
            .await
            .unwrap();
        assert_eq!(channel_detail_response.status(), axum::http::StatusCode::OK);
        let channel_body = axum::body::to_bytes(channel_detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let channel_payload: serde_json::Value = serde_json::from_slice(&channel_body).unwrap();
        assert_eq!(channel_payload["data"]["name"], "persisted-channel");

        let model_detail_request = axum::http::Request::builder()
            .uri("/api/models/4")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(axum::body::Body::empty())
            .unwrap();
        let model_detail_response = second_app
            .clone()
            .oneshot(model_detail_request)
            .await
            .unwrap();
        assert_eq!(model_detail_response.status(), axum::http::StatusCode::OK);
        let model_body = axum::body::to_bytes(model_detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let model_payload: serde_json::Value = serde_json::from_slice(&model_body).unwrap();
        assert_eq!(model_payload["data"]["name"], "persisted-model");

        let vendor_detail_request = axum::http::Request::builder()
            .uri("/api/vendors/4")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(axum::body::Body::empty())
            .unwrap();
        let vendor_detail_response = second_app.oneshot(vendor_detail_request).await.unwrap();
        assert_eq!(vendor_detail_response.status(), axum::http::StatusCode::OK);
        let vendor_body = axum::body::to_bytes(vendor_detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let vendor_payload: serde_json::Value = serde_json::from_slice(&vendor_body).unwrap();
        assert_eq!(vendor_payload["data"]["name"], "persisted-vendor");

        let _ = std::fs::remove_file(path);
    }

    #[tokio::test]
    async fn file_backed_admin_state_recovers_from_backup_after_corruption() {
        let base_path = std::env::temp_dir().join(format!(
            "new-api-rs-server-admin-recover-{}.db",
            std::process::id()
        ));
        let query_store_path =
            std::path::PathBuf::from(format!("{}.admin-query-store.json", base_path.display()));
        let backup_path = query_store_path.with_extension("json.bak");
        let _ = std::fs::remove_file(&query_store_path);
        let _ = std::fs::remove_file(&backup_path);

        let startup = StartupConfig {
            admin_query_backend: AdminQueryBackend::File,
            sqlite_path: base_path.display().to_string(),
            ..StartupConfig::default()
        };

        let (first_state, _) = build_admin_state(&startup);
        let first_app = http_admin::router_with_state(first_state);

        let create_token_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/token")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(axum::body::Body::from(
                serde_json::json!({
                    "name": "recover-token",
                    "group": "ops"
                })
                .to_string(),
            ))
            .unwrap();
        let create_token_response = first_app
            .clone()
            .oneshot(create_token_request)
            .await
            .unwrap();
        assert_eq!(
            create_token_response.status(),
            axum::http::StatusCode::CREATED
        );

        let create_channel_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/channel")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(axum::body::Body::from(
                serde_json::json!({
                    "name": "recover-channel",
                    "group": "ops",
                    "models": ["gpt-4.1"]
                })
                .to_string(),
            ))
            .unwrap();
        let create_channel_response = first_app
            .clone()
            .oneshot(create_channel_request)
            .await
            .unwrap();
        assert_eq!(
            create_channel_response.status(),
            axum::http::StatusCode::CREATED
        );

        let create_model_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/models")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(axum::body::Body::from(
                serde_json::json!({
                    "name": "recover-model",
                    "vendor_id": 1,
                    "enabled": true
                })
                .to_string(),
            ))
            .unwrap();
        let create_model_response = first_app
            .clone()
            .oneshot(create_model_request)
            .await
            .unwrap();
        assert_eq!(
            create_model_response.status(),
            axum::http::StatusCode::CREATED
        );

        let create_vendor_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/vendors")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(axum::body::Body::from(
                serde_json::json!({
                    "name": "recover-vendor",
                    "description": "Recover Vendor"
                })
                .to_string(),
            ))
            .unwrap();
        let create_vendor_response = first_app
            .clone()
            .oneshot(create_vendor_request)
            .await
            .unwrap();
        assert_eq!(
            create_vendor_response.status(),
            axum::http::StatusCode::CREATED
        );

        let update_token_request = axum::http::Request::builder()
            .method("PUT")
            .uri("/api/token")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(axum::body::Body::from(
                serde_json::json!({
                    "id": 3,
                    "name": "recover-token-v2",
                    "group": "ops"
                })
                .to_string(),
            ))
            .unwrap();
        let update_token_response = first_app.oneshot(update_token_request).await.unwrap();
        assert_eq!(update_token_response.status(), axum::http::StatusCode::OK);
        assert!(backup_path.exists());

        std::fs::write(&query_store_path, "{bad-json").unwrap();

        let (recovered_state, _) = build_admin_state(&startup);
        let recovered_app = http_admin::router_with_state(recovered_state);
        let status_request = axum::http::Request::builder()
            .uri("/api/status")
            .body(axum::body::Body::empty())
            .unwrap();
        let status_response = recovered_app.clone().oneshot(status_request).await.unwrap();
        assert_eq!(status_response.status(), axum::http::StatusCode::OK);
        let status_body = axum::body::to_bytes(status_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let status_payload: serde_json::Value = serde_json::from_slice(&status_body).unwrap();
        assert_eq!(status_payload["data"]["admin_backend"], "file");
        assert_eq!(status_payload["data"]["admin_persistent"], true);

        let token_detail_request = axum::http::Request::builder()
            .uri("/api/token/3")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(axum::body::Body::empty())
            .unwrap();
        let token_detail_response = recovered_app
            .clone()
            .oneshot(token_detail_request)
            .await
            .unwrap();
        assert_eq!(token_detail_response.status(), axum::http::StatusCode::OK);
        let token_body = axum::body::to_bytes(token_detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let token_payload: serde_json::Value = serde_json::from_slice(&token_body).unwrap();
        assert_eq!(token_payload["data"]["name"], "recover-token-v2");

        let channel_detail_request = axum::http::Request::builder()
            .uri("/api/channel/3")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(axum::body::Body::empty())
            .unwrap();
        let channel_detail_response = recovered_app
            .clone()
            .oneshot(channel_detail_request)
            .await
            .unwrap();
        assert_eq!(channel_detail_response.status(), axum::http::StatusCode::OK);
        let channel_body = axum::body::to_bytes(channel_detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let channel_payload: serde_json::Value = serde_json::from_slice(&channel_body).unwrap();
        assert_eq!(channel_payload["data"]["name"], "recover-channel");

        let model_detail_request = axum::http::Request::builder()
            .uri("/api/models/4")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(axum::body::Body::empty())
            .unwrap();
        let model_detail_response = recovered_app
            .clone()
            .oneshot(model_detail_request)
            .await
            .unwrap();
        assert_eq!(model_detail_response.status(), axum::http::StatusCode::OK);
        let model_body = axum::body::to_bytes(model_detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let model_payload: serde_json::Value = serde_json::from_slice(&model_body).unwrap();
        assert_eq!(model_payload["data"]["name"], "recover-model");

        let vendor_detail_request = axum::http::Request::builder()
            .uri("/api/vendors/4")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(axum::body::Body::empty())
            .unwrap();
        let vendor_detail_response = recovered_app.oneshot(vendor_detail_request).await.unwrap();
        assert_eq!(vendor_detail_response.status(), axum::http::StatusCode::OK);
        let vendor_body = axum::body::to_bytes(vendor_detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let vendor_payload: serde_json::Value = serde_json::from_slice(&vendor_body).unwrap();
        assert_eq!(vendor_payload["data"]["name"], "recover-vendor");

        let repaired = std::fs::read_to_string(&query_store_path).unwrap();
        assert!(repaired.contains("recover-model"));
        assert!(!repaired.contains("bad-json"));

        let _ = std::fs::remove_file(query_store_path);
        let _ = std::fs::remove_file(backup_path);
    }

    #[tokio::test]
    async fn memory_backed_admin_state_does_not_persist_across_rebuilds() {
        let startup = StartupConfig {
            admin_query_backend: AdminQueryBackend::Memory,
            ..StartupConfig::default()
        };

        let (first_state, _) = build_admin_state(&startup);
        let first_app = http_admin::router_with_state(first_state);
        let create_token_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/token")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(axum::body::Body::from(
                serde_json::json!({
                    "name": "ephemeral-token",
                    "group": "ops"
                })
                .to_string(),
            ))
            .unwrap();
        let create_token_response = first_app.oneshot(create_token_request).await.unwrap();
        assert_eq!(
            create_token_response.status(),
            axum::http::StatusCode::CREATED
        );

        let (second_state, _) = build_admin_state(&startup);
        let second_app = http_admin::router_with_state(second_state);
        let status_request = axum::http::Request::builder()
            .uri("/api/status")
            .body(axum::body::Body::empty())
            .unwrap();
        let status_response = second_app.clone().oneshot(status_request).await.unwrap();
        assert_eq!(status_response.status(), axum::http::StatusCode::OK);
        let status_body = axum::body::to_bytes(status_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let status_payload: serde_json::Value = serde_json::from_slice(&status_body).unwrap();
        assert_eq!(status_payload["data"]["admin_backend"], "memory");
        assert_eq!(status_payload["data"]["admin_persistent"], false);

        let detail_request = axum::http::Request::builder()
            .uri("/api/token/3")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(axum::body::Body::empty())
            .unwrap();
        let detail_response = second_app.oneshot(detail_request).await.unwrap();
        assert_eq!(detail_response.status(), axum::http::StatusCode::NOT_FOUND);
    }
}
