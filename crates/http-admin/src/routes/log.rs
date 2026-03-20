use axum::Json;
use serde::Serialize;

use super::common::ApiEnvelope;

#[derive(Debug, Serialize)]
pub(crate) struct LogItem {
    id: i64,
    model: &'static str,
    user: &'static str,
    quota: i64,
    status: &'static str,
}

#[derive(Debug, Serialize)]
pub(crate) struct LogListData {
    items: Vec<LogItem>,
    page: usize,
    total: usize,
    page_size: usize,
}

pub async fn list_logs() -> Json<ApiEnvelope<LogListData>> {
    let items = vec![
        LogItem {
            id: 1,
            model: "gpt-4.1",
            user: "root",
            quota: 42,
            status: "success",
        },
        LogItem {
            id: 2,
            model: "claude-3-7-sonnet",
            user: "root",
            quota: 18,
            status: "success",
        },
    ];
    Json(ApiEnvelope::ok(LogListData {
        total: items.len(),
        items,
        page: 0,
        page_size: 20,
    }))
}
