use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskState {
    NotStarted,
    Submitted,
    Running,
    Succeeded,
    Failed,
    Cancelled,
}

impl TaskState {
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            TaskState::Succeeded | TaskState::Failed | TaskState::Cancelled
        )
    }

    pub fn can_transition_to(self, next: TaskState) -> bool {
        use TaskState::*;
        match (self, next) {
            (NotStarted, Submitted | Cancelled) => true,
            (Submitted, Running | Failed | Cancelled) => true,
            (Running, Succeeded | Failed | Cancelled) => true,
            (Succeeded | Failed | Cancelled, _) => false,
            (current, next) if current == next => true,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskPlatform {
    Suno,
    Midjourney,
    Video,
    Other,
}

impl TaskPlatform {
    pub fn as_str(self) -> &'static str {
        match self {
            TaskPlatform::Suno => "suno",
            TaskPlatform::Midjourney => "midjourney",
            TaskPlatform::Video => "video",
            TaskPlatform::Other => "other",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskRecord {
    pub task_id: i64,
    pub platform: TaskPlatform,
    pub state: TaskState,
    pub upstream_id: Option<String>,
    pub message: Option<String>,
}

impl TaskRecord {
    pub fn new(task_id: i64, platform: TaskPlatform) -> Self {
        Self {
            task_id,
            platform,
            state: TaskState::NotStarted,
            upstream_id: None,
            message: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_state_helper_works() {
        assert!(TaskState::Succeeded.is_terminal());
        assert!(TaskState::Failed.is_terminal());
        assert!(!TaskState::Running.is_terminal());
    }

    #[test]
    fn transition_rules_are_guarded() {
        assert!(TaskState::NotStarted.can_transition_to(TaskState::Submitted));
        assert!(TaskState::Running.can_transition_to(TaskState::Succeeded));
        assert!(!TaskState::Succeeded.can_transition_to(TaskState::Running));
    }
}
