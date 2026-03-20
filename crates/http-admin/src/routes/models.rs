use axum::Json;
use serde::Serialize;
use std::collections::BTreeMap;

use super::common::ApiEnvelope;

#[derive(Debug, Clone, Serialize)]
pub(crate) struct ModelItem {
    id: i64,
    name: String,
    vendor: String,
    status: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct ModelListData {
    items: Vec<ModelItem>,
    vendor_counts: BTreeMap<String, usize>,
}

pub async fn list_models() -> Json<ApiEnvelope<ModelListData>> {
    let items = vec![
        ModelItem {
            id: 1,
            name: "gpt-4.1".into(),
            vendor: "openai".into(),
            status: "enabled".into(),
        },
        ModelItem {
            id: 2,
            name: "claude-3-7-sonnet".into(),
            vendor: "anthropic".into(),
            status: "enabled".into(),
        },
    ];
    let mut vendor_counts = BTreeMap::new();
    for item in &items {
        *vendor_counts.entry(item.vendor.clone()).or_insert(0) += 1;
    }
    Json(ApiEnvelope::ok(ModelListData { items, vendor_counts }))
}
