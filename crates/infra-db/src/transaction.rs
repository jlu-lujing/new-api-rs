use crate::DbExecutor;
use async_trait::async_trait;
use kernel::AppResult;

#[async_trait]
pub trait TransactionRunner: Send + Sync {
    async fn run_in_transaction<T, F>(&self, f: F) -> AppResult<T>
    where
        T: Send + 'static,
        F: Send + FnOnce(DbExecutor<'_>) -> AppResult<T> + 'static;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct InMemoryTransactionRunner;

#[async_trait]
impl TransactionRunner for InMemoryTransactionRunner {
    async fn run_in_transaction<T, F>(&self, f: F) -> AppResult<T>
    where
        T: Send + 'static,
        F: Send + FnOnce(DbExecutor<'_>) -> AppResult<T> + 'static,
    {
        f(DbExecutor::Transaction("in-memory-tx"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn in_memory_runner_executes_closure() {
        let runner = InMemoryTransactionRunner;
        let result = runner
            .run_in_transaction(|executor| {
                assert_eq!(executor.label(), "transaction");
                Ok::<_, kernel::AppError>(42)
            })
            .await
            .unwrap();
        assert_eq!(result, 42);
    }
}
