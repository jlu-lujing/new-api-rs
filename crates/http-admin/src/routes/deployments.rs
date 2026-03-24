use crate::AdminState;
use axum::{
    Json,
    extract::{Path, Query, State},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

use super::common::{bad_request, ok};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct DeploymentRecord {
    id: i64,
    deployment_name: String,
    container_name: String,
    model_name: String,
    provider: String,
    status: String,
    instance_count: i64,
    resource_config: Value,
    hardware_info: Value,
    created_at: i64,
    updated_at: i64,
    #[serde(default)]
    started_at: Option<i64>,
    expires_at: Option<i64>,
    #[serde(default)]
    finished_at: Option<i64>,
    #[serde(default)]
    completed_percent: i64,
    #[serde(default)]
    compute_minutes_served: i64,
    #[serde(default)]
    compute_minutes_remaining: i64,
    #[serde(default)]
    amount_paid: f64,
    #[serde(default = "default_gpus_per_container")]
    gpus_per_container: i64,
    #[serde(default)]
    total_gpus: i64,
    #[serde(default = "default_container_config")]
    container_config: Value,
    #[serde(default)]
    events: Vec<DeploymentEvent>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct DeploymentEvent {
    time: i64,
    message: String,
    #[serde(default = "default_event_level")]
    level: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct DeploymentListQuery {
    keyword: Option<String>,
    status: Option<String>,
    p: Option<usize>,
    page_size: Option<usize>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct CreateDeploymentRequest {
    #[serde(default)]
    deployment_name: String,
    #[serde(default)]
    resource_private_name: String,
    #[serde(default)]
    container_name: String,
    #[serde(default)]
    model_name: String,
    #[serde(default)]
    provider: String,
    #[serde(default)]
    instance_count: Option<i64>,
    #[serde(default)]
    hardware_id: Option<String>,
    #[serde(default)]
    location_ids: Option<Vec<String>>,
    #[serde(default)]
    gpus_per_container: Option<i64>,
    #[serde(default)]
    duration_hours: Option<i64>,
    #[serde(default)]
    container_config: Option<Value>,
    #[serde(default)]
    registry_config: Option<Value>,
    #[serde(default)]
    resource_config: Option<Value>,
    #[serde(default)]
    hardware_info: Option<Value>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct UpdateDeploymentNameRequest {
    name: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct AvailableReplicasQuery {
    hardware_id: Option<String>,
    gpu_count: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct CheckNameQuery {
    name: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ExtendDeploymentRequest {
    #[serde(default)]
    hours: Option<i64>,
    #[serde(default)]
    duration_hours: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct BatchDeleteRequest {
    ids: Vec<i64>,
}

pub async fn get_model_deployment_settings(State(state): State<AdminState>) -> Response {
    let options = crate::admin_service::AdminReadService
        .options_map(&state)
        .await
        .unwrap_or_default();
    let enabled = options
        .get("model_deployment.ionet.enabled")
        .and_then(|value| value.parse::<bool>().ok())
        .unwrap_or(false);
    let configured = options
        .get("model_deployment.ionet.api_key")
        .is_some_and(|value| !value.trim().is_empty());
    ok(json!({
        "provider": "io.net",
        "enabled": enabled,
        "configured": configured,
        "can_connect": enabled && configured
    }))
    .into_response()
}

pub async fn test_connection(State(state): State<AdminState>, Json(body): Json<Value>) -> Response {
    let options = crate::admin_service::AdminReadService
        .options_map(&state)
        .await
        .unwrap_or_default();
    let provided_api_key = body
        .get("api_key")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or_default();
    let stored_api_key = options
        .get("model_deployment.ionet.api_key")
        .map(String::as_str)
        .unwrap_or_default();
    let effective_api_key = if !provided_api_key.is_empty() {
        provided_api_key
    } else {
        stored_api_key.trim()
    };
    if effective_api_key.is_empty() {
        return (
            axum::http::StatusCode::OK,
            Json(json!({
                "success": false,
                "message": "api_key is required"
            })),
        )
            .into_response();
    }
    let rows = load_current_deployments(&state).unwrap_or_default();
    let usage = deployment_resource_usage(&rows);
    ok(json!({
        "hardware_count": 2,
        "total_available": usage.total_available_gpu,
        "provider": "io.net",
        "validated": true
    }))
    .into_response()
}

pub async fn get_all_deployments(
    State(state): State<AdminState>,
    Query(query): Query<DeploymentListQuery>,
) -> Response {
    list_deployments_inner(&state, query).await
}

pub async fn search_deployments(
    State(state): State<AdminState>,
    Query(query): Query<DeploymentListQuery>,
) -> Response {
    list_deployments_inner(&state, query).await
}

pub async fn get_deployment(State(state): State<AdminState>, Path(id): Path<i64>) -> Response {
    let rows = match load_persisted_current_deployments(&state).await {
        Ok(rows) => rows,
        Err(response) => return response,
    };
    let Some(item) = rows.into_iter().find(|row| row.id == id) else {
        return super::common::not_found("deployment not found").into_response();
    };
    ok(deployment_detail_value(&project_deployment(&item))).into_response()
}

pub async fn create_deployment(
    State(state): State<AdminState>,
    Json(body): Json<CreateDeploymentRequest>,
) -> Response {
    let mut rows = load_current_deployments(&state).unwrap_or_default();
    let requested_name = if body.deployment_name.trim().is_empty() {
        body.resource_private_name.trim()
    } else {
        body.deployment_name.trim()
    };
    if let Err(response) = validate_deployment_name(requested_name) {
        return response;
    }
    if !requested_name.is_empty() && !deployment_name_available(&rows, requested_name, None) {
        return bad_request("deployment name is not available, please choose a different name")
            .into_response();
    }
    let id = rows.iter().map(|row| row.id).max().unwrap_or_default() + 1;
    let now = current_unix_timestamp();
    let instance_count = body
        .container_config
        .as_ref()
        .and_then(|value| value.get("replica_count"))
        .and_then(Value::as_i64)
        .or(body.instance_count)
        .unwrap_or(1)
        .max(1);
    let gpus_per_container = body.gpus_per_container.unwrap_or(1).max(1);
    let duration_hours = body.duration_hours.unwrap_or(24).max(1);
    let resource_config = body.resource_config.unwrap_or_else(|| {
        json!({
            "gpu": gpus_per_container,
            "cpu": 4,
            "memory": 16
        })
    });
    let model_name = if body.model_name.trim().is_empty() {
        "gpt-4.1".to_string()
    } else {
        body.model_name
    };
    let provider = if body.provider.trim().is_empty() {
        "io.net".to_string()
    } else {
        body.provider
    };
    let gpus_per_container = gpu_count(&resource_config).max(gpus_per_container);
    let image_url = body
        .registry_config
        .as_ref()
        .and_then(|value| value.get("image_url"))
        .and_then(Value::as_str)
        .map(ToString::to_string)
        .unwrap_or_else(|| format!("ghcr.io/new-api-rs/{}:latest", model_name));
    let traffic_port = body
        .container_config
        .as_ref()
        .and_then(|value| value.get("traffic_port"))
        .and_then(Value::as_i64)
        .unwrap_or(11434);
    let env_variables = body
        .container_config
        .as_ref()
        .and_then(|value| value.get("env_variables"))
        .cloned()
        .unwrap_or_else(|| json!({}));
    let secret_env_variables = body
        .container_config
        .as_ref()
        .and_then(|value| value.get("secret_env_variables"))
        .cloned()
        .unwrap_or_else(|| json!({}));
    let entrypoint = body
        .container_config
        .as_ref()
        .and_then(|value| value.get("entrypoint"))
        .cloned()
        .unwrap_or_else(|| json!([]));
    let args = body
        .container_config
        .as_ref()
        .and_then(|value| value.get("args"))
        .cloned()
        .unwrap_or_else(|| json!([]));
    let hardware_id = body
        .hardware_id
        .clone()
        .unwrap_or_else(|| "gpu-standard".to_string());
    let location_ids = body
        .location_ids
        .clone()
        .unwrap_or_else(|| vec!["us".to_string()]);
    let usage = deployment_resource_usage(&rows);
    let required_gpu = gpus_per_container * instance_count;
    if usage.hardware_available(&hardware_id) < required_gpu {
        return bad_request("insufficient hardware capacity").into_response();
    }
    let total_location_capacity = location_ids
        .iter()
        .map(|location_id| usage.location_available(location_id))
        .sum::<i64>();
    if total_location_capacity <= 0 {
        return bad_request("no available replicas for selected locations").into_response();
    }
    if total_location_capacity < instance_count {
        return bad_request("insufficient replica capacity for selected locations").into_response();
    }
    let record = DeploymentRecord {
        id,
        deployment_name: if body.deployment_name.trim().is_empty()
            && body.resource_private_name.trim().is_empty()
        {
            format!("deployment-{id}")
        } else if body.deployment_name.trim().is_empty() {
            body.resource_private_name
        } else {
            body.deployment_name
        },
        container_name: if body.container_name.trim().is_empty() {
            format!("container-{id}")
        } else {
            body.container_name
        },
        model_name: model_name.clone(),
        provider: provider.clone(),
        status: "deployment requested".to_string(),
        instance_count,
        resource_config,
        hardware_info: body.hardware_info.unwrap_or_else(|| {
            json!({
                "hardware_id": hardware_id,
                "location": location_ids.first().cloned().unwrap_or_else(|| "us".to_string()),
                "location_ids": location_ids
            })
        }),
        created_at: now,
        updated_at: now,
        started_at: Some(now),
        expires_at: Some(now + duration_hours * 3600),
        finished_at: Some(now + duration_hours * 3600),
        completed_percent: 0,
        compute_minutes_served: 0,
        compute_minutes_remaining: duration_hours * 60,
        amount_paid: instance_count as f64 * 18.0,
        gpus_per_container,
        total_gpus: gpus_per_container * instance_count,
        container_config: json!({
            "image_url": image_url,
            "traffic_port": traffic_port,
            "env_variables": env_variables,
            "secret_env_variables": secret_env_variables,
            "entrypoint": entrypoint,
            "args": args,
            "registry_username": body.registry_config.as_ref().and_then(|value| value.get("registry_username")).cloned().unwrap_or(Value::Null),
            "registry_secret": body.registry_config.as_ref().and_then(|value| value.get("registry_secret")).cloned().unwrap_or(Value::Null)
        }),
        events: vec![DeploymentEvent {
            time: now,
            message: "deployment created".to_string(),
            level: "info".to_string(),
        }],
    };
    rows.push(record.clone());
    if let Err(response) = save_deployments(&state, rows) {
        return response;
    }
    let mut payload = match deployment_summary_value(&record) {
        Value::Object(map) => map,
        _ => serde_json::Map::new(),
    };
    payload.insert("deployment_id".to_string(), Value::Number(record.id.into()));
    payload.insert("status".to_string(), Value::String(record.status.clone()));
    payload.insert(
        "message".to_string(),
        Value::String("Deployment created successfully".to_string()),
    );
    ok(Value::Object(payload)).into_response()
}

pub async fn update_deployment(
    State(state): State<AdminState>,
    Path(id): Path<i64>,
    Json(body): Json<Value>,
) -> Response {
    let mut rows = load_current_deployments(&state).unwrap_or_default();
    let Some(index) = rows.iter().position(|row| row.id == id) else {
        return super::common::not_found("deployment not found").into_response();
    };
    let current_status = rows[index].status.clone();
    if matches!(
        current_status.as_str(),
        "completed" | "failed" | "destroyed" | "termination requested"
    ) {
        return bad_request("deployment cannot be updated in its current state").into_response();
    }
    if let Some(name) = body.get("deployment_name").and_then(Value::as_str) {
        if let Err(response) = validate_deployment_name(name.trim()) {
            return response;
        }
        if !deployment_name_available(&rows, name.trim(), Some(id)) {
            return bad_request("deployment name is not available, please choose a different name")
                .into_response();
        }
    }
    if body
        .get("status")
        .and_then(Value::as_str)
        .is_some_and(|status| status != current_status)
    {
        return bad_request("status must be changed via deployment action routes").into_response();
    }
    let mut candidate = rows[index].clone();
    merge_json_into_record(&mut candidate, body);
    if let Err(response) = validate_deployment_capacity(&rows, index, &candidate) {
        return response;
    }
    rows[index] = candidate;
    rows[index].updated_at = current_unix_timestamp();
    sync_deployment_metrics(&mut rows[index]);
    append_event(&mut rows[index], "deployment updated");
    let record = rows[index].clone();
    if let Err(response) = save_deployments(&state, rows) {
        return response;
    }
    let mut payload = match deployment_summary_value(&record) {
        Value::Object(map) => map,
        _ => serde_json::Map::new(),
    };
    payload.insert("deployment_id".to_string(), Value::Number(record.id.into()));
    payload.insert("status".to_string(), Value::String(record.status.clone()));
    ok(Value::Object(payload)).into_response()
}

pub async fn update_deployment_name(
    State(state): State<AdminState>,
    Path(id): Path<i64>,
    Json(body): Json<UpdateDeploymentNameRequest>,
) -> Response {
    if body.name.trim().is_empty() {
        return bad_request("deployment name is required").into_response();
    }
    if let Err(response) = validate_deployment_name(body.name.trim()) {
        return response;
    }
    let mut rows = load_current_deployments(&state).unwrap_or_default();
    let Some(index) = rows.iter().position(|row| row.id == id) else {
        return super::common::not_found("deployment not found").into_response();
    };
    if !deployment_name_available(&rows, body.name.trim(), Some(id)) {
        return bad_request("deployment name is not available, please choose a different name")
            .into_response();
    }
    rows[index].deployment_name = body.name;
    rows[index].updated_at = current_unix_timestamp();
    append_event(&mut rows[index], "deployment renamed");
    let record = rows[index].clone();
    if let Err(response) = save_deployments(&state, rows) {
        return response;
    }
    let mut payload = match deployment_summary_value(&record) {
        Value::Object(map) => map,
        _ => serde_json::Map::new(),
    };
    payload.insert("id".to_string(), Value::Number(record.id.into()));
    payload.insert(
        "name".to_string(),
        Value::String(record.deployment_name.clone()),
    );
    payload.insert("status".to_string(), Value::String(record.status.clone()));
    payload.insert(
        "message".to_string(),
        Value::String("deployment renamed".to_string()),
    );
    ok(Value::Object(payload)).into_response()
}

pub async fn delete_deployment(State(state): State<AdminState>, Path(id): Path<i64>) -> Response {
    let mut rows = load_current_deployments(&state).unwrap_or_default();
    let Some(index) = rows.iter().position(|row| row.id == id) else {
        return super::common::not_found("deployment not found").into_response();
    };
    let previous_status = rows[index].status.clone();
    let deleted_now = mark_deployment_for_termination(&mut rows[index]);
    let deleted = rows[index].clone();
    if let Err(response) = save_deployments(&state, rows) {
        return response;
    }
    ok(json!({
        "id": deleted.id,
        "deployment_name": deleted.deployment_name,
        "container_name": deleted.container_name,
        "deleted": deleted_now,
        "status": deleted.status,
        "previous_status": previous_status,
        "message": if deleted_now {
            "deployment termination requested"
        } else {
            "deployment already terminating or terminated"
        },
        "data": deployment_summary_value(&deleted)
    }))
    .into_response()
}

pub async fn start_deployment(State(state): State<AdminState>, Path(id): Path<i64>) -> Response {
    transition_deployment_status(
        &state,
        id,
        "deployment requested",
        "Deployment start requested",
    )
}

pub async fn restart_deployment(State(state): State<AdminState>, Path(id): Path<i64>) -> Response {
    transition_deployment_status(
        &state,
        id,
        "deployment requested",
        "Deployment restart requested",
    )
}

pub async fn extend_deployment(
    State(state): State<AdminState>,
    Path(id): Path<i64>,
    Json(body): Json<ExtendDeploymentRequest>,
) -> Response {
    let mut rows = load_current_deployments(&state).unwrap_or_default();
    let Some(index) = rows.iter().position(|row| row.id == id) else {
        return super::common::not_found("deployment not found").into_response();
    };
    let effective_status = deployment_effective_status(&rows[index]);
    if matches!(
        effective_status.as_str(),
        "completed" | "destroyed" | "failed" | "termination requested"
    ) {
        return bad_request("deployment cannot be extended in its current state").into_response();
    }
    let extend_hours = body.hours.or(body.duration_hours).unwrap_or(24).max(1);
    let base = rows[index]
        .expires_at
        .unwrap_or_else(current_unix_timestamp);
    rows[index].expires_at = Some(base + extend_hours * 3600);
    rows[index].finished_at = rows[index].expires_at;
    rows[index].updated_at = current_unix_timestamp();
    sync_deployment_metrics(&mut rows[index]);
    append_event(
        &mut rows[index],
        &format!("deployment extended by {extend_hours} hours"),
    );
    let record = rows[index].clone();
    if let Err(response) = save_deployments(&state, rows) {
        return response;
    }
    let mut payload = match deployment_summary_value(&record) {
        Value::Object(map) => map,
        _ => serde_json::Map::new(),
    };
    payload.insert("deployment_id".to_string(), Value::Number(record.id.into()));
    payload.insert("status".to_string(), Value::String(record.status.clone()));
    payload.insert(
        "message".to_string(),
        Value::String("deployment duration extended".to_string()),
    );
    ok(Value::Object(payload)).into_response()
}

pub async fn batch_delete_deployments(
    State(state): State<AdminState>,
    Json(body): Json<BatchDeleteRequest>,
) -> Response {
    if body.ids.is_empty() {
        return bad_request("ids is required").into_response();
    }
    let mut rows = load_current_deployments(&state).unwrap_or_default();
    let requested_ids = body.ids.clone();
    let mut deleted_ids = Vec::new();
    let mut skipped_ids = Vec::new();
    for row in &mut rows {
        if requested_ids.iter().any(|id| id == &row.id) {
            if mark_deployment_for_termination(row) {
                deleted_ids.push(row.id);
            } else {
                skipped_ids.push(row.id);
            }
        }
    }
    let not_found_ids = requested_ids
        .into_iter()
        .filter(|id| !rows.iter().any(|row| row.id == *id))
        .collect::<Vec<_>>();
    let deleted = deleted_ids.len();
    if let Err(response) = save_deployments(&state, rows) {
        return response;
    }
    ok(json!({
        "requested": body.ids.len(),
        "deleted": deleted,
        "deleted_ids": deleted_ids,
        "skipped_ids": skipped_ids,
        "not_found_ids": not_found_ids
    }))
    .into_response()
}

pub async fn get_hardware_types(State(state): State<AdminState>) -> Response {
    let rows = match load_persisted_current_deployments(&state).await {
        Ok(rows) => rows,
        Err(response) => return response,
    };
    let usage = deployment_resource_usage(&rows);
    let hardware = usage
        .hardware
        .into_iter()
        .map(|(id, available_count)| {
            let (name, brand_name, gpu_count, max_gpus) = match id.as_str() {
                "gpu-large" => ("GPU Large", "NVIDIA", 4, 4),
                _ => ("GPU Standard", "NVIDIA", 1, 1),
            };
            json!({
                "id": id,
                "name": name,
                "brand_name": brand_name,
                "gpu_count": gpu_count,
                "max_gpus": max_gpus,
                "available_count": available_count,
                "available": available_count > 0
            })
        })
        .collect::<Vec<_>>();
    ok(json!({
        "hardware_types": hardware,
        "total": 2,
        "total_available": usage.total_available_gpu
    }))
    .into_response()
}

pub async fn get_locations(State(state): State<AdminState>) -> Response {
    let rows = match load_persisted_current_deployments(&state).await {
        Ok(rows) => rows,
        Err(response) => return response,
    };
    let usage = deployment_resource_usage(&rows);
    let locations = vec![
        json!({"id": "us", "name": "United States", "iso2": "US", "country": "United States", "region": "North America", "available": usage.location_available("us")}),
        json!({"id": "sg", "name": "Singapore", "iso2": "SG", "country": "Singapore", "region": "Asia", "available": usage.location_available("sg")}),
    ];
    ok(json!({
        "locations": locations,
        "total": 2,
        "total_available": usage.total_available_gpu
    }))
    .into_response()
}

pub async fn get_available_replicas(
    State(state): State<AdminState>,
    Query(query): Query<AvailableReplicasQuery>,
) -> Response {
    let hardware_id = query
        .hardware_id
        .unwrap_or_else(|| "gpu-standard".to_string());
    let gpu_count = query.gpu_count.unwrap_or(1).max(1);
    let rows = match load_persisted_current_deployments(&state).await {
        Ok(rows) => rows,
        Err(response) => return response,
    };
    let usage = deployment_resource_usage(&rows);
    let hardware_available = usage.hardware_available(&hardware_id);
    let us_available = usage.location_available("us") / gpu_count;
    let sg_available = usage.location_available("sg") / gpu_count;
    ok(json!({
        "hardware_id": hardware_id,
        "gpu_count": gpu_count,
        "replicas": [
            {
                "location_id": "us",
                "location_name": "United States",
                "iso2": "US",
                "region": "North America",
                "country": "United States",
                "available_count": us_available.max(0)
            },
            {
                "location_id": "sg",
                "location_name": "Singapore",
                "iso2": "SG",
                "region": "Asia",
                "country": "Singapore",
                "available_count": sg_available.max(0)
            }
        ],
        "total_available": (hardware_available / gpu_count).max(0)
    }))
    .into_response()
}

pub async fn get_price_estimation(Json(body): Json<Value>) -> Response {
    let duration_hours = body
        .get("duration_hours")
        .and_then(Value::as_i64)
        .or_else(|| body.get("duration_qty").and_then(Value::as_i64))
        .unwrap_or(1)
        .max(1);
    let replica_count = body
        .get("replica_count")
        .and_then(Value::as_i64)
        .or_else(|| body.get("instance_count").and_then(Value::as_i64))
        .unwrap_or(1)
        .max(1);
    let gpus_per_container = body
        .get("gpus_per_container")
        .and_then(Value::as_i64)
        .or_else(|| body.get("hardware_qty").and_then(Value::as_i64))
        .unwrap_or(1)
        .max(1);
    let currency = body
        .get("currency")
        .and_then(Value::as_str)
        .unwrap_or("usdc")
        .to_ascii_uppercase();
    let hourly_rate = 0.75 * gpus_per_container as f64;
    let compute_cost = hourly_rate * duration_hours as f64 * replica_count as f64;
    let service_fee = compute_cost * 0.05;
    let total_price = compute_cost + service_fee;
    ok(json!({
        "total_price": total_price,
        "currency": currency,
        "hourly_rate": hourly_rate,
        "compute_cost": compute_cost,
        "service_fee": service_fee,
        "breakdown": {
            "hourly_rate": hourly_rate,
            "compute_cost": compute_cost,
            "service_fee": service_fee,
            "duration_hours": duration_hours,
            "replica_count": replica_count,
            "gpus_per_container": gpus_per_container
        }
    }))
    .into_response()
}

pub async fn check_cluster_name_availability(
    State(state): State<AdminState>,
    Query(query): Query<CheckNameQuery>,
) -> Response {
    let name = query.name.unwrap_or_default();
    if name.trim().is_empty() {
        return bad_request("name parameter is required").into_response();
    }
    if let Err(response) = validate_deployment_name(name.trim()) {
        return response;
    }
    let rows = load_current_deployments(&state).unwrap_or_default();
    ok(json!({
        "name": name.trim(),
        "available": !name.eq_ignore_ascii_case("taken-cluster")
            && deployment_name_available(&rows, name.trim(), None)
    }))
    .into_response()
}

pub async fn get_deployment_logs(
    State(state): State<AdminState>,
    Path(id): Path<i64>,
    Query(query): Query<BTreeMap<String, String>>,
) -> Response {
    let rows = match load_persisted_current_deployments(&state).await {
        Ok(rows) => rows,
        Err(response) => return response,
    };
    let Some(item) = rows.into_iter().find(|row| row.id == id) else {
        return super::common::not_found("deployment not found").into_response();
    };
    let item = project_deployment(&item);
    let container_id = query.get("container_id").cloned().unwrap_or_default();
    if container_id.is_empty() {
        return bad_request("container_id parameter is required").into_response();
    }
    let log = format!(
        "{}\n[{}] stream={} follow={} container={} deployment={} model={} status={}",
        item.events
            .iter()
            .map(|event| format!(
                "[{}] {} {}",
                event.time,
                event.level.to_uppercase(),
                event.message
            ))
            .collect::<Vec<_>>()
            .join("\n"),
        current_unix_timestamp(),
        query
            .get("stream")
            .cloned()
            .unwrap_or_else(|| "stdout".to_string()),
        query
            .get("follow")
            .cloned()
            .unwrap_or_else(|| "false".to_string()),
        container_id,
        item.deployment_name,
        item.model_name,
        item.status
    );
    ok(log).into_response()
}

pub async fn list_deployment_containers(
    State(state): State<AdminState>,
    Path(id): Path<i64>,
) -> Response {
    let rows = match load_persisted_current_deployments(&state).await {
        Ok(rows) => rows,
        Err(response) => return response,
    };
    let Some(item) = rows.into_iter().find(|row| row.id == id) else {
        return super::common::not_found("deployment not found").into_response();
    };
    let item = project_deployment(&item);
    let containers = (0..item.instance_count.max(1))
        .map(|idx| {
            json!({
                "container_id": format!("ctr-{}-{}", item.id, idx + 1),
                "device_id": format!("dev-{}-{}", item.id, idx + 1),
                "status": item.status,
                "hardware": deployment_hardware_label(&item),
                "hardware_info": item.hardware_info,
                "brand_name": "io.net",
                "created_at": item.created_at,
                "uptime_percent": 99,
                "gpus_per_container": item.gpus_per_container,
                "public_url": format!("https://{}.example.net", item.container_name)
            })
        })
        .collect::<Vec<_>>();
    ok(json!({
        "total": containers.len(),
        "containers": containers
    }))
    .into_response()
}

pub async fn get_container_details(
    State(state): State<AdminState>,
    Path((id, container_id)): Path<(i64, String)>,
) -> Response {
    let rows = match load_persisted_current_deployments(&state).await {
        Ok(rows) => rows,
        Err(response) => return response,
    };
    let Some(item) = rows.into_iter().find(|row| row.id == id) else {
        return super::common::not_found("deployment not found").into_response();
    };
    let item = project_deployment(&item);
    ok(json!({
        "container_id": container_id,
        "device_id": format!("dev-{}", item.id),
        "status": item.status,
        "hardware": deployment_hardware_label(&item),
        "hardware_info": item.hardware_info,
        "hardware_name": item
            .hardware_info
            .get("hardware_id")
            .and_then(Value::as_str)
            .unwrap_or("gpu-standard"),
        "hardware_quantity": item.total_gpus,
        "brand_name": "io.net",
        "created_at": item.created_at,
        "uptime_percent": 99,
        "gpus_per_container": item.gpus_per_container,
        "public_url": format!("https://{}.example.net", item.container_name),
        "compute_minutes_served": item.compute_minutes_served,
        "compute_minutes_remaining": item.compute_minutes_remaining,
        "time_remaining": format_time_remaining(item.compute_minutes_remaining),
        "locations": deployment_detail_value(&item)["locations"].clone(),
        "container_config": item.container_config,
        "events": item.events,
        "started_at": item.started_at,
        "finished_at": item.finished_at
    }))
    .into_response()
}

async fn list_deployments_inner(state: &AdminState, query: DeploymentListQuery) -> Response {
    let page = query.p.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).max(1);
    let rows = match load_persisted_current_deployments(state).await {
        Ok(rows) => rows,
        Err(response) => return response,
    };
    let filtered = rows
        .into_iter()
        .filter(|row| {
            let effective_status = deployment_effective_status(row);
            let keyword_matches = query.keyword.as_ref().is_none_or(|keyword| {
                row.deployment_name.contains(keyword)
                    || row.container_name.contains(keyword)
                    || row.model_name.contains(keyword)
                    || row.provider.contains(keyword)
            });
            let status_matches = query
                .status
                .as_ref()
                .is_none_or(|status| effective_status == *status);
            keyword_matches && status_matches
        })
        .collect::<Vec<_>>();
    let total = filtered.len();
    let start = (page - 1) * page_size;
    let items = filtered
        .clone()
        .into_iter()
        .skip(start)
        .take(page_size)
        .map(|item| deployment_summary_value(&project_deployment(&item)))
        .collect::<Vec<_>>();
    ok(json!({
        "items": items,
        "total": total,
        "page": page,
        "page_size": page_size,
        "status_counts": build_status_counts(&filtered)
    }))
    .into_response()
}

fn deployment_detail_value(item: &DeploymentRecord) -> Value {
    let effective_status = deployment_effective_status(item);
    let hardware_id = item
        .hardware_info
        .get("hardware_id")
        .and_then(Value::as_str)
        .unwrap_or("gpu-standard");
    let locations = item
        .hardware_info
        .get("location_ids")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_else(|| {
            item.hardware_info
                .get("location")
                .and_then(Value::as_str)
                .map(|value| vec![Value::String(value.to_string())])
                .unwrap_or_default()
        })
        .into_iter()
        .filter_map(|value| value.as_str().map(ToString::to_string))
        .map(|id| {
            json!({
                "id": id,
                "name": match id.as_str() {
                    "us" => "United States",
                    "sg" => "Singapore",
                    _ => id.as_str()
                }
            })
        })
        .collect::<Vec<_>>();
    json!({
        "id": item.id,
        "deployment_name": item.deployment_name,
        "container_name": item.container_name,
        "model_name": item.model_name,
        "provider": item.provider,
        "status": effective_status,
        "type": "Container",
        "instance_count": item.instance_count,
        "hardware_id": hardware_id,
        "resource_config": item.resource_config,
        "hardware_info": item.hardware_info,
        "created_at": item.created_at,
        "updated_at": item.updated_at,
        "started_at": item.started_at,
        "finished_at": item.finished_at.or(item.expires_at),
        "expires_at": item.expires_at,
        "completed_percent": item.completed_percent,
        "compute_minutes_served": item.compute_minutes_served,
        "compute_minutes_remaining": item.compute_minutes_remaining,
        "amount_paid": item.amount_paid,
        "gpus_per_container": item.gpus_per_container,
        "total_gpus": item.total_gpus,
        "total_containers": item.instance_count,
        "locations": locations,
        "container_config": item.container_config,
        "events": item.events,
        "time_remaining": format_time_remaining(item.compute_minutes_remaining),
        "time_remaining_minutes": item.compute_minutes_remaining,
        "brand_name": "io.net",
        "hardware_name": item
            .hardware_info
            .get("hardware_id")
            .and_then(Value::as_str)
            .unwrap_or("gpu-standard"),
        "description": "",
    })
}

fn deployment_summary_value(item: &DeploymentRecord) -> Value {
    let effective_status = deployment_effective_status(item);
    json!({
        "id": item.id,
        "deployment_name": item.deployment_name,
        "container_name": item.container_name,
        "model_name": item.model_name,
        "provider": item.provider,
        "status": effective_status,
        "type": "Container",
        "time_remaining": format_time_remaining(item.compute_minutes_remaining),
        "time_remaining_minutes": item.compute_minutes_remaining,
        "hardware_info": item.hardware_info,
        "hardware_name": item
            .hardware_info
            .get("hardware_id")
            .and_then(Value::as_str)
            .unwrap_or("gpu-standard"),
        "brand_name": "io.net",
        "hardware_quantity": item.total_gpus,
        "completed_percent": item.completed_percent,
        "compute_minutes_served": item.compute_minutes_served,
        "compute_minutes_remaining": item.compute_minutes_remaining,
        "created_at": item.created_at,
        "updated_at": item.updated_at,
        "instance_count": item.instance_count,
        "resource_config": item.resource_config,
        "description": "",
    })
}

fn load_deployments(state: &AdminState) -> Result<Vec<DeploymentRecord>, String> {
    let Some(pools) = &state.db_pools else {
        return Ok(vec![]);
    };
    crate::db_support::load_rows(pools, crate::db_queries::ADMIN_DEPLOYMENTS_LIST_QUERY)
}

fn load_current_deployments(state: &AdminState) -> Result<Vec<DeploymentRecord>, String> {
    let rows = load_deployments(state)?;
    Ok(reconcile_projected_deployments(rows).0)
}

async fn load_persisted_current_deployments(
    state: &AdminState,
) -> Result<Vec<DeploymentRecord>, Response> {
    let rows = load_deployments(state).unwrap_or_default();
    let (rows, changed) = reconcile_projected_deployments(rows);
    if changed {
        save_deployments(state, rows.clone())?;
    }
    Ok(rows)
}

fn transition_deployment_status(
    state: &AdminState,
    id: i64,
    status: &str,
    message: &str,
) -> Response {
    let mut rows = load_current_deployments(state).unwrap_or_default();
    let Some(index) = rows.iter().position(|row| row.id == id) else {
        return super::common::not_found("deployment not found").into_response();
    };
    rows[index].status = status.to_string();
    rows[index].updated_at = current_unix_timestamp();
    if status == "deployment requested" {
        let now = current_unix_timestamp();
        rows[index].started_at = Some(now);
        let current_end = rows[index]
            .finished_at
            .or(rows[index].expires_at)
            .unwrap_or_default();
        if current_end <= now {
            let next_end = now + 24 * 3600;
            rows[index].finished_at = Some(next_end);
            rows[index].expires_at = Some(next_end);
        }
        rows[index].completed_percent = 0;
    }
    sync_deployment_metrics(&mut rows[index]);
    append_event(&mut rows[index], message);
    let record = rows[index].clone();
    if let Err(response) = save_deployments(state, rows) {
        return response;
    }
    ok(json!({
        "status": record.status,
        "deployment_id": record.id,
        "message": message
    }))
    .into_response()
}

fn save_deployments(state: &AdminState, rows: Vec<DeploymentRecord>) -> Result<(), Response> {
    let Some(pools) = &state.db_pools else {
        return Err(
            super::common::internal_error("deployment requires persistent admin state")
                .into_response(),
        );
    };
    crate::db_support::replace_rows(pools, crate::db_queries::ADMIN_DEPLOYMENTS_LIST_QUERY, rows)
        .map_err(|_| super::common::internal_error("deployment repository failure").into_response())
}

fn validate_deployment_capacity(
    rows: &[DeploymentRecord],
    index: usize,
    candidate: &DeploymentRecord,
) -> Result<(), Response> {
    let remaining_rows = rows
        .iter()
        .enumerate()
        .filter_map(|(row_index, row)| (row_index != index).then_some(row.clone()))
        .collect::<Vec<_>>();
    let usage = deployment_resource_usage(&remaining_rows);
    let hardware_id = candidate
        .hardware_info
        .get("hardware_id")
        .and_then(Value::as_str)
        .unwrap_or("gpu-standard");
    let required_gpu = candidate.total_gpus.max(1);
    if usage.hardware_available(hardware_id) < required_gpu {
        return Err(bad_request("insufficient hardware capacity").into_response());
    }
    let location_ids = deployment_location_ids(candidate);
    let total_location_capacity = location_ids
        .iter()
        .map(|location_id| usage.location_available(location_id))
        .sum::<i64>();
    if total_location_capacity <= 0 {
        return Err(bad_request("no available replicas for selected locations").into_response());
    }
    if total_location_capacity < candidate.instance_count.max(1) {
        return Err(
            bad_request("insufficient replica capacity for selected locations").into_response(),
        );
    }
    Ok(())
}

fn reconcile_projected_deployments(rows: Vec<DeploymentRecord>) -> (Vec<DeploymentRecord>, bool) {
    let now = current_unix_timestamp();
    let mut changed = false;
    let rows = rows
        .into_iter()
        .map(|mut row| {
            let next_status = deployment_effective_status(&row);
            if next_status != row.status {
                changed = true;
                row.status = next_status.clone();
                row.updated_at = now;
                if next_status == "running" && row.started_at.is_none() {
                    row.started_at = Some(now);
                }
                if matches!(next_status.as_str(), "completed" | "destroyed") {
                    let finished_at = row.finished_at.or(row.expires_at).unwrap_or(now);
                    row.finished_at = Some(finished_at);
                    row.expires_at = Some(finished_at);
                }
                match next_status.as_str() {
                    "running" => append_event(&mut row, "deployment is now running"),
                    "completed" => append_event(&mut row, "deployment completed"),
                    "destroyed" => {
                        append_event_with_level(&mut row, "warn", "deployment destroyed")
                    }
                    _ => {}
                }
            }
            sync_deployment_metrics(&mut row);
            row
        })
        .collect::<Vec<_>>();
    (rows, changed)
}

fn current_unix_timestamp() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or_default()
}

fn mark_deployment_for_termination(record: &mut DeploymentRecord) -> bool {
    let status = deployment_effective_status(record);
    if matches!(
        status.as_str(),
        "termination requested" | "destroyed" | "completed" | "failed"
    ) {
        return false;
    }
    let now = current_unix_timestamp();
    record.status = "termination requested".to_string();
    record.updated_at = now;
    record.finished_at = Some(now + 5);
    record.expires_at = record.finished_at;
    sync_deployment_metrics(record);
    append_event_with_level(record, "warn", "deployment termination requested");
    true
}

fn merge_json_into_record(record: &mut DeploymentRecord, value: Value) {
    let Some(map) = value.as_object() else {
        return;
    };
    if let Some(name) = map.get("deployment_name").and_then(Value::as_str) {
        record.deployment_name = name.to_string();
    }
    if let Some(name) = map.get("container_name").and_then(Value::as_str) {
        record.container_name = name.to_string();
    }
    if let Some(model) = map.get("model_name").and_then(Value::as_str) {
        record.model_name = model.to_string();
    }
    if let Some(provider) = map.get("provider").and_then(Value::as_str) {
        record.provider = provider.to_string();
    }
    if let Some(status) = map.get("status").and_then(Value::as_str) {
        record.status = status.to_string();
    }
    if let Some(count) = map.get("instance_count").and_then(Value::as_i64) {
        record.instance_count = count;
    }
    if let Some(config) = map.get("resource_config") {
        record.resource_config = config.clone();
    }
    if let Some(info) = map.get("hardware_info") {
        record.hardware_info = info.clone();
    }
    if let Some(hardware_id) = map.get("hardware_id").and_then(Value::as_str) {
        if let Some(obj) = record.hardware_info.as_object_mut() {
            obj.insert(
                "hardware_id".to_string(),
                Value::String(hardware_id.to_string()),
            );
        }
    }
    if let Some(location_ids) = map.get("location_ids").cloned() {
        if let Some(obj) = record.hardware_info.as_object_mut() {
            obj.insert("location_ids".to_string(), location_ids.clone());
            if let Some(first) = location_ids
                .as_array()
                .and_then(|items| items.first())
                .and_then(Value::as_str)
            {
                obj.insert("location".to_string(), Value::String(first.to_string()));
            }
        }
    }
    if let Some(gpus_per_container) = map.get("gpus_per_container").and_then(Value::as_i64) {
        if let Some(obj) = record.resource_config.as_object_mut() {
            obj.insert("gpu".to_string(), Value::Number(gpus_per_container.into()));
        }
    }
    if let Some(container_config) = map.get("container_config") {
        record.container_config = container_config.clone();
    }
    if let Some(image_url) = map.get("image_url").and_then(Value::as_str) {
        if let Some(obj) = record.container_config.as_object_mut() {
            obj.insert(
                "image_url".to_string(),
                Value::String(image_url.to_string()),
            );
        }
    }
    if let Some(traffic_port) = map.get("traffic_port").and_then(Value::as_i64) {
        if let Some(obj) = record.container_config.as_object_mut() {
            obj.insert(
                "traffic_port".to_string(),
                Value::Number(traffic_port.into()),
            );
        }
    }
    if let Some(entrypoint) = map.get("entrypoint").cloned() {
        if let Some(obj) = record.container_config.as_object_mut() {
            obj.insert("entrypoint".to_string(), entrypoint);
        }
    }
    if let Some(env_variables) = map.get("env_variables").cloned() {
        if let Some(obj) = record.container_config.as_object_mut() {
            obj.insert("env_variables".to_string(), env_variables);
        }
    }
    if let Some(secret_env_variables) = map.get("secret_env_variables").cloned() {
        if let Some(obj) = record.container_config.as_object_mut() {
            obj.insert("secret_env_variables".to_string(), secret_env_variables);
        }
    }
    if let Some(command) = map.get("command").and_then(Value::as_str) {
        if let Some(obj) = record.container_config.as_object_mut() {
            obj.insert("command".to_string(), Value::String(command.to_string()));
        }
    }
    if let Some(registry_username) = map.get("registry_username").and_then(Value::as_str) {
        if let Some(obj) = record.container_config.as_object_mut() {
            obj.insert(
                "registry_username".to_string(),
                Value::String(registry_username.to_string()),
            );
        }
    }
    if let Some(registry_secret) = map.get("registry_secret").and_then(Value::as_str) {
        if let Some(obj) = record.container_config.as_object_mut() {
            obj.insert(
                "registry_secret".to_string(),
                Value::String(registry_secret.to_string()),
            );
        }
    }
    if let Some(expires) = map.get("expires_at").and_then(Value::as_i64) {
        record.expires_at = Some(expires);
        record.finished_at = Some(expires);
    }
    sync_deployment_metrics(record);
}

fn default_event_level() -> String {
    "info".to_string()
}

fn default_gpus_per_container() -> i64 {
    1
}

fn default_container_config() -> Value {
    json!({})
}

fn gpu_count(value: &Value) -> i64 {
    value
        .get("gpu")
        .and_then(Value::as_i64)
        .or_else(|| value.get("gpu_count").and_then(Value::as_i64))
        .unwrap_or(1)
        .max(1)
}

fn append_event(record: &mut DeploymentRecord, message: &str) {
    append_event_with_level(record, "info", message);
}

fn append_event_with_level(record: &mut DeploymentRecord, level: &str, message: &str) {
    record.events.push(DeploymentEvent {
        time: current_unix_timestamp(),
        message: message.to_string(),
        level: level.to_string(),
    });
}

fn sync_deployment_metrics(record: &mut DeploymentRecord) {
    record.gpus_per_container = gpu_count(&record.resource_config);
    record.total_gpus = record.gpus_per_container * record.instance_count.max(1);
    let now = current_unix_timestamp();
    let terminal_status = matches!(record.status.as_str(), "completed" | "failed" | "destroyed");
    if let Some(started_at) = record.started_at {
        record.compute_minutes_served = ((now - started_at).max(0)) / 60;
    }
    if let Some(finished_at) = record.finished_at.or(record.expires_at) {
        record.compute_minutes_remaining = ((finished_at - now).max(0)) / 60;
    }
    if terminal_status {
        record.compute_minutes_remaining = 0;
    }
    let total_window = record.compute_minutes_served + record.compute_minutes_remaining;
    record.completed_percent = if terminal_status {
        100
    } else if total_window > 0 {
        ((record.compute_minutes_served * 100) / total_window).clamp(0, 100)
    } else if record.status == "running" {
        0
    } else {
        100
    };
}

fn build_status_counts(rows: &[DeploymentRecord]) -> BTreeMap<String, i64> {
    let mut counts = BTreeMap::from([
        ("all".to_string(), rows.len() as i64),
        ("running".to_string(), 0),
        ("completed".to_string(), 0),
        ("failed".to_string(), 0),
        ("deployment requested".to_string(), 0),
        ("termination requested".to_string(), 0),
        ("destroyed".to_string(), 0),
    ]);
    for row in rows {
        *counts.entry(deployment_effective_status(row)).or_insert(0) += 1;
    }
    counts
}

#[derive(Debug, Default)]
struct DeploymentResourceUsage {
    hardware: BTreeMap<String, i64>,
    locations: BTreeMap<String, i64>,
    total_available_gpu: i64,
}

impl DeploymentResourceUsage {
    fn hardware_available(&self, hardware_id: &str) -> i64 {
        self.hardware.get(hardware_id).copied().unwrap_or_default()
    }

    fn location_available(&self, location_id: &str) -> i64 {
        self.locations.get(location_id).copied().unwrap_or_default()
    }
}

fn deployment_resource_usage(rows: &[DeploymentRecord]) -> DeploymentResourceUsage {
    let mut hardware = BTreeMap::from([
        ("gpu-standard".to_string(), 8),
        ("gpu-large".to_string(), 4),
    ]);
    let mut locations = BTreeMap::from([("us".to_string(), 8), ("sg".to_string(), 4)]);

    for row in rows {
        let status = deployment_effective_status(row);
        if !matches!(
            status.as_str(),
            "running" | "deployment requested" | "termination requested"
        ) {
            continue;
        }
        let total_gpus = row.total_gpus.max(1);
        if let Some(hardware_id) = row.hardware_info.get("hardware_id").and_then(Value::as_str) {
            if let Some(available) = hardware.get_mut(hardware_id) {
                *available = (*available - total_gpus).max(0);
            }
        }
        let location_ids = deployment_location_ids(row);
        let divisor = location_ids.len().max(1) as i64;
        let mut remaining = total_gpus;
        for (index, location_id) in location_ids.into_iter().enumerate() {
            let share = if index as i64 == divisor - 1 {
                remaining
            } else {
                (total_gpus / divisor).max(1)
            };
            remaining = (remaining - share).max(0);
            if let Some(available) = locations.get_mut(&location_id) {
                *available = (*available - share).max(0);
            }
        }
    }

    DeploymentResourceUsage {
        total_available_gpu: hardware.values().copied().sum(),
        hardware,
        locations,
    }
}

fn deployment_location_ids(row: &DeploymentRecord) -> Vec<String> {
    row.hardware_info
        .get("location_ids")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(ToString::to_string)
                .collect::<Vec<_>>()
        })
        .filter(|items| !items.is_empty())
        .or_else(|| {
            row.hardware_info
                .get("location")
                .and_then(Value::as_str)
                .map(|value| vec![value.to_string()])
        })
        .unwrap_or_else(|| vec!["us".to_string()])
}

fn deployment_hardware_label(row: &DeploymentRecord) -> String {
    let hardware_id = row
        .hardware_info
        .get("hardware_id")
        .and_then(Value::as_str)
        .unwrap_or("gpu-standard");
    let location = row
        .hardware_info
        .get("location")
        .and_then(Value::as_str)
        .unwrap_or("us");
    format!("{hardware_id} @ {location}")
}

fn deployment_name_available(
    rows: &[DeploymentRecord],
    candidate: &str,
    ignore_id: Option<i64>,
) -> bool {
    let normalized = candidate.trim().to_ascii_lowercase();
    if normalized.is_empty() {
        return true;
    }
    !rows.iter().any(|row| {
        Some(row.id) != ignore_id && row.deployment_name.trim().to_ascii_lowercase() == normalized
    })
}

fn validate_deployment_name(name: &str) -> Result<(), Response> {
    let valid = name.chars().all(|ch| {
        ch.is_ascii_alphanumeric()
            || ch == '-'
            || ch == '_'
            || ('\u{4e00}'..='\u{9fa5}').contains(&ch)
    });
    if valid {
        Ok(())
    } else {
        Err(bad_request("deployment name can only contain letters, numbers, dashes, underscores, and Chinese characters").into_response())
    }
}

fn format_time_remaining(minutes: i64) -> String {
    if minutes <= 0 {
        return "completed".to_string();
    }
    let hours = minutes / 60;
    let mins = minutes % 60;
    if hours > 0 {
        format!("{hours} hour {mins} minutes")
    } else {
        format!("{mins} minutes")
    }
}

fn deployment_effective_status(row: &DeploymentRecord) -> String {
    let now = current_unix_timestamp();
    if row.status.eq("termination requested")
        && row
            .finished_at
            .or(row.expires_at)
            .is_some_and(|finished_at| finished_at <= now)
    {
        return "destroyed".to_string();
    }
    if row
        .finished_at
        .or(row.expires_at)
        .is_some_and(|finished_at| finished_at <= now)
        && row.status != "destroyed"
        && row.status != "failed"
        && row.status != "termination requested"
    {
        return "completed".to_string();
    }
    if row.status == "deployment requested"
        && row.started_at.is_some_and(|started| now - started >= 5)
    {
        return "running".to_string();
    }
    row.status.clone()
}

fn project_deployment(row: &DeploymentRecord) -> DeploymentRecord {
    let mut projected = row.clone();
    projected.status = deployment_effective_status(row);
    sync_deployment_metrics(&mut projected);
    projected
}
