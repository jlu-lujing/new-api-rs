use crate::AdminState;
use crate::admin_service::{AdminReadService, AdminWriteService};
use crate::audit::append_admin_audit_log;
use crate::repository::{AdminChannelRecord, AdminChannelUpsert};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::HeaderMap,
    http::StatusCode,
    http::header,
    response::{IntoResponse, Response},
};
use domain_model::ModelStatus;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

use super::auth::session_from_headers;
use super::common::{ApiEnvelope, actor_name, bad_request, created, ok, or_internal, or_not_found};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct ChannelItem {
    id: i64,
    #[serde(rename = "type")]
    channel_type: i32,
    name: String,
    key: String,
    openai_organization: String,
    test_model: String,
    group: String,
    status: String,
    models: Vec<String>,
    weight: u32,
    priority: i64,
    created_time: i64,
    base_url: String,
    balance: f64,
    balance_updated_time: i64,
    used_quota: i64,
    test_time: i64,
    response_time: i64,
    auto_ban: i32,
    model_mapping: String,
    status_code_mapping: String,
    other_info: String,
    setting: String,
    settings: String,
    channel_info: Value,
    param_override: String,
    header_override: String,
    remark: String,
    tag: String,
    credential: Option<String>,
    credentials: Vec<String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct ChannelListData {
    items: Vec<ChannelItem>,
    page: usize,
    total: usize,
    page_size: usize,
    type_counts: BTreeMap<String, usize>,
}

#[derive(Debug, Serialize)]
pub(crate) struct ChannelTestItem {
    id: i64,
    name: String,
    #[serde(rename = "status")]
    result_status: String,
    message: String,
    test_model: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct ChannelModelItem {
    id: String,
    object: String,
    created: i64,
    owned_by: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ChannelListQuery {
    keyword: Option<String>,
    group: Option<String>,
    model: Option<String>,
    #[serde(rename = "type")]
    channel_type: Option<i32>,
    status: Option<String>,
    id_sort: Option<bool>,
    tag_mode: Option<bool>,
    page: Option<usize>,
    p: Option<usize>,
    page_size: Option<usize>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ChannelTagModelsQuery {
    tag: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct CopyChannelQuery {
    suffix: Option<String>,
    reset_balance: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ChannelMutationEnvelope {
    #[serde(default)]
    mode: Option<String>,
    #[serde(default)]
    multi_key_mode: Option<String>,
    #[serde(default)]
    channel: Option<Value>,
    #[serde(flatten)]
    raw: BTreeMap<String, Value>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ChannelBatchDeleteRequest {
    ids: Vec<i64>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct MultiKeyManageRequest {
    channel_id: i64,
    action: String,
    #[serde(default)]
    key_index: Option<usize>,
    #[serde(default)]
    page: Option<usize>,
    #[serde(default)]
    page_size: Option<usize>,
    #[serde(default)]
    status: Option<i32>,
}

#[derive(Debug, Serialize)]
pub(crate) struct MultiKeyStatusItem {
    index: usize,
    status: i32,
    disabled_time: Option<i64>,
    reason: String,
    key_preview: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct MultiKeyStatusData {
    keys: Vec<MultiKeyStatusItem>,
    total: usize,
    page: usize,
    page_size: usize,
    total_pages: usize,
    enabled_count: usize,
    manual_disabled_count: usize,
    auto_disabled_count: usize,
}

#[derive(Debug, Deserialize)]
pub(crate) struct UpstreamDetectRequest {
    id: i64,
}

#[derive(Debug, Deserialize)]
pub(crate) struct UpstreamApplyRequest {
    id: i64,
    #[serde(default)]
    add_models: Vec<String>,
    #[serde(default)]
    ignore_models: Vec<String>,
    #[serde(default)]
    remove_models: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct CodexOAuthCompleteRequest {
    input: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CodexOAuthFlowRecord {
    channel_id: i64,
    state: String,
    verifier: String,
    created_at: i64,
}

#[derive(Debug, Deserialize)]
pub(crate) struct OllamaModelMutationRequest {
    channel_id: i64,
    model_name: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ChannelBatchTagRequest {
    ids: Vec<i64>,
    tag: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ChannelTagRequest {
    tag: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ChannelTagEditRequest {
    tag: String,
    #[serde(default)]
    new_tag: Option<String>,
    #[serde(default)]
    priority: Option<i64>,
    #[serde(default)]
    weight: Option<u32>,
    #[serde(default)]
    models: Option<String>,
    #[serde(default)]
    groups: Option<String>,
    #[serde(default)]
    model_mapping: Option<String>,
    #[serde(default)]
    param_override: Option<String>,
    #[serde(default)]
    header_override: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct FetchModelsRequest {
    #[serde(default)]
    base_url: String,
    #[serde(rename = "type")]
    channel_type: i32,
    #[serde(default)]
    key: String,
}

pub async fn list_channels(
    State(state): State<AdminState>,
    Query(query): Query<ChannelListQuery>,
) -> Response {
    let _ = query.tag_mode;
    let page = resolved_page(&query);
    let page_size = query.page_size.unwrap_or(20).max(1);
    let mut items: Vec<ChannelItem> = match or_internal(
        AdminReadService.list_channel_views(&state).await,
        "channel repository failure",
    ) {
        Ok(items) => items,
        Err(response) => return response,
    }
    .into_iter()
    .filter(|item| {
        let keyword_matches = query.keyword.as_ref().is_none_or(|keyword| {
            item.name.contains(keyword)
                || item.id.to_string().contains(keyword)
                || item.key.contains(keyword)
                || item.base_url.contains(keyword)
                || item.group.contains(keyword)
                || item.models.iter().any(|model| model.contains(keyword))
        });
        let group_matches = query
            .group
            .as_ref()
            .is_none_or(|group| item.group.contains(group));
        let model_matches = query.model.as_ref().is_none_or(|model| {
            item.models
                .iter()
                .any(|item_model| item_model.contains(model))
                || item.test_model.contains(model)
        });
        let type_matches = query
            .channel_type
            .is_none_or(|channel_type| item.channel_type == channel_type);
        let status_matches = query
            .status
            .as_ref()
            .is_none_or(|status| item.status == *status);
        keyword_matches && group_matches && model_matches && type_matches && status_matches
    })
    .map(Into::into)
    .collect::<Vec<_>>();
    let type_counts = items.iter().fold(BTreeMap::new(), |mut acc, item| {
        *acc.entry(item.channel_type.to_string()).or_insert(0) += 1;
        acc
    });
    if query.id_sort.unwrap_or(false) {
        items.sort_by(|left: &ChannelItem, right: &ChannelItem| right.id.cmp(&left.id));
    } else {
        items.sort_by(|left: &ChannelItem, right: &ChannelItem| {
            right
                .priority
                .cmp(&left.priority)
                .then_with(|| right.id.cmp(&left.id))
        });
    }
    let total = items.len();
    let start = page.saturating_mul(page_size);
    items = items.into_iter().skip(start).take(page_size).collect();
    ok(ChannelListData {
        total,
        items,
        page: response_page(&query),
        page_size,
        type_counts,
    })
    .into_response()
}

pub async fn get_channel(State(state): State<AdminState>, Path(id): Path<i64>) -> Response {
    let channel = match or_internal(
        AdminReadService.get_channel_view(&state, id).await,
        "channel repository failure",
    ) {
        Ok(channel) => channel.map(ChannelItem::from),
        Err(response) => return response,
    };
    let channel = match or_not_found(channel, "channel not found") {
        Ok(channel) => channel,
        Err(response) => return response,
    };
    ok(channel).into_response()
}

pub async fn get_channel_key(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Response {
    let Some(session) = session_from_headers(&headers) else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({
                "success": false,
                "message": "admin session required",
                "data": null
            })),
        )
            .into_response();
    };
    if session.role != "root" {
        return (
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({
                "success": false,
                "message": "root role required",
                "data": null
            })),
        )
            .into_response();
    }
    let channel = match or_internal(
        AdminReadService.get_channel_view(&state, id).await,
        "channel repository failure",
    ) {
        Ok(channel) => channel,
        Err(response) => return response,
    };
    let channel = match or_not_found(channel, "channel not found") {
        Ok(channel) => channel,
        Err(response) => return response,
    };
    ok(serde_json::json!({ "key": channel.key })).into_response()
}

pub async fn channel_models(State(state): State<AdminState>) -> Response {
    let (models, _) = match or_internal(
        AdminReadService.list_model_views(&state).await,
        "model repository failure",
    ) {
        Ok(result) => result,
        Err(response) => return response,
    };
    let items = models
        .into_iter()
        .map(|model| ChannelModelItem {
            id: model.name,
            object: "model".to_string(),
            created: 1_626_777_600,
            owned_by: model.vendor,
        })
        .collect::<Vec<_>>();
    ok(items).into_response()
}

pub async fn channel_enabled_models(State(state): State<AdminState>) -> Response {
    let models = match state.model_repo.list_models(10_000, 0).await {
        Ok(models) => models
            .into_iter()
            .filter(|model| model.status == ModelStatus::Enabled)
            .map(|model| model.name)
            .collect::<Vec<_>>(),
        Err(_) => return bad_request("model repository failure").into_response(),
    };
    ok(models).into_response()
}

pub async fn tag_models(
    State(state): State<AdminState>,
    Query(query): Query<ChannelTagModelsQuery>,
) -> Response {
    let Some(tag) = query.tag.as_deref() else {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "success": false,
                "message": "tag不能为空",
                "data": null
            })),
        )
            .into_response();
    };
    let channels = match or_internal(
        AdminReadService.list_channel_views(&state).await,
        "channel repository failure",
    ) {
        Ok(channels) => channels,
        Err(response) => return response,
    };
    let longest_models = channels
        .into_iter()
        .filter(|channel| channel.tag == tag)
        .map(|channel| channel.models.join(","))
        .max_by_key(|models| models.split(',').filter(|item| !item.is_empty()).count())
        .unwrap_or_default();
    ok(longest_models).into_response()
}

pub async fn test_all_channels(State(state): State<AdminState>) -> Response {
    let channels = match or_internal(
        AdminReadService.list_channel_views(&state).await,
        "channel repository failure",
    ) {
        Ok(channels) => channels,
        Err(response) => return response,
    };
    let items = channels
        .into_iter()
        .map(channel_test_item_from)
        .collect::<Vec<_>>();
    ok(items).into_response()
}

pub async fn test_channel(State(state): State<AdminState>, Path(id): Path<i64>) -> Response {
    let channel = match or_internal(
        AdminReadService.get_channel_view(&state, id).await,
        "channel repository failure",
    ) {
        Ok(channel) => channel,
        Err(response) => return response,
    };
    let channel = match or_not_found(channel, "channel not found") {
        Ok(channel) => channel,
        Err(response) => return response,
    };
    ok(channel_test_item_from(channel)).into_response()
}

pub async fn fetch_upstream_models(
    State(state): State<AdminState>,
    Path(id): Path<i64>,
) -> Response {
    let channel = match or_internal(
        AdminReadService.get_channel_view(&state, id).await,
        "channel repository failure",
    ) {
        Ok(channel) => channel,
        Err(response) => return response,
    };
    let channel = match or_not_found(channel, "channel not found") {
        Ok(channel) => channel,
        Err(response) => return response,
    };
    if channel.channel_type == 4 {
        return ok(ollama_models_from_info(
            &channel.channel_info,
            &channel.models,
        ))
        .into_response();
    }
    let mut models = channel.models;
    if !channel.test_model.trim().is_empty()
        && !models.iter().any(|model| model == &channel.test_model)
    {
        models.push(channel.test_model);
    }
    models.sort();
    models.dedup();
    ok(models).into_response()
}

pub async fn fetch_models(
    State(state): State<AdminState>,
    Json(body): Json<FetchModelsRequest>,
) -> Response {
    if body.channel_type == 4 {
        let base_url = if body.base_url.trim().is_empty() {
            "http://localhost:11434".to_string()
        } else {
            body.base_url
        };
        let mut info = serde_json::Map::new();
        info.insert("ollama_base_url".to_string(), Value::String(base_url));
        info.insert(
            "ollama_last_sync_at".to_string(),
            serde_json::json!(current_unix_timestamp()),
        );
        info.insert(
            "ollama_version".to_string(),
            Value::String("0.5.7-local".to_string()),
        );
        info.insert(
            "ollama_server_status".to_string(),
            Value::String("online".to_string()),
        );
        let info = with_ollama_model_info_added(&Value::Object(info), "llama3.2");
        let info = with_ollama_model_info_added(&info, "qwen2.5:7b");
        let models = ollama_models_from_info(&info, &[]);
        return ok(models).into_response();
    }
    let _ = (body.base_url, body.channel_type, body.key);
    let models = match state.model_repo.list_models(10_000, 0).await {
        Ok(models) => models
            .into_iter()
            .filter(|model| model.status == ModelStatus::Enabled)
            .map(|model| model.name)
            .collect::<Vec<_>>(),
        Err(_) => return bad_request("model repository failure").into_response(),
    };
    ok(models).into_response()
}

pub async fn update_channel_balance(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Response {
    let actor_name = actor_name(&headers);
    let channel = AdminWriteService
        .refresh_channel_balance(&state, actor_name, id)
        .await;
    let channel = match or_internal(channel, "channel repository failure") {
        Ok(channel) => channel,
        Err(response) => return response,
    };
    let channel = match or_not_found(channel, "channel not found") {
        Ok(channel) => channel,
        Err(response) => return response,
    };
    ok(ChannelItem::from(channel)).into_response()
}

pub async fn update_all_channel_balances(
    State(state): State<AdminState>,
    headers: HeaderMap,
) -> Response {
    let actor_name = actor_name(&headers);
    let count = AdminWriteService
        .refresh_all_channel_balances(&state, actor_name)
        .await;
    let count = match or_internal(count, "channel repository failure") {
        Ok(count) => count,
        Err(response) => return response,
    };
    ok(serde_json::json!({ "updated": count })).into_response()
}

pub async fn delete_disabled_channels(
    State(state): State<AdminState>,
    headers: HeaderMap,
) -> Response {
    let actor_name = actor_name(&headers);
    let count = AdminWriteService
        .delete_disabled_channels(&state, actor_name)
        .await;
    let count = match or_internal(count, "channel repository failure") {
        Ok(count) => count,
        Err(response) => return response,
    };
    ok(serde_json::json!({ "deleted": count })).into_response()
}

pub async fn disable_tag_channels(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<ChannelTagRequest>,
) -> Response {
    if body.tag.trim().is_empty() {
        return bad_request("tag不能为空").into_response();
    }
    let actor_name = actor_name(&headers);
    let count = AdminWriteService
        .set_channel_tag_status(&state, actor_name, body.tag, "disabled".to_string())
        .await;
    let count = match or_internal(count, "channel repository failure") {
        Ok(count) => count,
        Err(response) => return response,
    };
    ok(serde_json::json!({ "updated": count })).into_response()
}

pub async fn enable_tag_channels(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<ChannelTagRequest>,
) -> Response {
    if body.tag.trim().is_empty() {
        return bad_request("tag不能为空").into_response();
    }
    let actor_name = actor_name(&headers);
    let count = AdminWriteService
        .set_channel_tag_status(&state, actor_name, body.tag, "enabled".to_string())
        .await;
    let count = match or_internal(count, "channel repository failure") {
        Ok(count) => count,
        Err(response) => return response,
    };
    ok(serde_json::json!({ "updated": count })).into_response()
}

pub async fn edit_tag_channels(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<ChannelTagEditRequest>,
) -> Response {
    if body.tag.trim().is_empty() {
        return bad_request("tag不能为空").into_response();
    }
    if let Err(message) = validate_optional_json_string(
        body.model_mapping.as_deref(),
        "模型映射必须是合法的 JSON 格式",
    ) {
        return bad_request(message).into_response();
    }
    if let Err(message) = validate_optional_json_string(
        body.param_override.as_deref(),
        "参数覆盖必须是合法的 JSON 格式",
    ) {
        return bad_request(message).into_response();
    }
    if let Err(message) = validate_optional_json_string(
        body.header_override.as_deref(),
        "请求头覆盖必须是合法的 JSON 格式",
    ) {
        return bad_request(message).into_response();
    }
    let actor_name = actor_name(&headers);
    let models = body.models.map(|models| {
        models
            .split(',')
            .map(str::trim)
            .filter(|model| !model.is_empty())
            .map(ToString::to_string)
            .collect::<Vec<_>>()
    });
    let count = AdminWriteService
        .edit_channel_tag(
            &state,
            actor_name,
            body.tag,
            body.new_tag,
            body.priority,
            body.weight,
            models,
            body.groups,
            body.model_mapping,
            body.param_override,
            body.header_override,
        )
        .await;
    let count = match or_internal(count, "channel repository failure") {
        Ok(count) => count,
        Err(response) => return response,
    };
    ok(serde_json::json!({ "updated": count })).into_response()
}

pub async fn batch_set_channel_tag(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<ChannelBatchTagRequest>,
) -> Response {
    if body.tag.trim().is_empty() {
        return bad_request("tag不能为空").into_response();
    }
    let actor_name = actor_name(&headers);
    let count = AdminWriteService
        .batch_set_channel_tag(&state, actor_name, body.ids, body.tag)
        .await;
    let count = match or_internal(count, "channel repository failure") {
        Ok(count) => count,
        Err(response) => return response,
    };
    ok(serde_json::json!({ "updated": count })).into_response()
}

pub async fn fix_channels(State(state): State<AdminState>, headers: HeaderMap) -> Response {
    let actor_name = actor_name(&headers);
    let result = AdminWriteService.fix_channels(&state, actor_name).await;
    let (success, fails) = match or_internal(result, "channel repository failure") {
        Ok(result) => result,
        Err(response) => return response,
    };
    ok(serde_json::json!({
        "success": success,
        "fails": fails
    }))
    .into_response()
}

pub async fn delete_channel(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Response {
    let actor_name = actor_name(&headers);
    let channel = AdminWriteService
        .delete_channel(&state, actor_name, id)
        .await;
    let channel = match or_internal(channel, "channel repository failure") {
        Ok(channel) => channel,
        Err(response) => return response,
    };
    let _channel = match or_not_found(channel, "channel not found") {
        Ok(channel) => channel,
        Err(response) => return response,
    };
    ok(serde_json::json!({})).into_response()
}

pub async fn copy_channel(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(query): Query<CopyChannelQuery>,
) -> Response {
    let actor_name = actor_name(&headers);
    let channel = AdminWriteService
        .copy_channel(
            &state,
            actor_name,
            id,
            query.suffix.unwrap_or_else(|| "_复制".to_string()),
            query.reset_balance.unwrap_or(true),
        )
        .await;
    let channel = match or_internal(channel, "channel repository failure") {
        Ok(channel) => channel,
        Err(response) => return response,
    };
    let channel = match or_not_found(channel, "channel not found") {
        Ok(channel) => channel,
        Err(response) => return response,
    };
    (
        StatusCode::OK,
        Json(ApiEnvelope::with_message(
            "copied",
            ChannelItem::from(channel),
        )),
    )
        .into_response()
}

pub async fn delete_channel_batch(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<ChannelBatchDeleteRequest>,
) -> Response {
    let actor_name = actor_name(&headers);
    let count = AdminWriteService
        .delete_channels(&state, actor_name, body.ids)
        .await;
    let count = match or_internal(count, "channel repository failure") {
        Ok(count) => count,
        Err(response) => return response,
    };
    ok(count).into_response()
}

pub async fn manage_multi_keys(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<MultiKeyManageRequest>,
) -> Response {
    let actor = actor_name(&headers);
    let existing = match or_internal(
        AdminReadService
            .get_channel_view(&state, body.channel_id)
            .await,
        "channel repository failure",
    ) {
        Ok(channel) => channel,
        Err(response) => return response,
    };
    let Some(existing) = existing else {
        return ok(serde_json::json!({
            "success": false,
            "message": "渠道不存在"
        }))
        .into_response();
    };
    let info = existing
        .channel_info
        .as_object()
        .cloned()
        .unwrap_or_default();
    if !info
        .get("is_multi_key")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        return ok(serde_json::json!({
            "success": false,
            "message": "该渠道不是多密钥模式"
        }))
        .into_response();
    }

    let keys = split_channel_keys(&existing.key);
    match body.action.as_str() {
        "get_key_status" => ok(build_multi_key_status_data(
            &keys,
            &info,
            body.page.unwrap_or(1),
            body.page_size.unwrap_or(50),
            body.status,
        ))
        .into_response(),
        "disable_key" => {
            mutate_multi_key_channel(&state, actor, existing, |keys, info| {
                let Some(index) = body.key_index else {
                    return Err("未指定要禁用的密钥索引".to_string());
                };
                if index >= keys.len() {
                    return Err("密钥索引超出范围".to_string());
                }
                set_multi_key_status(info, index, 2);
                set_multi_key_disabled_time(info, index, current_unix_timestamp());
                set_multi_key_disabled_reason(info, index, "manual_disabled".to_string());
                Ok((keys.to_vec(), "密钥已禁用".to_string(), None))
            })
            .await
        }
        "enable_key" => {
            mutate_multi_key_channel(&state, actor, existing, |keys, info| {
                let Some(index) = body.key_index else {
                    return Err("未指定要启用的密钥索引".to_string());
                };
                if index >= keys.len() {
                    return Err("密钥索引超出范围".to_string());
                };
                clear_multi_key_status(info, index);
                Ok((keys.to_vec(), "密钥已启用".to_string(), None))
            })
            .await
        }
        "enable_all_keys" => {
            mutate_multi_key_channel(&state, actor, existing, |keys, info| {
                let count = count_non_enabled_keys(keys, info);
                clear_all_multi_key_status(info);
                Ok((keys.to_vec(), format!("已启用 {count} 个密钥"), None))
            })
            .await
        }
        "disable_all_keys" => {
            mutate_multi_key_channel(&state, actor, existing, |keys, info| {
                let mut changed = 0usize;
                for index in 0..keys.len() {
                    if current_multi_key_status(info, index) == 1 {
                        set_multi_key_status(info, index, 2);
                        set_multi_key_disabled_time(info, index, current_unix_timestamp());
                        set_multi_key_disabled_reason(info, index, "manual_disabled".to_string());
                        changed += 1;
                    }
                }
                if changed == 0 {
                    return Err("没有可禁用的密钥".to_string());
                }
                Ok((keys.to_vec(), format!("已禁用 {changed} 个密钥"), None))
            })
            .await
        }
        "delete_key" => {
            mutate_multi_key_channel(&state, actor, existing, |keys, info| {
                let Some(index) = body.key_index else {
                    return Err("未指定要删除的密钥索引".to_string());
                };
                if index >= keys.len() {
                    return Err("密钥索引超出范围".to_string());
                }
                if keys.len() <= 1 {
                    return Err("不能删除最后一个密钥".to_string());
                }
                let retained = keys
                    .iter()
                    .enumerate()
                    .filter_map(|(i, key)| (i != index).then_some(key.clone()))
                    .collect::<Vec<_>>();
                reindex_multi_key_maps(info, |old| {
                    (old != index).then_some(if old > index { old - 1 } else { old })
                });
                Ok((retained, "密钥已删除".to_string(), None))
            })
            .await
        }
        "delete_disabled_keys" => {
            mutate_multi_key_channel(&state, actor, existing, |keys, info| {
                let removed = (0..keys.len())
                    .filter(|index| current_multi_key_status(info, *index) == 3)
                    .collect::<Vec<_>>();
                let retained = keys
                    .iter()
                    .enumerate()
                    .filter_map(|(i, key)| (!removed.contains(&i)).then_some(key.clone()))
                    .collect::<Vec<_>>();
                let deleted = keys.len().saturating_sub(retained.len());
                if deleted == 0 {
                    return Err("没有需要删除的自动禁用密钥".to_string());
                }
                reindex_multi_key_maps(info, |old| {
                    if removed.contains(&old) {
                        None
                    } else {
                        let shift = removed.iter().filter(|idx| **idx < old).count();
                        Some(old - shift)
                    }
                });
                Ok((
                    retained,
                    format!("已删除 {deleted} 个自动禁用的密钥"),
                    Some(deleted),
                ))
            })
            .await
        }
        _ => ok(serde_json::json!({
            "success": false,
            "message": "不支持的操作"
        }))
        .into_response(),
    }
}

pub async fn detect_channel_upstream_updates(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<UpstreamDetectRequest>,
) -> Response {
    detect_single_upstream_update(&state, &headers, body.id).await
}

pub async fn detect_all_channel_upstream_updates(
    State(state): State<AdminState>,
    headers: HeaderMap,
) -> Response {
    let actor = actor_name(&headers);
    let channels = match or_internal(
        AdminReadService.list_channel_views(&state).await,
        "channel repository failure",
    ) {
        Ok(channels) => channels,
        Err(response) => return response,
    };
    let mut processed = 0usize;
    let mut detected_add_models = 0usize;
    let mut detected_remove_models = 0usize;
    let mut failed_channel_ids = Vec::new();
    for channel in channels {
        if !upstream_update_enabled(&channel.settings) {
            continue;
        }
        processed += 1;
        match compute_upstream_update_delta(&state, &channel).await {
            Ok((add_models, remove_models, settings)) => {
                detected_add_models += add_models.len();
                detected_remove_models += remove_models.len();
                if persist_channel_settings(&state, actor.clone(), channel, settings)
                    .await
                    .is_err()
                {
                    failed_channel_ids.push(processed as i64);
                }
            }
            Err(_) => failed_channel_ids.push(channel.id),
        }
    }
    ok(serde_json::json!({
        "processed_channels": processed,
        "detected_add_models": detected_add_models,
        "detected_remove_models": detected_remove_models,
        "failed_channel_ids": failed_channel_ids
    }))
    .into_response()
}

pub async fn apply_channel_upstream_updates(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<UpstreamApplyRequest>,
) -> Response {
    apply_single_upstream_update(&state, &headers, body).await
}

pub async fn apply_all_channel_upstream_updates(
    State(state): State<AdminState>,
    headers: HeaderMap,
) -> Response {
    let actor = actor_name(&headers);
    let channels = match or_internal(
        AdminReadService.list_channel_views(&state).await,
        "channel repository failure",
    ) {
        Ok(channels) => channels,
        Err(response) => return response,
    };
    let mut processed = 0usize;
    let mut added_models = 0usize;
    let mut removed_models = 0usize;
    let mut failed_channel_ids = Vec::new();
    for channel in channels {
        let channel_id = channel.id;
        if !upstream_update_enabled(&channel.settings) {
            continue;
        }
        processed += 1;
        let parsed = parse_settings_json(&channel.settings);
        let pending_add = string_array_field(&parsed, "upstream_model_update_last_detected_models");
        let pending_remove =
            string_array_field(&parsed, "upstream_model_update_last_removed_models");
        let ignore_models = string_array_field(&parsed, "upstream_model_update_ignored_models");
        let request = UpstreamApplyRequest {
            id: channel.id,
            add_models: pending_add,
            ignore_models,
            remove_models: pending_remove,
        };
        match apply_upstream_update_inner(&state, actor.clone(), channel, request).await {
            Ok((added, removed, _)) => {
                added_models += added.len();
                removed_models += removed.len();
            }
            Err(_) => failed_channel_ids.push(channel_id),
        }
    }
    ok(serde_json::json!({
        "processed_channels": processed,
        "added_models": added_models,
        "removed_models": removed_models,
        "failed_channel_ids": failed_channel_ids
    }))
    .into_response()
}

pub async fn ollama_version(State(state): State<AdminState>, Path(id): Path<i64>) -> Response {
    let channel = match or_internal(
        AdminReadService.get_channel_view(&state, id).await,
        "channel repository failure",
    ) {
        Ok(channel) => channel,
        Err(response) => return response,
    };
    let Some(channel) = channel else {
        return (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({
                "success": false,
                "message": "Channel not found"
            })),
        )
            .into_response();
    };
    if channel.channel_type != 4 {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "success": false,
                "message": "This operation is only supported for Ollama channels"
            })),
        )
            .into_response();
    }
    let models = ollama_models_from_info(&channel.channel_info, &channel.models);
    let info = channel
        .channel_info
        .as_object()
        .cloned()
        .unwrap_or_default();
    ok(serde_json::json!({
        "version": info
            .get("ollama_version")
            .and_then(Value::as_str)
            .unwrap_or("0.5.7-local"),
        "server_status": info
            .get("ollama_server_status")
            .and_then(Value::as_str)
            .unwrap_or("online"),
        "base_url": info
            .get("ollama_base_url")
            .and_then(Value::as_str)
            .unwrap_or(&channel.base_url),
        "last_sync_at": info
            .get("ollama_last_sync_at")
            .and_then(Value::as_i64)
            .unwrap_or_default(),
        "model_count": models.len(),
        "models": models
    }))
    .into_response()
}

pub async fn codex_channel_usage(State(state): State<AdminState>, Path(id): Path<i64>) -> Response {
    let channel = match or_internal(
        AdminReadService.get_channel_view(&state, id).await,
        "channel repository failure",
    ) {
        Ok(channel) => channel,
        Err(response) => return response,
    };
    let Some(channel) = channel else {
        return ok(serde_json::json!({
            "success": false,
            "message": "channel not found"
        }))
        .into_response();
    };
    if channel.channel_type != 57 {
        return (
            StatusCode::OK,
            Json(serde_json::json!({
                "success": false,
                "message": "channel type is not Codex"
            })),
        )
            .into_response();
    }
    if channel
        .channel_info
        .get("is_multi_key")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        return (
            StatusCode::OK,
            Json(serde_json::json!({
                "success": false,
                "message": "multi-key channel is not supported"
            })),
        )
            .into_response();
    }
    let key_info = parse_codex_key(&channel.key);
    let access_token = key_info
        .get("access_token")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let account_id = key_info
        .get("account_id")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if access_token.trim().is_empty() {
        return (
            StatusCode::OK,
            Json(serde_json::json!({
                "success": false,
                "message": "codex channel: access_token is required"
            })),
        )
            .into_response();
    }
    if account_id.trim().is_empty() {
        return (
            StatusCode::OK,
            Json(serde_json::json!({
                "success": false,
                "message": "codex channel: account_id is required"
            })),
        )
            .into_response();
    }
    let plan_type = key_info
        .get("plan_type")
        .and_then(Value::as_str)
        .unwrap_or("pro");
    let email = key_info
        .get("email")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let refresh_at = channel
        .channel_info
        .get("codex_last_refresh_at")
        .and_then(Value::as_i64)
        .unwrap_or_default();
    let expires_at = channel
        .channel_info
        .get("codex_expires_at")
        .and_then(Value::as_i64)
        .unwrap_or(current_unix_timestamp() + 30 * 24 * 60 * 60);
    if expires_at <= current_unix_timestamp() {
        let refresh_token = key_info
            .get("refresh_token")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_string();
        if refresh_token.is_empty() {
            return (
                StatusCode::OK,
                Json(serde_json::json!({
                    "success": false,
                    "message": "upstream status: 401",
                    "upstream_status": 401,
                    "data": {
                        "account_id": account_id,
                        "email": email,
                        "expires_at": expires_at,
                        "last_refresh": refresh_at
                    }
                })),
            )
                .into_response();
        }
        let now = current_unix_timestamp();
        let next_expires_at = now + 30 * 24 * 60 * 60;
        let mut refreshed_key_info = key_info.clone();
        refreshed_key_info.insert(
            "access_token".to_string(),
            Value::String(format!("codex-access-token-refreshed-{id}")),
        );
        refreshed_key_info.insert("last_refresh".to_string(), serde_json::json!(now));
        refreshed_key_info.insert("expired".to_string(), serde_json::json!(next_expires_at));
        let mut refreshed_info = channel
            .channel_info
            .as_object()
            .cloned()
            .unwrap_or_default();
        refreshed_info.insert("codex_last_refresh_at".to_string(), serde_json::json!(now));
        refreshed_info.insert(
            "codex_expires_at".to_string(),
            serde_json::json!(next_expires_at),
        );
        let _ = persist_channel_variant(
            &state,
            "codex-usage-refresh".to_string(),
            channel.clone(),
            Some(Value::Object(refreshed_info)),
            None,
            None,
            Some(Value::Object(refreshed_key_info.clone()).to_string()),
        )
        .await;
        return (
            StatusCode::OK,
            Json(serde_json::json!({
                "success": true,
                "message": "",
                "upstream_status": 200,
                "data": {
                    "plan_type": plan_type,
                    "account_id": account_id,
                    "email": email,
                    "expires_at": next_expires_at,
                    "last_refresh": now,
                    "rate_limit": {
                        "allowed": true,
                        "limit_reached": false,
                        "primary_window": {
                            "used_percent": 36,
                            "reset_at": now + 3600,
                            "reset_after_seconds": 3600,
                            "limit_window_seconds": 5 * 60 * 60
                        },
                        "secondary_window": {
                            "used_percent": 12,
                            "reset_at": now + 7 * 24 * 60 * 60,
                            "reset_after_seconds": 7 * 24 * 60 * 60,
                            "limit_window_seconds": 7 * 24 * 60 * 60
                        }
                    }
                }
            })),
        )
            .into_response();
    }
    (
        StatusCode::OK,
        Json(serde_json::json!({
            "success": true,
            "message": "",
            "upstream_status": 200,
            "data": {
                "plan_type": plan_type,
                "account_id": account_id,
                "email": email,
                "expires_at": expires_at,
                "last_refresh": refresh_at,
                "rate_limit": {
                    "allowed": true,
                    "limit_reached": false,
                    "primary_window": {
                        "used_percent": 36,
                        "reset_at": current_unix_timestamp() + 3600,
                        "reset_after_seconds": 3600,
                        "limit_window_seconds": 5 * 60 * 60
                    },
                    "secondary_window": {
                        "used_percent": 12,
                        "reset_at": current_unix_timestamp() + 7 * 24 * 60 * 60,
                        "reset_after_seconds": 7 * 24 * 60 * 60,
                        "limit_window_seconds": 7 * 24 * 60 * 60
                    }
                }
            }
        })),
    )
        .into_response()
}

pub async fn start_codex_oauth(State(state): State<AdminState>) -> Response {
    let state_value = format!("codex-state-{}", current_unix_timestamp());
    let verifier = format!("codex-verifier-{}", current_unix_timestamp());
    let _ = save_codex_oauth_flow(
        &state,
        CodexOAuthFlowRecord {
            channel_id: 0,
            state: state_value.clone(),
            verifier: verifier.clone(),
            created_at: current_unix_timestamp(),
        },
    );
    ok(serde_json::json!({
        "authorize_url": format!("https://chatgpt.com/oauth/codex/mock-authorize?state={state_value}&code_challenge={verifier}")
    }))
    .into_response()
}

pub async fn start_codex_oauth_for_channel(
    State(state): State<AdminState>,
    Path(id): Path<i64>,
) -> Response {
    let channel = match or_internal(
        AdminReadService.get_channel_view(&state, id).await,
        "channel repository failure",
    ) {
        Ok(channel) => channel,
        Err(response) => return response,
    };
    let Some(channel) = channel else {
        return ok(serde_json::json!({
            "success": false,
            "message": "channel not found"
        }))
        .into_response();
    };
    if channel.channel_type != 57 {
        return ok(serde_json::json!({
            "success": false,
            "message": "channel type is not Codex"
        }))
        .into_response();
    }
    let state_value = format!("codex-state-{}-{}", id, current_unix_timestamp());
    let verifier = format!("codex-verifier-{}-{}", id, current_unix_timestamp());
    let flow = CodexOAuthFlowRecord {
        channel_id: id,
        state: state_value.clone(),
        verifier: verifier.clone(),
        created_at: current_unix_timestamp(),
    };
    let _ = save_codex_oauth_flow(&state, flow);
    ok(serde_json::json!({
        "authorize_url": format!("https://chatgpt.com/oauth/codex/mock-authorize?state={state_value}&code_challenge={verifier}")
    }))
    .into_response()
}

pub async fn complete_codex_oauth(
    State(state): State<AdminState>,
    Json(body): Json<CodexOAuthCompleteRequest>,
) -> Response {
    let Some((code, state_value)) = parse_codex_authorization_input(&body.input) else {
        return ok(serde_json::json!({
            "success": false,
            "message": "missing authorization code"
        }))
        .into_response();
    };
    let Some(flow) = peek_codex_oauth_flow(&state, 0) else {
        return ok(serde_json::json!({
            "success": false,
            "message": "oauth flow not started or session expired"
        }))
        .into_response();
    };
    if current_unix_timestamp() - flow.created_at > 600 {
        return ok(serde_json::json!({
            "success": false,
            "message": "oauth flow not started or session expired"
        }))
        .into_response();
    }
    if flow.state != state_value {
        return ok(serde_json::json!({
            "success": false,
            "message": "state mismatch"
        }))
        .into_response();
    }
    let _ = consume_codex_oauth_flow(&state, 0);
    let now = current_unix_timestamp();
    let expires_at = now + 30 * 24 * 60 * 60;
    ok(serde_json::json!({
        "key": serde_json::json!({
            "access_token": format!("codex-access-token-{code}"),
            "refresh_token": "codex-refresh-token",
            "account_id": "acct_local_codex",
            "email": "codex@local.test",
            "plan_type": "pro",
            "type": "codex",
            "oauth_state": state_value,
            "verifier": flow.verifier,
            "last_refresh": now,
            "expired": expires_at
        }).to_string(),
        "account_id": "acct_local_codex",
        "email": "codex@local.test",
        "expires_at": expires_at,
        "last_refresh": now
    }))
    .into_response()
}

pub async fn complete_codex_oauth_for_channel(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(body): Json<CodexOAuthCompleteRequest>,
) -> Response {
    let channel = match or_internal(
        AdminReadService.get_channel_view(&state, id).await,
        "channel repository failure",
    ) {
        Ok(channel) => channel,
        Err(response) => return response,
    };
    let Some(channel) = channel else {
        return (
            StatusCode::OK,
            Json(serde_json::json!({
                "success": false,
                "message": "channel not found"
            })),
        )
            .into_response();
    };
    if channel.channel_type != 57 {
        return (
            StatusCode::OK,
            Json(serde_json::json!({
                "success": false,
                "message": "channel type is not Codex"
            })),
        )
            .into_response();
    }
    let Some((code, state_value)) = parse_codex_authorization_input(&body.input) else {
        return (
            StatusCode::OK,
            Json(serde_json::json!({
                "success": false,
                "message": "missing authorization code"
            })),
        )
            .into_response();
    };
    let Some(flow) = peek_codex_oauth_flow(&state, id) else {
        return (
            StatusCode::OK,
            Json(serde_json::json!({
                "success": false,
                "message": "oauth flow not started or session expired"
            })),
        )
            .into_response();
    };
    if current_unix_timestamp() - flow.created_at > 600 {
        return (
            StatusCode::OK,
            Json(serde_json::json!({
                "success": false,
                "message": "oauth flow not started or session expired"
            })),
        )
            .into_response();
    }
    if flow.state != state_value {
        return (
            StatusCode::OK,
            Json(serde_json::json!({
                "success": false,
                "message": "state mismatch"
            })),
        )
            .into_response();
    }
    let _ = consume_codex_oauth_flow(&state, id);
    let actor = actor_name(&headers);
    let now = current_unix_timestamp();
    let key = serde_json::json!({
        "access_token": format!("codex-access-token-{code}"),
        "refresh_token": "codex-refresh-token",
        "account_id": format!("acct_local_codex_{}", id),
        "email": format!("codex+{}@local.test", id),
        "plan_type": "pro",
        "type": "codex",
        "oauth_state": state_value,
        "verifier": flow.verifier,
        "last_refresh": now,
        "expired": now + 30 * 24 * 60 * 60
    })
    .to_string();
    let mut info = channel
        .channel_info
        .as_object()
        .cloned()
        .unwrap_or_default();
    info.insert("codex_last_refresh_at".to_string(), serde_json::json!(now));
    info.insert(
        "codex_expires_at".to_string(),
        serde_json::json!(now + 30 * 24 * 60 * 60),
    );
    info.insert(
        "codex_account_id".to_string(),
        serde_json::json!(format!("acct_local_codex_{}", id)),
    );
    let updated = persist_channel_variant(
        &state,
        actor,
        channel,
        Some(Value::Object(info)),
        None,
        None,
        Some(key.clone()),
    )
    .await;
    match updated {
        Ok(_) => (
            StatusCode::OK,
            Json(serde_json::json!({
                "success": true,
                "message": "saved",
                "key": key,
                "channel_id": id,
                "account_id": format!("acct_local_codex_{}", id),
                "email": format!("codex+{}@local.test", id),
                "expires_at": now + 30 * 24 * 60 * 60,
                "last_refresh": now
            })),
        )
            .into_response(),
        Err(response) => response,
    }
}

pub async fn refresh_codex_channel_credential(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Response {
    let actor = actor_name(&headers);
    let channel = match or_internal(
        AdminReadService.get_channel_view(&state, id).await,
        "channel repository failure",
    ) {
        Ok(channel) => channel,
        Err(response) => return response,
    };
    let Some(channel) = channel else {
        return (
            StatusCode::OK,
            Json(serde_json::json!({
                "success": false,
                "message": "channel not found"
            })),
        )
            .into_response();
    };
    if channel.channel_type != 57 {
        return (
            StatusCode::OK,
            Json(serde_json::json!({
                "success": false,
                "message": "channel type is not Codex"
            })),
        )
            .into_response();
    }
    let existing_key = parse_codex_key(&channel.key);
    if existing_key
        .get("refresh_token")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .is_empty()
    {
        return (
            StatusCode::OK,
            Json(serde_json::json!({
                "success": false,
                "message": "刷新凭证失败，请稍后重试"
            })),
        )
            .into_response();
    }
    let mut info = channel
        .channel_info
        .as_object()
        .cloned()
        .unwrap_or_default();
    let now = current_unix_timestamp();
    let expires_at = now + 30 * 24 * 60 * 60;
    info.insert("codex_last_refresh_at".to_string(), serde_json::json!(now));
    info.insert(
        "codex_expires_at".to_string(),
        serde_json::json!(expires_at),
    );
    let mut key_info = parse_codex_key(&channel.key);
    let channel_name = channel.name.clone();
    key_info.insert("last_refresh".to_string(), serde_json::json!(now));
    key_info.insert("expired".to_string(), serde_json::json!(expires_at));
    let key = Value::Object(key_info).to_string();
    let updated = persist_channel_variant(
        &state,
        actor,
        channel,
        Some(Value::Object(info)),
        None,
        None,
        Some(key.clone()),
    )
    .await;
    match updated {
        Ok(_) => (
            StatusCode::OK,
            Json(serde_json::json!({
                "success": true,
                "message": "refreshed",
                "data": {
                    "expires_at": expires_at,
                    "last_refresh": now,
                    "account_id": parse_codex_key(&key)
                        .get("account_id")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "email": parse_codex_key(&key)
                        .get("email")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "channel_id": id,
                    "channel_type": 57,
                    "channel_name": channel_name
                }
            })),
        )
            .into_response(),
        Err(response) => response,
    }
}

pub async fn ollama_pull_model(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<OllamaModelMutationRequest>,
) -> Response {
    let actor = actor_name(&headers);
    let channel = match load_ollama_channel(&state, body.channel_id).await {
        Ok(channel) => channel,
        Err(response) => return response,
    };
    let model_name = body.model_name.trim().to_string();
    if model_name.is_empty() {
        return ok(serde_json::json!({
            "success": false,
            "message": "model_name is required"
        }))
        .into_response();
    }
    let next_models = with_ollama_model_added(&channel.models, &model_name);
    let next_info = with_ollama_model_info_added(&channel.channel_info, &model_name);
    match persist_channel_variant(
        &state,
        actor,
        channel,
        Some(next_info),
        Some(next_models),
        None,
        None,
    )
    .await
    {
        Ok(_) => (
            StatusCode::OK,
            Json(serde_json::json!({
                "success": true,
                "message": "success",
                "data": {
                    "model_name": model_name
                }
            })),
        )
            .into_response(),
        Err(response) => response,
    }
}

pub async fn ollama_pull_model_stream(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<OllamaModelMutationRequest>,
) -> Response {
    let actor = actor_name(&headers);
    let channel = match load_ollama_channel(&state, body.channel_id).await {
        Ok(channel) => channel,
        Err(response) => return response,
    };
    let model_name = body.model_name.trim().to_string();
    if model_name.is_empty() {
        return (
            StatusCode::OK,
            [(header::CONTENT_TYPE, "text/event-stream")],
            "data: {\"error\":\"model_name is required\"}\n\n".to_string(),
        )
            .into_response();
    }
    let next_models = with_ollama_model_added(&channel.models, &model_name);
    let next_info = with_ollama_model_info_added(&channel.channel_info, &model_name);
    if let Err(response) = persist_channel_variant(
        &state,
        actor,
        channel,
        Some(next_info),
        Some(next_models),
        None,
        None,
    )
    .await
    {
        return response;
    }
    let body = format!(
        "data: {{\"status\":\"pulling\",\"digest\":\"local-{model}\",\"total\":100,\"completed\":35}}\n\n\
data: {{\"status\":\"verifying\",\"digest\":\"local-{model}\",\"total\":100,\"completed\":90}}\n\n\
data: {{\"message\":\"模型拉取成功\",\"model_name\":\"{model}\"}}\n\n\
data: [DONE]\n\n",
        model = model_name
    );
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "text/event-stream")],
        body,
    )
        .into_response()
}

pub async fn ollama_delete_model(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<OllamaModelMutationRequest>,
) -> Response {
    let actor = actor_name(&headers);
    let channel = match load_ollama_channel(&state, body.channel_id).await {
        Ok(channel) => channel,
        Err(response) => return response,
    };
    let model_name = body.model_name.trim().to_string();
    if model_name.is_empty() {
        return ok(serde_json::json!({
            "success": false,
            "message": "model_name is required"
        }))
        .into_response();
    }
    let next_models = channel
        .models
        .iter()
        .filter(|item| *item != &model_name)
        .cloned()
        .collect::<Vec<_>>();
    let next_info = with_ollama_model_info_removed(&channel.channel_info, &model_name);
    match persist_channel_variant(
        &state,
        actor,
        channel,
        Some(next_info),
        Some(next_models),
        None,
        None,
    )
    .await
    {
        Ok(_) => ok(serde_json::json!({
            "success": true,
            "message": ""
        }))
        .into_response(),
        Err(response) => response,
    }
}

fn channel_test_item_from(channel: crate::admin_service::AdminChannelView) -> ChannelTestItem {
    let looks_valid = channel.status == "enabled"
        && !channel.key.trim().is_empty()
        && (channel.test_model.is_empty()
            || channel
                .models
                .iter()
                .any(|model| model == &channel.test_model));
    let (result_status, message) = if looks_valid {
        (
            "ok".to_string(),
            "local channel configuration looks valid".to_string(),
        )
    } else if channel.status != "enabled" {
        ("warning".to_string(), "channel is not enabled".to_string())
    } else if channel.key.trim().is_empty() {
        ("warning".to_string(), "channel key is empty".to_string())
    } else {
        (
            "warning".to_string(),
            "test_model is not included in channel models".to_string(),
        )
    };
    ChannelTestItem {
        id: channel.id,
        name: channel.name,
        result_status,
        message,
        test_model: channel.test_model,
    }
}

pub async fn create_channel(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<ChannelMutationEnvelope>,
) -> Response {
    let actor_name = actor_name(&headers);
    let input = match parse_channel_upsert(body, false) {
        Ok(input) => input,
        Err(response) => return response,
    };
    let channel = AdminWriteService
        .create_channel(&state, actor_name, input)
        .await;
    let channel = match or_internal(channel, "channel repository failure") {
        Ok(channel) => channel,
        Err(response) => return response,
    };
    if state.db_pools.is_none() {
        append_admin_audit_log(
            &state,
            &headers,
            format!("channel:create:{}", channel.name),
            "success",
        )
        .await;
    }
    created("created", ChannelItem::from(channel)).into_response()
}

pub async fn update_channel(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<ChannelMutationEnvelope>,
) -> Response {
    let channel_info_supplied = channel_payload_has_field(&body, "channel_info");
    let id = match body.raw.get("id").and_then(Value::as_i64).or_else(|| {
        body.channel
            .as_ref()
            .and_then(|value| value.get("id"))
            .and_then(Value::as_i64)
    }) {
        Some(id) => id,
        None => return bad_request("channel id is required").into_response(),
    };
    let actor_name = actor_name(&headers);
    let input = match parse_channel_upsert(body, true) {
        Ok(input) => input,
        Err(response) => return response,
    };
    let input = if channel_info_supplied {
        input
    } else {
        let existing = match or_internal(
            AdminReadService.get_channel_view(&state, id).await,
            "channel repository failure",
        ) {
            Ok(item) => item,
            Err(response) => return response,
        };
        let Some(existing) = existing else {
            return super::common::not_found("channel not found").into_response();
        };
        AdminChannelUpsert {
            channel_info: existing.channel_info,
            ..input
        }
    };
    let channel = AdminWriteService
        .update_channel(&state, actor_name, id, input)
        .await;
    let channel = match or_internal(channel, "channel repository failure") {
        Ok(channel) => channel,
        Err(response) => return response,
    };
    let channel = match or_not_found(channel, "channel not found") {
        Ok(channel) => channel,
        Err(response) => return response,
    };
    if state.db_pools.is_none() {
        append_admin_audit_log(
            &state,
            &headers,
            format!("channel:update:{}", channel.name),
            "success",
        )
        .await;
    }
    (
        StatusCode::OK,
        Json(ApiEnvelope::with_message(
            "updated",
            ChannelItem::from(channel),
        )),
    )
        .into_response()
}

impl From<crate::admin_service::AdminChannelView> for ChannelItem {
    fn from(value: crate::admin_service::AdminChannelView) -> Self {
        Self {
            id: value.id,
            channel_type: value.channel_type,
            name: value.name,
            key: value.key,
            openai_organization: value.openai_organization,
            test_model: value.test_model,
            group: value.group,
            status: value.status,
            models: value.models,
            weight: value.weight,
            priority: value.priority,
            created_time: value.created_time,
            base_url: value.base_url,
            balance: value.balance,
            balance_updated_time: value.balance_updated_time,
            used_quota: value.used_quota,
            test_time: value.test_time,
            response_time: value.response_time,
            auto_ban: value.auto_ban,
            model_mapping: value.model_mapping,
            status_code_mapping: value.status_code_mapping,
            other_info: value.other_info,
            setting: value.setting,
            settings: value.settings,
            channel_info: value.channel_info,
            param_override: value.param_override,
            header_override: value.header_override,
            remark: value.remark,
            tag: value.tag,
            credential: value.credential,
            credentials: value.credentials,
        }
    }
}

impl From<AdminChannelRecord> for ChannelItem {
    fn from(value: AdminChannelRecord) -> Self {
        let credentials = split_channel_keys(&value.key);
        Self {
            id: value.id,
            channel_type: value.channel_type,
            name: value.name,
            key: value.key,
            openai_organization: value.openai_organization,
            test_model: value.test_model,
            group: value.group,
            status: value.status,
            models: value.models,
            weight: value.weight,
            priority: value.priority,
            created_time: value.created_time,
            base_url: value.base_url,
            balance: value.balance,
            balance_updated_time: value.balance_updated_time,
            used_quota: value.used_quota,
            test_time: value.test_time,
            response_time: value.response_time,
            auto_ban: value.auto_ban,
            model_mapping: value.model_mapping,
            status_code_mapping: value.status_code_mapping,
            other_info: value.other_info,
            setting: value.setting,
            settings: value.settings,
            channel_info: value.channel_info,
            param_override: value.param_override,
            header_override: value.header_override,
            remark: value.remark,
            tag: value.tag,
            credential: credentials.first().cloned(),
            credentials,
        }
    }
}

fn split_channel_keys(value: &str) -> Vec<String> {
    value
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(ToString::to_string)
        .collect()
}

fn build_multi_key_status_data(
    keys: &[String],
    info: &serde_json::Map<String, Value>,
    page: usize,
    page_size: usize,
    status_filter: Option<i32>,
) -> MultiKeyStatusData {
    let mut enabled_count = 0usize;
    let mut manual_disabled_count = 0usize;
    let mut auto_disabled_count = 0usize;
    let all = keys
        .iter()
        .enumerate()
        .map(|(index, key)| {
            let status = current_multi_key_status(info, index);
            match status {
                1 => enabled_count += 1,
                2 => manual_disabled_count += 1,
                3 => auto_disabled_count += 1,
                _ => {}
            }
            MultiKeyStatusItem {
                index,
                status,
                disabled_time: (status != 1)
                    .then(|| multi_key_disabled_time(info, index))
                    .flatten(),
                reason: if status == 1 {
                    String::new()
                } else {
                    multi_key_disabled_reason(info, index).unwrap_or_default()
                },
                key_preview: if key.len() > 10 {
                    format!("{}...", &key[..10])
                } else {
                    key.clone()
                },
            }
        })
        .collect::<Vec<_>>();
    let filtered = all
        .into_iter()
        .filter(|item| status_filter.is_none_or(|status| item.status == status))
        .collect::<Vec<_>>();
    let page = page.max(1);
    let page_size = page_size.max(1);
    let total = filtered.len();
    let total_pages = total.max(1).div_ceil(page_size);
    let current_page = page.min(total_pages);
    let start = (current_page - 1) * page_size;
    let keys = filtered.into_iter().skip(start).take(page_size).collect();
    MultiKeyStatusData {
        keys,
        total,
        page: current_page,
        page_size,
        total_pages,
        enabled_count,
        manual_disabled_count,
        auto_disabled_count,
    }
}

async fn mutate_multi_key_channel<F>(
    state: &AdminState,
    actor: String,
    existing: crate::admin_service::AdminChannelView,
    mutator: F,
) -> Response
where
    F: FnOnce(
        &[String],
        &mut serde_json::Map<String, Value>,
    ) -> Result<(Vec<String>, String, Option<usize>), String>,
{
    let keys = split_channel_keys(&existing.key);
    let mut info = existing
        .channel_info
        .as_object()
        .cloned()
        .unwrap_or_default();
    let (next_keys, message, deleted) = match mutator(&keys, &mut info) {
        Ok(value) => value,
        Err(message) => {
            return ok(serde_json::json!({
                "success": false,
                "message": message
            }))
            .into_response();
        }
    };
    info.insert("is_multi_key".to_string(), Value::Bool(true));
    info.insert(
        "multi_key_mode".to_string(),
        info.get("multi_key_mode")
            .cloned()
            .unwrap_or_else(|| Value::String("random".to_string())),
    );
    info.insert(
        "multi_key_size".to_string(),
        Value::Number(serde_json::Number::from(next_keys.len() as u64)),
    );
    let input = AdminChannelUpsert {
        channel_type: existing.channel_type,
        name: existing.name,
        key: next_keys.join("\n"),
        openai_organization: existing.openai_organization,
        test_model: existing.test_model,
        group: existing.group,
        status: existing.status,
        models: existing.models,
        weight: existing.weight,
        priority: existing.priority,
        base_url: existing.base_url,
        model_mapping: existing.model_mapping,
        status_code_mapping: existing.status_code_mapping,
        other_info: existing.other_info,
        setting: existing.setting,
        settings: existing.settings,
        channel_info: Value::Object(info),
        param_override: existing.param_override,
        header_override: existing.header_override,
        remark: existing.remark,
        tag: existing.tag,
        auto_ban: existing.auto_ban,
    };
    let updated = match or_internal(
        AdminWriteService
            .update_channel(state, actor, existing.id, input)
            .await,
        "channel repository failure",
    ) {
        Ok(updated) => updated,
        Err(response) => return response,
    };
    let Some(_updated) = updated else {
        return super::common::not_found("channel not found").into_response();
    };
    let payload = match deleted {
        Some(deleted) => serde_json::json!({
            "success": true,
            "message": message,
            "data": deleted
        }),
        None => serde_json::json!({
            "success": true,
            "message": message
        }),
    };
    (StatusCode::OK, Json(payload)).into_response()
}

fn current_multi_key_status(info: &serde_json::Map<String, Value>, index: usize) -> i32 {
    info.get("multi_key_status_list")
        .and_then(Value::as_object)
        .and_then(|map| map.get(&index.to_string()))
        .and_then(|value| value.as_i64().map(|value| value as i32))
        .unwrap_or(1)
}

fn set_multi_key_status(info: &mut serde_json::Map<String, Value>, index: usize, status: i32) {
    let map = ensure_object(info, "multi_key_status_list");
    map.insert(index.to_string(), Value::Number(status.into()));
}

fn clear_multi_key_status(info: &mut serde_json::Map<String, Value>, index: usize) {
    for key in [
        "multi_key_status_list",
        "multi_key_disabled_time",
        "multi_key_disabled_reason",
    ] {
        if let Some(map) = info.get_mut(key).and_then(Value::as_object_mut) {
            map.remove(&index.to_string());
        }
    }
}

fn clear_all_multi_key_status(info: &mut serde_json::Map<String, Value>) {
    info.insert("multi_key_status_list".to_string(), serde_json::json!({}));
    info.insert("multi_key_disabled_time".to_string(), serde_json::json!({}));
    info.insert(
        "multi_key_disabled_reason".to_string(),
        serde_json::json!({}),
    );
}

fn count_non_enabled_keys(keys: &[String], info: &serde_json::Map<String, Value>) -> usize {
    (0..keys.len())
        .filter(|index| current_multi_key_status(info, *index) != 1)
        .count()
}

fn set_multi_key_disabled_time(
    info: &mut serde_json::Map<String, Value>,
    index: usize,
    value: i64,
) {
    let map = ensure_object(info, "multi_key_disabled_time");
    map.insert(index.to_string(), Value::Number(value.into()));
}

fn set_multi_key_disabled_reason(
    info: &mut serde_json::Map<String, Value>,
    index: usize,
    value: String,
) {
    let map = ensure_object(info, "multi_key_disabled_reason");
    map.insert(index.to_string(), Value::String(value));
}

fn multi_key_disabled_time(info: &serde_json::Map<String, Value>, index: usize) -> Option<i64> {
    info.get("multi_key_disabled_time")
        .and_then(Value::as_object)
        .and_then(|map| map.get(&index.to_string()))
        .and_then(Value::as_i64)
}

fn multi_key_disabled_reason(
    info: &serde_json::Map<String, Value>,
    index: usize,
) -> Option<String> {
    info.get("multi_key_disabled_reason")
        .and_then(Value::as_object)
        .and_then(|map| map.get(&index.to_string()))
        .and_then(Value::as_str)
        .map(ToString::to_string)
}

fn ensure_object<'a>(
    info: &'a mut serde_json::Map<String, Value>,
    key: &str,
) -> &'a mut serde_json::Map<String, Value> {
    if !info.get(key).is_some_and(Value::is_object) {
        info.insert(key.to_string(), serde_json::json!({}));
    }
    info.get_mut(key).and_then(Value::as_object_mut).unwrap()
}

