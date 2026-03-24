use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

pub trait QueryBackend: Send + Sync + std::fmt::Debug {
    fn query_rows(&self, name: &str) -> Result<Vec<Value>, String>;
    fn replace_rows(&self, name: &str, rows: Vec<Value>) -> Result<(), String>;
    fn backend_label(&self) -> &'static str;
    fn is_persistent(&self) -> bool;
    fn backend_path(&self) -> Option<&Path>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct QueryKey(&'static str);

impl QueryKey {
    pub const fn new(name: &'static str) -> Self {
        Self(name)
    }

    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

#[derive(Debug, Clone, Default)]
pub struct InMemoryQueryStore {
    rows: Arc<RwLock<HashMap<String, Vec<Value>>>>,
}

impl InMemoryQueryStore {
    pub fn new(rows: HashMap<String, Vec<Value>>) -> Self {
        Self {
            rows: Arc::new(RwLock::new(rows)),
        }
    }

    pub fn query_rows(&self, name: &str) -> Option<Vec<Value>> {
        self.rows.read().ok()?.get(name).cloned()
    }

    pub fn query_rows_as<T: DeserializeOwned>(&self, name: &str) -> Result<Vec<T>, String> {
        self.query_rows(name)
            .ok_or_else(|| format!("query rows not found for {name}"))?
            .into_iter()
            .map(serde_json::from_value::<T>)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|err| format!("invalid row for {name}: {err}"))
    }

    pub fn query_rows_for(&self, key: QueryKey) -> Option<Vec<Value>> {
        self.query_rows(key.as_str())
    }

    pub fn query_rows_as_for<T: DeserializeOwned>(&self, key: QueryKey) -> Result<Vec<T>, String> {
        self.query_rows_as(key.as_str())
    }

    pub fn with_rows(mut self, name: impl Into<String>, rows: Vec<Value>) -> Self {
        let mut next = self.rows.read().expect("query store poisoned").clone();
        next.insert(name.into(), rows);
        self.rows = Arc::new(RwLock::new(next));
        self
    }

    pub fn replace_rows(&self, name: impl Into<String>, rows: Vec<Value>) -> Result<(), String> {
        let mut guard = self
            .rows
            .write()
            .map_err(|_| "query store lock poisoned".to_string())?;
        guard.insert(name.into(), rows);
        Ok(())
    }

    pub fn replace_rows_for(&self, key: QueryKey, rows: Vec<Value>) -> Result<(), String> {
        self.replace_rows(key.as_str(), rows)
    }

    pub fn replace_rows_as<T: Serialize>(
        &self,
        name: impl Into<String>,
        rows: Vec<T>,
    ) -> Result<(), String> {
        let rows = rows
            .into_iter()
            .map(serde_json::to_value)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|err| format!("failed to serialize rows: {err}"))?;
        self.replace_rows(name, rows)
    }

    pub fn replace_rows_as_for<T: Serialize>(
        &self,
        key: QueryKey,
        rows: Vec<T>,
    ) -> Result<(), String> {
        self.replace_rows_as(key.as_str(), rows)
    }

    pub fn mutate_rows_as_for<T, R, F>(&self, key: QueryKey, f: F) -> Result<R, String>
    where
        T: DeserializeOwned + Serialize,
        F: FnOnce(&mut Vec<T>) -> Result<R, String>,
    {
        let mut rows = self.query_rows_as_for::<T>(key)?;
        let result = f(&mut rows)?;
        self.replace_rows_as_for(key, rows)?;
        Ok(result)
    }
}

impl QueryBackend for InMemoryQueryStore {
    fn query_rows(&self, name: &str) -> Result<Vec<Value>, String> {
        InMemoryQueryStore::query_rows(self, name)
            .ok_or_else(|| format!("query rows not found for {name}"))
    }

    fn replace_rows(&self, name: &str, rows: Vec<Value>) -> Result<(), String> {
        InMemoryQueryStore::replace_rows(self, name.to_string(), rows)
    }

    fn backend_label(&self) -> &'static str {
        "memory"
    }

    fn is_persistent(&self) -> bool {
        false
    }

    fn backend_path(&self) -> Option<&Path> {
        None
    }
}

#[derive(Debug, Clone, Default)]
pub struct SqlStubQueryBackend {
    rows: Arc<RwLock<HashMap<String, Vec<Value>>>>,
}

