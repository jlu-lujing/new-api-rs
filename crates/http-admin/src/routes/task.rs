use crate::AdminState;
use crate::admin_service::AdminReadService;
use axum::{
    extract::{Query, State},
    http::HeaderMap,
    response::{IntoResponse, Response},
};
use serde::Deserialize;

use super::auth::session_from_headers;
use super::common::{ok, or_internal};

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
    list_tasks_inner(&state, query, None).await
}

pub async fn list_self_tasks(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Query(query): Query<TaskListQuery>,
) -> Response {
    let user_id = session_from_headers(&headers).map(|session| session.actor_id);
    list_tasks_inner(&state, query, user_id).await
}

async fn list_tasks_inner(
    state: &AdminState,
    query: TaskListQuery,
    user_id: Option<i64>,
) -> Response {
    let page = query.p.unwrap_or(1);
    let page_size = query.page_size.unwrap_or(20);
    let page = match or_internal(
        AdminReadService
            .list_task_views_filtered(
                state,
                user_id,
                query.task_id.as_deref(),
                query.channel_id.as_deref(),
                query.status.as_deref(),
                query.action.as_deref(),
                query.platform.as_deref(),
                query.start_timestamp,
                query.end_timestamp,
                page,
                page_size,
            )
            .await,
        "task repository failure",
    ) {
        Ok(page) => page,
        Err(response) => return response,
    };
    ok(page).into_response()
}
