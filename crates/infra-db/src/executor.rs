use crate::{DbPools, QueryKey};
use serde::de::DeserializeOwned;
use serde_json::Value;

pub enum DbExecutor<'a> {
    Pool(&'a DbPools),
    Transaction(&'a str),
    TransactionPool { id: &'a str, pool: &'a DbPools },
}

impl<'a> DbExecutor<'a> {
    pub fn as_pool(&self) -> Option<&'a DbPools> {
        match self {
            Self::Pool(pool) => Some(pool),
            Self::Transaction(_) => None,
            Self::TransactionPool { pool, .. } => Some(pool),
        }
    }

    pub fn as_transaction(&self) -> Option<&'a str> {
        match self {
            Self::Transaction(id) => Some(id),
            Self::TransactionPool { id, .. } => Some(id),
            Self::Pool(_) => None,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Pool(_) => "pool",
            Self::Transaction(_) | Self::TransactionPool { .. } => "transaction",
        }
    }

    pub fn query_rows(&self, name: &str) -> Result<Vec<Value>, String> {
        match self {
            Self::Pool(pool) => pool.query_rows(name),
            Self::Transaction(_) => Err(format!(
                "query rows not available in transaction for {name}"
            )),
            Self::TransactionPool { pool, .. } => pool.query_rows(name),
        }
    }

    pub fn query_rows_as<T: DeserializeOwned>(&self, name: &str) -> Result<Vec<T>, String> {
        match self {
            Self::Pool(pool) => pool.query_rows_as(name),
            Self::Transaction(_) => Err(format!(
                "query rows not available in transaction for {name}"
            )),
            Self::TransactionPool { pool, .. } => pool.query_rows_as(name),
        }
    }

    pub fn query_rows_for(&self, key: QueryKey) -> Result<Vec<Value>, String> {
        self.query_rows(key.as_str())
    }

    pub fn query_rows_as_for<T: DeserializeOwned>(&self, key: QueryKey) -> Result<Vec<T>, String> {
        self.query_rows_as(key.as_str())
    }

    pub fn mutate_rows_as_for<T, R, F>(&self, key: QueryKey, f: F) -> Result<R, String>
    where
        T: DeserializeOwned + serde::Serialize,
        F: FnOnce(&mut Vec<T>) -> Result<R, String>,
    {
        match self {
            Self::Pool(pool) => pool.mutate_rows_as_for(key, f),
            Self::Transaction(_) => Err(format!(
                "row mutation not available in transaction for {}",
                key.as_str()
            )),
            Self::TransactionPool { pool, .. } => pool.mutate_rows_as_for(key, f),
        }
    }

    pub fn replace_rows_as_for<T: serde::Serialize>(
        &self,
        key: QueryKey,
        rows: Vec<T>,
    ) -> Result<(), String> {
        match self {
            Self::Pool(pool) => pool.replace_rows_as(key.as_str(), rows),
            Self::Transaction(_) => Err(format!(
                "row replacement not available in transaction for {}",
                key.as_str()
            )),
            Self::TransactionPool { pool, .. } => pool.replace_rows_as(key.as_str(), rows),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DatabaseDialect, DbPools, InMemoryQueryStore, QueryKey};
    use serde_json::json;

    #[test]
    fn executor_reports_variant() {
        let pools = DbPools::new("sqlite://db".into(), None, DatabaseDialect::Sqlite);
        let exec = DbExecutor::Pool(&pools);
        assert_eq!(exec.label(), "pool");
        assert!(exec.as_pool().is_some());
        let pools = pools.with_query_store(
            InMemoryQueryStore::default().with_rows("models.list", vec![json!({"id": 1})]),
        );
        let exec = DbExecutor::Pool(&pools);
        assert_eq!(exec.query_rows("models.list").unwrap().len(), 1);
        let typed = exec
            .query_rows_as::<std::collections::BTreeMap<String, serde_json::Value>>("models.list")
            .unwrap();
        assert_eq!(typed[0]["id"], 1);
        let typed_with_key = exec
            .query_rows_as_for::<std::collections::BTreeMap<String, serde_json::Value>>(
                QueryKey::new("models.list"),
            )
            .unwrap();
        assert_eq!(typed_with_key[0]["id"], 1);
        let count = exec
            .mutate_rows_as_for::<std::collections::BTreeMap<String, serde_json::Value>, _, _>(
                QueryKey::new("models.list"),
                |rows| {
                    rows.push(std::collections::BTreeMap::from([(
                        "id".to_string(),
                        serde_json::Value::from(2),
                    )]));
                    Ok(rows.len())
                },
            )
            .unwrap();
        assert_eq!(count, 2);

        exec.replace_rows_as_for(
            QueryKey::new("models.list"),
            vec![std::collections::BTreeMap::from([(
                "id".to_string(),
                serde_json::Value::from(3),
            )])],
        )
        .unwrap();
        let replaced = exec
            .query_rows_as_for::<std::collections::BTreeMap<String, serde_json::Value>>(
                QueryKey::new("models.list"),
            )
            .unwrap();
        assert_eq!(replaced[0]["id"], 3);

        let tx = DbExecutor::Transaction("tx-1");
        assert_eq!(tx.label(), "transaction");
        assert_eq!(tx.as_transaction(), Some("tx-1"));
        assert!(tx.query_rows("models.list").is_err());
        assert!(
            tx.replace_rows_as_for(
                QueryKey::new("models.list"),
                vec![std::collections::BTreeMap::from([(
                    "id".to_string(),
                    serde_json::Value::from(1),
                )])]
            )
            .is_err()
        );
        assert!(
            tx.mutate_rows_as_for::<std::collections::BTreeMap<String, serde_json::Value>, _, _>(
                QueryKey::new("models.list"),
                |_| Ok(0),
            )
            .is_err()
        );

        let tx_pool = DbExecutor::TransactionPool {
            id: "tx-2",
            pool: &pools,
        };
        assert_eq!(tx_pool.label(), "transaction");
        assert_eq!(tx_pool.as_transaction(), Some("tx-2"));
        assert!(tx_pool.as_pool().is_some());
        assert_eq!(tx_pool.query_rows("models.list").unwrap().len(), 1);
        tx_pool
            .replace_rows_as_for(
                QueryKey::new("models.list"),
                vec![std::collections::BTreeMap::from([(
                    "id".to_string(),
                    serde_json::Value::from(4),
                )])],
            )
            .unwrap();
        let rows = tx_pool
            .query_rows_as_for::<std::collections::BTreeMap<String, serde_json::Value>>(
                QueryKey::new("models.list"),
            )
            .unwrap();
        assert_eq!(rows[0]["id"], 4);
    }
}