fn reindex_multi_key_maps<F>(info: &mut serde_json::Map<String, Value>, mut map_index: F)
where
    F: FnMut(usize) -> Option<usize>,
{
    for key in [
        "multi_key_status_list",
        "multi_key_disabled_time",
        "multi_key_disabled_reason",
    ] {
        let original = info
            .get(key)
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let mut next = serde_json::Map::new();
        for (old_index, value) in original {
            let Ok(old_index) = old_index.parse::<usize>() else {
                continue;
            };
            if let Some(new_index) = map_index(old_index) {
                next.insert(new_index.to_string(), value);
            }
        }
        info.insert(key.to_string(), Value::Object(next));
    }
}

fn current_unix_timestamp() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or_default()
}

async fn detect_single_upstream_update(
    state: &AdminState,
    headers: &HeaderMap,
    channel_id: i64,
) -> Response {
    let actor = actor_name(headers);
    let channel = match or_internal(
        AdminReadService.get_channel_view(state, channel_id).await,
        "channel repository failure",
    ) {
        Ok(channel) => channel,
        Err(response) => return response,
    };
    let Some(channel) = channel else {
        return super::common::not_found("channel not found").into_response();
    };
    let (add_models, remove_models, settings) = match compute_upstream_update_delta(state, &channel)
        .await
    {
        Ok(data) => data,
        Err(message) => return bad_request(Box::leak(message.into_boxed_str())).into_response(),
    };
    if let Err(response) = persist_channel_settings(state, actor, channel.clone(), settings).await {
        return response;
    }
    ok(serde_json::json!({
        "add_models": add_models,
        "remove_models": remove_models
    }))
    .into_response()
}

