use crate::AdminState;
use crate::admin_service::AdminReadService;
use axum::extract::State;
use axum::Json;
use serde::Serialize;

use super::common::ApiEnvelope;

#[derive(Debug, Serialize)]
pub(crate) struct LogItem {
    id: i64,
    model: String,
    user: String,
    quota: i64,
    status: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct LogListData {
    items: Vec<LogItem>,
    page: usize,
    total: usize,
    page_size: usize,
}

pub async fn list_logs(State(state): State<AdminState>) -> Json<ApiEnvelope<LogListData>> {
    let items = AdminReadService
        .list_log_views(&state)
        .await
        .unwrap_or_default()
        .into_iter()
        .map(LogItem::from)
        .collect::<Vec<_>>();
    Json(ApiEnvelope::ok(LogListData {
        total: items.len(),
        items,
        page: 0,
        page_size: 20,
    }))
}

impl From<crate::admin_service::AdminLogView> for LogItem {
    fn from(value: crate::admin_service::AdminLogView) -> Self {
        Self {
            id: value.id,
            model: value.model,
            user: value.user,
            quota: value.quota,
            status: value.status,
        }
    }
}
