use kernel::ChannelId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SelectionPolicy {
    pub user_group: Option<String>,
    pub using_group: Option<String>,
    pub auto_groups: Vec<String>,
    pub cross_group_retry: bool,
    pub max_retry: u32,
    pub specific_channel_id: Option<ChannelId>,
    pub target_model: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RetryState {
    pub attempt: u32,
    pub current_group_index: usize,
    pub current_priority_retry: u32,
    pub selected_auto_group: Option<String>,
    pub reset_next_attempt: bool,
    pub affinity_skip_retry: bool,
}
