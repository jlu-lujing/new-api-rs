use crate::{
    TaskCreateCommand, TaskPollCommand, TaskRecord, TaskRepository, TaskState,
    TaskUpdateCommand,
};

#[derive(Default)]
pub struct TaskService;

impl TaskService {
    pub async fn create_task<R: TaskRepository + ?Sized>(
        &self,
        repo: &R,
        command: TaskCreateCommand,
    ) -> Result<(), String> {
        let mut task = TaskRecord::new(command.task_id, command.platform);
        task.upstream_id = command.upstream_id;
        task.message = command.message;
        repo.create(task).await
    }

    pub async fn apply_update<R: TaskRepository + ?Sized>(
        &self,
        repo: &R,
        update: TaskUpdateCommand,
    ) -> Result<(), String> {
        let current = repo
            .find_by_id(update.task_id)
            .await?
            .ok_or_else(|| format!("task {} not found", update.task_id))?;
        if !current.state.can_transition_to(update.next_state) {
            return Err(format!(
                "invalid task transition: {:?} -> {:?}",
                current.state, update.next_state
            ));
        }
        repo.update_state(
            update.task_id,
            update.next_state,
            update.message.as_deref(),
        )
            .await
    }
}

#[derive(Default)]
pub struct TaskPollingService;

impl TaskPollingService {
    pub async fn poll_candidates<R: TaskRepository + ?Sized>(
        &self,
        repo: &R,
        command: TaskPollCommand,
    ) -> Result<Vec<TaskRecord>, String> {
        repo.list_unfinished(command.platform, command.limit).await
    }

    pub async fn mark_failed<R: TaskRepository + ?Sized>(
        &self,
        repo: &R,
        task_id: i64,
        reason: Option<&str>,
    ) -> Result<(), String> {
        repo.update_state(task_id, TaskState::Failed, reason).await
    }

    pub async fn mark_succeeded<R: TaskRepository + ?Sized>(
        &self,
        repo: &R,
        task_id: i64,
        message: Option<&str>,
    ) -> Result<(), String> {
        repo.update_state(task_id, TaskState::Succeeded, message).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TaskPlatform;
    use async_trait::async_trait;
    use std::collections::HashMap;
    use std::sync::Arc;
    use tokio::sync::RwLock;

    #[derive(Clone, Default)]
    struct MemoryRepo {
        tasks: Arc<RwLock<HashMap<i64, TaskRecord>>>,
    }

    #[async_trait]
    impl TaskRepository for MemoryRepo {
        async fn create(&self, task: TaskRecord) -> Result<(), String> {
            self.tasks.write().await.insert(task.task_id, task);
            Ok(())
        }

        async fn find_by_id(&self, task_id: i64) -> Result<Option<TaskRecord>, String> {
            Ok(self.tasks.read().await.get(&task_id).cloned())
        }

        async fn update_state(
            &self,
            task_id: i64,
            next_state: TaskState,
            message: Option<&str>,
        ) -> Result<(), String> {
            let mut guard = self.tasks.write().await;
            let task = guard
                .get_mut(&task_id)
                .ok_or_else(|| format!("task {} not found", task_id))?;
            task.state = next_state;
            task.message = message.map(|value| value.to_string());
            Ok(())
        }

        async fn list_unfinished(
            &self,
            platform: TaskPlatform,
            limit: usize,
        ) -> Result<Vec<TaskRecord>, String> {
            Ok(self
                .tasks
                .read()
                .await
                .values()
                .filter(|task| task.platform == platform && !task.state.is_terminal())
                .take(limit)
                .cloned()
                .collect())
        }
    }

    #[async_trait]
    impl crate::MidjourneyRepository for MemoryRepo {
        async fn update_progress(&self, task_id: i64, progress: &str) -> Result<(), String> {
            self.update_state(task_id, TaskState::Running, Some(progress)).await
        }
    }

    #[tokio::test]
    async fn task_service_creates_and_updates_tasks() {
        let repo = MemoryRepo::default();
        let service = TaskService;
        service
            .create_task(
                &repo,
                TaskCreateCommand {
                    task_id: 1,
                    platform: TaskPlatform::Suno,
                    upstream_id: Some("up-1".into()),
                    message: Some("created".into()),
                },
            )
            .await
            .unwrap();
        service
            .apply_update(
                &repo,
                TaskUpdateCommand {
                    task_id: 1,
                    next_state: TaskState::Submitted,
                    message: Some("submitted".into()),
                },
            )
            .await
            .unwrap();
        let task = repo.find_by_id(1).await.unwrap().unwrap();
        assert_eq!(task.state, TaskState::Submitted);
        assert_eq!(task.upstream_id.as_deref(), Some("up-1"));
    }

    #[tokio::test]
    async fn invalid_transition_is_rejected() {
        let repo = MemoryRepo::default();
        let service = TaskService;
        repo.create(TaskRecord {
            task_id: 2,
            platform: TaskPlatform::Video,
            state: TaskState::Succeeded,
            upstream_id: None,
            message: None,
        })
        .await
        .unwrap();
        let result = service
            .apply_update(
                &repo,
                TaskUpdateCommand {
                    task_id: 2,
                    next_state: TaskState::Running,
                    message: None,
                },
            )
            .await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn polling_service_filters_unfinished_tasks() {
        let repo = MemoryRepo::default();
        repo.create(TaskRecord {
            task_id: 3,
            platform: TaskPlatform::Suno,
            state: TaskState::Running,
            upstream_id: None,
            message: None,
        })
        .await
        .unwrap();
        repo.create(TaskRecord {
            task_id: 4,
            platform: TaskPlatform::Suno,
            state: TaskState::Succeeded,
            upstream_id: None,
            message: None,
        })
        .await
        .unwrap();

        let polling = TaskPollingService;
        let tasks = polling
            .poll_candidates(
                &repo,
                TaskPollCommand {
                    platform: TaskPlatform::Suno,
                    limit: 10,
                },
            )
            .await
            .unwrap();
        assert_eq!(tasks.len(), 1);
        assert_eq!(tasks[0].task_id, 3);
    }
}
