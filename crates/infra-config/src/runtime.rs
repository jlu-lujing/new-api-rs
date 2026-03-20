use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeConfig {
    pub retry_times: u32,
    pub channel_affinity_enabled: bool,
    pub model_request_rate_limit_enabled: bool,
    pub runtime_snapshot_refresh_interval_seconds: u64,
    pub runtime_config_reload_interval_seconds: u64,
    pub codex_credential_refresh_interval_seconds: u64,
    pub codex_usage_sync_interval_seconds: u64,
}

impl RuntimeConfig {
    pub fn load() -> Self {
        Self::from_env(std::env::vars())
    }

    pub fn from_env<I>(vars: I) -> Self
    where
        I: IntoIterator<Item = (String, String)>,
    {
        let vars = vars.into_iter().collect::<HashMap<_, _>>();
        Self {
            retry_times: map_u32(&vars, "RELAY_RETRY_TIMES", 3),
            channel_affinity_enabled: map_bool(&vars, "CHANNEL_AFFINITY_ENABLED", true),
            model_request_rate_limit_enabled: map_bool(&vars, "MODEL_REQUEST_RATE_LIMIT", false),
            runtime_snapshot_refresh_interval_seconds: map_u64(
                &vars,
                "RUNTIME_SNAPSHOT_REFRESH_INTERVAL_SECONDS",
                300,
            ),
            runtime_config_reload_interval_seconds: map_u64(
                &vars,
                "RUNTIME_CONFIG_RELOAD_INTERVAL_SECONDS",
                300,
            ),
            codex_credential_refresh_interval_seconds: map_u64(
                &vars,
                "CODEX_CREDENTIAL_REFRESH_INTERVAL_SECONDS",
                300,
            ),
            codex_usage_sync_interval_seconds: map_u64(
                &vars,
                "CODEX_USAGE_SYNC_INTERVAL_SECONDS",
                300,
            ),
        }
    }

    pub fn merge(&mut self, next: RuntimeConfig) {
        *self = next;
    }
}

impl Default for RuntimeConfig {
    fn default() -> Self {
        Self {
            retry_times: 3,
            channel_affinity_enabled: true,
            model_request_rate_limit_enabled: false,
            runtime_snapshot_refresh_interval_seconds: 300,
            runtime_config_reload_interval_seconds: 300,
            codex_credential_refresh_interval_seconds: 300,
            codex_usage_sync_interval_seconds: 300,
        }
    }
}

fn map_u32(vars: &HashMap<String, String>, name: &str, default: u32) -> u32 {
    vars.get(name)
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(default)
}

fn map_u64(vars: &HashMap<String, String>, name: &str, default: u64) -> u64 {
    vars.get(name)
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(default)
}

fn map_bool(vars: &HashMap<String, String>, name: &str, default: bool) -> bool {
    match vars.get(name).map(|v| v.to_lowercase()) {
        Some(value) if value == "1" || value == "true" || value == "yes" => true,
        Some(value) if value == "0" || value == "false" || value == "no" => false,
        _ => default,
    }
}

#[cfg(test)]
mod tests {
    use super::RuntimeConfig;

    #[test]
    fn defaults_apply_when_env_missing() {
        let config = RuntimeConfig::from_env(std::iter::empty::<(String, String)>());
        assert_eq!(config.retry_times, 3);
        assert!(config.channel_affinity_enabled);
        assert!(!config.model_request_rate_limit_enabled);
        assert_eq!(config.runtime_snapshot_refresh_interval_seconds, 300);
        assert_eq!(config.runtime_config_reload_interval_seconds, 300);
        assert_eq!(config.codex_credential_refresh_interval_seconds, 300);
        assert_eq!(config.codex_usage_sync_interval_seconds, 300);
    }

    #[test]
    fn env_parsing_handles_values() {
        let config = RuntimeConfig::from_env([
            ("RELAY_RETRY_TIMES".to_string(), "5".to_string()),
            ("CHANNEL_AFFINITY_ENABLED".to_string(), "false".to_string()),
            ("MODEL_REQUEST_RATE_LIMIT".to_string(), "true".to_string()),
            (
                "RUNTIME_SNAPSHOT_REFRESH_INTERVAL_SECONDS".to_string(),
                "45".to_string(),
            ),
            (
                "RUNTIME_CONFIG_RELOAD_INTERVAL_SECONDS".to_string(),
                "60".to_string(),
            ),
            (
                "CODEX_CREDENTIAL_REFRESH_INTERVAL_SECONDS".to_string(),
                "90".to_string(),
            ),
            (
                "CODEX_USAGE_SYNC_INTERVAL_SECONDS".to_string(),
                "120".to_string(),
            ),
        ]);
        assert_eq!(config.retry_times, 5);
        assert!(!config.channel_affinity_enabled);
        assert!(config.model_request_rate_limit_enabled);
        assert_eq!(config.runtime_snapshot_refresh_interval_seconds, 45);
        assert_eq!(config.runtime_config_reload_interval_seconds, 60);
        assert_eq!(config.codex_credential_refresh_interval_seconds, 90);
        assert_eq!(config.codex_usage_sync_interval_seconds, 120);
    }

    #[test]
    fn from_env_builds_runtime_config_without_process_env() {
        let config = RuntimeConfig::from_env([
            ("RELAY_RETRY_TIMES".to_string(), "9".to_string()),
            ("CHANNEL_AFFINITY_ENABLED".to_string(), "false".to_string()),
        ]);
        assert_eq!(config.retry_times, 9);
        assert!(!config.channel_affinity_enabled);
        assert!(!config.model_request_rate_limit_enabled);
        assert_eq!(config.runtime_snapshot_refresh_interval_seconds, 300);
        assert_eq!(config.runtime_config_reload_interval_seconds, 300);
        assert_eq!(config.codex_credential_refresh_interval_seconds, 300);
        assert_eq!(config.codex_usage_sync_interval_seconds, 300);
    }
}
