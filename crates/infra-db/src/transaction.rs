use crate::{DbExecutor, DbPools};
use async_trait::async_trait;
use kernel::AppResult;

#[async_trait]
pub trait TransactionRunner: Send + Sync {
    async fn run_in_transaction<T, F>(&self, f: F) -> AppResult<T>
    where
        T: Send + 'static,
        F: Send + FnOnce(DbExecutor<'_>) -> AppResult<T> + 'static;
}

#[derive(Debug, Default, Clone)]
pub struct InMemoryTransactionRunner {
    pools: Option<DbPools>,
}

impl InMemoryTransactionRunner {
    pub fn with_pools(pools: DbPools) -> Self {
        Self { pools: Some(pools) }
    }
}

#[async_trait]
impl TransactionRunner for InMemoryTransactionRunner {
    async fn run_in_transaction<T, F>(&self, f: F) -> AppResult<T>
    where
        T: Send + 'static,
        F: Send + FnOnce(DbExecutor<'_>) -> AppResult<T> + 'static,
    {
        match &self.pools {
            Some(pools) => f(DbExecutor::TransactionPool {
                id: "in-memory-tx",
                pool: pools,
            }),
            None => f(DbExecutor::Transaction("in-memory-tx")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DbPools, InMemoryQueryStore, QueryKey};
    use serde_json::{Value, json};
    use std::collections::BTreeMap;

    #[tokio::test]
    async fn in_memory_runner_executes_closure() {
        let runner = InMemoryTransactionRunner::default();
        let result = runner
            .run_in_transaction(|executor| {
                assert_eq!(executor.label(), "transaction");
                Ok::<_, kernel::AppError>(42)
            })
            .await
            .unwrap();
        assert_eq!(result, 42);
    }

    #[tokio::test]
    async fn in_memory_runner_with_pools_supports_transactional_row_access() {
        let pools = DbPools::default().with_query_store(
            InMemoryQueryStore::default().with_rows("admin.test", vec![json!({"id": 1})]),
        );
        let runner = InMemoryTransactionRunner::with_pools(pools);
        let result = runner
            .run_in_transaction(|executor| {
                assert_eq!(executor.label(), "transaction");
                assert_eq!(executor.as_transaction(), Some("in-memory-tx"));
                assert!(executor.as_pool().is_some());

                let rows = executor
                    .query_rows_as_for::<BTreeMap<String, Value>>(QueryKey::new("admin.test"))
                    .map_err(kernel::AppError::Internal)?;
                assert_eq!(rows[0]["id"], 1);

                executor
                    .replace_rows_as_for(
                        QueryKey::new("admin.test"),
                        vec![BTreeMap::from([("id".to_string(), Value::from(2))])],
                    )
                    .map_err(kernel::AppError::Internal)?;

                let rows = executor
                    .query_rows_as_for::<BTreeMap<String, Value>>(QueryKey::new("admin.test"))
                    .map_err(kernel::AppError::Internal)?;
                Ok::<_, kernel::AppError>(rows[0]["id"].as_i64().unwrap())
            })
            .await
            .unwrap();
        assert_eq!(result, 2);
    }
}