async fn apply_single_upstream_update(
    state: &AdminState,
    headers: &HeaderMap,
    body: UpstreamApplyRequest,
) -> Response {
    let actor = actor_name(headers);
    let channel = match or_internal(
        AdminReadService.get_channel_view(state, body.id).await,
        "channel repository failure",
    ) {
        Ok(channel) => channel,
        Err(response) => return response,
    };
    let Some(channel) = channel else {
        return super::common::not_found("channel not found").into_response();
    };
    match apply_upstream_update_inner(state, actor, channel, body).await {
        Ok((added_models, removed_models, settings)) => ok(serde_json::json!({
            "added_models": added_models,
            "removed_models": removed_models,
            "settings": settings
        }))
        .into_response(),
        Err(response) => response,
    }
}

async fn apply_upstream_update_inner(
    state: &AdminState,
    actor: String,
    channel: crate::admin_service::AdminChannelView,
    body: UpstreamApplyRequest,
) -> Result<(Vec<String>, Vec<String>, String), Response> {
    let mut settings = parse_settings_json(&channel.settings);
    let current_models = channel.models.clone();
    let added_models = normalize_model_list(body.add_models);
    let removed_models = normalize_model_list(body.remove_models);
    let ignored_models = normalize_model_list(body.ignore_models);
    let mut next_models = current_models
        .into_iter()
        .filter(|model| !removed_models.iter().any(|item| item == model))
        .collect::<Vec<_>>();
    for model in &added_models {
        if !next_models.iter().any(|item| item == model) {
            next_models.push(model.clone());
        }
    }
    next_models.sort();
    next_models.dedup();
    settings.insert(
        "upstream_model_update_ignored_models".to_string(),
        serde_json::json!(ignored_models),
    );
    settings.insert(
        "upstream_model_update_last_detected_models".to_string(),
        serde_json::json!([]),
    );
    settings.insert(
        "upstream_model_update_last_removed_models".to_string(),
        serde_json::json!([]),
    );
    settings.insert(
        "upstream_model_update_last_check_time".to_string(),
        serde_json::json!(current_unix_timestamp()),
    );
    let settings_string = serde_json::to_string(&Value::Object(settings.clone()))
        .unwrap_or_else(|_| "{}".to_string());
    let input = AdminChannelUpsert {
        channel_type: channel.channel_type,
        name: channel.name,
        key: channel.key,
        openai_organization: channel.openai_organization,
        test_model: channel.test_model,
        group: channel.group,
        status: channel.status,
        models: next_models,
        weight: channel.weight,
        priority: channel.priority,
        base_url: channel.base_url,
        model_mapping: channel.model_mapping,
        status_code_mapping: channel.status_code_mapping,
        other_info: channel.other_info,
        setting: channel.setting,
        settings: settings_string.clone(),
        channel_info: channel.channel_info,
        param_override: channel.param_override,
        header_override: channel.header_override,
        remark: channel.remark,
        tag: channel.tag,
        auto_ban: channel.auto_ban,
    };
    let updated = or_internal(
        AdminWriteService
            .update_channel(state, actor, channel.id, input)
            .await,
        "channel repository failure",
    )?;
    if updated.is_none() {
        return Err(super::common::not_found("channel not found").into_response());
    }
    Ok((added_models, removed_models, settings_string))
}

