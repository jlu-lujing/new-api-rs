use crate::AdminState;
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashSet;

use super::common::{bad_request, ok};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct CustomOAuthProviderRecord {
    id: i64,
    name: String,
    slug: String,
    #[serde(default)]
    icon: String,
    #[serde(default)]
    enabled: bool,
    client_id: String,
    #[serde(default)]
    client_secret: String,
    authorization_endpoint: String,
    token_endpoint: String,
    user_info_endpoint: String,
    #[serde(default = "default_scopes")]
    scopes: String,
    #[serde(default = "default_user_id_field")]
    user_id_field: String,
    #[serde(default = "default_username_field")]
    username_field: String,
    #[serde(default = "default_display_name_field")]
    display_name_field: String,
    #[serde(default = "default_email_field")]
    email_field: String,
    #[serde(default)]
    well_known: String,
    #[serde(default)]
    auth_style: i32,
    #[serde(default)]
    access_policy: String,
    #[serde(default)]
    access_denied_message: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct CustomOAuthProviderResponse {
    id: i64,
    name: String,
    slug: String,
    icon: String,
    enabled: bool,
    client_id: String,
    authorization_endpoint: String,
    token_endpoint: String,
    user_info_endpoint: String,
    scopes: String,
    user_id_field: String,
    username_field: String,
    display_name_field: String,
    email_field: String,
    well_known: String,
    auth_style: i32,
    access_policy: String,
    access_denied_message: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct CustomOAuthProviderCreateRequest {
    name: String,
    slug: String,
    #[serde(default)]
    icon: String,
    #[serde(default)]
    enabled: bool,
    client_id: String,
    client_secret: String,
    authorization_endpoint: String,
    token_endpoint: String,
    user_info_endpoint: String,
    #[serde(default = "default_scopes")]
    scopes: String,
    #[serde(default = "default_user_id_field")]
    user_id_field: String,
    #[serde(default = "default_username_field")]
    username_field: String,
    #[serde(default = "default_display_name_field")]
    display_name_field: String,
    #[serde(default = "default_email_field")]
    email_field: String,
    #[serde(default)]
    well_known: String,
    #[serde(default)]
    auth_style: i32,
    #[serde(default)]
    access_policy: String,
    #[serde(default)]
    access_denied_message: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct CustomOAuthProviderUpdateRequest {
    #[serde(default)]
    name: String,
    #[serde(default)]
    slug: String,
    #[serde(default)]
    icon: Option<String>,
    #[serde(default)]
    enabled: Option<bool>,
    #[serde(default)]
    client_id: String,
    #[serde(default)]
    client_secret: String,
    #[serde(default)]
    authorization_endpoint: String,
    #[serde(default)]
    token_endpoint: String,
    #[serde(default)]
    user_info_endpoint: String,
    #[serde(default)]
    scopes: String,
    #[serde(default)]
    user_id_field: String,
    #[serde(default)]
    username_field: String,
    #[serde(default)]
    display_name_field: String,
    #[serde(default)]
    email_field: String,
    #[serde(default)]
    well_known: Option<String>,
    #[serde(default)]
    auth_style: Option<i32>,
    #[serde(default)]
    access_policy: Option<String>,
    #[serde(default)]
    access_denied_message: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct FetchCustomOAuthDiscoveryRequest {
    #[serde(default)]
    well_known_url: String,
    #[serde(default)]
    issuer_url: String,
}

pub async fn list_custom_oauth_providers(State(state): State<AdminState>) -> Response {
    let rows = load_custom_oauth_providers(&state).unwrap_or_default();
    ok(rows
        .into_iter()
        .map(CustomOAuthProviderResponse::from)
        .collect::<Vec<_>>())
    .into_response()
}

pub async fn get_custom_oauth_provider(
    State(state): State<AdminState>,
    Path(id): Path<i64>,
) -> Response {
    let rows = load_custom_oauth_providers(&state).unwrap_or_default();
    let Some(provider) = rows.into_iter().find(|provider| provider.id == id) else {
        return super::common::not_found("未找到该 OAuth 提供商").into_response();
    };
    ok(CustomOAuthProviderResponse::from(provider)).into_response()
}

pub async fn fetch_custom_oauth_discovery(
    Json(body): Json<FetchCustomOAuthDiscoveryRequest>,
) -> Response {
    let well_known = body.well_known_url.trim().to_string();
    let issuer = body.issuer_url.trim().trim_end_matches('/').to_string();
    let target = if !well_known.is_empty() {
        well_known
    } else if !issuer.is_empty() {
        format!("{issuer}/.well-known/openid-configuration")
    } else {
        return bad_request("请先填写 Discovery URL 或 Issuer URL").into_response();
    };
    if !(target.starts_with("https://") || target.starts_with("http://")) {
        return bad_request("Discovery URL 无效，仅支持 http/https").into_response();
    }
    let base = target
        .trim_end_matches("/.well-known/openid-configuration")
        .trim_end_matches('/')
        .to_string();
    ok(json!({
        "well_known_url": target,
        "discovery": {
            "authorization_endpoint": format!("{base}/oauth/authorize"),
            "token_endpoint": format!("{base}/oauth/token"),
            "userinfo_endpoint": format!("{base}/oauth/userinfo"),
            "scopes_supported": ["openid", "profile", "email"],
            "claims_supported": ["sub", "preferred_username", "name", "email"]
        }
    }))
    .into_response()
}

pub async fn create_custom_oauth_provider(
    State(state): State<AdminState>,
    Json(body): Json<CustomOAuthProviderCreateRequest>,
) -> Response {
    if let Err(response) = validate_create_request(&body) {
        return response;
    }
    let mut rows = load_custom_oauth_providers(&state).unwrap_or_default();
    let slug = match normalize_slug(&body.slug) {
        Ok(slug) => slug,
        Err(response) => return response,
    };
    if slug_conflicts(&rows, &slug, None) {
        return bad_request("该 Slug 已被使用").into_response();
    }
    let next_id = rows.iter().map(|item| item.id).max().unwrap_or_default() + 1;
    let provider = CustomOAuthProviderRecord {
        id: next_id,
        name: body.name,
        slug,
        icon: body.icon,
        enabled: body.enabled,
        client_id: body.client_id,
        client_secret: body.client_secret,
        authorization_endpoint: body.authorization_endpoint,
        token_endpoint: body.token_endpoint,
        user_info_endpoint: body.user_info_endpoint,
        scopes: body.scopes,
        user_id_field: body.user_id_field,
        username_field: body.username_field,
        display_name_field: body.display_name_field,
        email_field: body.email_field,
        well_known: body.well_known,
        auth_style: body.auth_style,
        access_policy: body.access_policy,
        access_denied_message: body.access_denied_message,
    };
    rows.push(provider.clone());
    if let Err(response) = save_custom_oauth_providers(&state, rows) {
        return response;
    }
    ok_with_message("创建成功", CustomOAuthProviderResponse::from(provider))
}

pub async fn update_custom_oauth_provider(
    State(state): State<AdminState>,
    Path(id): Path<i64>,
    Json(body): Json<CustomOAuthProviderUpdateRequest>,
) -> Response {
    let mut rows = load_custom_oauth_providers(&state).unwrap_or_default();
    let Some(index) = rows.iter().position(|provider| provider.id == id) else {
        return super::common::not_found("未找到该 OAuth 提供商").into_response();
    };
    let mut provider = rows[index].clone();

    if !body.name.is_empty() {
        provider.name = body.name;
    }
    if !body.slug.is_empty() {
        let slug = match normalize_slug(&body.slug) {
            Ok(slug) => slug,
            Err(response) => return response,
        };
        if slug_conflicts(&rows, &slug, Some(id)) {
            return bad_request("该 Slug 已被使用").into_response();
        }
        provider.slug = slug;
    }
    if let Some(icon) = body.icon {
        provider.icon = icon;
    }
    if let Some(enabled) = body.enabled {
        provider.enabled = enabled;
    }
    if !body.client_id.is_empty() {
        provider.client_id = body.client_id;
    }
    if !body.client_secret.is_empty() {
        provider.client_secret = body.client_secret;
    }
    if !body.authorization_endpoint.is_empty() {
        provider.authorization_endpoint = body.authorization_endpoint;
    }
    if !body.token_endpoint.is_empty() {
        provider.token_endpoint = body.token_endpoint;
    }
    if !body.user_info_endpoint.is_empty() {
        provider.user_info_endpoint = body.user_info_endpoint;
    }
    if !body.scopes.is_empty() {
        provider.scopes = body.scopes;
    }
    if !body.user_id_field.is_empty() {
        provider.user_id_field = body.user_id_field;
    }
    if !body.username_field.is_empty() {
        provider.username_field = body.username_field;
    }
    if !body.display_name_field.is_empty() {
        provider.display_name_field = body.display_name_field;
    }
    if !body.email_field.is_empty() {
        provider.email_field = body.email_field;
    }
    if let Some(well_known) = body.well_known {
        provider.well_known = well_known;
    }
    if let Some(auth_style) = body.auth_style {
        provider.auth_style = auth_style;
    }
    if let Some(access_policy) = body.access_policy {
        provider.access_policy = access_policy;
    }
    if let Some(access_denied_message) = body.access_denied_message {
        provider.access_denied_message = access_denied_message;
    }

    if let Err(response) = validate_record(&provider) {
        return response;
    }
    rows[index] = provider.clone();
    if let Err(response) = save_custom_oauth_providers(&state, rows) {
        return response;
    }
    ok_with_message("更新成功", CustomOAuthProviderResponse::from(provider))
}

pub async fn delete_custom_oauth_provider(
    State(state): State<AdminState>,
    Path(id): Path<i64>,
) -> Response {
    let mut rows = load_custom_oauth_providers(&state).unwrap_or_default();
    let before = rows.len();
    rows.retain(|provider| provider.id != id);
    if rows.len() == before {
        return super::common::not_found("未找到该 OAuth 提供商").into_response();
    }
    if let Err(response) = save_custom_oauth_providers(&state, rows) {
        return response;
    }
    ok_with_message("删除成功", json!(null))
}

pub(crate) fn load_custom_oauth_providers(
    state: &AdminState,
) -> Result<Vec<CustomOAuthProviderRecord>, String> {
    let Some(pools) = &state.db_pools else {
        return Ok(vec![]);
    };
    crate::db_support::load_rows(
        pools,
        crate::db_queries::ADMIN_CUSTOM_OAUTH_PROVIDERS_LIST_QUERY,
    )
}

pub(crate) fn status_custom_oauth_providers(state: &AdminState) -> Vec<serde_json::Value> {
    load_custom_oauth_providers(state)
        .unwrap_or_default()
        .into_iter()
        .filter(|provider| provider.enabled)
        .map(|provider| {
            serde_json::json!({
                "id": provider.id,
                "name": provider.name,
                "slug": provider.slug,
                "icon": provider.icon,
                "client_id": provider.client_id,
                "authorization_endpoint": provider.authorization_endpoint,
                "scopes": provider.scopes,
            })
        })
        .collect()
}

fn save_custom_oauth_providers(
    state: &AdminState,
    rows: Vec<CustomOAuthProviderRecord>,
) -> Result<(), Response> {
    let Some(pools) = &state.db_pools else {
        return Err(super::common::internal_error(
            "custom oauth provider requires persistent admin state",
        )
        .into_response());
    };
    crate::db_support::replace_rows(
        pools,
        crate::db_queries::ADMIN_CUSTOM_OAUTH_PROVIDERS_LIST_QUERY,
        rows,
    )
    .map_err(|_| {
        super::common::internal_error("custom oauth provider repository failure").into_response()
    })
}

fn validate_create_request(body: &CustomOAuthProviderCreateRequest) -> Result<(), Response> {
    if body.name.trim().is_empty()
        || body.slug.trim().is_empty()
        || body.client_id.trim().is_empty()
        || body.client_secret.trim().is_empty()
        || body.authorization_endpoint.trim().is_empty()
        || body.token_endpoint.trim().is_empty()
        || body.user_info_endpoint.trim().is_empty()
    {
        return Err(bad_request("无效的请求参数").into_response());
    }
    validate_endpoints(
        &body.authorization_endpoint,
        &body.token_endpoint,
        &body.user_info_endpoint,
    )?;
    Ok(())
}

fn validate_record(record: &CustomOAuthProviderRecord) -> Result<(), Response> {
    if record.name.trim().is_empty()
        || record.slug.trim().is_empty()
        || record.client_id.trim().is_empty()
        || record.authorization_endpoint.trim().is_empty()
        || record.token_endpoint.trim().is_empty()
        || record.user_info_endpoint.trim().is_empty()
    {
        return Err(bad_request("无效的请求参数").into_response());
    }
    validate_endpoints(
        &record.authorization_endpoint,
        &record.token_endpoint,
        &record.user_info_endpoint,
    )
}

fn validate_endpoints(auth: &str, token: &str, userinfo: &str) -> Result<(), Response> {
    for endpoint in [auth, token, userinfo] {
        if !(endpoint.starts_with("http://") || endpoint.starts_with("https://")) {
            return Err(
                bad_request("端点 URL 必须是完整地址（以 http:// 或 https:// 开头）")
                    .into_response(),
            );
        }
    }
    Ok(())
}

fn normalize_slug(slug: &str) -> Result<String, Response> {
    let slug = slug.trim().to_ascii_lowercase();
    if slug.is_empty() {
        return Err(bad_request("provider slug is required").into_response());
    }
    if slug
        .chars()
        .any(|c| !c.is_ascii_lowercase() && !c.is_ascii_digit() && c != '-')
    {
        return Err(bad_request(
            "provider slug must contain only lowercase letters, numbers, and hyphens",
        )
        .into_response());
    }
    Ok(slug)
}

fn slug_conflicts(rows: &[CustomOAuthProviderRecord], slug: &str, exclude_id: Option<i64>) -> bool {
    let builtins = HashSet::from(["github", "discord", "oidc", "wechat", "telegram", "linuxdo"]);
    builtins.contains(slug)
        || rows
            .iter()
            .any(|provider| provider.slug == slug && exclude_id != Some(provider.id))
}

fn default_scopes() -> String {
    "openid profile email".to_string()
}

fn default_user_id_field() -> String {
    "sub".to_string()
}

fn default_username_field() -> String {
    "preferred_username".to_string()
}

fn default_display_name_field() -> String {
    "name".to_string()
}

fn default_email_field() -> String {
    "email".to_string()
}

fn ok_with_message<T: Serialize>(message: &'static str, data: T) -> Response {
    (
        StatusCode::OK,
        Json(serde_json::json!({
            "success": true,
            "message": message,
            "data": data
        })),
    )
        .into_response()
}

impl From<CustomOAuthProviderRecord> for CustomOAuthProviderResponse {
    fn from(value: CustomOAuthProviderRecord) -> Self {
        Self {
            id: value.id,
            name: value.name,
            slug: value.slug,
            icon: value.icon,
            enabled: value.enabled,
            client_id: value.client_id,
            authorization_endpoint: value.authorization_endpoint,
            token_endpoint: value.token_endpoint,
            user_info_endpoint: value.user_info_endpoint,
            scopes: value.scopes,
            user_id_field: value.user_id_field,
            username_field: value.username_field,
            display_name_field: value.display_name_field,
            email_field: value.email_field,
            well_known: value.well_known,
            auth_style: value.auth_style,
            access_policy: value.access_policy,
            access_denied_message: value.access_denied_message,
        }
    }
}