impl SqlStubQueryBackend {
    pub fn new(rows: HashMap<String, Vec<Value>>) -> Self {
        Self {
            rows: Arc::new(RwLock::new(rows)),
        }
    }
}

impl QueryBackend for SqlStubQueryBackend {
    fn query_rows(&self, name: &str) -> Result<Vec<Value>, String> {
        self.rows
            .read()
            .map_err(|_| "sql stub query backend lock poisoned".to_string())?
            .get(name)
            .cloned()
            .ok_or_else(|| format!("query rows not found for {name}"))
    }

    fn replace_rows(&self, name: &str, rows: Vec<Value>) -> Result<(), String> {
        self.rows
            .write()
            .map_err(|_| "sql stub query backend lock poisoned".to_string())?
            .insert(name.to_string(), rows);
        Ok(())
    }

    fn backend_label(&self) -> &'static str {
        "sql-stub"
    }

    fn is_persistent(&self) -> bool {
        false
    }

    fn backend_path(&self) -> Option<&Path> {
        None
    }
}

#[derive(Debug, Clone)]
pub struct FileQueryStore {
    path: Arc<PathBuf>,
    seed_rows: Arc<HashMap<String, Vec<Value>>>,
}

impl FileQueryStore {
    pub fn new(path: impl Into<PathBuf>, seed_rows: HashMap<String, Vec<Value>>) -> Self {
        Self {
            path: Arc::new(path.into()),
            seed_rows: Arc::new(seed_rows),
        }
    }

    fn backup_path(&self) -> PathBuf {
        self.path.with_extension(format!(
            "{}.bak",
            self.path
                .extension()
                .and_then(|ext| ext.to_str())
                .unwrap_or("json")
        ))
    }

    fn load_rows(&self) -> Result<HashMap<String, Vec<Value>>, String> {
        if !self.path.exists() {
            let seeded = (*self.seed_rows).clone();
            self.persist_rows_without_backup(&seeded)?;
            return Ok(seeded);
        }
        let contents = std::fs::read_to_string(&*self.path)
            .map_err(|err| format!("failed to read query store file {:?}: {err}", self.path))?;
        match serde_json::from_str::<HashMap<String, Vec<Value>>>(&contents) {
            Ok(rows) => Ok(rows),
            Err(main_err) => {
                let backup_path = self.backup_path();
                if !backup_path.exists() {
                    return Err(format!(
                        "failed to parse query store file {:?}: {main_err}",
                        self.path
                    ));
                }
                let backup_contents = std::fs::read_to_string(&backup_path).map_err(|err| {
                    format!(
                        "failed to read backup query store file {:?}: {err}",
                        backup_path
                    )
                })?;
                let recovered_rows = serde_json::from_str::<HashMap<String, Vec<Value>>>(
                    &backup_contents,
                )
                .map_err(|backup_err| {
                    format!(
                        "failed to parse query store file {:?}: {main_err}; backup {:?} also invalid: {backup_err}",
                        self.path, backup_path
                    )
                })?;
                self.persist_rows_without_backup(&recovered_rows)?;
                Ok(recovered_rows)
            }
        }
    }

    fn persist_rows(&self, rows: &HashMap<String, Vec<Value>>) -> Result<(), String> {
        self.persist_rows_with_backup(rows, true)
    }

    fn persist_rows_without_backup(
        &self,
        rows: &HashMap<String, Vec<Value>>,
    ) -> Result<(), String> {
        self.persist_rows_with_backup(rows, false)
    }

    fn persist_rows_with_backup(
        &self,
        rows: &HashMap<String, Vec<Value>>,
        write_backup: bool,
    ) -> Result<(), String> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|err| format!("failed to create query store dir {:?}: {err}", parent))?;
        }
        let contents = serde_json::to_string_pretty(rows)
            .map_err(|err| format!("failed to serialize query store {:?}: {err}", self.path))?;
        static TMP_FILE_COUNTER: std::sync::atomic::AtomicU64 =
            std::sync::atomic::AtomicU64::new(1);
        let tmp_suffix = TMP_FILE_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let tmp_path = self.path.with_extension(format!(
            "{}.{tmp_suffix}.tmp",
            self.path
                .extension()
                .and_then(|ext| ext.to_str())
                .unwrap_or("json")
        ));
        let backup_path = self.backup_path();
        std::fs::write(&tmp_path, contents).map_err(|err| {
            format!(
                "failed to write temp query store file {:?}: {err}",
                tmp_path
            )
        })?;
        if write_backup && self.path.exists() {
            std::fs::copy(&*self.path, &backup_path).map_err(|err| {
                format!(
                    "failed to write backup query store file {:?} from {:?}: {err}",
                    backup_path, self.path
                )
            })?;
        }
        std::fs::rename(&tmp_path, &*self.path).map_err(|err| {
            format!(
                "failed to move temp query store file {:?} -> {:?}: {err}",
                tmp_path, self.path
            )
        })
    }

    pub fn path(&self) -> &Path {
        self.path.as_path()
    }
}

