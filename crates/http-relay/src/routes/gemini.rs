use super::support::execute_stub_json_operation_for_provider;
use crate::RelayRouteState;
use axum::{
    extract::{Path, State},
    http::{HeaderMap, Uri},
    response::Response,
};
use kernel::StreamMode;
use provider_core::{OperationKind, ProviderKind};

pub async fn list_gemini_models(
    State(state): State<RelayRouteState>,
    headers: HeaderMap,
    uri: Uri,
) -> Response {
    execute_stub_json_operation_for_provider(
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
) -> Response {
    let model = path
        .split(':')
        .next()
        .unwrap_or("gemini-2.5-pro")
        .trim_start_matches("models/")
        .to_string();

    execute_stub_json_operation_for_provider(
        &state,
        ProviderKind::Gemini,
        OperationKind::Responses,
        &model,
        StreamMode::None,
        "/v1beta/models/*path",
        &headers,
        &uri,
        &serde_json::json!({
            "path": path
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
    async fn gemini_route_returns_success() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("POST")
            .uri("/v1beta/models/gemini-2.5-pro:generateContent")
            .header("x-goog-api-key", "gemini-key")
            .header("content-type", "application/json")
            .body(Body::from("{}"))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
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
}
