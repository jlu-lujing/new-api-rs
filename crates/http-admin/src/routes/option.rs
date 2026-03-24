use crate::AdminState;
use crate::admin_service::{AdminReadService, AdminWriteService};
use crate::audit::append_admin_audit_log;
use crate::repository::AdminOptionRecord;
use axum::http::HeaderMap;
use axum::{
    Json,
    extract::{Query, State},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

use super::common::{ApiEnvelope, bad_request, ok, text_error};

#[derive(Debug, Serialize)]
pub(crate) struct OptionData {
    options: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct OptionUpdate {
    options: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ChannelAffinityCacheQuery {
    all: Option<bool>,
    rule_name: Option<String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct ChannelAffinityCacheStatsData {
    enabled: bool,
    total: i64,
    unknown: i64,
    by_rule_name: BTreeMap<String, i64>,
    cache_capacity: i64,
    cache_algo: String,
}

fn to_map(records: Vec<AdminOptionRecord>) -> BTreeMap<String, String> {
    records
        .into_iter()
        .map(|record| (record.key, record.value))
        .collect()
}

pub async fn get_options(State(state): State<AdminState>) -> Json<ApiEnvelope<OptionData>> {
    let options = AdminReadService
        .options_map(&state)
        .await
        .unwrap_or_default();
    Json(ApiEnvelope::ok(OptionData { options }))
}

pub async fn update_options(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<OptionUpdate>,
) -> Json<ApiEnvelope<OptionData>> {
    let records = body
        .options
        .into_iter()
        .map(|(key, value)| AdminOptionRecord { key, value })
        .collect::<Vec<_>>();
    let actor_name = actor_name(&headers);
    let options = if state.db_pools.is_some() {
        AdminWriteService
            .replace_options(&state, actor_name, records, "option:update".to_string())
            .await
    } else {
        let result = AdminWriteService
            .replace_options(&state, actor_name, records, "option:update".to_string())
            .await;
        if result.is_ok() {
            append_admin_audit_log(&state, &headers, "option:update", "success").await;
        }
        result
    }
    .map(to_map)
    .unwrap_or_default();
    Json(ApiEnvelope::with_message("updated", OptionData { options }))
}

pub async fn get_channel_affinity_cache(State(state): State<AdminState>) -> Response {
    let options = AdminReadService
        .options_map(&state)
        .await
        .unwrap_or_default();
    let rules = parse_json_vec(options.get("channel_affinity_setting.rules"));
    let by_rule_name = rules
        .iter()
        .filter_map(|item| {
            let name = item.get("name").and_then(Value::as_str)?.trim().to_string();
            let include_rule_name = item
                .get("include_rule_name")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            include_rule_name.then_some((name, 0))
        })
        .collect::<BTreeMap<_, _>>();
    ok(ChannelAffinityCacheStatsData {
        enabled: parse_bool(options.get("channel_affinity_setting.enabled"), false),
        total: by_rule_name.values().sum(),
        unknown: 0,
        by_rule_name,
        cache_capacity: parse_i64(options.get("channel_affinity_setting.max_entries"), 100_000),
        cache_algo: "in_memory_lru".to_string(),
    })
    .into_response()
}

pub async fn clear_channel_affinity_cache(
    Query(query): Query<ChannelAffinityCacheQuery>,
) -> Response {
    if query.all.unwrap_or(false) {
        return ok(serde_json::json!({ "deleted": 0 })).into_response();
    }
    let Some(rule_name) = query.rule_name.map(|value| value.trim().to_string()) else {
        return bad_request("缺少参数：rule_name，或使用 all=true 清空全部").into_response();
    };
    if rule_name.is_empty() {
        return bad_request("缺少参数：rule_name，或使用 all=true 清空全部").into_response();
    }
    ok(serde_json::json!({ "deleted": 0 })).into_response()
}

pub async fn reset_model_ratio(State(state): State<AdminState>, headers: HeaderMap) -> Response {
    let actor_name = actor_name(&headers);
    let records = vec![
        AdminOptionRecord {
            key: "ModelRatio".to_string(),
            value: "{}".to_string(),
        },
        AdminOptionRecord {
            key: "CompletionRatio".to_string(),
            value: "{}".to_string(),
        },
        AdminOptionRecord {
            key: "CacheRatio".to_string(),
            value: "{}".to_string(),
        },
        AdminOptionRecord {
            key: "ModelPrice".to_string(),
            value: "{}".to_string(),
        },
    ];
    let result = AdminWriteService
        .replace_options(
            &state,
            actor_name,
            records,
            "option:reset_model_ratio".to_string(),
        )
        .await;
    match result {
        Ok(_) => ok(serde_json::json!({ "message": "重置模型倍率成功" })).into_response(),
        Err(_) => text_error(
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            "重置模型倍率失败",
        ),
    }
}

pub async fn migrate_console_setting(
    State(state): State<AdminState>,
    headers: HeaderMap,
) -> Response {
    let options = AdminReadService
        .options_map(&state)
        .await
        .unwrap_or_default();
    let api_info = options.get("ApiInfo").cloned().unwrap_or_default();
    let announcements = options.get("Announcements").cloned().unwrap_or_default();
    let faq = options.get("FAQ").cloned().unwrap_or_default();
    let uptime_url = options.get("UptimeKumaUrl").cloned().unwrap_or_default();
    let uptime_slug = options.get("UptimeKumaSlug").cloned().unwrap_or_default();

    let mut migrated = Vec::new();
    let mut records = Vec::new();

    if !api_info.trim().is_empty() {
        records.push(AdminOptionRecord {
            key: "console_setting.api_info".to_string(),
            value: api_info,
        });
        migrated.push("ApiInfo");
    }
    if !announcements.trim().is_empty() {
        records.push(AdminOptionRecord {
            key: "console_setting.announcements".to_string(),
            value: announcements,
        });
        migrated.push("Announcements");
    }
    if !faq.trim().is_empty() {
        records.push(AdminOptionRecord {
            key: "console_setting.faq".to_string(),
            value: faq,
        });
        migrated.push("FAQ");
    }
    if !uptime_url.trim().is_empty() && !uptime_slug.trim().is_empty() {
        records.push(AdminOptionRecord {
            key: "console_setting.uptime_kuma_groups".to_string(),
            value: serde_json::json!([{
                "id": 1,
                "categoryName": "old",
                "url": uptime_url,
                "slug": uptime_slug,
                "description": ""
            }])
            .to_string(),
        });
        migrated.push("UptimeKuma");
    }

    let actor_name = actor_name(&headers);
    let result = AdminWriteService
        .replace_options(
            &state,
            actor_name,
            records,
            "option:migrate_console_setting".to_string(),
        )
        .await;
    match result {
        Ok(_) => ok(serde_json::json!({
            "migrated": migrated,
            "message": "migrated"
        }))
        .into_response(),
        Err(_) => text_error(
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            "获取配置失败，请稍后重试",
        ),
    }
}

fn actor_name(headers: &HeaderMap) -> String {
    headers
        .get("x-user-name")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("system")
        .to_string()
}

fn parse_bool(value: Option<&String>, default: bool) -> bool {
    value
        .and_then(|item| item.parse::<bool>().ok())
        .unwrap_or(default)
}

fn parse_i64(value: Option<&String>, default: i64) -> i64 {
    value
        .and_then(|item| item.parse::<i64>().ok())
        .unwrap_or(default)
}

fn parse_json_vec(value: Option<&String>) -> Vec<Value> {
    value
        .and_then(|item| serde_json::from_str::<Vec<Value>>(item).ok())
        .unwrap_or_default()
}
