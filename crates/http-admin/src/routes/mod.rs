mod auth;
mod common;
mod channel;
mod health;
mod log;
mod models;
mod option;
mod status;
mod system;
mod token;
mod user;

use axum::{Router, middleware, routing::{get, post}};

pub fn router() -> Router {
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
        .route("/api/channel", get(channel::list_channels).post(channel::create_channel).put(channel::update_channel))
        .route("/api/token", get(token::list_tokens).post(token::create_token).put(token::update_token))
        .route("/api/token/:id", get(token::get_token))
        .route("/api/token/:id/key", post(token::get_token_key))
        .route("/api/option", get(option::get_options).put(option::update_options))
        .route("/api/log", get(log::list_logs))
        .route("/api/models", get(models::list_models))
        .layer(middleware::from_fn(auth::require_admin));

    public_routes.merge(user_routes).merge(admin_routes)
}

#[cfg(test)]
mod tests {
    use super::router;
    use axum::{body::Body, http::StatusCode};
    use tower::util::ServiceExt;

    #[tokio::test]
    async fn status_endpoint_returns_expected_shape() {
        let app = router();
        let request = axum::http::Request::builder()
            .uri("/api/status")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn user_self_endpoint_returns_expected_shape() {
        let app = router();
        let request = axum::http::Request::builder()
            .uri("/api/user/self")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn user_self_groups_endpoint_returns_expected_shape() {
        let app = router();
        let request = axum::http::Request::builder()
            .uri("/api/user/self/groups")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn user_self_subscription_endpoint_returns_expected_shape() {
        let app = router();
        let request = axum::http::Request::builder()
            .uri("/api/user/self/subscription")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn login_endpoint_returns_expected_shape() {
        let app = router();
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
    }

    #[tokio::test]
    async fn setup_and_notice_endpoints_return_expected_shape() {
        let app = router();
        for path in ["/api/setup", "/api/notice", "/api/about"] {
            let request = axum::http::Request::builder()
                .uri(path)
                .body(Body::empty())
                .unwrap();
            let response = app.clone().oneshot(request).await.unwrap();
            assert_eq!(response.status(), StatusCode::OK);
        }
    }

    #[tokio::test]
    async fn token_endpoints_return_expected_shape() {
        let app = router();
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
        let app = router();
        for (method, path, body) in [
            ("GET", "/api/channel", None),
            ("GET", "/api/option", None),
            ("GET", "/api/log", None),
            ("GET", "/api/models", None),
            ("POST", "/api/setup", Some(serde_json::json!({}).to_string())),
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
            let request = builder
                .body(Body::from(body.unwrap_or_default()))
                .unwrap();
            let response = app.clone().oneshot(request).await.unwrap();
            assert_eq!(response.status(), StatusCode::OK, "failed on {}", path);
        }
    }
}
