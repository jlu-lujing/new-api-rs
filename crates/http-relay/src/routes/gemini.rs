use super::support::execute_json_operation_for_provider;
use crate::RelayRouteState;
use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, Uri},
    response::Response,
};
use kernel::StreamMode;
use provider_core::{OperationKind, ProviderKind};
use serde_json::Value;

pub async fn list_gemini_models(
    State(state): State<RelayRouteState>,
    headers: HeaderMap,
    uri: Uri,
) -> Response {
    execute_json_operation_for_provider(
        &state,
        ProviderKind::Gemini,
        OperationKind::ListModels,
        "gemini-2.5-pro",
        StreamMode::None,
        "/v1beta/models",
        &headers,
        &uri,
        &serde_json::json!({}),
    )
    .await
}

pub async fn relay_gemini_model_path(
    State(state): State<RelayRouteState>,
    headers: HeaderMap,
    uri: Uri,
    Path(path): Path<String>,
    Json(body): Json<Value>,
) -> Response {
    let model = path
        .split(':')
        .next()
        .unwrap_or("gemini-2.5-pro")
        .trim_start_matches("models/")
        .to_string();
    let operation = gemini_operation_for_path(&path);

    execute_json_operation_for_provider(
        &state,
        ProviderKind::Gemini,
        operation,
        &model,
        StreamMode::None,
        "/v1beta/models/*path",
        &headers,
        &uri,
        &body,
    )
    .await
}

fn gemini_operation_for_path(path: &str) -> OperationKind {
    let suffix = path.split(':').nth(1).unwrap_or_default();
    match suffix {
        "generateContent" | "streamGenerateContent" => OperationKind::ChatCompletions,
        "embedContent" => OperationKind::Embeddings,
        _ => OperationKind::Responses,
    }
}

#[cfg(test)]
mod tests {
    use super::gemini_operation_for_path;
    use crate::routes::support;
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use provider_core::OperationKind;
    use serde_json::Value;
    use tower::ServiceExt;

    #[tokio::test]
    async fn gemini_generate_content_route_passes_contents_payload_to_provider() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1beta/models/gemini-2.5-pro:generateContent")
            .header("x-goog-api-key", "gemini-key")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "contents": [{"parts": [{"text": "gemini route text"}]}]
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert!(payload.to_string().contains("gemini route text"));
    }

    #[tokio::test]
    async fn gemini_embed_content_route_passes_input_payload_to_provider() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1beta/models/text-embedding-004:embedContent")
            .header("x-goog-api-key", "gemini-key")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "input": "embed me"
                })
                .to_string(),
            ))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["embedding"]["values"][0].as_f64(), Some(0.800000011920929));
    }

    #[tokio::test]
    async fn gemini_list_route_returns_success() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("GET")
            .uri("/v1beta/models?key=gemini-key")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }

    #[test]
    fn gemini_path_maps_to_operation_kind() {
        assert_eq!(
            gemini_operation_for_path("gemini-2.5-pro:generateContent"),
            OperationKind::ChatCompletions
        );
        assert_eq!(
            gemini_operation_for_path("gemini-2.5-pro:streamGenerateContent"),
            OperationKind::ChatCompletions
        );
        assert_eq!(
            gemini_operation_for_path("text-embedding-004:embedContent"),
            OperationKind::Embeddings
        );
        assert_eq!(
            gemini_operation_for_path("gemini-2.5-pro:anythingElse"),
            OperationKind::Responses
        );
    }
}
