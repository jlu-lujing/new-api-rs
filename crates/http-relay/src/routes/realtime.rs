use super::support::execute_stub_json_operation;
use crate::RelayRouteState;
use axum::{
    extract::State,
    http::{HeaderMap, Uri},
    response::Response,
};
use kernel::StreamMode;
use provider_core::OperationKind;

pub async fn create_session(
    State(state): State<RelayRouteState>,
    headers: HeaderMap,
    uri: Uri,
) -> Response {
    execute_stub_json_operation(
        &state,
        OperationKind::Realtime,
        "gpt-realtime",
        StreamMode::WebSocket,
        "/v1/realtime",
        &headers,
        &uri,
        &serde_json::json!({}),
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
    async fn realtime_route_returns_success() {
        let app = crate::router_with_state(support::test_state());
        let request = Request::builder()
            .method("GET")
            .uri("/v1/realtime")
            .header("authorization", "Bearer sk-test")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }
}
