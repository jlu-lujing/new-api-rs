use async_trait::async_trait;
use kernel::{AppResult, ChannelId};

use crate::types::ChannelSnapshot;

#[async_trait]
pub trait ChannelRepository: Send + Sync {
    async fn find_by_id(&self, channel_id: ChannelId) -> AppResult<Option<ChannelSnapshot>>;
    async fn list_enabled(&self) -> AppResult<Vec<ChannelSnapshot>>;
    async fn list_by_model(&self, model: &str) -> AppResult<Vec<ChannelSnapshot>>;
}

#[async_trait]
pub trait AbilityRepository: Send + Sync {
    async fn list_available_groups(&self, model: &str) -> AppResult<Vec<String>>;
}
