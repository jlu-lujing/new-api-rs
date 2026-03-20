use axum::Json;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use super::common::ApiEnvelope;

#[derive(Debug, Serialize)]
pub(crate) struct OptionData {
    options: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct OptionUpdate {
    options: BTreeMap<String, String>,
}

pub async fn get_options() -> Json<ApiEnvelope<OptionData>> {
    let mut options = BTreeMap::new();
    options.insert("Notice".into(), "Rust rewrite bootstrap notice".into());
    options.insert("SystemName".into(), "new-api-rust".into());
    Json(ApiEnvelope::ok(OptionData { options }))
}

pub async fn update_options(Json(body): Json<OptionUpdate>) -> Json<ApiEnvelope<OptionData>> {
    Json(ApiEnvelope::with_message(
        "updated",
        OptionData {
            options: body.options,
        },
    ))
}
