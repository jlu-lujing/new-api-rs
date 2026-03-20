use crate::{WorkerDescriptor, WorkerJob};
use std::sync::Arc;

#[derive(Default)]
pub struct WorkerRegistry {
    jobs: Vec<Arc<dyn WorkerJob>>,
}

impl WorkerRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, job: Arc<dyn WorkerJob>) {
        self.jobs.push(job);
    }

    pub fn jobs(&self) -> &[Arc<dyn WorkerJob>] {
        &self.jobs
    }

    pub fn is_empty(&self) -> bool {
        self.jobs.is_empty()
    }

    pub fn len(&self) -> usize {
        self.jobs.len()
    }

    pub fn descriptors(&self) -> Vec<WorkerDescriptor> {
        self.jobs
            .iter()
            .map(|job| WorkerDescriptor::from_job(job.as_ref()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use kernel::AppResult;

    struct DummyJob;

    #[async_trait]
    impl WorkerJob for DummyJob {
        fn name(&self) -> &'static str {
            "dummy"
        }

        async fn run_once(&self) -> AppResult<()> {
            Ok(())
        }
    }

    #[test]
    fn registry_exposes_descriptors() {
        let mut registry = WorkerRegistry::new();
        registry.register(Arc::new(DummyJob));
        assert_eq!(registry.len(), 1);
        assert_eq!(registry.descriptors()[0].name, "dummy");
    }
}
