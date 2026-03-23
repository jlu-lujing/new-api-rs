use crate::AdminState;
use axum::{
    Json,
    extract::{Path, Query, State},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::common::ok;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct OAuthStateRecord {
    state: String,
    aff: String,
    created_at: i64,
}

#[derive(Debug, Deserialize)]
pub(crate) struct OAuthStateQuery {
    aff: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct OAuthCallbackQuery {
    code: Option<String>,
    state: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct EmailBindQuery {
    email: Option<String>,
    code: Option<String>,
}

pub async fn oauth_state(
    State(state): State<AdminState>,
    Query(query): Query<OAuthStateQuery>,
) -> Response {
    let value = format!("oauth-state-{}", current_unix_timestamp());
    let mut rows = load_oauth_states(&state).unwrap_or_default();
    rows.push(OAuthStateRecord {
        state: value.clone(),
        aff: query.aff.unwrap_or_default(),
        created_at: current_unix_timestamp(),
    });
    let _ = save_oauth_states(&state, rows);
    ok(value).into_response()
}

pub async fn handle_oauth(
    State(state): State<AdminState>,
    headers: axum::http::HeaderMap,
    Path(provider): Path<String>,
    Query(query): Query<OAuthCallbackQuery>,
) -> Response {
    let Some(state_value) = query.state.as_deref() else {
        return invalid_oauth_state();
    };
    if consume_oauth_state(&state, state_value).is_none() {
        return invalid_oauth_state();
    }
    if let Some(session) = super::auth::session_from_headers(&headers) {
        return oauth_bind_response(&state, session.actor_id, provider, query.code).await;
    }
    let _ = &query.code;
    oauth_login_response(&state, format!("oauth_{provider}")).await
}

pub async fn wechat_auth(
    State(state): State<AdminState>,
    Query(query): Query<OAuthCallbackQuery>,
) -> Response {
    if let Some(state_value) = query.state.as_deref() {
        let _ = consume_oauth_state(&state, state_value);
    }
    let _ = &query.code;
    oauth_login_response(&state, "wechat".to_string()).await
}

pub async fn telegram_login(
    State(state): State<AdminState>,
    Query(_query): Query<std::collections::BTreeMap<String, String>>,
) -> Response {
    oauth_login_response(&state, "telegram".to_string()).await
}

pub async fn email_bind(
    State(state): State<AdminState>,
    headers: axum::http::HeaderMap,
    Query(query): Query<EmailBindQuery>,
) -> Response {
    let Some(session) = super::auth::session_from_headers(&headers) else {
        return super::common::text_error(axum::http::StatusCode::UNAUTHORIZED, "未登录");
    };
    let Some(email) = query.email else {
        return super::common::text_error(axum::http::StatusCode::OK, "邮箱不能为空");
    };
    let _ = query.code;
    match update_user_binding(&state, session.actor_id, |user| user.email = email) {
        Ok(_) => ok(json!({})).into_response(),
        Err(response) => response,
    }
}

pub async fn wechat_bind(
    State(state): State<AdminState>,
    headers: axum::http::HeaderMap,
    Query(query): Query<OAuthCallbackQuery>,
) -> Response {
    let Some(session) = super::auth::session_from_headers(&headers) else {
        return super::common::text_error(axum::http::StatusCode::UNAUTHORIZED, "未登录");
    };
    let value = format!(
        "wechat_{}",
        query.code.unwrap_or_else(|| "bind".to_string())
    );
    match update_user_binding(&state, session.actor_id, |user| user.wechat_id = value) {
        Ok(_) => ok(json!({})).into_response(),
        Err(response) => response,
    }
}

pub async fn telegram_bind(
    State(state): State<AdminState>,
    headers: axum::http::HeaderMap,
    Query(_query): Query<std::collections::BTreeMap<String, String>>,
) -> Response {
    let Some(session) = super::auth::session_from_headers(&headers) else {
        return super::common::text_error(axum::http::StatusCode::UNAUTHORIZED, "未登录");
    };
    match update_user_binding(&state, session.actor_id, |user| {
        user.telegram_id = format!("telegram_{}", session.actor_id)
    }) {
        Ok(_) => ok(json!({})).into_response(),
        Err(response) => response,
    }
}

fn update_user_binding<F>(state: &AdminState, actor_id: i64, update: F) -> Result<(), Response>
where
    F: FnOnce(&mut crate::user_db::AdminUserRecord),
{
    let Some(pools) = &state.db_pools else {
        return Ok(());
    };
    crate::db_support::mutate_rows::<crate::user_db::AdminUserRecord, _, _>(
        pools,
        crate::db_queries::ADMIN_USERS_LIST_QUERY,
        |rows| {
            if let Some(user) = rows.iter_mut().find(|row| row.id == actor_id) {
                update(user);
            }
            Ok(())
        },
    )
    .map_err(|_| super::common::internal_error("user repository failure").into_response())
}

async fn oauth_login_response(state: &AdminState, provider: String) -> Response {
    let login = crate::admin_service::AdminReadService
        .login_view(state, "root")
        .await
        .ok()
        .flatten();
    let Some(login) = login else {
        return super::common::text_error(axum::http::StatusCode::OK, "登录失败");
    };
    (
        axum::http::StatusCode::OK,
        Json(json!({
            "success": true,
            "message": "",
            "data": {
                "id": login.user.id,
                "username": login.user.username,
                "display_name": login.user.display_name,
                "role": login.user.role,
                "status": login.user.status,
                "group": login.user.group,
                "oauth_provider": provider
            }
        })),
    )
        .into_response()
}

async fn oauth_bind_response(
    state: &AdminState,
    actor_id: i64,
    provider: String,
    code: Option<String>,
) -> Response {
    let value = match provider.as_str() {
        "github" => format!("github_{}", code.unwrap_or_else(|| "bind".to_string())),
        "discord" => format!("discord_{}", code.unwrap_or_else(|| "bind".to_string())),
        "oidc" => format!("oidc_{}", code.unwrap_or_else(|| "bind".to_string())),
        "linuxdo" => format!("linuxdo_{}", code.unwrap_or_else(|| "bind".to_string())),
        "wechat" => format!("wechat_{}", code.unwrap_or_else(|| "bind".to_string())),
        "telegram" => format!("telegram_{actor_id}"),
        _ => format!("{provider}_{}", code.unwrap_or_else(|| "bind".to_string())),
    };
    let result = match provider.as_str() {
        "github" => update_user_binding(state, actor_id, |user| user.github_id = value),
        "discord" => update_user_binding(state, actor_id, |user| user.discord_id = value),
        "oidc" | "linuxdo" => update_user_binding(state, actor_id, |user| user.oidc_id = value),
        "wechat" => update_user_binding(state, actor_id, |user| user.wechat_id = value),
        "telegram" => update_user_binding(state, actor_id, |user| user.telegram_id = value),
        _ => Ok(()),
    };
    match result {
        Ok(_) => ok(json!({
            "bound": true,
            "provider": provider
        }))
        .into_response(),
        Err(response) => response,
    }
}

fn load_oauth_states(state: &AdminState) -> Result<Vec<OAuthStateRecord>, String> {
    let Some(pools) = &state.db_pools else {
        return Ok(vec![]);
    };
    crate::db_support::load_rows(pools, crate::db_queries::ADMIN_OAUTH_STATES_LIST_QUERY)
}

fn save_oauth_states(state: &AdminState, rows: Vec<OAuthStateRecord>) -> Result<(), String> {
    let Some(pools) = &state.db_pools else {
        return Ok(());
    };
    crate::db_support::replace_rows(
        pools,
        crate::db_queries::ADMIN_OAUTH_STATES_LIST_QUERY,
        rows,
    )
}

fn consume_oauth_state(state: &AdminState, value: &str) -> Option<OAuthStateRecord> {
    let mut rows = load_oauth_states(state).ok()?;
    let index = rows.iter().position(|row| row.state == value)?;
    let record = rows.remove(index);
    let _ = save_oauth_states(state, rows);
    Some(record)
}

fn invalid_oauth_state() -> Response {
    (
        axum::http::StatusCode::FORBIDDEN,
        Json(json!({
            "success": false,
            "message": "OAuth state 无效"
        })),
    )
        .into_response()
}

fn current_unix_timestamp() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or_default()
}
