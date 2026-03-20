use crate::DatabaseDialect;

#[derive(Debug, Clone)]
pub struct DbPools {
    pub primary_dsn: String,
    pub log_dsn: Option<String>,
    pub dialect: DatabaseDialect,
    pub log_dialect: DatabaseDialect,
}

impl Default for DbPools {
    fn default() -> Self {
        Self {
            primary_dsn: "sqlite://new-api.db".to_string(),
            log_dsn: None,
            dialect: DatabaseDialect::Sqlite,
            log_dialect: DatabaseDialect::Sqlite,
        }
    }
}

impl DbPools {
    pub fn new(primary_dsn: String, log_dsn: Option<String>, dialect: DatabaseDialect) -> Self {
        let log_dialect = log_dsn
            .as_deref()
            .map(DatabaseDialect::detect)
            .unwrap_or(dialect);
        Self {
            primary_dsn,
            log_dsn,
            dialect,
            log_dialect,
        }
    }

    pub fn from_dsns(primary_dsn: impl Into<String>, log_dsn: Option<String>) -> Self {
        let primary_dsn = primary_dsn.into();
        let dialect = DatabaseDialect::detect(&primary_dsn);
        Self::new(primary_dsn, log_dsn, dialect)
    }

    pub fn log_dsn_or_primary(&self) -> &str {
        self.log_dsn.as_deref().unwrap_or(&self.primary_dsn)
    }

    pub fn has_split_log_db(&self) -> bool {
        self.log_dsn.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_dsns_detects_dialects() {
        let pools = DbPools::from_dsns(
            "postgresql://user:pass@localhost:5432/db",
            Some("sqlite://logs.db".into()),
        );
        assert_eq!(pools.dialect, DatabaseDialect::Postgres);
        assert_eq!(pools.log_dialect, DatabaseDialect::Sqlite);
        assert!(pools.has_split_log_db());
    }
}
