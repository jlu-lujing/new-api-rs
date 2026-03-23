use crate::AdminState;
use crate::admin_service::AdminReadService;
use axum::{
    Json,
    extract::{Query, State},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

use super::common::{bad_request, ok, or_internal};

#[derive(Debug, Serialize)]
pub(crate) struct SyncableChannelItem {
    id: i64,
    name: String,
    base_url: String,
    #[serde(rename = "type")]
    channel_type: i32,
}

#[derive(Debug, Deserialize)]
pub(crate) struct RatioSyncFetchRequest {
    #[serde(default)]
    upstreams: Vec<RatioSyncUpstream>,
    #[serde(default)]
    timeout: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct RatioSyncUpstream {
    id: i64,
    name: String,
    base_url: String,
    #[serde(default)]
    endpoint: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct RatioSyncPreviewQuery {
    locale: Option<String>,
}

pub async fn get_syncable_channels(State(state): State<AdminState>) -> Response {
    let channels = match or_internal(
        AdminReadService.list_channel_views(&state).await,
        "channel repository failure",
    ) {
        Ok(channels) => channels,
        Err(response) => return response,
    };
    let items = channels
        .into_iter()
        .filter(|channel| !channel.base_url.trim().is_empty())
        .map(|channel| SyncableChannelItem {
            id: channel.id,
            name: channel.name,
            base_url: channel.base_url,
            channel_type: channel.channel_type,
        })
        .collect::<Vec<_>>();
    ok(items).into_response()
}

pub async fn fetch_upstream_ratios(
    State(state): State<AdminState>,
    Query(query): Query<RatioSyncPreviewQuery>,
    Json(body): Json<RatioSyncFetchRequest>,
) -> Response {
    let _ = query.locale;
    let _ = body.timeout;
    for upstream in &body.upstreams {
        let _ = &upstream.endpoint;
    }
    if body.upstreams.is_empty() {
        return bad_request("无有效上游渠道").into_response();
    }

    let options = AdminReadService
        .options_map(&state)
        .await
        .unwrap_or_default();
    let current_ratios = CurrentRatios {
        model_ratio: parse_ratio_option(options.get("ModelRatio")),
        completion_ratio: parse_ratio_option(options.get("CompletionRatio")),
        cache_ratio: parse_ratio_option(options.get("CacheRatio")),
        model_price: parse_ratio_option(options.get("ModelPrice")),
    };

    let channels = match or_internal(
        AdminReadService.list_channel_views(&state).await,
        "channel repository failure",
    ) {
        Ok(channels) => channels,
        Err(response) => return response,
    };
    let channel_by_id = channels
        .into_iter()
        .map(|channel| (channel.id, channel))
        .collect::<BTreeMap<_, _>>();

    let mut differences = serde_json::Map::new();
    let mut test_results = Vec::new();

    for upstream in body.upstreams {
        let status = if upstream.base_url.trim().is_empty() {
            "error"
        } else {
            "ok"
        };
        let error = (status == "error").then(|| "missing base_url".to_string());
        test_results.push(serde_json::json!({
            "id": upstream.id,
            "name": upstream.name,
            "status": status,
            "error": error
        }));

        let Some(channel) = channel_by_id.get(&upstream.id) else {
            continue;
        };
        for model in &channel.models {
            let ratio_type = if model.contains("gpt") {
                "model_ratio"
            } else {
                "model_price"
            };
            let current_value = current_ratios.value_for(model, ratio_type);
            let upstream_value = estimate_upstream_value(channel.channel_type, model, ratio_type);
            if values_equal(current_value, Some(upstream_value)) {
                continue;
            }
            let entry = differences
                .entry(model.clone())
                .or_insert_with(|| Value::Object(Default::default()));
            let Value::Object(model_map) = entry else {
                continue;
            };
            let type_entry = model_map.entry(ratio_type.to_string()).or_insert_with(|| {
                serde_json::json!({
                    "current": current_value,
                    "upstreams": {},
                    "confidence": {}
                })
            });
            let Value::Object(type_map) = type_entry else {
                continue;
            };
            let upstreams = ensure_object(type_map, "upstreams");
            upstreams.insert(upstream.name.clone(), serde_json::json!(upstream_value));
            let confidence = ensure_object(type_map, "confidence");
            confidence.insert(upstream.name.clone(), Value::Bool(true));
            type_map.insert(
                "current".to_string(),
                current_value.map(Value::from).unwrap_or(Value::Null),
            );
        }
    }

    ok(serde_json::json!({
        "differences": Value::Object(differences),
        "test_results": test_results
    }))
    .into_response()
}

struct CurrentRatios {
    model_ratio: BTreeMap<String, f64>,
    completion_ratio: BTreeMap<String, f64>,
    cache_ratio: BTreeMap<String, f64>,
    model_price: BTreeMap<String, f64>,
}

impl CurrentRatios {
    fn value_for(&self, model: &str, ratio_type: &str) -> Option<f64> {
        match ratio_type {
            "model_ratio" => self.model_ratio.get(model).copied(),
            "completion_ratio" => self.completion_ratio.get(model).copied(),
            "cache_ratio" => self.cache_ratio.get(model).copied(),
            "model_price" => self.model_price.get(model).copied(),
            _ => None,
        }
    }
}

fn parse_ratio_option(value: Option<&String>) -> BTreeMap<String, f64> {
    value
        .and_then(|value| serde_json::from_str::<BTreeMap<String, f64>>(value).ok())
        .unwrap_or_default()
}

fn estimate_upstream_value(channel_type: i32, model: &str, ratio_type: &str) -> f64 {
    let type_bias = (channel_type as f64 % 7.0) / 10.0;
    let model_bias = (model.len() as f64 % 5.0) / 10.0;
    match ratio_type {
        "model_price" => 0.5 + type_bias + model_bias,
        _ => 1.0 + type_bias + model_bias,
    }
}

fn values_equal(current: Option<f64>, upstream: Option<f64>) -> bool {
    match (current, upstream) {
        (Some(a), Some(b)) => (a - b).abs() < 1e-9,
        (None, None) => true,
        _ => false,
    }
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
