use crate::{TaskPlatform, TaskRecord, TaskState};
use async_trait::async_trait;

#[async_trait]
pub trait TaskRepository: Send + Sync {
    async fn create(&self, task: TaskRecord) -> Result<(), String>;

    async fn find_by_id(&self, task_id: i64) -> Result<Option<TaskRecord>, String>;

    async fn update_state(
        &self,
        task_id: i64,
        next_state: TaskState,
        message: Option<&str>,
    ) -> Result<(), String>;

    async fn list_unfinished(
        &self,
        platform: TaskPlatform,
        limit: usize,
    ) -> Result<Vec<TaskRecord>, String>;
}

#[async_trait]
pub trait MidjourneyRepository: Send + Sync {
    async fn update_progress(&self, task_id: i64, progress: &str) -> Result<(), String>;
}
