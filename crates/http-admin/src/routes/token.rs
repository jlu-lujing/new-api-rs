use axum::{
    Json,
    extract::Path,
};
use serde::{Deserialize, Serialize};

use super::common::ApiEnvelope;

#[derive(Debug, Serialize)]
pub(crate) struct TokenListData {
    items: Vec<TokenItem>,
    page: usize,
    total: usize,
    page_size: usize,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct TokenItem {
    id: i64,
    name: &'static str,
    key: &'static str,
    group: &'static str,
    status: &'static str,
}

#[derive(Debug, Serialize)]
pub(crate) struct TokenKeyData {
    key: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct TokenMutation {
    id: Option<i64>,
    name: String,
    group: String,
}

pub async fn list_tokens() -> Json<ApiEnvelope<TokenListData>> {
    let items = stub_tokens();
    Json(ApiEnvelope::ok(TokenListData {
        total: items.len(),
        items,
        page: 0,
        page_size: 20,
    }))
}

pub async fn get_token(Path(id): Path<i64>) -> Json<ApiEnvelope<TokenItem>> {
    let token = stub_tokens()
        .into_iter()
        .find(|item| item.id == id)
        .unwrap_or(TokenItem {
            id,
            name: "token-stub",
            key: "sk-stub",
            group: "default",
            status: "enabled",
        });
    Json(ApiEnvelope::ok(token))
}

pub async fn get_token_key(Path(id): Path<i64>) -> Json<ApiEnvelope<TokenKeyData>> {
    Json(ApiEnvelope::ok(TokenKeyData {
        key: format!("sk-token-{id}"),
    }))
}

pub async fn create_token(Json(body): Json<TokenMutation>) -> Json<ApiEnvelope<TokenItem>> {
    Json(ApiEnvelope::with_message(
        "created",
        TokenItem {
            id: body.id.unwrap_or(100),
            name: Box::leak(body.name.into_boxed_str()),
            key: "sk-created",
            group: Box::leak(body.group.into_boxed_str()),
            status: "enabled",
        },
    ))
}

pub async fn update_token(Json(body): Json<TokenMutation>) -> Json<ApiEnvelope<TokenItem>> {
    Json(ApiEnvelope::with_message(
        "updated",
        TokenItem {
            id: body.id.unwrap_or(1),
            name: Box::leak(body.name.into_boxed_str()),
            key: "sk-updated",
            group: Box::leak(body.group.into_boxed_str()),
            status: "enabled",
        },
    ))
}

fn stub_tokens() -> Vec<TokenItem> {
    vec![
        TokenItem {
            id: 1,
            name: "default-token",
            key: "sk-default",
            group: "default",
            status: "enabled",
        },
        TokenItem {
            id: 2,
            name: "fallback-token",
            key: "sk-fallback",
            group: "fallback",
            status: "enabled",
        },
    ]
}
