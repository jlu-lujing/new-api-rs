mod auth;
mod channel;
mod common;
mod health;
mod log;
mod models;
mod option;
mod status;
mod system;
mod token;
mod user;
mod vendors;

use crate::AdminState;
use axum::{
    Router, middleware,
    routing::{get, post},
};

pub fn router(state: AdminState) -> Router {
    let public_routes = Router::new()
        .route("/api/healthz", get(health::healthz))
        .route("/api/status", get(status::status))
        .route("/api/setup", get(system::setup).post(system::setup_post))
        .route("/api/notice", get(system::notice))
        .route("/api/about", get(system::about))
        .route("/api/user/login", post(user::login))
        .route("/api/user/logout", get(user::logout));

    let user_routes = Router::new()
        .route("/api/user/self", get(user::self_profile))
        .route("/api/user/self/groups", get(user::self_groups))
        .route("/api/user/self/subscription", get(user::self_subscription))
        .route("/api/user/groups", get(user::groups))
        .route("/api/user/token", get(user::access_token))
        .layer(middleware::from_fn(auth::require_user));

    let admin_routes = Router::new()
        .route(
            "/api/channel",
            get(channel::list_channels)
                .post(channel::create_channel)
                .put(channel::update_channel),
        )
        .route("/api/channel/:id", get(channel::get_channel))
        .route(
            "/api/token",
            get(token::list_tokens)
                .post(token::create_token)
                .put(token::update_token),
        )
        .route("/api/token/:id", get(token::get_token))
        .route("/api/token/:id/key", post(token::get_token_key))
        .route(
            "/api/option",
            get(option::get_options).put(option::update_options),
        )
        .route("/api/log", get(log::list_logs))
        .route(
            "/api/models",
            get(models::list_models)
                .post(models::create_model)
                .put(models::update_model),
        )
        .route("/api/models/:id", get(models::get_model))
        .route(
            "/api/vendors",
            get(vendors::list_vendors)
                .post(vendors::create_vendor)
                .put(vendors::update_vendor),
        )
        .route("/api/vendors/:id", get(vendors::get_vendor))
        .layer(middleware::from_fn(auth::require_admin))
        .with_state(state.clone());

    public_routes
        .merge(user_routes)
        .merge(admin_routes)
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use crate::AdminState;
    use axum::{body::{Body, to_bytes}, http::StatusCode};
    use serde_json::Value;
    use tower::util::ServiceExt;

    #[tokio::test]
    async fn status_endpoint_returns_expected_shape() {
        let app = crate::router();
        let request = axum::http::Request::builder()
            .uri("/api/status")
            .body(Body::empty())
            .unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"]["admin_backend"], "memory");
        assert_eq!(payload["data"]["admin_persistent"], false);
        assert!(payload["data"]["admin_backend_path"].is_null());
    }

    #[tokio::test]
    async fn user_self_endpoint_returns_expected_shape() {
        let app = crate::router();
        let request = axum::http::Request::builder()
            .uri("/api/user/self")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"]["username"], "root");
        assert_eq!(payload["data"]["group"], "default");
        assert_eq!(payload["data"]["role"], 100);
    }

    #[tokio::test]
    async fn user_self_groups_endpoint_returns_expected_shape() {
        let app = crate::router();
        let request = axum::http::Request::builder()
            .uri("/api/user/self/groups")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"]["default_group"], "default");
        assert_eq!(payload["data"]["groups"][0], "default");
    }

    #[tokio::test]
    async fn user_self_subscription_endpoint_returns_expected_shape() {
        let app = crate::router();
        let request = axum::http::Request::builder()
            .uri("/api/user/self/subscription")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"]["active"], true);
        assert_eq!(payload["data"]["plan"]["name"], "basic");
    }

    #[tokio::test]
    async fn login_endpoint_returns_expected_shape() {
        let app = crate::router();
        let request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/login")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "username": "root",
                    "password": "123456"
                })
                .to_string(),
            ))
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["message"], "ok");
        assert_eq!(payload["data"]["user"]["username"], "root");
        assert_eq!(payload["data"]["access_token"], "session-1000-root");
    }

    #[tokio::test]
    async fn user_groups_and_token_endpoints_return_state_backed_data() {
        let app = crate::router();
        let groups_request = axum::http::Request::builder()
            .uri("/api/user/groups")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let groups_response = app.clone().oneshot(groups_request).await.unwrap();
        assert_eq!(groups_response.status(), StatusCode::OK);
        let groups_body = to_bytes(groups_response.into_body(), usize::MAX).await.unwrap();
        let groups_payload: Value = serde_json::from_slice(&groups_body).unwrap();
        assert_eq!(groups_payload["data"]["groups"][0], "default");
        assert_eq!(groups_payload["data"]["groups"][1], "fallback");

        let token_request = axum::http::Request::builder()
            .uri("/api/user/token")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let token_response = app.oneshot(token_request).await.unwrap();
        assert_eq!(token_response.status(), StatusCode::OK);
        let token_body = to_bytes(token_response.into_body(), usize::MAX).await.unwrap();
        let token_payload: Value = serde_json::from_slice(&token_body).unwrap();
        assert_eq!(token_payload["data"]["access_token"], "session-1000-root");
    }

    #[tokio::test]
    async fn setup_and_notice_endpoints_return_expected_shape() {
        let app = crate::router();
        let setup_request = axum::http::Request::builder()
            .uri("/api/setup")
            .body(Body::empty())
            .unwrap();
        let setup_response = app.clone().oneshot(setup_request).await.unwrap();
        assert_eq!(setup_response.status(), StatusCode::OK);
        let setup_body = to_bytes(setup_response.into_body(), usize::MAX).await.unwrap();
        let setup_payload: Value = serde_json::from_slice(&setup_body).unwrap();
        assert_eq!(setup_payload["data"]["initialized"], true);

        let notice_request = axum::http::Request::builder()
            .uri("/api/notice")
            .body(Body::empty())
            .unwrap();
        let notice_response = app.clone().oneshot(notice_request).await.unwrap();
        assert_eq!(notice_response.status(), StatusCode::OK);
        let notice_body = to_bytes(notice_response.into_body(), usize::MAX).await.unwrap();
        let notice_payload: Value = serde_json::from_slice(&notice_body).unwrap();
        assert_eq!(notice_payload["data"]["content"], "Rust rewrite bootstrap notice");

        let about_request = axum::http::Request::builder()
            .uri("/api/about")
            .body(Body::empty())
            .unwrap();
        let about_response = app.oneshot(about_request).await.unwrap();
        assert_eq!(about_response.status(), StatusCode::OK);
        let about_body = to_bytes(about_response.into_body(), usize::MAX).await.unwrap();
        let about_payload: Value = serde_json::from_slice(&about_body).unwrap();
        assert_eq!(about_payload["data"]["title"], "New API Rust");
    }

    #[tokio::test]
    async fn option_and_log_endpoints_return_state_backed_data() {
        let app = crate::router();
        let option_request = axum::http::Request::builder()
            .uri("/api/option")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let option_response = app.clone().oneshot(option_request).await.unwrap();
        assert_eq!(option_response.status(), StatusCode::OK);
        let option_body = to_bytes(option_response.into_body(), usize::MAX).await.unwrap();
        let option_payload: Value = serde_json::from_slice(&option_body).unwrap();
        assert_eq!(
            option_payload["data"]["options"]["SystemName"],
            "new-api-rust"
        );

        let log_request = axum::http::Request::builder()
            .uri("/api/log")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let log_response = app.oneshot(log_request).await.unwrap();
        assert_eq!(log_response.status(), StatusCode::OK);
        let log_body = to_bytes(log_response.into_body(), usize::MAX).await.unwrap();
        let log_payload: Value = serde_json::from_slice(&log_body).unwrap();
        assert_eq!(log_payload["data"]["items"][0]["model"], "gpt-4.1");
        assert_eq!(log_payload["data"]["total"], 2);
    }

    #[tokio::test]
    async fn admin_write_operations_append_audit_logs() {
        let app = crate::router();
        let create_token_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/token")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "name": "audit-token",
                    "group": "ops"
                })
                .to_string(),
            ))
            .unwrap();
        let create_token_response = app.clone().oneshot(create_token_request).await.unwrap();
        assert_eq!(create_token_response.status(), StatusCode::CREATED);

        let log_request = axum::http::Request::builder()
            .uri("/api/log")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let log_response = app.oneshot(log_request).await.unwrap();
        assert_eq!(log_response.status(), StatusCode::OK);
        let log_body = to_bytes(log_response.into_body(), usize::MAX).await.unwrap();
        let log_payload: Value = serde_json::from_slice(&log_body).unwrap();
        assert_eq!(log_payload["data"]["total"], 3);
        assert_eq!(log_payload["data"]["items"][2]["model"], "token:create:audit-token");
        assert_eq!(log_payload["data"]["items"][2]["user"], "root");
    }

    #[tokio::test]
    async fn option_and_setup_writes_append_audit_logs() {
        let app = crate::router();

        let option_request = axum::http::Request::builder()
            .method("PUT")
            .uri("/api/option")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "options": {
                        "SystemName": "new-api-rust",
                        "Notice": "Updated notice"
                    }
                })
                .to_string(),
            ))
            .unwrap();
        let option_response = app.clone().oneshot(option_request).await.unwrap();
        assert_eq!(option_response.status(), StatusCode::OK);

        let setup_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/setup")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from("{}"))
            .unwrap();
        let setup_response = app.clone().oneshot(setup_request).await.unwrap();
        assert_eq!(setup_response.status(), StatusCode::OK);

        let option_get_request = axum::http::Request::builder()
            .uri("/api/option")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let option_get_response = app.clone().oneshot(option_get_request).await.unwrap();
        let option_get_body = to_bytes(option_get_response.into_body(), usize::MAX).await.unwrap();
        let option_get_payload: Value = serde_json::from_slice(&option_get_body).unwrap();
        assert_eq!(option_get_payload["data"]["options"]["Notice"], "Updated notice");
        assert_eq!(option_get_payload["data"]["options"]["Initialized"], "true");

        let log_request = axum::http::Request::builder()
            .uri("/api/log")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let log_response = app.oneshot(log_request).await.unwrap();
        assert_eq!(log_response.status(), StatusCode::OK);
        let log_body = to_bytes(log_response.into_body(), usize::MAX).await.unwrap();
        let log_payload: Value = serde_json::from_slice(&log_body).unwrap();
        assert_eq!(log_payload["data"]["total"], 4);
        assert_eq!(log_payload["data"]["items"][2]["model"], "option:update");
        assert_eq!(log_payload["data"]["items"][3]["model"], "system:setup");
    }

    #[tokio::test]
    async fn token_endpoints_return_expected_shape() {
        let app = crate::router();
        let list_request = axum::http::Request::builder()
            .uri("/api/token")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let list_response = app.clone().oneshot(list_request).await.unwrap();
        assert_eq!(list_response.status(), StatusCode::OK);

        let detail_request = axum::http::Request::builder()
            .uri("/api/token/1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let detail_response = app.clone().oneshot(detail_request).await.unwrap();
        assert_eq!(detail_response.status(), StatusCode::OK);

        let key_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/token/1/key")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let key_response = app.oneshot(key_request).await.unwrap();
        assert_eq!(key_response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn p0_admin_stub_endpoints_return_success() {
        let app = crate::router();
        for (method, path, body) in [
            ("GET", "/api/channel", None),
            ("GET", "/api/channel/1", None),
            ("GET", "/api/option", None),
            ("GET", "/api/log", None),
            ("GET", "/api/models", None),
            ("GET", "/api/models/1", None),
            ("GET", "/api/vendors", None),
            ("GET", "/api/vendors/1", None),
            (
                "POST",
                "/api/setup",
                Some(serde_json::json!({}).to_string()),
            ),
        ] {
            let mut builder = axum::http::Request::builder().method(method).uri(path);
            if path != "/api/setup" {
                builder = builder
                    .header("x-user-id", "1")
                    .header("x-user-name", "root")
                    .header("x-user-role", "root");
            }
            if body.is_some() {
                builder = builder.header("content-type", "application/json");
            }
            let request = builder.body(Body::from(body.unwrap_or_default())).unwrap();
            let response = app.clone().oneshot(request).await.unwrap();
            assert_eq!(response.status(), StatusCode::OK, "failed on {}", path);
        }
    }

    #[tokio::test]
    async fn default_router_serves_models_from_db_backed_state() {
        let app = crate::router();
        let request = axum::http::Request::builder()
            .uri("/api/models")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"]["items"][0]["name"], "gpt-4.1");

        let detail_request = axum::http::Request::builder()
            .uri("/api/models/1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let detail_response = app.clone().oneshot(detail_request).await.unwrap();
        assert_eq!(detail_response.status(), StatusCode::OK);
        let detail_body = to_bytes(detail_response.into_body(), usize::MAX).await.unwrap();
        let detail_payload: Value = serde_json::from_slice(&detail_body).unwrap();
        assert_eq!(detail_payload["data"]["name"], "gpt-4.1");
        assert_eq!(detail_payload["data"]["vendor"], "openai");

        let vendor_request = axum::http::Request::builder()
            .uri("/api/vendors")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let vendor_response = app.clone().oneshot(vendor_request).await.unwrap();
        assert_eq!(vendor_response.status(), StatusCode::OK);

        let vendor_detail_request = axum::http::Request::builder()
            .uri("/api/vendors/1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let vendor_detail_response = app.oneshot(vendor_detail_request).await.unwrap();
        assert_eq!(vendor_detail_response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn default_router_persists_full_db_token_and_channel_writes() {
        let app = crate::router();

        let create_token = axum::http::Request::builder()
            .method("POST")
            .uri("/api/token")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "name": "ops token",
                    "group": "ops"
                })
                .to_string(),
            ))
            .unwrap();
        let create_token_response = app.clone().oneshot(create_token).await.unwrap();
        assert_eq!(create_token_response.status(), StatusCode::CREATED);
        let create_token_body = to_bytes(create_token_response.into_body(), usize::MAX).await.unwrap();
        let create_token_payload: Value = serde_json::from_slice(&create_token_body).unwrap();
        assert_eq!(create_token_payload["data"]["name"], "ops token");

        let update_token = axum::http::Request::builder()
            .method("PUT")
            .uri("/api/token")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "id": 3,
                    "name": "ops token v2",
                    "group": "ops"
                })
                .to_string(),
            ))
            .unwrap();
        let update_token_response = app.clone().oneshot(update_token).await.unwrap();
        assert_eq!(update_token_response.status(), StatusCode::OK);

        let token_detail = axum::http::Request::builder()
            .uri("/api/token/3")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let token_detail_response = app.clone().oneshot(token_detail).await.unwrap();
        assert_eq!(token_detail_response.status(), StatusCode::OK);
        let token_detail_body = to_bytes(token_detail_response.into_body(), usize::MAX).await.unwrap();
        let token_detail_payload: Value = serde_json::from_slice(&token_detail_body).unwrap();
        assert_eq!(token_detail_payload["data"]["name"], "ops token v2");

        let create_channel = axum::http::Request::builder()
            .method("POST")
            .uri("/api/channel")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "name": "gemini-primary",
                    "group": "default",
                    "models": ["gemini-2.5-pro"]
                })
                .to_string(),
            ))
            .unwrap();
        let create_channel_response = app.clone().oneshot(create_channel).await.unwrap();
        assert_eq!(create_channel_response.status(), StatusCode::CREATED);
        let create_channel_body = to_bytes(create_channel_response.into_body(), usize::MAX).await.unwrap();
        let create_channel_payload: Value = serde_json::from_slice(&create_channel_body).unwrap();
        assert_eq!(create_channel_payload["data"]["name"], "gemini-primary");

        let update_channel = axum::http::Request::builder()
            .method("PUT")
            .uri("/api/channel")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "id": 3,
                    "name": "gemini-primary-v2",
                    "group": "ops",
                    "models": ["gemini-2.5-pro"]
                })
                .to_string(),
            ))
            .unwrap();
        let update_channel_response = app.clone().oneshot(update_channel).await.unwrap();
        assert_eq!(update_channel_response.status(), StatusCode::OK);

        let channel_list = axum::http::Request::builder()
            .uri("/api/channel")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let channel_list_response = app.clone().oneshot(channel_list).await.unwrap();
        assert_eq!(channel_list_response.status(), StatusCode::OK);
        let channel_list_body = to_bytes(channel_list_response.into_body(), usize::MAX).await.unwrap();
        let channel_list_payload: Value = serde_json::from_slice(&channel_list_body).unwrap();
        assert_eq!(channel_list_payload["data"]["total"], 3);
    }

    #[tokio::test]
    async fn models_route_supports_db_backed_state() {
        let app = crate::router_with_state(AdminState::with_db(infra_db::DbPools::default()));
        let request = axum::http::Request::builder()
            .uri("/api/models")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn full_db_state_supports_token_and_channel_read_routes() {
        let app = crate::router_with_state(AdminState::with_db(infra_db::DbPools::default()));

        let token_list = axum::http::Request::builder()
            .uri("/api/token")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let token_list_response = app.clone().oneshot(token_list).await.unwrap();
        assert_eq!(token_list_response.status(), StatusCode::OK);
        let token_list_body = to_bytes(token_list_response.into_body(), usize::MAX).await.unwrap();
        let token_list_payload: Value = serde_json::from_slice(&token_list_body).unwrap();
        assert_eq!(token_list_payload["data"]["total"], 2);

        let token_detail = axum::http::Request::builder()
            .uri("/api/token/1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let token_detail_response = app.clone().oneshot(token_detail).await.unwrap();
        assert_eq!(token_detail_response.status(), StatusCode::OK);
        let token_detail_body = to_bytes(token_detail_response.into_body(), usize::MAX).await.unwrap();
        let token_detail_payload: Value = serde_json::from_slice(&token_detail_body).unwrap();
        assert_eq!(token_detail_payload["data"]["name"], "default-token");

        let token_key = axum::http::Request::builder()
            .method("POST")
            .uri("/api/token/1/key")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let token_key_response = app.clone().oneshot(token_key).await.unwrap();
        assert_eq!(token_key_response.status(), StatusCode::OK);
        let token_key_body = to_bytes(token_key_response.into_body(), usize::MAX).await.unwrap();
        let token_key_payload: Value = serde_json::from_slice(&token_key_body).unwrap();
        assert_eq!(token_key_payload["data"]["key"], "sk-default");

        let channel_list = axum::http::Request::builder()
            .uri("/api/channel")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let channel_list_response = app.clone().oneshot(channel_list).await.unwrap();
        assert_eq!(channel_list_response.status(), StatusCode::OK);
        let channel_list_body = to_bytes(channel_list_response.into_body(), usize::MAX).await.unwrap();
        let channel_list_payload: Value = serde_json::from_slice(&channel_list_body).unwrap();
        assert_eq!(channel_list_payload["data"]["total"], 2);

        let channel_detail = axum::http::Request::builder()
            .uri("/api/channel/1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let channel_detail_response = app.oneshot(channel_detail).await.unwrap();
        assert_eq!(channel_detail_response.status(), StatusCode::OK);
        let channel_detail_body = to_bytes(channel_detail_response.into_body(), usize::MAX).await.unwrap();
        let channel_detail_payload: Value = serde_json::from_slice(&channel_detail_body).unwrap();
        assert_eq!(channel_detail_payload["data"]["name"], "openai-primary");
    }

    #[tokio::test]
    async fn full_db_state_persists_token_write_routes() {
        let app = crate::router_with_state(AdminState::with_db(infra_db::DbPools::default()));

        let create = axum::http::Request::builder()
            .method("POST")
            .uri("/api/token")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "name": "ops token",
                    "group": "ops"
                })
                .to_string(),
            ))
            .unwrap();
        let create_response = app.clone().oneshot(create).await.unwrap();
        assert_eq!(create_response.status(), StatusCode::CREATED);
        let create_body = to_bytes(create_response.into_body(), usize::MAX).await.unwrap();
        let create_payload: Value = serde_json::from_slice(&create_body).unwrap();
        assert_eq!(create_payload["data"]["name"], "ops token");

        let update = axum::http::Request::builder()
            .method("PUT")
            .uri("/api/token")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "id": 3,
                    "name": "ops token v2",
                    "group": "ops"
                })
                .to_string(),
            ))
            .unwrap();
        let update_response = app.clone().oneshot(update).await.unwrap();
        assert_eq!(update_response.status(), StatusCode::OK);
        let update_body = to_bytes(update_response.into_body(), usize::MAX).await.unwrap();
        let update_payload: Value = serde_json::from_slice(&update_body).unwrap();
        assert_eq!(update_payload["data"]["name"], "ops token v2");

        let detail = axum::http::Request::builder()
            .uri("/api/token/3")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let detail_response = app.oneshot(detail).await.unwrap();
        assert_eq!(detail_response.status(), StatusCode::OK);
        let detail_body = to_bytes(detail_response.into_body(), usize::MAX).await.unwrap();
        let detail_payload: Value = serde_json::from_slice(&detail_body).unwrap();
        assert_eq!(detail_payload["data"]["group"], "ops");
    }

    #[tokio::test]
    async fn full_db_state_persists_channel_write_routes() {
        let app = crate::router_with_state(AdminState::with_db(infra_db::DbPools::default()));

        let create = axum::http::Request::builder()
            .method("POST")
            .uri("/api/channel")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "name": "gemini-primary",
                    "group": "default",
                    "models": ["gemini-2.5-pro"]
                })
                .to_string(),
            ))
            .unwrap();
        let create_response = app.clone().oneshot(create).await.unwrap();
        assert_eq!(create_response.status(), StatusCode::CREATED);
        let create_body = to_bytes(create_response.into_body(), usize::MAX).await.unwrap();
        let create_payload: Value = serde_json::from_slice(&create_body).unwrap();
        assert_eq!(create_payload["data"]["name"], "gemini-primary");

        let update = axum::http::Request::builder()
            .method("PUT")
            .uri("/api/channel")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "id": 3,
                    "name": "gemini-primary-v2",
                    "group": "ops",
                    "models": ["gemini-2.5-pro"]
                })
                .to_string(),
            ))
            .unwrap();
        let update_response = app.clone().oneshot(update).await.unwrap();
        assert_eq!(update_response.status(), StatusCode::OK);
        let update_body = to_bytes(update_response.into_body(), usize::MAX).await.unwrap();
        let update_payload: Value = serde_json::from_slice(&update_body).unwrap();
        assert_eq!(update_payload["data"]["group"], "ops");

        let channel_list = axum::http::Request::builder()
            .uri("/api/channel")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let channel_list_response = app.oneshot(channel_list).await.unwrap();
        assert_eq!(channel_list_response.status(), StatusCode::OK);
        let channel_list_body = to_bytes(channel_list_response.into_body(), usize::MAX).await.unwrap();
        let channel_list_payload: Value = serde_json::from_slice(&channel_list_body).unwrap();
        assert_eq!(channel_list_payload["data"]["total"], 3);
        assert_eq!(channel_list_payload["data"]["items"][2]["name"], "gemini-primary-v2");
    }
}
