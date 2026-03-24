use super::support::execute_json_operation;
use crate::RelayRouteState;
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, Uri},
    response::Response,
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
    execute_json_operation(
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
    execute_json_operation(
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
    use serde_json::Value;
    use tower::ServiceExt;

    #[tokio::test]
    async fn audio_routes_return_success() {
        let app = crate::router_with_state(support::test_state());
        for (path, model, expected_operation, body) in [
            (
                "/v1/audio/transcriptions",
                "gpt-4o-mini-transcribe",
                "audiotranscription",
                serde_json::json!({"model":"gpt-4o-mini-transcribe","input":"hello"}).to_string(),
            ),
            (
                "/v1/audio/speech",
                "gpt-4o-mini-tts",
                "audiospeech",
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
            assert_eq!(response.headers().get("x-relay-route").unwrap(), path);
            assert_eq!(
                response.headers().get("x-provider-kind").unwrap(),
                "openai_compatible"
            );
            assert_eq!(
                response.headers().get("x-newapi-operation").unwrap(),
                expected_operation
            );
            assert_eq!(
                response.headers().get("x-newapi-model-requested").unwrap(),
                model
            );
            assert_eq!(
                response.headers().get("x-newapi-model-upstream").unwrap(),
                model
            );
            assert!(response.headers().get("x-provider-request-id").is_some());
            let body = axum::body::to_bytes(response.into_body(), usize::MAX)
                .await
                .unwrap();
            let payload: Value = serde_json::from_slice(&body).unwrap();
            if path == "/v1/audio/transcriptions" {
                assert_eq!(payload["language"], "en");
                assert_eq!(payload["text"], "transcribed: hello");
            } else {
                assert_eq!(payload["object"], "audio.speech");
                assert_eq!(payload["format"], "mp3");
                assert_eq!(payload["text"], "hello");
                assert_eq!(
                    payload["url"],
                    "https://primary.invalid/audio/gpt-4o-mini-tts.mp3"
                );
            }
        }
    }
}
