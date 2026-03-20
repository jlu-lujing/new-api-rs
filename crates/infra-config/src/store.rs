use crate::{runtime::RuntimeConfig, startup::StartupConfig};
use std::sync::Arc;
use tokio::sync::RwLock;

#[derive(Debug, Clone)]
pub struct ConfigStore {
    pub startup: StartupConfig,
    runtime: Arc<RwLock<RuntimeConfig>>,
}

impl ConfigStore {
    pub fn new(startup: StartupConfig, runtime: RuntimeConfig) -> Self {
        Self {
            startup,
            runtime: Arc::new(RwLock::new(runtime)),
        }
    }

    pub fn default_store() -> Self {
        Self::new(StartupConfig::default(), RuntimeConfig::default())
    }

    pub fn load() -> Result<Self, crate::ConfigError> {
        Ok(Self::new(StartupConfig::load()?, RuntimeConfig::load()))
    }

    pub fn runtime_handle(&self) -> Arc<RwLock<RuntimeConfig>> {
        Arc::clone(&self.runtime)
    }

    pub async fn snapshot_runtime(&self) -> RuntimeConfig {
        self.runtime.read().await.clone()
    }

    pub async fn replace_runtime(&self, next: RuntimeConfig) {
        let mut guard = self.runtime.write().await;
        *guard = next;
    }

    pub async fn reload_runtime_from_env(&self) {
        let next = RuntimeConfig::load();
        self.replace_runtime(next).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn store_replaces_runtime_snapshot() {
        let store = ConfigStore::new(StartupConfig::default(), RuntimeConfig::default());
        store
            .replace_runtime(RuntimeConfig {
                retry_times: 9,
                channel_affinity_enabled: false,
                model_request_rate_limit_enabled: true,
                runtime_snapshot_refresh_interval_seconds: 60,
                runtime_config_reload_interval_seconds: 15,
                codex_credential_refresh_interval_seconds: 45,
                codex_usage_sync_interval_seconds: 30,
            })
            .await;
        let snapshot = store.snapshot_runtime().await;
        assert_eq!(snapshot.retry_times, 9);
        assert!(!snapshot.channel_affinity_enabled);
        assert!(snapshot.model_request_rate_limit_enabled);
        assert_eq!(snapshot.runtime_snapshot_refresh_interval_seconds, 60);
        assert_eq!(snapshot.runtime_config_reload_interval_seconds, 15);
        assert_eq!(snapshot.codex_credential_refresh_interval_seconds, 45);
        assert_eq!(snapshot.codex_usage_sync_interval_seconds, 30);
    }
}
