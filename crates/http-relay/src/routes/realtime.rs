use super::support::execute_json_operation;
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
    execute_json_operation(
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
    use serde_json::Value;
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
        assert_eq!(
            response.headers().get("x-relay-route").unwrap(),
            "/v1/realtime"
        );
        assert_eq!(
            response.headers().get("x-stream-mode").unwrap(),
            "websocket"
        );
        assert_eq!(
            response.headers().get("x-provider-kind").unwrap(),
            "openai_compatible"
        );
        assert_eq!(
            response.headers().get("x-newapi-operation").unwrap(),
            "realtime"
        );
        assert_eq!(
            response.headers().get("x-newapi-model-requested").unwrap(),
            "gpt-realtime"
        );
        assert_eq!(
            response.headers().get("x-newapi-model-upstream").unwrap(),
            "gpt-realtime"
        );
        assert_eq!(response.headers().get("x-upstream-status").unwrap(), "200");
        assert_eq!(response.headers().get("x-channel-attempt").unwrap(), "1");
        assert_eq!(response.headers().get("x-channel-id").unwrap(), "1");
        assert_eq!(
            response.headers().get("x-billing-source").unwrap(),
            "wallet"
        );
        assert_eq!(
            response.headers().get("x-billing-state").unwrap(),
            "settled"
        );
        assert_eq!(response.headers().get("x-billing-settled").unwrap(), "0");
        assert_eq!(
            response.headers().get("x-channel-name").unwrap(),
            "gpt-realtime-primary"
        );
        assert_eq!(
            response.headers().get("x-channel-base-url").unwrap(),
            "https://primary.invalid"
        );
        assert_eq!(
            response.headers().get("x-provider-request-id").unwrap(),
            "oai_ok_realtime_1"
        );
        let snapshot: Value = serde_json::from_str(
            response
                .headers()
                .get("x-billing-snapshot")
                .unwrap()
                .to_str()
                .unwrap(),
        )
        .unwrap();
        assert_eq!(snapshot["source"], "wallet");
        assert_eq!(snapshot["state"], "settled");
        assert_eq!(snapshot["settled"], 0);
        assert_eq!(snapshot["terminal"], true);
        assert!(snapshot["request_key"].is_string());
        assert!(snapshot["reserved"].is_number());
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["object"], "realtime");
        assert_eq!(payload["protocol"], "websocket");
        assert_eq!(payload["session_id"], "rt-gpt-realtime");
        assert_eq!(payload["target"], "wss://realtime.invalid/gpt-realtime");
    }
}