impl QueryBackend for FileQueryStore {
    fn query_rows(&self, name: &str) -> Result<Vec<Value>, String> {
        self.load_rows()?
            .get(name)
            .cloned()
            .ok_or_else(|| format!("query rows not found for {name}"))
    }

    fn replace_rows(&self, name: &str, rows: Vec<Value>) -> Result<(), String> {
        let mut all_rows = self.load_rows()?;
        all_rows.insert(name.to_string(), rows);
        self.persist_rows(&all_rows)
    }

    fn backend_label(&self) -> &'static str {
        "file"
    }

    fn is_persistent(&self) -> bool {
        true
    }

    fn backend_path(&self) -> Option<&Path> {
        Some(self.path())
    }
}

#[cfg(test)]
mod tests {
    use super::{FileQueryStore, InMemoryQueryStore, QueryBackend, QueryKey, SqlStubQueryBackend};
    use serde_json::{Value, json};
    use std::collections::HashMap;

    #[test]
    fn query_store_returns_rows_by_name() {
        let store = InMemoryQueryStore::default()
            .with_rows("models.list", vec![json!({"id": 1, "name": "gpt-4.1"})]);
        let rows = store.query_rows("models.list").unwrap();
        assert_eq!(rows[0]["name"], "gpt-4.1");
        assert!(store.query_rows("missing").is_none());
    }

    #[test]
    fn query_store_can_deserialize_rows() {
        let store = InMemoryQueryStore::default()
            .with_rows("models.list", vec![json!({"id": 1, "name": "gpt-4.1"})]);
        let rows = store
            .query_rows_as::<std::collections::BTreeMap<String, Value>>("models.list")
            .unwrap();
        assert_eq!(rows[0]["name"], "gpt-4.1");
    }

    #[test]
    fn query_store_can_replace_rows_and_use_query_keys() {
        let store = InMemoryQueryStore::default().with_rows(
            QueryKey::new("models.list").as_str(),
            vec![json!({"id": 1})],
        );
        store
            .replace_rows_for(QueryKey::new("models.list"), vec![json!({"id": 2})])
            .unwrap();
        let rows = store.query_rows_for(QueryKey::new("models.list")).unwrap();
        assert_eq!(rows[0]["id"], 2);
    }

    #[test]
    fn query_store_can_replace_typed_rows() {
        let store = InMemoryQueryStore::default();
        store
            .replace_rows_as_for(
                QueryKey::new("models.list"),
                vec![std::collections::BTreeMap::from([(
                    "id".to_string(),
                    Value::from(3),
                )])],
            )
            .unwrap();
        let rows = store
            .query_rows_as_for::<std::collections::BTreeMap<String, Value>>(QueryKey::new(
                "models.list",
            ))
            .unwrap();
        assert_eq!(rows[0]["id"], 3);
    }

