use domain_channel::{RetryState, SelectedChannel};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RelayAttempt {
    pub retry: RetryState,
    pub selected_channel: Option<SelectedChannel>,
}

impl RelayAttempt {
    pub fn with_selected_channel(mut self, selected_channel: Option<SelectedChannel>) -> Self {
        self.selected_channel = selected_channel;
        self
    }
}
