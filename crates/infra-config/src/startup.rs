use std::collections::HashMap;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeRole {
    Master,
    Slave,
}

impl NodeRole {
    fn from_env(value: &str) -> Result<Self, ConfigError> {
        match value.to_lowercase().as_str() {
            "master" => Ok(NodeRole::Master),
            "slave" => Ok(NodeRole::Slave),
            other => Err(ConfigError::InvalidNodeRole(other.to_string())),
        }
    }
}

#[derive(Debug, Clone)]
pub struct StartupConfig {
    pub host: String,
    pub port: u16,
    pub node_role: NodeRole,
    pub primary_dsn: String,
    pub log_dsn: Option<String>,
    pub sqlite_path: String,
    pub redis_dsn: Option<String>,
    pub frontend_base_url: Option<String>,
    pub debug: bool,
}

#[derive(Debug)]
pub enum ConfigError {
    InvalidPort(String, std::num::ParseIntError),
    InvalidNodeRole(String),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::InvalidPort(value, err) => {
                write!(f, "invalid PORT value {value:?}: {err}")
            }
            ConfigError::InvalidNodeRole(value) => write!(f, "invalid NODE_TYPE value {value:?}"),
        }
    }
}

impl std::error::Error for ConfigError {}

impl StartupConfig {
    pub fn load() -> Result<Self, ConfigError> {
        Self::from_env(std::env::vars())
    }

    pub fn from_env<I>(vars: I) -> Result<Self, ConfigError>
    where
        I: IntoIterator<Item = (String, String)>,
    {
        let vars = vars.into_iter().collect::<HashMap<_, _>>();
        let host = vars
            .get("STARTUP_HOST")
            .cloned()
            .unwrap_or_else(|| "0.0.0.0".into());
        let raw_port = vars
            .get("PORT")
            .cloned()
            .unwrap_or_else(|| "3000".into());
        let port = raw_port
            .parse::<u16>()
            .map_err(|err| ConfigError::InvalidPort(raw_port.clone(), err))?;
        let node_role = match vars.get("NODE_TYPE") {
            Some(value) => NodeRole::from_env(value)?,
            None => NodeRole::Master,
        };
        let primary_dsn = vars
            .get("SQL_DSN")
            .cloned()
            .unwrap_or_else(|| "sqlite://new-api.db".into());
        let log_dsn = vars.get("LOG_SQL_DSN").cloned();
        let sqlite_path = vars
            .get("SQLITE_PATH")
            .cloned()
            .unwrap_or_else(|| "data/new-api.db".into());
        let redis_dsn = vars.get("REDIS_CONN_STRING").cloned();
        let frontend_base_url = vars.get("FRONTEND_BASE_URL").cloned();
        let debug = matches!(
            vars.get("DEBUG").map(String::as_str),
            Some("1" | "true" | "yes")
        );

        Ok(Self {
            host,
            port,
            node_role,
            primary_dsn,
            log_dsn,
            sqlite_path,
            redis_dsn,
            frontend_base_url,
            debug,
        })
    }

    pub fn bind_addr(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

impl Default for StartupConfig {
    fn default() -> Self {
        Self {
            host: "0.0.0.0".into(),
            port: 3000,
            node_role: NodeRole::Master,
            primary_dsn: "sqlite://new-api.db".into(),
            log_dsn: None,
            sqlite_path: "data/new-api.db".into(),
            redis_dsn: None,
            frontend_base_url: None,
            debug: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{LazyLock, Mutex};

    static ENV_LOCK: LazyLock<Mutex<()>> = LazyLock::new(|| Mutex::new(()));

    fn clear_env() {
        unsafe {
            for key in &[
                "PORT",
                "NODE_TYPE",
                "SQL_DSN",
                "LOG_SQL_DSN",
                "SQLITE_PATH",
                "REDIS_CONN_STRING",
                "FRONTEND_BASE_URL",
                "DEBUG",
                "STARTUP_HOST",
            ] {
                std::env::remove_var(key);
            }
        }
    }

    #[test]
    fn loads_defaults_when_env_missing() {
        let _guard = ENV_LOCK.lock().unwrap();
        clear_env();
        let config = StartupConfig::load().expect("should load defaults");
        assert_eq!(config.port, 3000);
        assert_eq!(config.host, "0.0.0.0");
        assert_eq!(config.node_role, NodeRole::Master);
        assert!(config.log_dsn.is_none());
        assert_eq!(config.sqlite_path, "data/new-api.db");
        clear_env();
    }

    #[test]
    fn fails_on_invalid_port() {
        let _guard = ENV_LOCK.lock().unwrap();
        clear_env();
        unsafe {
            std::env::set_var("PORT", "not-a-port");
        }
        let err = StartupConfig::load().unwrap_err();
        assert!(matches!(err, ConfigError::InvalidPort(_, _)));
        clear_env();
    }

    #[test]
    fn parses_node_role() {
        let _guard = ENV_LOCK.lock().unwrap();
        clear_env();
        unsafe {
            std::env::set_var("NODE_TYPE", "slave");
        }
        let config = StartupConfig::load().expect("should parse node role");
        assert_eq!(config.node_role, NodeRole::Slave);
        clear_env();
    }

    #[test]
    fn from_env_builds_startup_config_without_process_env() {
        let config = StartupConfig::from_env([
            ("PORT".to_string(), "8080".to_string()),
            ("NODE_TYPE".to_string(), "master".to_string()),
            ("FRONTEND_BASE_URL".to_string(), "https://frontend.invalid".to_string()),
        ])
        .unwrap();
        assert_eq!(config.port, 8080);
        assert_eq!(config.bind_addr(), "0.0.0.0:8080");
        assert_eq!(config.frontend_base_url.as_deref(), Some("https://frontend.invalid"));
    }
}
