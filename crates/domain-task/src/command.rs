use crate::{TaskPlatform, TaskState};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskUpdateCommand {
    pub task_id: i64,
    pub next_state: TaskState,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskCreateCommand {
    pub task_id: i64,
    pub platform: TaskPlatform,
    pub upstream_id: Option<String>,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskPollCommand {
    pub platform: TaskPlatform,
    pub limit: usize,
}
