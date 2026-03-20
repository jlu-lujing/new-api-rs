use crate::WorkerRegistry;
use kernel::AppResult;

#[derive(Debug, Default, Clone, Copy)]
pub struct SequentialWorkerRunner;

impl SequentialWorkerRunner {
    pub async fn run_enabled(&self, registry: &WorkerRegistry) -> AppResult<Vec<&'static str>> {
        let mut executed = Vec::new();
        for job in registry.jobs() {
            if !job.schedule().enabled {
                continue;
            }
            job.run_once().await?;
            executed.push(job.name());
        }
        Ok(executed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{WorkerJob, WorkerSchedule, registry::WorkerRegistry};
    use async_trait::async_trait;
    use kernel::{AppError, AppResult};
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    use std::time::Duration;

    struct CountingJob {
        name: &'static str,
        calls: Arc<AtomicUsize>,
        enabled: bool,
    }

    #[async_trait]
    impl WorkerJob for CountingJob {
        fn name(&self) -> &'static str {
            self.name
        }

        fn schedule(&self) -> WorkerSchedule {
            if self.enabled {
                WorkerSchedule::every(Duration::from_secs(1))
            } else {
                WorkerSchedule::disabled()
            }
        }

        async fn run_once(&self) -> AppResult<()> {
            self.calls.fetch_add(1, Ordering::Relaxed);
            Ok(())
        }
    }

    struct FailingJob;

    #[async_trait]
    impl WorkerJob for FailingJob {
        fn name(&self) -> &'static str {
            "failing"
        }

        async fn run_once(&self) -> AppResult<()> {
            Err(AppError::Unavailable("boom".into()))
        }
    }

    #[tokio::test]
    async fn runner_executes_only_enabled_jobs() {
        let calls = Arc::new(AtomicUsize::new(0));
        let mut registry = WorkerRegistry::new();
        registry.register(Arc::new(CountingJob {
            name: "enabled",
            calls: Arc::clone(&calls),
            enabled: true,
        }));
        registry.register(Arc::new(CountingJob {
            name: "disabled",
            calls: Arc::clone(&calls),
            enabled: false,
        }));

        let runner = SequentialWorkerRunner;
        let executed = runner.run_enabled(&registry).await.unwrap();
        assert_eq!(executed, vec!["enabled"]);
        assert_eq!(calls.load(Ordering::Relaxed), 1);
    }

    #[tokio::test]
    async fn runner_propagates_job_errors() {
        let mut registry = WorkerRegistry::new();
        registry.register(Arc::new(FailingJob));
        let runner = SequentialWorkerRunner;
        assert!(runner.run_enabled(&registry).await.is_err());
    }
}
