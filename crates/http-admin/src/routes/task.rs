use crate::AdminState;
use axum::{
    extract::{Query, State},
    http::HeaderMap,
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};

use super::auth::session_from_headers;
use super::common::ok;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct TaskRecord {
    id: i64,
    user_id: i64,
    username: String,
    platform: String,
    task_id: String,
    status: String,
    action: String,
    channel_id: String,
    created_at: i64,
}

#[derive(Debug, Deserialize)]
pub(crate) struct TaskListQuery {
    p: Option<usize>,
    page_size: Option<usize>,
    task_id: Option<String>,
    channel_id: Option<String>,
    status: Option<String>,
    action: Option<String>,
    platform: Option<String>,
    start_timestamp: Option<i64>,
    end_timestamp: Option<i64>,
}

pub async fn list_tasks(
    State(state): State<AdminState>,
    Query(query): Query<TaskListQuery>,
) -> Response {
    list_tasks_inner(&state, query, None)
}

pub async fn list_self_tasks(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Query(query): Query<TaskListQuery>,
) -> Response {
    let user_id = session_from_headers(&headers).map(|session| session.actor_id);
    list_tasks_inner(&state, query, user_id)
}

fn list_tasks_inner(state: &AdminState, query: TaskListQuery, user_id: Option<i64>) -> Response {
    let page = query.p.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).max(1);
    let rows = load_tasks(state)
        .unwrap_or_default()
        .into_iter()
        .filter(|row| user_id.is_none_or(|id| row.user_id == id))
        .filter(|row| {
            query
                .task_id
                .as_ref()
                .is_none_or(|task_id| row.task_id.contains(task_id))
        })
        .filter(|row| {
            query
                .channel_id
                .as_ref()
                .is_none_or(|channel_id| row.channel_id == *channel_id)
        })
        .filter(|row| {
            query
                .status
                .as_ref()
                .is_none_or(|status| row.status == *status)
        })
        .filter(|row| {
            query
                .action
                .as_ref()
                .is_none_or(|action| row.action == *action)
        })
        .filter(|row| {
            query
                .platform
                .as_ref()
                .is_none_or(|platform| row.platform == *platform)
        })
        .filter(|row| {
            query
                .start_timestamp
                .is_none_or(|start| row.created_at >= start)
        })
        .filter(|row| query.end_timestamp.is_none_or(|end| row.created_at <= end))
        .collect::<Vec<_>>();
    let total = rows.len();
    let start = (page - 1) * page_size;
    let items = rows
        .into_iter()
        .skip(start)
        .take(page_size)
        .collect::<Vec<_>>();
    ok(serde_json::json!({
        "items": items,
        "total": total,
        "page": page,
        "page_size": page_size
    }))
    .into_response()
}

fn load_tasks(state: &AdminState) -> Result<Vec<TaskRecord>, String> {
    let Some(pools) = &state.db_pools else {
        return Ok(vec![]);
    };
    crate::db_support::load_rows(pools, crate::db_queries::ADMIN_TASKS_LIST_QUERY)
}
