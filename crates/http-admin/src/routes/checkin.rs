use crate::AdminState;
use axum::{
    Json,
    extract::{Query, State},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeMap;

use super::auth::session_from_headers;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CheckinRecord {
    user_id: i64,
    checkin_date: String,
    quota_awarded: i64,
    created_at: i64,
}

#[derive(Debug, Deserialize)]
pub(crate) struct CheckinQuery {
    month: Option<String>,
    turnstile: Option<String>,
}

#[derive(Debug, Serialize)]
struct CheckinStats {
    checked_in_today: bool,
    total_checkins: usize,
    total_quota: i64,
    checkin_count: usize,
    records: Vec<CheckinRecord>,
}

pub async fn get_checkin_status(
    State(state): State<AdminState>,
    headers: axum::http::HeaderMap,
    Query(query): Query<CheckinQuery>,
) -> Response {
    let Some(session) = session_from_headers(&headers) else {
        return super::common::text_error(
            axum::http::StatusCode::UNAUTHORIZED,
            "user session required",
        );
    };
    let options = crate::admin_service::AdminReadService
        .options_map(&state)
        .await
        .unwrap_or_default();
    if !parse_bool(&options, "checkin_setting.enabled", false) {
        return (
            axum::http::StatusCode::OK,
            Json(json!({"success": false, "message": "签到功能未启用"})),
        )
            .into_response();
    }
    let month = query.month.unwrap_or_else(current_month_string);
    let records = load_checkins(&state)
        .unwrap_or_default()
        .into_iter()
        .filter(|record| {
            record.user_id == session.actor_id && record.checkin_date.starts_with(&month)
        })
        .collect::<Vec<_>>();
    let today = current_date_string();
    let stats = CheckinStats {
        checked_in_today: records.iter().any(|record| record.checkin_date == today),
        total_checkins: records.len(),
        total_quota: records.iter().map(|record| record.quota_awarded).sum(),
        checkin_count: records.len(),
        records,
    };
    (
        axum::http::StatusCode::OK,
        Json(json!({
            "success": true,
            "data": {
                "enabled": true,
                "min_quota": parse_i64(&options, "checkin_setting.min_quota", 1000),
                "max_quota": parse_i64(&options, "checkin_setting.max_quota", 10000),
                "stats": stats
            }
        })),
    )
        .into_response()
}

pub async fn do_checkin(
    State(state): State<AdminState>,
    headers: axum::http::HeaderMap,
    Query(query): Query<CheckinQuery>,
) -> Response {
    let Some(session) = session_from_headers(&headers) else {
        return super::common::text_error(
            axum::http::StatusCode::UNAUTHORIZED,
            "user session required",
        );
    };
    let _ = query.turnstile;
    let options = crate::admin_service::AdminReadService
        .options_map(&state)
        .await
        .unwrap_or_default();
    if !parse_bool(&options, "checkin_setting.enabled", false) {
        return (
            axum::http::StatusCode::OK,
            Json(json!({"success": false, "message": "签到功能未启用"})),
        )
            .into_response();
    }
    let today = current_date_string();
    let mut rows = load_checkins(&state).unwrap_or_default();
    if rows
        .iter()
        .any(|record| record.user_id == session.actor_id && record.checkin_date == today)
    {
        return (
            axum::http::StatusCode::OK,
            Json(json!({"success": false, "message": "今天已经签到过了"})),
        )
            .into_response();
    }
    let min_quota = parse_i64(&options, "checkin_setting.min_quota", 1000);
    let max_quota = parse_i64(&options, "checkin_setting.max_quota", 10000);
    let quota_awarded = min_quota.min(max_quota);
    rows.push(CheckinRecord {
        user_id: session.actor_id,
        checkin_date: today.clone(),
        quota_awarded,
        created_at: current_unix_timestamp(),
    });
    if let Err(response) = save_checkins(&state, rows) {
        return response;
    }
    let _ = update_user_quota(&state, session.actor_id, quota_awarded);
    (
        axum::http::StatusCode::OK,
        Json(json!({
            "success": true,
            "message": "签到成功",
            "data": {
                "quota_awarded": quota_awarded,
                "checkin_date": today
            }
        })),
    )
        .into_response()
}

fn load_checkins(state: &AdminState) -> Result<Vec<CheckinRecord>, String> {
    let Some(pools) = &state.db_pools else {
        return Ok(vec![]);
    };
    crate::db_support::load_rows(pools, crate::db_queries::ADMIN_CHECKINS_LIST_QUERY)
}

fn save_checkins(state: &AdminState, rows: Vec<CheckinRecord>) -> Result<(), Response> {
    let Some(pools) = &state.db_pools else {
        return Err(
            super::common::internal_error("checkin requires persistent admin state")
                .into_response(),
        );
    };
    crate::db_support::replace_rows(pools, crate::db_queries::ADMIN_CHECKINS_LIST_QUERY, rows)
        .map_err(|_| super::common::internal_error("checkin repository failure").into_response())
}

fn update_user_quota(state: &AdminState, user_id: i64, delta: i64) -> Result<(), String> {
    let Some(pools) = &state.db_pools else {
        return Ok(());
    };
    crate::db_support::mutate_rows::<crate::user_db::AdminUserRecord, _, _>(
        pools,
        crate::db_queries::ADMIN_USERS_LIST_QUERY,
        |rows| {
            if let Some(user) = rows.iter_mut().find(|row| row.id == user_id) {
                user.quota += delta;
            }
            Ok(())
        },
    )
}

fn parse_bool(options: &BTreeMap<String, String>, key: &str, default: bool) -> bool {
    options
        .get(key)
        .and_then(|value| value.parse::<bool>().ok())
        .unwrap_or(default)
}

fn parse_i64(options: &BTreeMap<String, String>, key: &str, default: i64) -> i64 {
    options
        .get(key)
        .and_then(|value| value.parse::<i64>().ok())
        .unwrap_or(default)
}

fn current_unix_timestamp() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or_default()
}

fn current_date_string() -> String {
    let (y, m, d) = unix_to_ymd(current_unix_timestamp());
    format!("{y:04}-{m:02}-{d:02}")
}

fn current_month_string() -> String {
    let (y, m, _) = unix_to_ymd(current_unix_timestamp());
    format!("{y:04}-{m:02}")
}

fn unix_to_ymd(unix: i64) -> (i32, u32, u32) {
    let days = unix.div_euclid(86_400);
    civil_from_days(days)
}

fn civil_from_days(days: i64) -> (i32, u32, u32) {
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year as i32, m as u32, d as u32)
}