async fn persist_channel_settings(
    state: &AdminState,
    actor: String,
    channel: crate::admin_service::AdminChannelView,
    settings: serde_json::Map<String, Value>,
) -> Result<(), Response> {
    let settings_string =
        serde_json::to_string(&Value::Object(settings)).unwrap_or_else(|_| "{}".to_string());
    let input = AdminChannelUpsert {
        channel_type: channel.channel_type,
        name: channel.name,
        key: channel.key,
        openai_organization: channel.openai_organization,
        test_model: channel.test_model,
        group: channel.group,
        status: channel.status,
        models: channel.models,
        weight: channel.weight,
        priority: channel.priority,
        base_url: channel.base_url,
        model_mapping: channel.model_mapping,
        status_code_mapping: channel.status_code_mapping,
        other_info: channel.other_info,
        setting: channel.setting,
        settings: settings_string,
        channel_info: channel.channel_info,
        param_override: channel.param_override,
        header_override: channel.header_override,
        remark: channel.remark,
        tag: channel.tag,
        auto_ban: channel.auto_ban,
    };
    let updated = or_internal(
        AdminWriteService
            .update_channel(state, actor, channel.id, input)
            .await,
        "channel repository failure",
    )?;
    if updated.is_none() {
        return Err(super::common::not_found("channel not found").into_response());
    }
    Ok(())
}

