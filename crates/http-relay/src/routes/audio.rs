use super::support::execute_stub_json_operation;
use crate::RelayRouteState;
use axum::{
    extract::State,
    http::{HeaderMap, Uri},
    response::Response,
    Json,
};
use kernel::StreamMode;
use provider_core::OperationKind;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct AudioRequest {
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub input: Option<String>,
}

pub async fn transcriptions(
    State(state): State<RelayRouteState>,
    headers: HeaderMap,
    uri: Uri,
    Json(body): Json<AudioRequest>,
) -> Response {
    execute_stub_json_operation(
        &state,
        OperationKind::AudioTranscription,
        body.model.as_deref().unwrap_or("gpt-4o-mini-transcribe"),
        StreamMode::None,
        "/v1/audio/transcriptions",
        &headers,
        &uri,
        &serde_json::json!({
            "model": body.model,
            "input": body.input
        }),
    )
    .await
}

pub async fn speech(
    State(state): State<RelayRouteState>,
    headers: HeaderMap,
    uri: Uri,
    Json(body): Json<AudioRequest>,
) -> Response {
    execute_stub_json_operation(
        &state,
        OperationKind::AudioSpeech,
        body.model.as_deref().unwrap_or("gpt-4o-mini-tts"),
        StreamMode::None,
        "/v1/audio/speech",
        &headers,
        &uri,
        &serde_json::json!({
            "model": body.model,
            "input": body.input
        }),
    )
    .await
}

#[cfg(test)]
mod tests {
    use crate::routes::support;
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use tower::ServiceExt;

    #[tokio::test]
    async fn audio_routes_return_success() {
        let app = crate::router_with_state(support::test_state());
        for (path, body) in [
            (
                "/v1/audio/transcriptions",
                serde_json::json!({"model":"gpt-4o-mini-transcribe","input":"hello"}).to_string(),
            ),
            (
                "/v1/audio/speech",
                serde_json::json!({"model":"gpt-4o-mini-tts","input":"hello"}).to_string(),
            ),
        ] {
            let request = Request::builder()
                .method("POST")
                .uri(path)
                .header("authorization", "Bearer sk-test")
                .header("content-type", "application/json")
                .body(Body::from(body))
                .unwrap();
            let response = app.clone().oneshot(request).await.unwrap();
            assert_eq!(response.status(), StatusCode::OK);
        }
    }
}
