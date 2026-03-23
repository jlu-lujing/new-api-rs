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
struct MjRecord {
    id: i64,
    user_id: i64,
    mj_id: String,
    channel_id: String,
    image_url: String,
    progress: String,
    status: String,
    created_at: i64,
}

#[derive(Debug, Deserialize)]
pub(crate) struct MjListQuery {
    p: Option<usize>,
    page_size: Option<usize>,
    mj_id: Option<String>,
    channel_id: Option<String>,
    start_timestamp: Option<i64>,
    end_timestamp: Option<i64>,
}

pub async fn list_mj(
    State(state): State<AdminState>,
    Query(query): Query<MjListQuery>,
) -> Response {
    list_mj_inner(&state, query, None)
}

pub async fn list_self_mj(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Query(query): Query<MjListQuery>,
) -> Response {
    let user_id = session_from_headers(&headers).map(|session| session.actor_id);
    list_mj_inner(&state, query, user_id)
}

fn list_mj_inner(state: &AdminState, query: MjListQuery, user_id: Option<i64>) -> Response {
    let page = query.p.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).max(1);
    let rows = load_mj(state)
        .unwrap_or_default()
        .into_iter()
        .filter(|row| user_id.is_none_or(|id| row.user_id == id))
        .filter(|row| {
            query
                .mj_id
                .as_ref()
                .is_none_or(|mj_id| row.mj_id.contains(mj_id))
        })
        .filter(|row| {
            query
                .channel_id
                .as_ref()
                .is_none_or(|channel_id| row.channel_id == *channel_id)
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

fn load_mj(state: &AdminState) -> Result<Vec<MjRecord>, String> {
    let Some(pools) = &state.db_pools else {
        return Ok(vec![]);
    };
    crate::db_support::load_rows(pools, crate::db_queries::ADMIN_MJ_LIST_QUERY)
}
