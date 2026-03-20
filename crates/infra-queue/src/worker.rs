use crate::WorkerSchedule;
use async_trait::async_trait;
use kernel::AppResult;

#[async_trait]
pub trait WorkerJob: Send + Sync {
    fn name(&self) -> &'static str;

    fn schedule(&self) -> WorkerSchedule {
        WorkerSchedule::default()
    }

    async fn run_once(&self) -> AppResult<()>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkerDescriptor {
    pub name: &'static str,
    pub enabled: bool,
    pub interval_secs: u64,
}

impl WorkerDescriptor {
    pub fn from_job(job: &dyn WorkerJob) -> Self {
        let schedule = job.schedule();
        Self {
            name: job.name(),
            enabled: schedule.enabled,
            interval_secs: schedule.interval.as_secs(),
        }
    }
}