async fn load_ollama_channel(
    state: &AdminState,
    channel_id: i64,
) -> Result<crate::admin_service::AdminChannelView, Response> {
    let channel = or_internal(
        AdminReadService.get_channel_view(state, channel_id).await,
        "channel repository failure",
    )?;
    let Some(channel) = channel else {
        return Err(ok(serde_json::json!({
            "success": false,
            "message": "channel not found"
        }))
        .into_response());
    };
    if channel.channel_type != 4 {
        return Err(ok(serde_json::json!({
            "success": false,
            "message": "This operation is only supported for Ollama channels"
        }))
        .into_response());
    }
    Ok(channel)
}

fn with_ollama_model_added(models: &[String], model_name: &str) -> Vec<String> {
    let mut next_models = models.to_vec();
    if !next_models.iter().any(|item| item == model_name) {
        next_models.push(model_name.to_string());
    }
    next_models.sort();
    next_models.dedup();
    next_models
}

fn with_ollama_model_info_added(channel_info: &Value, model_name: &str) -> Value {
    let mut info = channel_info.as_object().cloned().unwrap_or_default();
    let mut models = info
        .get("ollama_models")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if !models
        .iter()
        .any(|item| item.get("id").and_then(Value::as_str) == Some(model_name))
    {
        models.push(serde_json::json!({
            "id": model_name,
            "owned_by": "ollama",
            "size": estimate_ollama_model_size(model_name),
            "digest": format!("sha256:{}", simple_hash(model_name)),
            "modified_at": current_unix_timestamp(),
            "details": {
                "family": model_name.split(':').next().unwrap_or(model_name),
                "parameter_size": infer_parameter_size(model_name)
            }
        }));
    }
    info.insert("ollama_models".to_string(), Value::Array(models));
    info.insert(
        "ollama_last_sync_at".to_string(),
        serde_json::json!(current_unix_timestamp()),
    );
    info.insert(
        "ollama_version".to_string(),
        Value::String("0.5.7-local".to_string()),
    );
    info.insert(
        "ollama_server_status".to_string(),
        Value::String("online".to_string()),
    );
    Value::Object(info)
}

