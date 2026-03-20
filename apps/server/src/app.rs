use domain_channel::ChannelSelectionService;
use domain_relay::RelayService;
use http_relay::{
    CacheBackedChannelRepository, CacheBackedRelayChannelHealthStore, CacheBackedTokenRepository,
    ChannelSnapshotRefreshService, RefreshableChannelSnapshotRepository, RefreshableTokenRepository,
    RelayAuthStore, RelayBillingStore, RelayRouteState, StubChannelRepository, TokenSnapshot,
    TokenSnapshotRefreshService,
};
use infra_cache::StringCache;
use infra_config::{ConfigStore, RuntimeConfig, StartupConfig};
use infra_observability::{ObservabilityComponents, RequestIdGenerator};
use integration_codex::{CodexCredentialRefreshService, CodexOAuthService, CodexUsageService};
use provider_core::{ProviderKind, ProviderRegistry, TaskProviderRegistry};
use provider_anthropic::AnthropicProvider;
use provider_domestic::DomesticProvider;
use provider_gemini::GeminiProvider;
use provider_openai_compatible::OpenAiCompatibleProvider;
use provider_platform::PlatformProvider;
use provider_task::{TaskPlatformProvider, register_task_provider};
use std::net::SocketAddr;
use std::sync::Arc;

#[derive(Clone)]
pub struct RuntimeSnapshotRefreshService {
    pub token: Arc<TokenSnapshotRefreshService>,
    pub channel: Arc<ChannelSnapshotRefreshService>,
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
            codex_credential_refresh_interval_seconds: value.codex_credential_refresh_interval_seconds,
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

fn build_relay_routes() -> (
    RelayRouteState,
    Arc<TokenSnapshotRefreshService>,
    Arc<ChannelSnapshotRefreshService>,
) {
    let observability = Arc::new(ObservabilityComponents::named("new-api-rust"));
    let auth_loader = Arc::new(RelayAuthStore::with_defaults());
    let token_repo = RefreshableTokenRepository::new(RelayAuthStore::default_snapshot());
    let token_snapshot_refresh_service = Arc::new(TokenSnapshotRefreshService::new(
        token_repo.clone(),
        auth_loader,
    ));
    let channel_repo = RefreshableChannelSnapshotRepository::new(
        StubChannelRepository::channels_for_model("gpt-4.1"),
    );
    let channel_snapshot_refresh_service = Arc::new(ChannelSnapshotRefreshService::new(
        channel_repo.clone(),
        Arc::new(StubChannelRepository),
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
        channel_health_store: Arc::new(CacheBackedRelayChannelHealthStore::new(
            StringCache::default(),
        )),
        channel_selection_service: Arc::new(ChannelSelectionService),
        observability: Arc::clone(&observability),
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

pub fn build_application() -> anyhow::Result<Application> {
    let startup = StartupConfig::load()?;
    let runtime = RuntimeConfig::load();
    let worker_runtime = WorkerRuntimeSettings::from(&runtime);
    let config_store = ConfigStore::new(startup, runtime);
    let service_name: Arc<str> = Arc::from("new-api-rust");
    let (relay_routes, token_snapshot_refresh_service, channel_snapshot_refresh_service) =
        build_relay_routes();
    let runtime_snapshot_refresh_service = Arc::new(RuntimeSnapshotRefreshService::new(
        token_snapshot_refresh_service.clone(),
        channel_snapshot_refresh_service.clone(),
    ));

    Ok(Application {
        service_name: Arc::clone(&service_name),
        config_store: Arc::new(config_store),
        worker_runtime,
        observability: Arc::new(ObservabilityComponents::named("new-api-rust")),
        relay_routes,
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
    use super::{build_application, WorkerRuntimeSettings};
    use infra_config::RuntimeConfig;
    use provider_core::ProviderKind;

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
        assert_eq!(refreshed.len(), 3);
    }

    #[tokio::test]
    async fn build_application_exposes_token_snapshot_refresh_handle() {
        let application = build_application().unwrap();
        let refreshed = application
            .token_snapshot_refresh_service
            .refresh()
            .await
            .unwrap();
        assert!(refreshed.identities.contains_key("sk-test"));
    }

    #[tokio::test]
    async fn build_application_exposes_runtime_snapshot_refresh_handle() {
        let application = build_application().unwrap();
        let result = application.refresh_runtime_snapshots().await.unwrap();
        assert_eq!(result.token_identity_count, 3);
        assert_eq!(result.token_policy_count, 3);
        assert_eq!(result.channel_snapshot_count, 3);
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
}
