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
    list_mj_inner(&state, query, None).await
}

pub async fn list_self_mj(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Query(query): Query<MjListQuery>,
) -> Response {
    let user_id = session_from_headers(&headers).map(|session| session.actor_id);
    list_mj_inner(&state, query, user_id).await
}

async fn list_mj_inner(state: &AdminState, query: MjListQuery, user_id: Option<i64>) -> Response {
    let page = query.p.unwrap_or(1);
    let page_size = query.page_size.unwrap_or(20);
    let page = match or_internal(
        AdminReadService
            .list_mj_views_filtered(
                state,
                user_id,
                query.mj_id.as_deref(),
                query.channel_id.as_deref(),
                query.start_timestamp,
                query.end_timestamp,
                page,
                page_size,
            )
            .await,
        "mj repository failure",
    ) {
        Ok(page) => page,
        Err(response) => return response,
    };
    ok(page).into_response()
}