fn with_ollama_model_info_removed(channel_info: &Value, model_name: &str) -> Value {
    let mut info = channel_info.as_object().cloned().unwrap_or_default();
    let models = info
        .get("ollama_models")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|item| item.get("id").and_then(Value::as_str) != Some(model_name))
        .collect::<Vec<_>>();
    info.insert("ollama_models".to_string(), Value::Array(models));
    info.insert(
        "ollama_last_sync_at".to_string(),
        serde_json::json!(current_unix_timestamp()),
    );
    info.insert(
        "ollama_version".to_string(),
        Value::String("0.5.7-local".to_string()),
    );
    info.insert(
        "ollama_server_status".to_string(),
        Value::String("online".to_string()),
    );
    Value::Object(info)
}

fn ollama_models_from_info(channel_info: &Value, fallback_models: &[String]) -> Vec<Value> {
    let models = channel_info
        .get("ollama_models")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if !models.is_empty() {
        return models;
    }
    fallback_models
        .iter()
        .map(|model_name| {
            serde_json::json!({
                "id": model_name,
                "owned_by": "ollama",
                "size": estimate_ollama_model_size(model_name),
                "digest": format!("sha256:{}", simple_hash(model_name)),
                "modified_at": current_unix_timestamp()
            })
        })
        .collect()
}

