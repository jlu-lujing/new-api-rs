use axum::Json;
use serde::{Deserialize, Serialize};

use super::common::ApiEnvelope;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct ChannelItem {
    id: i64,
    name: String,
    group: String,
    status: String,
    models: Vec<String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct ChannelListData {
    items: Vec<ChannelItem>,
    page: usize,
    total: usize,
    page_size: usize,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ChannelMutation {
    id: Option<i64>,
    name: String,
    group: String,
    models: Vec<String>,
}

pub async fn list_channels() -> Json<ApiEnvelope<ChannelListData>> {
    let items = stub_channels();
    Json(ApiEnvelope::ok(ChannelListData {
        total: items.len(),
        items,
        page: 0,
        page_size: 20,
    }))
}

pub async fn create_channel(Json(body): Json<ChannelMutation>) -> Json<ApiEnvelope<ChannelItem>> {
    Json(ApiEnvelope::with_message(
        "created",
        ChannelItem {
            id: body.id.unwrap_or(100),
            name: body.name,
            group: body.group,
            status: "enabled".into(),
            models: body.models,
        },
    ))
}

pub async fn update_channel(Json(body): Json<ChannelMutation>) -> Json<ApiEnvelope<ChannelItem>> {
    Json(ApiEnvelope::with_message(
        "updated",
        ChannelItem {
            id: body.id.unwrap_or(1),
            name: body.name,
            group: body.group,
            status: "enabled".into(),
            models: body.models,
        },
    ))
}

fn stub_channels() -> Vec<ChannelItem> {
    vec![
        ChannelItem {
            id: 1,
            name: "openai-primary".into(),
            group: "default".into(),
            status: "enabled".into(),
            models: vec!["gpt-4.1".into(), "gpt-4o".into()],
        },
        ChannelItem {
            id: 2,
            name: "anthropic-fallback".into(),
            group: "fallback".into(),
            status: "enabled".into(),
            models: vec!["claude-3-7-sonnet".into()],
        },
    ]
}