    #[test]
    fn query_store_can_mutate_typed_rows() {
        let store = InMemoryQueryStore::default().with_rows(
            QueryKey::new("models.list").as_str(),
            vec![json!({"id": 1})],
        );
        let count = store
            .mutate_rows_as_for::<std::collections::BTreeMap<String, Value>, _, _>(
                QueryKey::new("models.list"),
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
        let rows = store
            .query_rows_as_for::<std::collections::BTreeMap<String, Value>>(QueryKey::new(
                "models.list",
            ))
            .unwrap();
        assert_eq!(rows.len(), 2);
    }

    #[test]
    fn file_query_store_persists_rows() {
        let path = std::env::temp_dir().join(format!(
            "new-api-rs-file-query-store-{}.json",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        let store = FileQueryStore::new(
            &path,
            HashMap::from([(
                "models.list".to_string(),
                vec![json!({"id": 1, "name": "gpt-4.1"})],
            )]),
        );

        let initial = store.query_rows("models.list").unwrap();
        assert_eq!(initial[0]["name"], "gpt-4.1");

        store
            .replace_rows("models.list", vec![json!({"id": 2, "name": "gpt-4o"})])
            .unwrap();

        let reread = store.query_rows("models.list").unwrap();
        assert_eq!(reread[0]["name"], "gpt-4o");

        let _ = std::fs::remove_file(store.path());
    }

    #[test]
    fn file_query_store_uses_seed_rows_when_file_is_missing() {
        let path = std::env::temp_dir().join(format!(
            "new-api-rs-file-query-store-missing-{}.json",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        let store = FileQueryStore::new(
            &path,
            HashMap::from([(
                "models.list".to_string(),
                vec![json!({"id": 1, "name": "seed-model"})],
            )]),
        );

        let rows = store.query_rows("models.list").unwrap();
        assert_eq!(rows[0]["name"], "seed-model");
        let _ = std::fs::remove_file(store.path());
    }

    #[test]
    fn file_query_store_reports_parse_errors() {
        let path = std::env::temp_dir().join(format!(
            "new-api-rs-file-query-store-bad-{}.json",
            std::process::id()
        ));
        std::fs::write(&path, "{not-json").unwrap();
        let store = FileQueryStore::new(&path, HashMap::new());

        let err = store.query_rows("models.list").unwrap_err();
        assert!(err.contains("failed to parse query store file"));
        let _ = std::fs::remove_file(store.path());
    }

    #[test]
    fn file_query_store_recovers_from_backup() {
        let path = std::env::temp_dir().join(format!(
            "new-api-rs-file-query-store-recover-{}.json",
            std::process::id()
        ));
        let backup_path = path.with_extension("json.bak");
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(&backup_path);

        let store = FileQueryStore::new(
            &path,
            HashMap::from([(
                "models.list".to_string(),
                vec![json!({"id": 1, "name": "seed"})],
            )]),
        );
        store
            .replace_rows("models.list", vec![json!({"id": 2, "name": "good"})])
            .unwrap();
        store
            .replace_rows("models.list", vec![json!({"id": 3, "name": "better"})])
            .unwrap();

        std::fs::write(&path, "{bad-json").unwrap();

        let rows = store.query_rows("models.list").unwrap();
        assert_eq!(rows[0]["name"], "good");
        let repaired = std::fs::read_to_string(&path).unwrap();
        assert!(repaired.contains("good"));
        assert!(!repaired.contains("bad-json"));

        let _ = std::fs::remove_file(store.path());
        let _ = std::fs::remove_file(backup_path);
    }

    #[test]
    fn file_query_store_reports_when_main_and_backup_are_broken() {
        let path = std::env::temp_dir().join(format!(
            "new-api-rs-file-query-store-broken-both-{}.json",
            std::process::id()
        ));
        let backup_path = path.with_extension("json.bak");
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(&backup_path);

        std::fs::write(&path, "{bad-json").unwrap();
        std::fs::write(&backup_path, "{bad-backup").unwrap();

        let store = FileQueryStore::new(&path, HashMap::new());
        let err = store.query_rows("models.list").unwrap_err();
        assert!(err.contains("backup"));

        let _ = std::fs::remove_file(store.path());
        let _ = std::fs::remove_file(backup_path);
    }

    #[test]
    fn sql_stub_query_backend_reports_metadata_and_supports_queries() {
        let store = SqlStubQueryBackend::new(HashMap::from([(
            "models.list".to_string(),
            vec![json!({"id": 1, "name": "sql-stub-model"})],
        )]));

        assert_eq!(store.backend_label(), "sql-stub");
        assert!(!store.is_persistent());
        assert!(store.backend_path().is_none());

        let rows = store.query_rows("models.list").unwrap();
        assert_eq!(rows[0]["name"], "sql-stub-model");

        store
            .replace_rows(
                "models.list",
                vec![json!({"id": 2, "name": "sql-stub-next"})],
            )
            .unwrap();
        let rows = store.query_rows("models.list").unwrap();
        assert_eq!(rows[0]["name"], "sql-stub-next");
    }
}