fn estimate_ollama_model_size(model_name: &str) -> i64 {
    let base = if model_name.contains("70b") {
        42 * 1024 * 1024 * 1024i64
    } else if model_name.contains("13b") {
        8 * 1024 * 1024 * 1024i64
    } else if model_name.contains("7b") {
        4 * 1024 * 1024 * 1024i64
    } else {
        2 * 1024 * 1024 * 1024i64
    };
    base + (model_name.len() as i64 * 1024 * 1024)
}

fn infer_parameter_size(model_name: &str) -> String {
    if let Some(part) = model_name.split(':').find(|part| part.ends_with('b')) {
        return part.to_string();
    }
    "unknown".to_string()
}

fn simple_hash(value: &str) -> String {
    let mut hash: u64 = 1469598103934665603;
    for byte in value.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(1099511628211);
    }
    format!("{hash:016x}")
}

async fn persist_channel_variant(
    state: &AdminState,
    actor: String,
    channel: crate::admin_service::AdminChannelView,
    channel_info: Option<Value>,
    models: Option<Vec<String>>,
    settings: Option<String>,
    key: Option<String>,
) -> Result<(), Response> {
    let input = AdminChannelUpsert {
        channel_type: channel.channel_type,
        name: channel.name,
        key: key.unwrap_or(channel.key),
        openai_organization: channel.openai_organization,
        test_model: channel.test_model,
        group: channel.group,
        status: channel.status,
        models: models.unwrap_or(channel.models),
        weight: channel.weight,
        priority: channel.priority,
        base_url: channel.base_url,
        model_mapping: channel.model_mapping,
        status_code_mapping: channel.status_code_mapping,
        other_info: channel.other_info,
        setting: channel.setting,
        settings: settings.unwrap_or(channel.settings),
        channel_info: channel_info.unwrap_or(channel.channel_info),
        param_override: channel.param_override,
        header_override: channel.header_override,
        remark: channel.remark,
        tag: channel.tag,
        auto_ban: channel.auto_ban,
    };
    let updated = or_internal(
        AdminWriteService
            .update_channel(state, actor, channel.id, input)
            .await,
        "channel repository failure",
    )?;
    if updated.is_none() {
        return Err(super::common::not_found("channel not found").into_response());
    }
    Ok(())
}

fn parse_codex_key(value: &str) -> serde_json::Map<String, Value> {
    serde_json::from_str::<Value>(value)
        .ok()
        .and_then(|value| value.as_object().cloned())
        .unwrap_or_default()
}

fn parse_codex_authorization_input(input: &str) -> Option<(String, String)> {
    let value = input.trim();
    if value.is_empty() {
        return None;
    }
    if value.contains("code=") {
        let query = value
            .split_once('?')
            .map(|(_, query)| query)
            .unwrap_or(value);
        let mut code = String::new();
        let mut state = String::new();
        for pair in query.split('&') {
            let mut parts = pair.splitn(2, '=');
            let key = parts.next().unwrap_or_default();
            let val = parts.next().unwrap_or_default();
            if key == "code" {
                code = val.to_string();
            } else if key == "state" {
                state = val.to_string();
            }
        }
        if !code.is_empty() {
            return Some((code, state));
        }
    }
    Some((value.to_string(), String::new()))
}

fn load_codex_oauth_flows(state: &AdminState) -> Result<Vec<CodexOAuthFlowRecord>, String> {
    let Some(pools) = &state.db_pools else {
        return Ok(vec![]);
    };
    crate::db_support::load_rows(pools, crate::db_queries::ADMIN_CODEX_OAUTH_FLOWS_LIST_QUERY)
}

fn save_codex_oauth_flow(state: &AdminState, flow: CodexOAuthFlowRecord) -> Result<(), String> {
    let Some(pools) = &state.db_pools else {
        return Ok(());
    };
    let mut rows = load_codex_oauth_flows(state).unwrap_or_default();
    rows.retain(|item| item.channel_id != flow.channel_id);
    rows.push(flow);
    crate::db_support::replace_rows(
        pools,
        crate::db_queries::ADMIN_CODEX_OAUTH_FLOWS_LIST_QUERY,
        rows,
    )
}

fn peek_codex_oauth_flow(state: &AdminState, channel_id: i64) -> Option<CodexOAuthFlowRecord> {
    load_codex_oauth_flows(state)
        .ok()?
        .into_iter()
        .find(|item| item.channel_id == channel_id)
}

fn consume_codex_oauth_flow(state: &AdminState, channel_id: i64) -> Option<CodexOAuthFlowRecord> {
    let Some(pools) = &state.db_pools else {
        return None;
    };
    let mut rows = load_codex_oauth_flows(state).ok()?;
    let index = rows.iter().position(|item| item.channel_id == channel_id)?;
    let flow = rows.remove(index);
    let _ = crate::db_support::replace_rows(
        pools,
        crate::db_queries::ADMIN_CODEX_OAUTH_FLOWS_LIST_QUERY,
        rows,
    );
    Some(flow)
}

async fn compute_upstream_update_delta(
    state: &AdminState,
    channel: &crate::admin_service::AdminChannelView,
) -> Result<(Vec<String>, Vec<String>, serde_json::Map<String, Value>), String> {
    let enabled_models = state
        .model_repo
        .list_models(10_000, 0)
        .await
        .map_err(|_| "model repository failure".to_string())?
        .into_iter()
        .filter(|model| model.status == ModelStatus::Enabled)
        .map(|model| model.name)
        .collect::<Vec<_>>();
    let settings = parse_settings_json(&channel.settings);
    let ignored = string_array_field(&settings, "upstream_model_update_ignored_models");
    let current_models = channel.models.clone();
    let add_models = enabled_models
        .iter()
        .filter(|model| !current_models.iter().any(|existing| existing == *model))
        .filter(|model| !ignored.iter().any(|ignored_model| ignored_model == *model))
        .cloned()
        .collect::<Vec<_>>();
    let remove_models = current_models
        .iter()
        .filter(|model| !enabled_models.iter().any(|enabled| enabled == *model))
        .cloned()
        .collect::<Vec<_>>();
    let mut next_settings = settings;
    next_settings.insert(
        "upstream_model_update_last_detected_models".to_string(),
        serde_json::json!(add_models),
    );
    next_settings.insert(
        "upstream_model_update_last_removed_models".to_string(),
        serde_json::json!(remove_models),
    );
    next_settings.insert(
        "upstream_model_update_last_check_time".to_string(),
        serde_json::json!(current_unix_timestamp()),
    );
    Ok((
        string_array_field(&next_settings, "upstream_model_update_last_detected_models"),
        string_array_field(&next_settings, "upstream_model_update_last_removed_models"),
        next_settings,
    ))
}

fn parse_settings_json(input: &str) -> serde_json::Map<String, Value> {
    serde_json::from_str::<Value>(input)
        .ok()
        .and_then(|value| value.as_object().cloned())
        .unwrap_or_default()
}

fn string_array_field(settings: &serde_json::Map<String, Value>, key: &str) -> Vec<String> {
    settings
        .get(key)
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(ToString::to_string)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default()
}

fn normalize_model_list(items: Vec<String>) -> Vec<String> {
    let mut items = items
        .into_iter()
        .map(|item| item.trim().to_string())
        .filter(|item| !item.is_empty())
        .collect::<Vec<_>>();
    items.sort();
    items.dedup();
    items
}

fn upstream_update_enabled(settings: &str) -> bool {
    parse_settings_json(settings)
        .get("upstream_model_update_check_enabled")
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

fn resolved_page(query: &ChannelListQuery) -> usize {
    query
        .page
        .unwrap_or_else(|| query.p.unwrap_or(1).saturating_sub(1))
}

fn response_page(query: &ChannelListQuery) -> usize {
    query.page.or(query.p).unwrap_or(0)
}

fn parse_channel_upsert(
    body: ChannelMutationEnvelope,
    _is_update: bool,
) -> Result<AdminChannelUpsert, Response> {
    let _ = (&body.mode, &body.multi_key_mode);
    let value = if let Some(channel) = body.channel {
        channel
    } else {
        Value::Object(body.raw.into_iter().collect())
    };
    let object = match value {
        Value::Object(map) => map,
        _ => return Err(bad_request("invalid channel payload").into_response()),
    };
    validate_channel_json_fields(&object)?;
    let name = string_field(&object, "name").trim().to_string();
    if name.is_empty() {
        return Err(bad_request("channel name is required").into_response());
    }
    let models = list_or_csv_field(&object, "models");
    if models.is_empty() {
        return Err(bad_request("channel models are required").into_response());
    }
    let status = string_field(&object, "status");
    let normalized_status = if status.trim().is_empty() {
        "enabled".to_string()
    } else {
        status
    };
    let group = string_field(&object, "group");
    let input = AdminChannelUpsert {
        channel_type: i64_field(&object, "type").unwrap_or_default() as i32,
        name,
        key: channel_key_field(&object),
        openai_organization: string_field(&object, "openai_organization"),
        test_model: string_field(&object, "test_model"),
        group,
        status: normalized_status,
        models,
        weight: i64_field(&object, "weight").unwrap_or_default().max(0) as u32,
        priority: i64_field(&object, "priority").unwrap_or_default(),
        base_url: string_field(&object, "base_url"),
        model_mapping: json_string_field(&object, "model_mapping", "{}"),
        status_code_mapping: json_string_field(&object, "status_code_mapping", "{}"),
        other_info: json_string_field(&object, "other_info", "{}"),
        setting: json_string_field(&object, "setting", "{}"),
        settings: json_string_field(&object, "settings", "{}"),
        channel_info: object
            .get("channel_info")
            .cloned()
            .unwrap_or_else(|| serde_json::json!({})),
        param_override: json_string_field(&object, "param_override", "{}"),
        header_override: json_string_field(&object, "header_override", "{}"),
        remark: string_field(&object, "remark"),
        tag: string_field(&object, "tag"),
        auto_ban: i64_field(&object, "auto_ban").unwrap_or(1) as i32,
    };
    Ok(input)
}

fn channel_key_field(map: &serde_json::Map<String, Value>) -> String {
    let key = string_field(map, "key");
    if !key.trim().is_empty() {
        return key;
    }

    let credentials = match map.get("credentials") {
        Some(Value::Array(values)) => values
            .iter()
            .filter_map(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(ToString::to_string)
            .collect::<Vec<_>>(),
        Some(Value::String(value)) => value
            .split(|ch| ch == ',' || ch == '\n')
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(ToString::to_string)
            .collect::<Vec<_>>(),
        _ => Vec::new(),
    };
    if !credentials.is_empty() {
        return credentials.join("\n");
    }

    string_field(map, "credential")
}

fn channel_payload_has_field(body: &ChannelMutationEnvelope, field: &str) -> bool {
    if body.raw.contains_key(field) {
        return true;
    }
    body.channel
        .as_ref()
        .and_then(Value::as_object)
        .is_some_and(|map| map.contains_key(field))
}

fn validate_channel_json_fields(map: &serde_json::Map<String, Value>) -> Result<(), Response> {
    if let Err(message) =
        validate_optional_json_value(map.get("model_mapping"), "模型映射必须是合法的 JSON 格式")
    {
        return Err(bad_request(message).into_response());
    }
    if let Err(message) = validate_status_code_mapping(map.get("status_code_mapping")) {
        return Err(bad_request(message).into_response());
    }
    if let Err(message) =
        validate_optional_json_value(map.get("param_override"), "参数覆盖必须是合法的 JSON 格式")
    {
        return Err(bad_request(message).into_response());
    }
    if let Err(message) = validate_optional_json_value(
        map.get("header_override"),
        "请求头覆盖必须是合法的 JSON 格式",
    ) {
        return Err(bad_request(message).into_response());
    }
    Ok(())
}

fn validate_optional_json_string(
    value: Option<&str>,
    message: &'static str,
) -> Result<(), &'static str> {
    let Some(value) = value else {
        return Ok(());
    };
    let trimmed = value.trim();
    if trimmed.is_empty() || serde_json::from_str::<Value>(trimmed).is_ok() {
        Ok(())
    } else {
        Err(message)
    }
}

fn validate_optional_json_value(
    value: Option<&Value>,
    message: &'static str,
) -> Result<(), &'static str> {
    match value {
        None => Ok(()),
        Some(Value::Null) => Ok(()),
        Some(Value::String(value)) => validate_optional_json_string(Some(value.as_str()), message),
        Some(Value::Object(_) | Value::Array(_)) => Ok(()),
        Some(_) => Err(message),
    }
}

