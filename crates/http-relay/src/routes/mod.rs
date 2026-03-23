mod audio;
mod chat;
mod completions;
mod debug;
mod embeddings;
mod gemini;
mod health;
mod images;
mod messages;
mod models;
mod realtime;
mod rerank;
mod responses;
mod support;

use crate::RelayRouteState;
use axum::{
    Router,
    routing::{get, post},
};

pub fn router(state: RelayRouteState) -> Router {
    Router::new()
        .route("/v1/healthz", get(health::healthz))
        .route("/internal/debug/billing", get(debug::billing_debug))
        .route("/v1/models", get(models::list_models))
        .route("/v1/models/:model", get(models::get_model))
        .route("/v1/chat/completions", post(chat::chat_completions))
        .route("/v1/responses", post(responses::create_response))
        .route("/v1/embeddings", post(embeddings::create_embedding))
        .route("/v1/completions", post(completions::create_completion))
        .route("/v1/messages", post(messages::create_message))
        .route("/v1/images/generations", post(images::generations))
        .route("/v1/audio/transcriptions", post(audio::transcriptions))
        .route("/v1/audio/speech", post(audio::speech))
        .route("/v1/rerank", post(rerank::rerank))
        .route("/v1/realtime", get(realtime::create_session))
        .route("/v1beta/models", get(gemini::list_gemini_models))
        .route(
            "/v1beta/models/*path",
            post(gemini::relay_gemini_model_path),
        )
        .with_state(state)
}

pub fn default_router() -> Router {
    router(RelayRouteState::default())
}
