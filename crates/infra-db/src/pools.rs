use crate::{DatabaseDialect, FileQueryStore, InMemoryQueryStore, QueryBackend, SqlStubQueryBackend};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone)]
pub struct DbPools {
    pub primary_dsn: String,
    pub log_dsn: Option<String>,
    pub dialect: DatabaseDialect,
    pub log_dialect: DatabaseDialect,
    pub query_backend: Arc<dyn QueryBackend>,
}

impl std::fmt::Debug for DbPools {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DbPools")
            .field("primary_dsn", &self.primary_dsn)
            .field("log_dsn", &self.log_dsn)
            .field("dialect", &self.dialect)
            .field("log_dialect", &self.log_dialect)
            .finish_non_exhaustive()
    }
}

impl Default for DbPools {
    fn default() -> Self {
        Self {
            primary_dsn: "sqlite://new-api.db".to_string(),
            log_dsn: None,
            dialect: DatabaseDialect::Sqlite,
            log_dialect: DatabaseDialect::Sqlite,
            query_backend: Arc::new(InMemoryQueryStore::default()),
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
            query_backend: Arc::new(InMemoryQueryStore::default()),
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

    pub fn with_query_store(mut self, query_store: InMemoryQueryStore) -> Self {
        self.query_backend = Arc::new(query_store);
        self
    }

    pub fn with_query_backend(mut self, query_backend: Arc<dyn QueryBackend>) -> Self {
        self.query_backend = query_backend;
        self
    }

    pub fn with_file_query_store(
        mut self,
        path: impl Into<std::path::PathBuf>,
        seed_rows: HashMap<String, Vec<Value>>,
    ) -> Self {
        self.query_backend = Arc::new(FileQueryStore::new(path, seed_rows));
        self
    }

    pub fn with_sql_stub_query_backend(
        mut self,
        seed_rows: HashMap<String, Vec<Value>>,
    ) -> Self {
        self.query_backend = Arc::new(SqlStubQueryBackend::new(seed_rows));
        self
    }

    pub fn query_backend_label(&self) -> &'static str {
        self.query_backend.backend_label()
    }

    pub fn query_backend_is_persistent(&self) -> bool {
        self.query_backend.is_persistent()
    }

    pub fn query_backend_path(&self) -> Option<&std::path::Path> {
        self.query_backend.backend_path()
    }

    pub fn query_rows(&self, name: &str) -> Result<Vec<Value>, String> {
        self.query_backend.query_rows(name)
    }

    pub fn query_rows_as<T: DeserializeOwned>(&self, name: &str) -> Result<Vec<T>, String> {
        self.query_rows(name)?
            .into_iter()
            .map(serde_json::from_value::<T>)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|err| format!("invalid row for {name}: {err}"))
    }

    pub fn replace_rows(&self, name: &str, rows: Vec<Value>) -> Result<(), String> {
        self.query_backend.replace_rows(name, rows)
    }

    pub fn replace_rows_as<T: Serialize>(&self, name: &str, rows: Vec<T>) -> Result<(), String> {
        let rows = rows
            .into_iter()
            .map(serde_json::to_value)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|err| format!("failed to serialize rows for {name}: {err}"))?;
        self.replace_rows(name, rows)
    }

    pub fn mutate_rows_as_for<T, R, F>(&self, key: crate::QueryKey, f: F) -> Result<R, String>
    where
        T: DeserializeOwned + Serialize,
        F: FnOnce(&mut Vec<T>) -> Result<R, String>,
    {
        let mut rows = self.query_rows_as::<T>(key.as_str())?;
        let result = f(&mut rows)?;
        self.replace_rows_as(key.as_str(), rows)?;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::collections::HashMap;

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

    #[test]
    fn default_backend_reports_memory_metadata() {
        let pools = DbPools::default();
        assert_eq!(pools.query_backend_label(), "memory");
        assert!(!pools.query_backend_is_persistent());
        assert!(pools.query_backend_path().is_none());
    }

    #[test]
    fn file_backend_reports_file_metadata() {
        let path = std::env::temp_dir().join(format!(
            "new-api-rs-db-pools-{}.json",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        let pools = DbPools::default().with_file_query_store(
            &path,
            HashMap::from([("models.list".to_string(), vec![json!({"id": 1})])]),
        );
        assert_eq!(pools.query_backend_label(), "file");
        assert!(pools.query_backend_is_persistent());
        assert_eq!(pools.query_backend_path(), Some(path.as_path()));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn sql_stub_backend_reports_metadata() {
        let pools = DbPools::default().with_sql_stub_query_backend(HashMap::from([(
            "models.list".to_string(),
            vec![json!({"id": 1})],
        )]));
        assert_eq!(pools.query_backend_label(), "sql-stub");
        assert!(!pools.query_backend_is_persistent());
        assert!(pools.query_backend_path().is_none());
    }

    #[test]
    fn pools_support_typed_query_and_replace_operations() {
        let pools = DbPools::default().with_sql_stub_query_backend(HashMap::from([(
            "models.list".to_string(),
            vec![json!({"id": 1, "name": "seed"})],
        )]));

        let rows = pools
            .query_rows_as::<std::collections::BTreeMap<String, Value>>("models.list")
            .unwrap();
        assert_eq!(rows[0]["name"], "seed");

        pools
            .replace_rows_as(
                "models.list",
                vec![std::collections::BTreeMap::from([
                    ("id".to_string(), Value::from(2)),
                    ("name".to_string(), Value::from("next")),
                ])],
            )
            .unwrap();

        let rows = pools
            .query_rows_as::<std::collections::BTreeMap<String, Value>>("models.list")
            .unwrap();
        assert_eq!(rows[0]["id"], 2);
        assert_eq!(rows[0]["name"], "next");
    }

    #[test]
    fn pools_support_typed_mutation_operations() {
        let pools = DbPools::default().with_sql_stub_query_backend(HashMap::from([(
            "models.list".to_string(),
            vec![json!({"id": 1})],
        )]));

        let count = pools
            .mutate_rows_as_for::<std::collections::BTreeMap<String, Value>, _, _>(
                crate::QueryKey::new("models.list"),
                |rows| {
                    rows.push(std::collections::BTreeMap::from([(
                        "id".to_string(),
                        Value::from(2),
                    )]));
                    Ok(rows.len())
                },
            )
            .unwrap();

        assert_eq!(count, 2);
        let rows = pools
            .query_rows_as::<std::collections::BTreeMap<String, Value>>("models.list")
            .unwrap();
        assert_eq!(rows.len(), 2);
    }
}