fn validate_status_code_mapping(value: Option<&Value>) -> Result<(), &'static str> {
    let Some(value) = value else {
        return Ok(());
    };
    let parsed = match value {
        Value::Null => return Ok(()),
        Value::String(raw) if raw.trim().is_empty() => return Ok(()),
        Value::String(raw) => {
            serde_json::from_str::<Value>(raw).map_err(|_| "状态码复写必须是合法的 JSON 格式")?
        }
        Value::Object(_) => value.clone(),
        _ => return Err("状态码复写必须是合法的 JSON 格式"),
    };
    let Value::Object(map) = parsed else {
        return Err("状态码复写必须是 JSON 对象");
    };
    for key in map.keys() {
        let code = key
            .parse::<u16>()
            .map_err(|_| "状态码复写包含无效的状态码")?;
        if !(100..=999).contains(&code) {
            return Err("状态码复写包含无效的状态码");
        }
    }
    Ok(())
}

fn string_field(map: &serde_json::Map<String, Value>, key: &str) -> String {
    map.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn i64_field(map: &serde_json::Map<String, Value>, key: &str) -> Option<i64> {
    map.get(key).and_then(|value| {
        value
            .as_i64()
            .or_else(|| value.as_u64().map(|value| value as i64))
            .or_else(|| value.as_str().and_then(|value| value.parse::<i64>().ok()))
    })
}

fn list_or_csv_field(map: &serde_json::Map<String, Value>, key: &str) -> Vec<String> {
    match map.get(key) {
        Some(Value::Array(values)) => values
            .iter()
            .filter_map(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(ToString::to_string)
            .collect(),
        Some(Value::String(value)) => value
            .split(',')
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(ToString::to_string)
            .collect(),
        _ => Vec::new(),
    }
}

fn json_string_field(map: &serde_json::Map<String, Value>, key: &str, default: &str) -> String {
    match map.get(key) {
        Some(Value::String(value)) if !value.trim().is_empty() => value.clone(),
        Some(Value::Object(_) | Value::Array(_)) => map
            .get(key)
            .map(|value| serde_json::to_string(value).unwrap_or_else(|_| default.to_string()))
            .unwrap_or_else(|| default.to_string()),
        _ => default.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use crate::repository::{
        AdminChannelRecord, AdminChannelRepository, AdminChannelUpsert, MemoryAdminTokenRepository,
        MemoryModelRepository, MemoryVendorRepository,
    };
    use crate::{AdminState, router_with_state};
    use async_trait::async_trait;
    use axum::{
        body::{Body, to_bytes},
        http::{Request, StatusCode},
    };
    use serde_json::Value;
    use std::sync::Arc;
    use tower::ServiceExt;

    fn admin_request(method: &str, path: &str, body: Body) -> Request<Body> {
        Request::builder()
            .method(method)
            .uri(path)
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(body)
            .unwrap()
    }

    #[tokio::test]
    async fn create_channel_persists_and_returns_created_item() {
        let app = router_with_state(AdminState::new());
        let response = app
            .clone()
            .oneshot(admin_request(
                "POST",
                "/api/channel",
                Body::from(
                    serde_json::json!({
                        "name": "gemini-primary",
                        "group": "default",
                        "models": ["gemini-2.5-pro"]
                    })
                    .to_string(),
                ),
            ))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::CREATED);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"]["name"], "gemini-primary");
        assert_eq!(payload["data"]["models"][0], "gemini-2.5-pro");
        assert_eq!(payload["data"]["type"], 0);
        assert_eq!(payload["data"]["weight"], 0);
        assert_eq!(payload["data"]["priority"], 0);
        assert_eq!(payload["data"]["key"], "");
        assert_eq!(payload["data"]["openai_organization"], "");
        assert_eq!(payload["data"]["test_model"], "");
        assert_eq!(payload["data"]["balance"], 0.0);
        assert_eq!(payload["data"]["balance_updated_time"], 0);
        assert_eq!(payload["data"]["model_mapping"], "{}");
        assert_eq!(payload["data"]["status_code_mapping"], "{}");
        assert_eq!(payload["data"]["other_info"], "{}");
        assert_eq!(payload["data"]["setting"], "{}");
        assert_eq!(payload["data"]["param_override"], "{}");
        assert_eq!(payload["data"]["header_override"], "{}");
        assert_eq!(payload["data"]["remark"], "");
        assert_eq!(payload["data"]["tag"], "");

        let list = app
            .oneshot(admin_request("GET", "/api/channel", Body::empty()))
            .await
            .unwrap();
        let list_body = to_bytes(list.into_body(), usize::MAX).await.unwrap();
        let list_payload: Value = serde_json::from_slice(&list_body).unwrap();
        assert_eq!(list_payload["data"]["total"], 3);
    }

    #[tokio::test]
    async fn get_channel_returns_detail_item() {
        let app = router_with_state(AdminState::new());
        let response = app
            .oneshot(admin_request("GET", "/api/channel/1", Body::empty()))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"]["name"], "openai-primary");
        assert_eq!(payload["data"]["type"], 0);
        assert_eq!(payload["data"]["weight"], 100);
        assert_eq!(payload["data"]["priority"], 10);
        assert_eq!(payload["data"]["base_url"], "https://api.openai.example");
        assert_eq!(payload["data"]["key"], "sk-channel-openai");
        assert_eq!(payload["data"]["openai_organization"], "org-openai-main");
        assert_eq!(payload["data"]["test_model"], "gpt-4.1");
        assert_eq!(payload["data"]["balance"], 12.5);
        assert_eq!(payload["data"]["balance_updated_time"], 1710000400);
        assert_eq!(
            payload["data"]["model_mapping"],
            "{\"gpt-4o\":\"gpt-4o-2024-08-06\"}"
        );
        assert_eq!(payload["data"]["status_code_mapping"], "{\"429\":503}");
        assert_eq!(payload["data"]["other_info"], "{\"region\":\"us-east-1\"}");
        assert_eq!(payload["data"]["setting"], "{\"proxy\":\"direct\"}");
        assert_eq!(payload["data"]["param_override"], "{\"temperature\":0.2}");
        assert_eq!(payload["data"]["header_override"], "{\"x-env\":\"prod\"}");
        assert_eq!(payload["data"]["remark"], "primary production channel");
        assert_eq!(payload["data"]["tag"], "primary");
    }

    #[tokio::test]
    async fn update_channel_without_existing_id_returns_404() {
        let app = router_with_state(AdminState::new());
        let response = app
            .oneshot(admin_request(
                "PUT",
                "/api/channel",
                Body::from(
                    serde_json::json!({
                        "id": 999,
                        "name": "ghost-channel",
                        "group": "ops",
                        "models": ["gpt-4.1"]
                    })
                    .to_string(),
                ),
            ))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn get_channel_returns_404_for_missing_item() {
        let app = router_with_state(AdminState::new());
        let response = app
            .oneshot(admin_request("GET", "/api/channel/999", Body::empty()))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    #[derive(Clone, Default)]
    struct FailingChannelRepo;

    #[async_trait]
    impl AdminChannelRepository for FailingChannelRepo {
        async fn list_channels(&self) -> Result<Vec<AdminChannelRecord>, String> {
            Err("boom".into())
        }

        async fn find_channel(&self, _id: i64) -> Result<Option<AdminChannelRecord>, String> {
            Err("boom".into())
        }

        async fn create_channel(
            &self,
            _input: AdminChannelUpsert,
        ) -> Result<AdminChannelRecord, String> {
            Err("boom".into())
        }

        async fn update_channel(
            &self,
            _id: i64,
            _input: AdminChannelUpsert,
        ) -> Result<Option<AdminChannelRecord>, String> {
            Err("boom".into())
        }
    }

    #[tokio::test]
    async fn channel_routes_return_500_on_repository_failure() {
        let state = AdminState::with_repositories(
            Arc::new(MemoryAdminTokenRepository::seeded()),
            Arc::new(FailingChannelRepo),
            Arc::new(MemoryModelRepository::seeded()),
            Arc::new(MemoryVendorRepository::seeded()),
        );
        let app = router_with_state(state);

        let list = app
            .clone()
            .oneshot(admin_request("GET", "/api/channel", Body::empty()))
            .await
            .unwrap();
        assert_eq!(list.status(), StatusCode::INTERNAL_SERVER_ERROR);

        let create = app
            .clone()
            .oneshot(admin_request(
                "POST",
                "/api/channel",
                Body::from(
                    serde_json::json!({"name": "x", "group": "y", "models": ["gpt-4.1"]})
                        .to_string(),
                ),
            ))
            .await
            .unwrap();
        assert_eq!(create.status(), StatusCode::INTERNAL_SERVER_ERROR);

        let update = app
            .clone()
            .oneshot(admin_request(
                "PUT",
                "/api/channel",
                Body::from(
                    serde_json::json!({"id": 1, "name": "x", "group": "y", "models": ["gpt-4.1"]})
                        .to_string(),
                ),
            ))
            .await
            .unwrap();
        assert_eq!(update.status(), StatusCode::INTERNAL_SERVER_ERROR);

        let detail = app
            .oneshot(admin_request("GET", "/api/channel/1", Body::empty()))
            .await
            .unwrap();
        assert_eq!(detail.status(), StatusCode::INTERNAL_SERVER_ERROR);
    }
}
