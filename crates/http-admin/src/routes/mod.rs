mod auth;
mod channel;
mod checkin;
mod common;
mod custom_oauth_provider;
mod dashboard_billing;
mod data;
mod deployments;
mod health;
mod log;
mod mj;
mod models;
mod oauth;
mod option;
mod payment_webhooks;
mod performance;
mod prefill_group;
mod public_misc;
mod ratio_sync;
mod redemption;
mod status;
mod subscription;
mod system;
mod task;
mod token;
mod topup;
mod user;
mod vendors;

use crate::AdminState;
use axum::{
    Router, middleware,
    routing::{delete, get, post},
};

pub fn router(state: AdminState) -> Router {
    let public_routes = Router::new()
        .route("/api/healthz", get(health::healthz))
        .route(
            "/dashboard/billing/subscription",
            get(dashboard_billing::subscription),
        )
        .route(
            "/v1/dashboard/billing/subscription",
            get(dashboard_billing::subscription),
        )
        .route("/dashboard/billing/usage", get(dashboard_billing::usage))
        .route("/v1/dashboard/billing/usage", get(dashboard_billing::usage))
        .route("/api/status", get(status::status))
        .route("/api/uptime/status", get(status::uptime_status))
        .route("/api/setup", get(system::setup).post(system::setup_post))
        .route("/api/notice", get(system::notice))
        .route("/api/user-agreement", get(public_misc::user_agreement))
        .route("/api/privacy-policy", get(public_misc::privacy_policy))
        .route("/api/about", get(system::about))
        .route(
            "/api/home_page_content",
            get(public_misc::home_page_content),
        )
        .route("/api/pricing", get(public_misc::pricing))
        .route("/api/ratio_config", get(public_misc::ratio_config))
        .route(
            "/api/stripe/webhook",
            post(payment_webhooks::stripe_webhook),
        )
        .route("/api/creem/webhook", post(payment_webhooks::creem_webhook))
        .route("/api/waffo/webhook", post(payment_webhooks::waffo_webhook))
        .route(
            "/api/verification",
            get(public_misc::send_email_verification),
        )
        .route(
            "/api/reset_password",
            get(public_misc::send_password_reset_email),
        )
        .route("/api/user/reset", post(public_misc::reset_user_password))
        .route("/api/topup/callback", post(topup::topup_callback))
        .route(
            "/api/user/epay/notify",
            get(topup::epay_notify_get).post(topup::epay_notify_post),
        )
        .route(
            "/api/subscription/callback",
            post(subscription::subscription_order_callback),
        )
        .route(
            "/api/subscription/epay/notify",
            get(subscription::subscription_epay_return)
                .post(subscription::subscription_epay_notify),
        )
        .route(
            "/api/subscription/epay/return",
            get(subscription::subscription_epay_return)
                .post(subscription::subscription_epay_notify),
        )
        .route("/api/user/register", post(user::register))
        .route("/api/user/login", post(user::login))
        .route("/api/user/login/2fa", post(user::login_with_two_fa))
        .route(
            "/api/user/passkey/login/begin",
            post(user::passkey_login_begin),
        )
        .route(
            "/api/user/passkey/login/finish",
            post(user::passkey_login_finish),
        )
        .route("/api/user/logout", get(user::logout))
        .route("/api/oauth/state", get(oauth::oauth_state))
        .route("/api/oauth/email/bind", get(oauth::email_bind))
        .route("/api/oauth/wechat", get(oauth::wechat_auth))
        .route("/api/oauth/wechat/bind", get(oauth::wechat_bind))
        .route("/api/oauth/telegram/login", get(oauth::telegram_login))
        .route("/api/oauth/telegram/bind", get(oauth::telegram_bind))
        .route("/api/oauth/:provider", get(oauth::handle_oauth))
        .route("/usage/token", get(token::token_usage))
        .route("/api/log/token", get(log::list_logs_by_token));

    let user_routes = Router::new()
        .route(
            "/api/user/self",
            get(user::self_profile)
                .put(user::update_self_profile)
                .delete(user::delete_self),
        )
        .route("/api/user/self/groups", get(user::self_groups))
        .route("/api/user/models", get(user::self_models))
        .route("/api/models", get(models::list_models_compat))
        .route("/api/user/self/subscription", get(user::self_subscription))
        .route(
            "/api/user/self/subscription/plans",
            get(user::self_subscription_plans),
        )
        .route("/api/user/topup/info", get(topup::user_topup_info))
        .route("/api/user/topup/self", get(topup::user_topup_history))
        .route("/api/user/topup", post(topup::create_topup))
        .route("/api/user/pay", post(topup::request_topup_pay))
        .route("/api/user/amount", post(topup::request_topup_amount))
        .route(
            "/api/user/stripe/pay",
            post(topup::request_topup_stripe_pay),
        )
        .route(
            "/api/user/stripe/amount",
            post(topup::request_topup_stripe_amount),
        )
        .route("/api/user/creem/pay", post(topup::request_topup_creem_pay))
        .route("/api/user/waffo/pay", post(topup::request_topup_waffo_pay))
        .route("/api/user/aff", get(user::self_aff_code))
        .route("/api/user/aff_transfer", post(user::self_aff_transfer))
        .route("/api/user/oauth/bindings", get(user::self_oauth_bindings))
        .route(
            "/api/user/oauth/bindings/:provider_id",
            delete(user::self_unbind_oauth_binding),
        )
        .route(
            "/api/user/setting",
            axum::routing::put(user::update_self_profile),
        )
        .route(
            "/api/subscription/plans",
            get(subscription::list_subscription_plans),
        )
        .route(
            "/api/subscription/self",
            get(subscription::subscription_self).put(subscription::update_subscription_preference),
        )
        .route(
            "/api/subscription/self/preference",
            axum::routing::put(subscription::update_subscription_preference_alias),
        )
        .route(
            "/api/subscription/epay/pay",
            post(subscription::create_subscription_epay_order),
        )
        .route(
            "/api/subscription/stripe/pay",
            post(subscription::create_subscription_stripe_order),
        )
        .route(
            "/api/subscription/creem/pay",
            post(subscription::create_subscription_creem_order),
        )
        .route(
            "/api/subscription/orders/self",
            get(subscription::subscription_orders_self),
        )
        .route("/api/user/groups", get(user::groups))
        .route("/api/user/token", get(user::access_token))
        .route(
            "/api/user/passkey",
            get(user::passkey_status).delete(user::delete_passkey),
        )
        .route(
            "/api/user/passkey/register/begin",
            post(user::passkey_register_begin),
        )
        .route(
            "/api/user/passkey/register/finish",
            post(user::passkey_register_finish),
        )
        .route(
            "/api/user/passkey/verify/begin",
            post(user::passkey_verify_begin),
        )
        .route(
            "/api/user/passkey/verify/finish",
            post(user::passkey_verify_finish),
        )
        .route("/api/verify", post(user::universal_verify))
        .route("/api/user/2fa/status", get(user::two_fa_status))
        .route("/api/user/2fa/setup", post(user::setup_two_fa))
        .route("/api/user/2fa/enable", post(user::enable_two_fa))
        .route("/api/user/2fa/disable", post(user::disable_two_fa))
        .route(
            "/api/user/2fa/backup_codes",
            post(user::regenerate_backup_codes),
        )
        .route(
            "/api/user/checkin",
            get(checkin::get_checkin_status).post(checkin::do_checkin),
        )
        .route("/api/mj/self", get(mj::list_self_mj))
        .route("/api/mj/self/", get(mj::list_self_mj))
        .route("/api/task/self", get(task::list_self_tasks))
        .route("/api/task/self/", get(task::list_self_tasks))
        .route("/api/data/self", get(data::self_quota_dates))
        .layer(middleware::from_fn(auth::require_user));

    let admin_routes = Router::new()
        .route(
            "/api/channel",
            get(channel::list_channels)
                .post(channel::create_channel)
                .put(channel::update_channel),
        )
        .route("/api/channel/models", get(channel::channel_models))
        .route(
            "/api/channel/models_enabled",
            get(channel::channel_enabled_models),
        )
        .route("/api/channel/tag/models", get(channel::tag_models))
        .route(
            "/api/channel/update_balance",
            get(channel::update_all_channel_balances),
        )
        .route(
            "/api/channel/update_balance/:id",
            get(channel::update_channel_balance),
        )
        .route(
            "/api/channel/disabled",
            delete(channel::delete_disabled_channels),
        )
        .route(
            "/api/channel/tag/disabled",
            post(channel::disable_tag_channels),
        )
        .route(
            "/api/channel/tag/enabled",
            post(channel::enable_tag_channels),
        )
        .route(
            "/api/channel/tag",
            axum::routing::put(channel::edit_tag_channels),
        )
        .route(
            "/api/channel/batch/tag",
            post(channel::batch_set_channel_tag),
        )
        .route("/api/channel/fix", post(channel::fix_channels))
        .route("/api/channel/copy/:id", post(channel::copy_channel))
        .route("/api/channel/test", get(channel::test_all_channels))
        .route("/api/channel/test/:id", get(channel::test_channel))
        .route("/api/channel/fetch_models", post(channel::fetch_models))
        .route(
            "/api/channel/fetch_models/:id",
            get(channel::fetch_upstream_models),
        )
        .route(
            "/api/channel/codex/oauth/start",
            post(channel::start_codex_oauth),
        )
        .route(
            "/api/channel/codex/oauth/complete",
            post(channel::complete_codex_oauth),
        )
        .route(
            "/api/channel/:id/codex/oauth/start",
            post(channel::start_codex_oauth_for_channel),
        )
        .route(
            "/api/channel/:id/codex/oauth/complete",
            post(channel::complete_codex_oauth_for_channel),
        )
        .route(
            "/api/channel/:id/codex/refresh",
            post(channel::refresh_codex_channel_credential),
        )
        .route(
            "/api/channel/:id/codex/usage",
            get(channel::codex_channel_usage),
        )
        .route("/api/channel/ollama/pull", post(channel::ollama_pull_model))
        .route(
            "/api/channel/ollama/pull/stream",
            post(channel::ollama_pull_model_stream),
        )
        .route(
            "/api/channel/ollama/delete",
            delete(channel::ollama_delete_model),
        )
        .route(
            "/api/channel/ollama/version/:id",
            get(channel::ollama_version),
        )
        .route("/api/channel/search", get(channel::list_channels))
        .route(
            "/api/channel/:id",
            get(channel::get_channel).delete(channel::delete_channel),
        )
        .route("/api/channel/:id/key", post(channel::get_channel_key))
        .route("/api/channel/batch", post(channel::delete_channel_batch))
        .route(
            "/api/channel/multi_key/manage",
            post(channel::manage_multi_keys),
        )
        .route(
            "/api/channel/upstream_updates/detect",
            post(channel::detect_channel_upstream_updates),
        )
        .route(
            "/api/channel/upstream_updates/detect_all",
            post(channel::detect_all_channel_upstream_updates),
        )
        .route(
            "/api/channel/upstream_updates/apply",
            post(channel::apply_channel_upstream_updates),
        )
        .route(
            "/api/channel/upstream_updates/apply_all",
            post(channel::apply_all_channel_upstream_updates),
        )
        .route(
            "/api/token",
            get(token::list_tokens)
                .post(token::create_token)
                .put(token::update_token),
        )
        .route("/api/token/search", get(token::list_tokens))
        .route("/api/token/batch", post(token::delete_token_batch))
        .route(
            "/api/user",
            get(user::list_admin_users)
                .post(user::create_admin_user)
                .put(user::update_admin_user),
        )
        .route("/api/group", get(user::admin_groups))
        .route("/api/mj", get(mj::list_mj))
        .route("/api/mj/", get(mj::list_mj))
        .route("/api/task", get(task::list_tasks))
        .route("/api/task/", get(task::list_tasks))
        .route(
            "/api/prefill_group",
            get(prefill_group::list_prefill_groups)
                .post(prefill_group::create_prefill_group)
                .put(prefill_group::update_prefill_group),
        )
        .route(
            "/api/prefill_group/:id",
            delete(prefill_group::delete_prefill_group),
        )
        .route(
            "/api/redemption",
            get(redemption::list_redemptions)
                .post(redemption::create_redemption)
                .put(redemption::update_redemption),
        )
        .route("/api/redemption/search", get(redemption::list_redemptions))
        .route(
            "/api/redemption/invalid",
            delete(redemption::delete_invalid_redemptions),
        )
        .route(
            "/api/redemption/:id",
            get(redemption::get_redemption).delete(redemption::delete_redemption),
        )
        .route("/api/user/manage", post(user::manage_admin_user))
        .route("/api/user/search", get(user::list_admin_users))
        .route(
            "/api/user/:id/reset_passkey",
            delete(user::admin_reset_passkey),
        )
        .route("/api/user/2fa/stats", get(user::admin_two_fa_stats))
        .route("/api/user/:id/2fa", delete(user::admin_disable_two_fa))
        .route(
            "/api/user/:id",
            get(user::get_admin_user).delete(user::delete_admin_user),
        )
        .route(
            "/api/user/:id/oauth/bindings",
            get(user::admin_oauth_bindings),
        )
        .route(
            "/api/user/:id/oauth/bindings/:provider_id",
            delete(user::admin_unbind_oauth_binding),
        )
        .route(
            "/api/user/:id/bindings/:binding_type",
            delete(user::clear_admin_user_binding),
        )
        .route(
            "/api/token/:id",
            get(token::get_token).delete(token::delete_token),
        )
        .route("/api/token/:id/key", post(token::get_token_key))
        .route(
            "/api/performance/stats",
            get(performance::get_performance_stats),
        )
        .route("/api/status/test", get(status::status_test))
        .route(
            "/api/performance/disk_cache",
            delete(performance::clear_disk_cache),
        )
        .route(
            "/api/performance/reset_stats",
            post(performance::reset_performance_stats),
        )
        .route("/api/performance/gc", post(performance::force_gc))
        .route("/api/data", get(data::all_quota_dates))
        .route(
            "/api/log",
            get(log::list_logs).delete(log::delete_history_logs),
        )
        .route("/api/log/search", get(log::deprecated_search_logs))
        .route("/api/log/self", get(log::list_self_logs))
        .route(
            "/api/log/self/search",
            get(log::deprecated_search_self_logs),
        )
        .route("/api/log/stat", get(log::log_stat))
        .route("/api/log/self/stat", get(log::log_self_stat))
        .route(
            "/api/log/channel_affinity_usage_cache",
            get(log::channel_affinity_usage_cache),
        )
        .route(
            "/api/models",
            post(models::create_model).put(models::update_model),
        )
        .route(
            "/api/models/sync_upstream/preview",
            get(models::preview_sync_upstream),
        )
        .route(
            "/api/models/sync_upstream",
            post(models::sync_upstream_models),
        )
        .route("/api/models/missing", get(models::get_missing_models))
        .route("/api/models/search", get(models::list_models_admin))
        .route(
            "/api/models/:id",
            get(models::get_model).delete(models::delete_model),
        )
        .route(
            "/api/vendors",
            get(vendors::list_vendors)
                .post(vendors::create_vendor)
                .put(vendors::update_vendor),
        )
        .route("/api/vendors/search", get(vendors::list_vendors))
        .route(
            "/api/vendors/:id",
            get(vendors::get_vendor).delete(vendors::delete_vendor),
        )
        .route(
            "/api/subscription/plans",
            post(subscription::create_subscription_plan)
                .put(subscription::update_subscription_plan),
        )
        .route(
            "/api/subscription/plans/:id",
            get(subscription::get_subscription_plan),
        )
        .route(
            "/api/subscription/users/:id",
            get(subscription::admin_user_subscriptions),
        )
        .route(
            "/api/subscription/bind",
            post(subscription::bind_user_subscription),
        )
        .route(
            "/api/subscription/admin/plans",
            get(subscription::list_subscription_plans).post(subscription::create_subscription_plan),
        )
        .route(
            "/api/subscription/admin/plans/:id",
            get(subscription::get_subscription_plan)
                .put(subscription::update_subscription_plan_by_id)
                .patch(subscription::patch_subscription_plan_status_by_id),
        )
        .route(
            "/api/subscription/admin/orders",
            get(subscription::admin_subscription_orders),
        )
        .route(
            "/api/subscription/admin/orders/:trade_no",
            get(subscription::admin_subscription_order_detail),
        )
        .route(
            "/api/subscription/admin/reservations",
            get(subscription::admin_subscription_reservations),
        )
        .route(
            "/api/subscription/admin/reservations/summary",
            get(subscription::admin_subscription_reservations_summary),
        )
        .route(
            "/api/subscription/admin/reservations/:request_id",
            get(subscription::admin_subscription_reservation_detail),
        )
        .route(
            "/api/subscription/admin/user_subscriptions",
            get(subscription::admin_all_user_subscriptions),
        )
        .route(
            "/api/subscription/admin/users/:id/subscriptions",
            get(subscription::admin_user_subscriptions)
                .post(subscription::create_user_subscription),
        )
        .route(
            "/api/subscription/admin/user_subscriptions/:id/invalidate",
            post(subscription::invalidate_user_subscription),
        )
        .route(
            "/api/subscription/admin/user_subscriptions/:id",
            get(subscription::admin_user_subscription_detail)
                .delete(subscription::delete_user_subscription),
        )
        .route(
            "/api/subscription/admin/bind",
            post(subscription::bind_user_subscription),
        )
        .route(
            "/api/deployments/settings",
            get(deployments::get_model_deployment_settings),
        )
        .route(
            "/api/deployments/settings/test-connection",
            post(deployments::test_connection),
        )
        .route(
            "/api/deployments",
            get(deployments::get_all_deployments).post(deployments::create_deployment),
        )
        .route(
            "/api/deployments/",
            get(deployments::get_all_deployments).post(deployments::create_deployment),
        )
        .route(
            "/api/deployments/search",
            get(deployments::search_deployments),
        )
        .route(
            "/api/deployments/test-connection",
            post(deployments::test_connection),
        )
        .route(
            "/api/deployments/hardware-types",
            get(deployments::get_hardware_types),
        )
        .route(
            "/api/deployments/locations",
            get(deployments::get_locations),
        )
        .route(
            "/api/deployments/available-replicas",
            get(deployments::get_available_replicas),
        )
        .route(
            "/api/deployments/price-estimation",
            post(deployments::get_price_estimation),
        )
        .route(
            "/api/deployments/check-name",
            get(deployments::check_cluster_name_availability),
        )
        .route(
            "/api/deployments/:id",
            get(deployments::get_deployment)
                .put(deployments::update_deployment)
                .delete(deployments::delete_deployment),
        )
        .route(
            "/api/deployments/:id/logs",
            get(deployments::get_deployment_logs),
        )
        .route(
            "/api/deployments/:id/containers",
            get(deployments::list_deployment_containers),
        )
        .route(
            "/api/deployments/:id/containers/:container_id",
            get(deployments::get_container_details),
        )
        .route(
            "/api/deployments/:id/start",
            post(deployments::start_deployment),
        )
        .route(
            "/api/deployments/:id/restart",
            post(deployments::restart_deployment),
        )
        .route(
            "/api/deployments/:id/extend",
            post(deployments::extend_deployment),
        )
        .route(
            "/api/deployments/:id/name",
            axum::routing::put(deployments::update_deployment_name),
        )
        .route(
            "/api/deployments/batch_delete",
            post(deployments::batch_delete_deployments),
        )
        .route("/api/topup", get(topup::admin_topup_history))
        .route("/api/topup/:trade_no", get(topup::admin_topup_detail))
        .route("/api/topup/complete", post(topup::admin_complete_topup))
        .route("/api/user/topup", get(topup::admin_topup_history))
        .route(
            "/api/user/topup/complete",
            post(topup::admin_complete_topup),
        )
        .with_state(state.clone());

    let root_routes = Router::new()
        .route(
            "/api/option",
            get(option::get_options).put(option::update_options),
        )
        .route(
            "/api/option/channel_affinity_cache",
            get(option::get_channel_affinity_cache).delete(option::clear_channel_affinity_cache),
        )
        .route(
            "/api/option/rest_model_ratio",
            post(option::reset_model_ratio),
        )
        .route(
            "/api/option/migrate_console_setting",
            post(option::migrate_console_setting),
        )
        .route(
            "/api/ratio_sync/channels",
            get(ratio_sync::get_syncable_channels),
        )
        .route(
            "/api/ratio_sync/fetch",
            post(ratio_sync::fetch_upstream_ratios),
        )
        .route(
            "/api/custom-oauth-provider/discovery",
            post(custom_oauth_provider::fetch_custom_oauth_discovery),
        )
        .route(
            "/api/custom-oauth-provider/",
            get(custom_oauth_provider::list_custom_oauth_providers)
                .post(custom_oauth_provider::create_custom_oauth_provider),
        )
        .route(
            "/api/custom-oauth-provider/:id",
            get(custom_oauth_provider::get_custom_oauth_provider)
                .put(custom_oauth_provider::update_custom_oauth_provider)
                .delete(custom_oauth_provider::delete_custom_oauth_provider),
        )
        .layer(middleware::from_fn(auth::require_root))
        .with_state(state.clone());

    public_routes
        .merge(user_routes)
        .merge(admin_routes.layer(middleware::from_fn(auth::require_admin)))
        .merge(root_routes)
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use crate::AdminState;
    use axum::{
        body::{Body, to_bytes},
        http::StatusCode,
    };
    use serde_json::Value;
    use tower::util::ServiceExt;

    fn assert_json_fixture(actual: &Value, fixture: &str) {
        let expected: Value = serde_json::from_str(fixture).unwrap();
        assert_eq!(actual, &expected);
    }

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
    async fn key_admin_contract_responses_match_fixtures() {
        let app = crate::router();

        let status_request = axum::http::Request::builder()
            .uri("/api/status")
            .body(Body::empty())
            .unwrap();
        let status_response = app.clone().oneshot(status_request).await.unwrap();
        assert_eq!(status_response.status(), StatusCode::OK);
        let status_body = to_bytes(status_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let status_payload: Value = serde_json::from_slice(&status_body).unwrap();
        assert_json_fixture(&status_payload, include_str!("fixtures/status.json"));

        let self_request = axum::http::Request::builder()
            .uri("/api/user/self")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let self_response = app.clone().oneshot(self_request).await.unwrap();
        assert_eq!(self_response.status(), StatusCode::OK);
        let self_body = to_bytes(self_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let self_payload: Value = serde_json::from_slice(&self_body).unwrap();
        assert_json_fixture(&self_payload, include_str!("fixtures/user_self_root.json"));

        let admin_user_list_request = axum::http::Request::builder()
            .uri("/api/user")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let admin_user_list_response = app.clone().oneshot(admin_user_list_request).await.unwrap();
        assert_eq!(admin_user_list_response.status(), StatusCode::OK);
        let admin_user_list_body = to_bytes(admin_user_list_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let admin_user_list_payload: Value = serde_json::from_slice(&admin_user_list_body).unwrap();
        assert_json_fixture(
            &admin_user_list_payload,
            include_str!("fixtures/user_admin_list_default.json"),
        );

        let admin_user_detail_request = axum::http::Request::builder()
            .uri("/api/user/1")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let admin_user_detail_response = app
            .clone()
            .oneshot(admin_user_detail_request)
            .await
            .unwrap();
        assert_eq!(admin_user_detail_response.status(), StatusCode::OK);
        let admin_user_detail_body = to_bytes(admin_user_detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let admin_user_detail_payload: Value =
            serde_json::from_slice(&admin_user_detail_body).unwrap();
        assert_json_fixture(
            &admin_user_detail_payload,
            include_str!("fixtures/user_admin_detail_admin.json"),
        );

        let prefill_group_request = axum::http::Request::builder()
            .uri("/api/prefill_group?type=models")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let prefill_group_response = app.clone().oneshot(prefill_group_request).await.unwrap();
        assert_eq!(prefill_group_response.status(), StatusCode::OK);
        let prefill_group_body = to_bytes(prefill_group_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let prefill_group_payload: Value = serde_json::from_slice(&prefill_group_body).unwrap();
        assert_json_fixture(
            &prefill_group_payload,
            include_str!("fixtures/prefill_group_models.json"),
        );

        let group_request = axum::http::Request::builder()
            .uri("/api/group")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let group_response = app.clone().oneshot(group_request).await.unwrap();
        assert_eq!(group_response.status(), StatusCode::OK);
        let group_body = to_bytes(group_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let group_payload: Value = serde_json::from_slice(&group_body).unwrap();
        assert_json_fixture(
            &group_payload,
            include_str!("fixtures/group_list_default.json"),
        );

        let user_groups_request = axum::http::Request::builder()
            .uri("/api/user/groups")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let user_groups_response = app.clone().oneshot(user_groups_request).await.unwrap();
        assert_eq!(user_groups_response.status(), StatusCode::OK);
        let user_groups_body = to_bytes(user_groups_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let user_groups_payload: Value = serde_json::from_slice(&user_groups_body).unwrap();
        assert_json_fixture(
            &user_groups_payload,
            include_str!("fixtures/user_groups_root.json"),
        );

        let channel_models_request = axum::http::Request::builder()
            .uri("/api/channel/models")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let channel_models_response = app.clone().oneshot(channel_models_request).await.unwrap();
        assert_eq!(channel_models_response.status(), StatusCode::OK);
        let channel_models_body = to_bytes(channel_models_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let channel_models_payload: Value = serde_json::from_slice(&channel_models_body).unwrap();
        assert_json_fixture(
            &channel_models_payload,
            include_str!("fixtures/channel_models_default.json"),
        );

        let dashboard_subscription_request = axum::http::Request::builder()
            .uri("/dashboard/billing/subscription")
            .header("authorization", "Bearer sk-default")
            .body(Body::empty())
            .unwrap();
        let dashboard_subscription_response = app
            .clone()
            .oneshot(dashboard_subscription_request)
            .await
            .unwrap();
        assert_eq!(dashboard_subscription_response.status(), StatusCode::OK);
        let dashboard_subscription_body =
            to_bytes(dashboard_subscription_response.into_body(), usize::MAX)
                .await
                .unwrap();
        let dashboard_subscription_payload: Value =
            serde_json::from_slice(&dashboard_subscription_body).unwrap();
        assert_eq!(
            dashboard_subscription_payload["object"],
            "billing_subscription"
        );
        assert!(dashboard_subscription_payload["soft_limit_usd"].is_number());

        let dashboard_usage_request = axum::http::Request::builder()
            .uri("/v1/dashboard/billing/usage")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let dashboard_usage_response = app.clone().oneshot(dashboard_usage_request).await.unwrap();
        assert_eq!(dashboard_usage_response.status(), StatusCode::OK);
        let dashboard_usage_body = to_bytes(dashboard_usage_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let dashboard_usage_payload: Value = serde_json::from_slice(&dashboard_usage_body).unwrap();
        assert_eq!(dashboard_usage_payload["object"], "list");
        assert!(dashboard_usage_payload["total_usage"].is_number());

        let model_list_request = axum::http::Request::builder()
            .uri("/api/models")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let model_list_response = app.clone().oneshot(model_list_request).await.unwrap();
        assert_eq!(model_list_response.status(), StatusCode::OK);
        let model_list_body = to_bytes(model_list_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let model_list_payload: Value = serde_json::from_slice(&model_list_body).unwrap();
        assert_json_fixture(
            &model_list_payload,
            include_str!("fixtures/model_list_default.json"),
        );

        let dashboard_model_request = axum::http::Request::builder()
            .uri("/api/models")
            .header("x-user-id", "2000")
            .header("x-user-name", "alice")
            .header("x-user-role", "user")
            .body(Body::empty())
            .unwrap();
        let dashboard_model_response = app.clone().oneshot(dashboard_model_request).await.unwrap();
        assert_eq!(dashboard_model_response.status(), StatusCode::OK);
        let dashboard_model_body = to_bytes(dashboard_model_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let dashboard_model_payload: Value = serde_json::from_slice(&dashboard_model_body).unwrap();
        assert_eq!(dashboard_model_payload["success"], true);
        assert!(dashboard_model_payload["data"]["0"].is_array());

        let model_search_request = axum::http::Request::builder()
            .uri("/api/models/search?keyword=gpt&page=0&page_size=1")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let model_search_response = app.clone().oneshot(model_search_request).await.unwrap();
        assert_eq!(model_search_response.status(), StatusCode::OK);
        let model_search_body = to_bytes(model_search_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let model_search_payload: Value = serde_json::from_slice(&model_search_body).unwrap();
        assert_json_fixture(
            &model_search_payload,
            include_str!("fixtures/model_search_gpt.json"),
        );

        let vendor_list_request = axum::http::Request::builder()
            .uri("/api/vendors")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let vendor_list_response = app.clone().oneshot(vendor_list_request).await.unwrap();
        assert_eq!(vendor_list_response.status(), StatusCode::OK);
        let vendor_list_body = to_bytes(vendor_list_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let vendor_list_payload: Value = serde_json::from_slice(&vendor_list_body).unwrap();
        assert_json_fixture(
            &vendor_list_payload,
            include_str!("fixtures/vendor_list_default.json"),
        );

        let vendor_search_request = axum::http::Request::builder()
            .uri("/api/vendors/search?keyword=open&page=0&page_size=1")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let vendor_search_response = app.clone().oneshot(vendor_search_request).await.unwrap();
        assert_eq!(vendor_search_response.status(), StatusCode::OK);
        let vendor_search_body = to_bytes(vendor_search_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let vendor_search_payload: Value = serde_json::from_slice(&vendor_search_body).unwrap();
        assert_json_fixture(
            &vendor_search_payload,
            include_str!("fixtures/vendor_search_openai.json"),
        );

        let passkey_request = axum::http::Request::builder()
            .uri("/api/user/passkey")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let passkey_response = app.clone().oneshot(passkey_request).await.unwrap();
        assert_eq!(passkey_response.status(), StatusCode::OK);
        let passkey_body = to_bytes(passkey_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let passkey_payload: Value = serde_json::from_slice(&passkey_body).unwrap();
        assert_json_fixture(
            &passkey_payload,
            include_str!("fixtures/user_passkey_root.json"),
        );

        let two_fa_request = axum::http::Request::builder()
            .uri("/api/user/2fa/status")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let two_fa_response = app.clone().oneshot(two_fa_request).await.unwrap();
        assert_eq!(two_fa_response.status(), StatusCode::OK);
        let two_fa_body = to_bytes(two_fa_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let two_fa_payload: Value = serde_json::from_slice(&two_fa_body).unwrap();
        assert_json_fixture(
            &two_fa_payload,
            include_str!("fixtures/user_two_fa_root.json"),
        );

        let redemption_request = axum::http::Request::builder()
            .uri("/api/redemption")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let redemption_response = app.clone().oneshot(redemption_request).await.unwrap();
        assert_eq!(redemption_response.status(), StatusCode::OK);
        let redemption_body = to_bytes(redemption_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let redemption_payload: Value = serde_json::from_slice(&redemption_body).unwrap();
        assert_json_fixture(
            &redemption_payload,
            include_str!("fixtures/redemption_list_default.json"),
        );

        let redemption_search_request = axum::http::Request::builder()
            .uri("/api/redemption/search?keyword=starter&page=0&page_size=1")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let redemption_search_response = app
            .clone()
            .oneshot(redemption_search_request)
            .await
            .unwrap();
        assert_eq!(redemption_search_response.status(), StatusCode::OK);
        let redemption_search_body = to_bytes(redemption_search_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let redemption_search_payload: Value =
            serde_json::from_slice(&redemption_search_body).unwrap();
        assert_json_fixture(
            &redemption_search_payload,
            include_str!("fixtures/redemption_search_starter.json"),
        );

        let redemption_detail_request = axum::http::Request::builder()
            .uri("/api/redemption/1")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let redemption_detail_response = app
            .clone()
            .oneshot(redemption_detail_request)
            .await
            .unwrap();
        assert_eq!(redemption_detail_response.status(), StatusCode::OK);
        let redemption_detail_body = to_bytes(redemption_detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let redemption_detail_payload: Value =
            serde_json::from_slice(&redemption_detail_body).unwrap();
        assert_json_fixture(
            &redemption_detail_payload,
            include_str!("fixtures/redemption_detail_1.json"),
        );

        let prefill_group_empty_request = axum::http::Request::builder()
            .uri("/api/prefill_group?type=tags")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let prefill_group_empty_response = app
            .clone()
            .oneshot(prefill_group_empty_request)
            .await
            .unwrap();
        assert_eq!(prefill_group_empty_response.status(), StatusCode::OK);
        let prefill_group_empty_body =
            to_bytes(prefill_group_empty_response.into_body(), usize::MAX)
                .await
                .unwrap();
        let prefill_group_empty_payload: Value =
            serde_json::from_slice(&prefill_group_empty_body).unwrap();
        assert_json_fixture(
            &prefill_group_empty_payload,
            include_str!("fixtures/prefill_group_tags_empty.json"),
        );

        let topup_info_request = axum::http::Request::builder()
            .uri("/api/user/topup/info")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let topup_info_response = app.clone().oneshot(topup_info_request).await.unwrap();
        assert_eq!(topup_info_response.status(), StatusCode::OK);
        let topup_info_body = to_bytes(topup_info_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let topup_info_payload: Value = serde_json::from_slice(&topup_info_body).unwrap();
        assert_json_fixture(
            &topup_info_payload,
            include_str!("fixtures/topup_info_root.json"),
        );

        let log_request = axum::http::Request::builder()
            .uri("/api/log")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let log_response = app.clone().oneshot(log_request).await.unwrap();
        assert_eq!(log_response.status(), StatusCode::OK);
        let log_body = to_bytes(log_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let log_payload: Value = serde_json::from_slice(&log_body).unwrap();
        assert_json_fixture(&log_payload, include_str!("fixtures/log_list_default.json"));

        let token_list_request = axum::http::Request::builder()
            .uri("/api/token")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let token_list_response = app.clone().oneshot(token_list_request).await.unwrap();
        assert_eq!(token_list_response.status(), StatusCode::OK);
        let token_list_body = to_bytes(token_list_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let token_list_payload: Value = serde_json::from_slice(&token_list_body).unwrap();
        assert_json_fixture(
            &token_list_payload,
            include_str!("fixtures/token_list_default.json"),
        );

        let token_detail_request = axum::http::Request::builder()
            .uri("/api/token/1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let token_detail_response = app.clone().oneshot(token_detail_request).await.unwrap();
        assert_eq!(token_detail_response.status(), StatusCode::OK);
        let token_detail_body = to_bytes(token_detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let token_detail_payload: Value = serde_json::from_slice(&token_detail_body).unwrap();
        assert_json_fixture(
            &token_detail_payload,
            include_str!("fixtures/token_detail_default_token.json"),
        );

        let channel_list_request = axum::http::Request::builder()
            .uri("/api/channel")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let channel_list_response = app.clone().oneshot(channel_list_request).await.unwrap();
        assert_eq!(channel_list_response.status(), StatusCode::OK);
        let channel_list_body = to_bytes(channel_list_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let channel_list_payload: Value = serde_json::from_slice(&channel_list_body).unwrap();
        assert_json_fixture(
            &channel_list_payload,
            include_str!("fixtures/channel_list_default.json"),
        );
        assert_eq!(channel_list_payload["data"]["type_counts"]["0"], 1);
        assert_eq!(channel_list_payload["data"]["items"][0]["used_quota"], 512);
        assert_eq!(
            channel_list_payload["data"]["items"][0]["settings"],
            "{\"allow_service_tier\":true}"
        );

        let channel_detail_request = axum::http::Request::builder()
            .uri("/api/channel/1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let channel_detail_response = app.clone().oneshot(channel_detail_request).await.unwrap();
        assert_eq!(channel_detail_response.status(), StatusCode::OK);
        let channel_detail_body = to_bytes(channel_detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let channel_detail_payload: Value = serde_json::from_slice(&channel_detail_body).unwrap();
        assert_json_fixture(
            &channel_detail_payload,
            include_str!("fixtures/channel_detail_openai_primary.json"),
        );
        assert_eq!(channel_detail_payload["data"]["response_time"], 1200);
        assert_eq!(channel_detail_payload["data"]["auto_ban"], 1);

        let subscription_self_request = axum::http::Request::builder()
            .uri("/api/subscription/self")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let subscription_self_response = app.oneshot(subscription_self_request).await.unwrap();
        assert_eq!(subscription_self_response.status(), StatusCode::OK);
        let subscription_self_body = to_bytes(subscription_self_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let subscription_self_payload: Value =
            serde_json::from_slice(&subscription_self_body).unwrap();
        assert_json_fixture(
            &subscription_self_payload,
            include_str!("fixtures/subscription_self_root.json"),
        );
    }

    #[tokio::test]
    async fn key_admin_operator_contract_responses_match_fixtures() {
        let app = crate::router();

        let topup_history_request = axum::http::Request::builder()
            .uri("/api/topup?page=0&page_size=20")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let topup_history_response = app.clone().oneshot(topup_history_request).await.unwrap();
        assert_eq!(topup_history_response.status(), StatusCode::OK);
        let topup_history_body = to_bytes(topup_history_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let topup_history_payload: Value = serde_json::from_slice(&topup_history_body).unwrap();
        assert_json_fixture(
            &topup_history_payload,
            include_str!("fixtures/topup_admin_history_page.json"),
        );

        let topup_detail_request = axum::http::Request::builder()
            .uri("/api/topup/topup-1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let topup_detail_response = app.clone().oneshot(topup_detail_request).await.unwrap();
        assert_eq!(topup_detail_response.status(), StatusCode::OK);
        let topup_detail_body = to_bytes(topup_detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let topup_detail_payload: Value = serde_json::from_slice(&topup_detail_body).unwrap();
        assert_json_fixture(
            &topup_detail_payload,
            include_str!("fixtures/topup_admin_detail_topup_1.json"),
        );

        let orders_request = axum::http::Request::builder()
            .uri("/api/subscription/admin/orders?keyword=basic&page=0&page_size=1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let orders_response = app.clone().oneshot(orders_request).await.unwrap();
        assert_eq!(orders_response.status(), StatusCode::OK);
        let orders_body = to_bytes(orders_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let orders_payload: Value = serde_json::from_slice(&orders_body).unwrap();
        assert_json_fixture(
            &orders_payload,
            include_str!("fixtures/subscription_admin_orders_basic_page.json"),
        );

        let order_detail_request = axum::http::Request::builder()
            .uri("/api/subscription/admin/orders/sub-1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let order_detail_response = app.clone().oneshot(order_detail_request).await.unwrap();
        assert_eq!(order_detail_response.status(), StatusCode::OK);
        let order_detail_body = to_bytes(order_detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let order_detail_payload: Value = serde_json::from_slice(&order_detail_body).unwrap();
        assert_json_fixture(
            &order_detail_payload,
            include_str!("fixtures/subscription_admin_order_detail_sub_1.json"),
        );

        let state = AdminState::with_db(infra_db::DbPools::default());
        state
            .reserve_subscription_for_request(1000, "req-admin-1", 5)
            .await
            .unwrap();
        state
            .reserve_subscription_for_request(1000, "req-admin-2", 4)
            .await
            .unwrap();
        state
            .settle_subscription_request_delta(1000, "req-admin-2", 2)
            .await
            .unwrap();
        crate::db_support::mutate_rows::<crate::repository::AdminSubscriptionReservationRecord, _, _>(
            state.db_pools.as_ref().unwrap(),
            crate::db_queries::ADMIN_SUBSCRIPTION_RESERVATIONS_LIST_QUERY,
            |rows| {
                if let Some(row) = rows.iter_mut().find(|row| row.request_id == "req-admin-1") {
                    row.created_time = 1_710_000_000;
                    row.finalized_time = None;
                }
                if let Some(row) = rows.iter_mut().find(|row| row.request_id == "req-admin-2") {
                    row.created_time = 1_710_003_600;
                    row.finalized_time = Some(1_710_007_200);
                }
                Ok(())
            },
        )
        .unwrap();
        let app = crate::router_with_state(state.clone());
        let reservations_list_request = axum::http::Request::builder()
            .uri("/api/subscription/admin/reservations?keyword=req-admin&page=0&page_size=10")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let reservations_list_response = app
            .clone()
            .oneshot(reservations_list_request)
            .await
            .unwrap();
        assert_eq!(reservations_list_response.status(), StatusCode::OK);
        let reservations_list_body = to_bytes(reservations_list_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let reservations_list_payload: Value =
            serde_json::from_slice(&reservations_list_body).unwrap();
        assert_json_fixture(
            &reservations_list_payload,
            include_str!("fixtures/subscription_admin_reservations_list.json"),
        );

        let reservations_detail_request = axum::http::Request::builder()
            .uri("/api/subscription/admin/reservations/req-admin-1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let reservations_detail_response = app
            .clone()
            .oneshot(reservations_detail_request)
            .await
            .unwrap();
        assert_eq!(reservations_detail_response.status(), StatusCode::OK);
        let reservations_detail_body =
            to_bytes(reservations_detail_response.into_body(), usize::MAX)
                .await
                .unwrap();
        let reservations_detail_payload: Value =
            serde_json::from_slice(&reservations_detail_body).unwrap();
        assert_json_fixture(
            &reservations_detail_payload,
            include_str!("fixtures/subscription_admin_reservation_detail_req_admin_1.json"),
        );

        let reservations_summary_request = axum::http::Request::builder()
            .uri("/api/subscription/admin/reservations/summary")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let reservations_summary_response =
            app.oneshot(reservations_summary_request).await.unwrap();
        assert_eq!(reservations_summary_response.status(), StatusCode::OK);
        let reservations_summary_body =
            to_bytes(reservations_summary_response.into_body(), usize::MAX)
                .await
                .unwrap();
        let reservations_summary_payload: Value =
            serde_json::from_slice(&reservations_summary_body).unwrap();
        assert_json_fixture(
            &reservations_summary_payload,
            include_str!("fixtures/subscription_admin_reservations_summary.json"),
        );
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
        assert_eq!(payload["data"]["display_name"], "Root");
        assert_eq!(payload["data"]["group"], "default");
        assert_eq!(payload["data"]["role"], 100);
        assert_eq!(payload["data"]["status"], 1);
        assert_eq!(payload["data"]["email"], "root@example.com");
        assert_eq!(payload["data"]["setting"]["theme"], "dark");
        assert_eq!(payload["data"]["setting"]["language"], "zh-CN");
        assert_eq!(payload["data"]["setting"]["notifications"], false);
    }

    #[tokio::test]
    async fn user_self_put_updates_language_sidebar_modules_and_profile() {
        let app = crate::router();
        let update_request = axum::http::Request::builder()
            .method("PUT")
            .uri("/api/user/self")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "display_name": "Root Console",
                    "language": "en",
                    "sidebar_modules": ["dashboard", "token"]
                })
                .to_string(),
            ))
            .unwrap();
        let update_response = app.clone().oneshot(update_request).await.unwrap();
        assert_eq!(update_response.status(), StatusCode::OK);
        let update_body = to_bytes(update_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let update_payload: Value = serde_json::from_slice(&update_body).unwrap();
        assert_eq!(update_payload["data"]["display_name"], "Root Console");
        assert_eq!(update_payload["data"]["setting"]["language"], "en");
        assert_eq!(
            update_payload["data"]["sidebar_modules"],
            serde_json::json!(["dashboard", "token"])
        );

        let self_request = axum::http::Request::builder()
            .uri("/api/user/self")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let self_response = app.oneshot(self_request).await.unwrap();
        assert_eq!(self_response.status(), StatusCode::OK);
        let self_body = to_bytes(self_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let self_payload: Value = serde_json::from_slice(&self_body).unwrap();
        assert_eq!(self_payload["data"]["display_name"], "Root Console");
        assert_eq!(self_payload["data"]["setting"]["language"], "en");
        assert_eq!(
            self_payload["data"]["sidebar_modules"],
            serde_json::json!(["dashboard", "token"])
        );
    }

    #[tokio::test]
    async fn user_setting_put_alias_updates_setting_fields() {
        let app = crate::router();
        let update_request = axum::http::Request::builder()
            .method("PUT")
            .uri("/api/user/setting")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "language": "ja",
                    "sidebar_modules": ["dashboard", "pricing", "token"]
                })
                .to_string(),
            ))
            .unwrap();
        let update_response = app.clone().oneshot(update_request).await.unwrap();
        assert_eq!(update_response.status(), StatusCode::OK);
        let update_body = to_bytes(update_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let update_payload: Value = serde_json::from_slice(&update_body).unwrap();
        assert_eq!(update_payload["data"]["setting"]["language"], "ja");
        assert_eq!(
            update_payload["data"]["sidebar_modules"],
            serde_json::json!(["dashboard", "pricing", "token"])
        );

        let self_request = axum::http::Request::builder()
            .uri("/api/user/self")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let self_response = app.oneshot(self_request).await.unwrap();
        assert_eq!(self_response.status(), StatusCode::OK);
        let self_body = to_bytes(self_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let self_payload: Value = serde_json::from_slice(&self_body).unwrap();
        assert_eq!(self_payload["data"]["setting"]["language"], "ja");
        assert_eq!(
            self_payload["data"]["sidebar_modules"],
            serde_json::json!(["dashboard", "pricing", "token"])
        );
    }

    #[tokio::test]
    async fn user_aff_endpoint_returns_existing_or_generates_new_code() {
        let app = crate::router();
        let request = axum::http::Request::builder()
            .uri("/api/user/aff")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"], "AFFROOT");

        let state = AdminState::with_db(infra_db::DbPools::default());
        crate::db_support::replace_rows(
            state.db_pools.as_ref().unwrap(),
            crate::db_queries::ADMIN_USERS_LIST_QUERY,
            vec![serde_json::json!({
                "id": 77,
                "username": "blank-aff",
                "display_name": "Blank Aff",
                "role": "user",
                "status": 1,
                "email": "blank@example.com",
                "default_group": "default",
                "groups": ["default"],
                "quota": 100,
                "used_quota": 0,
                "request_count": 0,
                "aff_code": "",
                "aff_count": 0,
                "aff_quota": 0,
                "aff_history_quota": 0,
                "inviter_id": 0,
                "remark": "",
                "stripe_customer": "",
                "linux_do_id": "",
                "billing_preference": "subscription_first",
                "setting": "{\"theme\":\"light\",\"language\":\"en\",\"notifications\":true}"
            })],
        )
        .unwrap();
        let app = crate::router_with_state(state.clone());
        let request = axum::http::Request::builder()
            .uri("/api/user/aff")
            .header("x-user-id", "77")
            .header("x-user-name", "blank-aff")
            .header("x-user-role", "user")
            .body(Body::empty())
            .unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        let generated = payload["data"].as_str().unwrap();
        assert!(!generated.is_empty());
        assert_ne!(generated, "AFFROOT");

        let confirm = axum::http::Request::builder()
            .uri("/api/user/aff")
            .header("x-user-id", "77")
            .header("x-user-name", "blank-aff")
            .header("x-user-role", "user")
            .body(Body::empty())
            .unwrap();
        let confirm_response = app.oneshot(confirm).await.unwrap();
        assert_eq!(confirm_response.status(), StatusCode::OK);
        let confirm_body = to_bytes(confirm_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let confirm_payload: Value = serde_json::from_slice(&confirm_body).unwrap();
        assert_eq!(confirm_payload["data"], generated);
    }

    #[tokio::test]
    async fn user_passkey_status_endpoint_returns_disabled_shape() {
        let app = crate::router();
        let request = axum::http::Request::builder()
            .uri("/api/user/passkey")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"]["enabled"], true);
        assert_eq!(payload["data"]["last_used_at"], 1710000200);
    }

    #[tokio::test]
    async fn user_two_fa_status_endpoint_returns_disabled_shape() {
        let app = crate::router();
        let request = axum::http::Request::builder()
            .uri("/api/user/2fa/status")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"]["enabled"], true);
        assert_eq!(payload["data"]["locked"], false);
        assert_eq!(payload["data"]["backup_codes_remaining"], 6);
    }

    #[tokio::test]
    async fn admin_two_fa_stats_endpoint_returns_basic_counts() {
        let app = crate::router();
        let request = axum::http::Request::builder()
            .uri("/api/user/2fa/stats")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"]["total_users"], 2);
        assert_eq!(payload["data"]["enabled_users"], 1);
        assert_eq!(payload["data"]["enabled_rate"], "50.0%");
    }

    #[tokio::test]
    async fn admin_reset_passkey_clears_passkey_state() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        let app = crate::router_with_state(state);

        let reset_request = axum::http::Request::builder()
            .method("DELETE")
            .uri("/api/user/1000/reset_passkey")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let reset_response = app.clone().oneshot(reset_request).await.unwrap();
        assert_eq!(reset_response.status(), StatusCode::OK);

        let status_request = axum::http::Request::builder()
            .uri("/api/user/passkey")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let status_response = app.oneshot(status_request).await.unwrap();
        assert_eq!(status_response.status(), StatusCode::OK);
        let status_body = to_bytes(status_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let status_payload: Value = serde_json::from_slice(&status_body).unwrap();
        assert_eq!(status_payload["data"]["enabled"], false);
        assert!(status_payload["data"]["last_used_at"].is_null());
    }

    #[tokio::test]
    async fn user_delete_passkey_clears_own_passkey_state() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        let app = crate::router_with_state(state);

        let delete_request = axum::http::Request::builder()
            .method("DELETE")
            .uri("/api/user/passkey")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let delete_response = app.clone().oneshot(delete_request).await.unwrap();
        assert_eq!(delete_response.status(), StatusCode::OK);

        let status_request = axum::http::Request::builder()
            .uri("/api/user/passkey")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let status_response = app.oneshot(status_request).await.unwrap();
        assert_eq!(status_response.status(), StatusCode::OK);
        let status_body = to_bytes(status_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let status_payload: Value = serde_json::from_slice(&status_body).unwrap();
        assert_eq!(status_payload["data"]["enabled"], false);
        assert!(status_payload["data"]["last_used_at"].is_null());
    }

    #[tokio::test]
    async fn admin_disable_two_fa_route_enforces_permissions() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        let app = crate::router_with_state(state);

        let root_request = axum::http::Request::builder()
            .method("DELETE")
            .uri("/api/user/1000/2fa")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let root_response = app.clone().oneshot(root_request).await.unwrap();
        assert_eq!(root_response.status(), StatusCode::OK);

        let status_request = axum::http::Request::builder()
            .uri("/api/user/2fa/status")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let status_response = app.clone().oneshot(status_request).await.unwrap();
        let status_body = to_bytes(status_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let status_payload: Value = serde_json::from_slice(&status_body).unwrap();
        assert_eq!(status_payload["data"]["enabled"], false);
        assert_eq!(status_payload["data"]["backup_codes_remaining"], 0);

        let admin_forbidden = axum::http::Request::builder()
            .method("DELETE")
            .uri("/api/user/1000/2fa")
            .header("x-user-id", "1")
            .header("x-user-name", "admin")
            .header("x-user-role", "admin")
            .body(Body::empty())
            .unwrap();
        let admin_forbidden_response = app.oneshot(admin_forbidden).await.unwrap();
        assert_eq!(admin_forbidden_response.status(), StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn user_two_fa_setup_enable_disable_flow_updates_state() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        let app = crate::router_with_state(state);

        let setup_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/2fa/setup")
            .header("x-user-id", "1")
            .header("x-user-name", "admin")
            .header("x-user-role", "admin")
            .body(Body::empty())
            .unwrap();
        let setup_response = app.clone().oneshot(setup_request).await.unwrap();
        assert_eq!(setup_response.status(), StatusCode::OK);
        let setup_body = to_bytes(setup_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let setup_payload: Value = serde_json::from_slice(&setup_body).unwrap();
        assert_eq!(
            setup_payload["data"]["backup_codes"]
                .as_array()
                .unwrap()
                .len(),
            8
        );

        let enable_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/2fa/enable")
            .header("x-user-id", "1")
            .header("x-user-name", "admin")
            .header("x-user-role", "admin")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({ "code": "123456" }).to_string(),
            ))
            .unwrap();
        let enable_response = app.clone().oneshot(enable_request).await.unwrap();
        assert_eq!(enable_response.status(), StatusCode::OK);

        let status_request = axum::http::Request::builder()
            .uri("/api/user/2fa/status")
            .header("x-user-id", "1")
            .header("x-user-name", "admin")
            .header("x-user-role", "admin")
            .body(Body::empty())
            .unwrap();
        let status_response = app.clone().oneshot(status_request).await.unwrap();
        let status_body = to_bytes(status_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let status_payload: Value = serde_json::from_slice(&status_body).unwrap();
        assert_eq!(status_payload["data"]["enabled"], true);
        assert_eq!(status_payload["data"]["backup_codes_remaining"], 8);

        let disable_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/2fa/disable")
            .header("x-user-id", "1")
            .header("x-user-name", "admin")
            .header("x-user-role", "admin")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({ "code": "123456" }).to_string(),
            ))
            .unwrap();
        let disable_response = app.clone().oneshot(disable_request).await.unwrap();
        assert_eq!(disable_response.status(), StatusCode::OK);

        let status_request = axum::http::Request::builder()
            .uri("/api/user/2fa/status")
            .header("x-user-id", "1")
            .header("x-user-name", "admin")
            .header("x-user-role", "admin")
            .body(Body::empty())
            .unwrap();
        let status_response = app.oneshot(status_request).await.unwrap();
        let status_body = to_bytes(status_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let status_payload: Value = serde_json::from_slice(&status_body).unwrap();
        assert_eq!(status_payload["data"]["enabled"], false);
        assert_eq!(status_payload["data"]["backup_codes_remaining"], 0);
    }

    #[tokio::test]
    async fn user_two_fa_backup_codes_endpoint_regenerates_codes() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        let app = crate::router_with_state(state);

        let enable_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/2fa/enable")
            .header("x-user-id", "1")
            .header("x-user-name", "admin")
            .header("x-user-role", "admin")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({ "code": "123456" }).to_string(),
            ))
            .unwrap();
        let enable_response = app.clone().oneshot(enable_request).await.unwrap();
        assert_eq!(enable_response.status(), StatusCode::OK);

        let codes_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/2fa/backup_codes")
            .header("x-user-id", "1")
            .header("x-user-name", "admin")
            .header("x-user-role", "admin")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({ "code": "123456" }).to_string(),
            ))
            .unwrap();
        let codes_response = app.clone().oneshot(codes_request).await.unwrap();
        assert_eq!(codes_response.status(), StatusCode::OK);
        let codes_body = to_bytes(codes_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let codes_payload: Value = serde_json::from_slice(&codes_body).unwrap();
        assert_eq!(codes_payload["data"].as_array().unwrap().len(), 8);

        let status_request = axum::http::Request::builder()
            .uri("/api/user/2fa/status")
            .header("x-user-id", "1")
            .header("x-user-name", "admin")
            .header("x-user-role", "admin")
            .body(Body::empty())
            .unwrap();
        let status_response = app.oneshot(status_request).await.unwrap();
        let status_body = to_bytes(status_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let status_payload: Value = serde_json::from_slice(&status_body).unwrap();
        assert_eq!(status_payload["data"]["backup_codes_remaining"], 8);
    }

    #[tokio::test]
    async fn user_oauth_binding_endpoints_list_and_unbind_aliases_work() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        let app = crate::router_with_state(state);

        let self_bindings = axum::http::Request::builder()
            .uri("/api/user/oauth/bindings")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let self_bindings_response = app.clone().oneshot(self_bindings).await.unwrap();
        assert_eq!(self_bindings_response.status(), StatusCode::OK);
        let self_bindings_body = to_bytes(self_bindings_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let self_bindings_payload: Value = serde_json::from_slice(&self_bindings_body).unwrap();
        assert_eq!(self_bindings_payload["data"][0]["provider_id"], "github");

        let admin_bindings = axum::http::Request::builder()
            .uri("/api/user/1/oauth/bindings")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let admin_bindings_response = app.clone().oneshot(admin_bindings).await.unwrap();
        assert_eq!(admin_bindings_response.status(), StatusCode::OK);
        let admin_bindings_body = to_bytes(admin_bindings_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let admin_bindings_payload: Value = serde_json::from_slice(&admin_bindings_body).unwrap();
        assert_eq!(admin_bindings_payload["data"][0]["provider_id"], "github");

        let self_unbind = axum::http::Request::builder()
            .method("DELETE")
            .uri("/api/user/oauth/bindings/github")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let self_unbind_response = app.clone().oneshot(self_unbind).await.unwrap();
        assert_eq!(self_unbind_response.status(), StatusCode::OK);

        let self_after = axum::http::Request::builder()
            .uri("/api/user/oauth/bindings")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let self_after_response = app.clone().oneshot(self_after).await.unwrap();
        let self_after_body = to_bytes(self_after_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let self_after_payload: Value = serde_json::from_slice(&self_after_body).unwrap();
        assert!(
            self_after_payload["data"]
                .as_array()
                .unwrap()
                .iter()
                .all(|item| item["provider_id"] != "github")
        );

        let admin_unbind = axum::http::Request::builder()
            .method("DELETE")
            .uri("/api/user/1/oauth/bindings/discord")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let admin_unbind_response = app.clone().oneshot(admin_unbind).await.unwrap();
        assert_eq!(admin_unbind_response.status(), StatusCode::OK);

        let admin_after = axum::http::Request::builder()
            .uri("/api/user/1/oauth/bindings")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let admin_after_response = app.oneshot(admin_after).await.unwrap();
        let admin_after_body = to_bytes(admin_after_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let admin_after_payload: Value = serde_json::from_slice(&admin_after_body).unwrap();
        assert!(
            admin_after_payload["data"]
                .as_array()
                .unwrap()
                .iter()
                .all(|item| item["provider_id"] != "discord")
        );
    }

    #[tokio::test]
    async fn user_aff_transfer_moves_aff_quota_into_quota() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        let app = crate::router_with_state(state);

        let transfer_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/aff_transfer")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "quota": 20
                })
                .to_string(),
            ))
            .unwrap();
        let transfer_response = app.clone().oneshot(transfer_request).await.unwrap();
        assert_eq!(transfer_response.status(), StatusCode::OK);

        let self_request = axum::http::Request::builder()
            .uri("/api/user/self")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let self_response = app.clone().oneshot(self_request).await.unwrap();
        let self_body = to_bytes(self_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let self_payload: Value = serde_json::from_slice(&self_body).unwrap();
        assert_eq!(self_payload["data"]["quota"], 5020);
        assert_eq!(self_payload["data"]["aff_quota"], 100);

        let invalid_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/aff_transfer")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "quota": 1000
                })
                .to_string(),
            ))
            .unwrap();
        let invalid_response = app.oneshot(invalid_request).await.unwrap();
        assert_eq!(invalid_response.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn user_models_endpoint_returns_enabled_model_names() {
        let app = crate::router();
        let request = axum::http::Request::builder()
            .uri("/api/user/models")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_json_fixture(&payload, include_str!("fixtures/user_models_root.json"));
    }

    #[tokio::test]
    async fn user_delete_endpoints_enforce_permissions_and_remove_rows() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        let app = crate::router_with_state(state);

        let root_self_delete = axum::http::Request::builder()
            .method("DELETE")
            .uri("/api/user/self")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let root_self_delete_response = app.clone().oneshot(root_self_delete).await.unwrap();
        assert_eq!(root_self_delete_response.status(), StatusCode::FORBIDDEN);

        let admin_delete_root = axum::http::Request::builder()
            .method("DELETE")
            .uri("/api/user/1000")
            .header("x-user-id", "1")
            .header("x-user-name", "admin")
            .header("x-user-role", "admin")
            .body(Body::empty())
            .unwrap();
        let admin_delete_root_response = app.clone().oneshot(admin_delete_root).await.unwrap();
        assert_eq!(admin_delete_root_response.status(), StatusCode::FORBIDDEN);

        let root_delete_admin = axum::http::Request::builder()
            .method("DELETE")
            .uri("/api/user/1")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let root_delete_admin_response = app.clone().oneshot(root_delete_admin).await.unwrap();
        assert_eq!(root_delete_admin_response.status(), StatusCode::OK);

        let admin_detail = axum::http::Request::builder()
            .uri("/api/user/1")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let admin_detail_response = app.oneshot(admin_detail).await.unwrap();
        assert_eq!(admin_detail_response.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn admin_user_manage_endpoint_supports_core_actions() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        let app = crate::router_with_state(state);

        let disable_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/manage")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "id": 1,
                    "action": "disable"
                })
                .to_string(),
            ))
            .unwrap();
        let disable_response = app.clone().oneshot(disable_request).await.unwrap();
        assert_eq!(disable_response.status(), StatusCode::OK);
        let disable_body = to_bytes(disable_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let disable_payload: Value = serde_json::from_slice(&disable_body).unwrap();
        assert_eq!(disable_payload["data"]["status"], 2);

        let demote_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/manage")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "id": 1,
                    "action": "demote"
                })
                .to_string(),
            ))
            .unwrap();
        let demote_response = app.clone().oneshot(demote_request).await.unwrap();
        assert_eq!(demote_response.status(), StatusCode::OK);
        let demote_body = to_bytes(demote_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let demote_payload: Value = serde_json::from_slice(&demote_body).unwrap();
        assert_eq!(demote_payload["data"]["role"], 10);

        let promote_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/manage")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "id": 1,
                    "action": "promote"
                })
                .to_string(),
            ))
            .unwrap();
        let promote_response = app.clone().oneshot(promote_request).await.unwrap();
        assert_eq!(promote_response.status(), StatusCode::OK);
        let promote_body = to_bytes(promote_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let promote_payload: Value = serde_json::from_slice(&promote_body).unwrap();
        assert_eq!(promote_payload["data"]["role"], 50);

        let forbidden_promote_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/manage")
            .header("x-user-id", "1")
            .header("x-user-name", "admin")
            .header("x-user-role", "admin")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "id": 1,
                    "action": "demote"
                })
                .to_string(),
            ))
            .unwrap();
        let forbidden_promote_response = app
            .clone()
            .oneshot(forbidden_promote_request)
            .await
            .unwrap();
        assert_eq!(forbidden_promote_response.status(), StatusCode::FORBIDDEN);

        let delete_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/manage")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "id": 1,
                    "action": "delete"
                })
                .to_string(),
            ))
            .unwrap();
        let delete_response = app.clone().oneshot(delete_request).await.unwrap();
        assert_eq!(delete_response.status(), StatusCode::OK);

        let detail_request = axum::http::Request::builder()
            .uri("/api/user/1")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let detail_response = app.clone().oneshot(detail_request).await.unwrap();
        assert_eq!(detail_response.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn admin_user_create_endpoint_creates_user_and_enforces_role_rules() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        let app = crate::router_with_state(state);

        let create_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "username": "operator",
                    "display_name": "Operator",
                    "role": 10,
                    "email": "operator@example.com",
                    "group": "ops"
                })
                .to_string(),
            ))
            .unwrap();
        let create_response = app.clone().oneshot(create_request).await.unwrap();
        assert_eq!(create_response.status(), StatusCode::CREATED);
        let create_body = to_bytes(create_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let create_payload: Value = serde_json::from_slice(&create_body).unwrap();
        assert_eq!(create_payload["data"]["username"], "operator");
        assert_eq!(create_payload["data"]["group"], "ops");

        let duplicate_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "username": "operator",
                    "display_name": "Operator Duplicate",
                    "role": 10,
                    "email": "duplicate@example.com",
                    "group": "ops"
                })
                .to_string(),
            ))
            .unwrap();
        let duplicate_response = app.clone().oneshot(duplicate_request).await.unwrap();
        assert_eq!(duplicate_response.status(), StatusCode::BAD_REQUEST);

        let forbidden_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user")
            .header("x-user-id", "1")
            .header("x-user-name", "admin")
            .header("x-user-role", "admin")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "username": "root-clone",
                    "display_name": "Root Clone",
                    "role": 100,
                    "email": "root-clone@example.com",
                    "group": "default"
                })
                .to_string(),
            ))
            .unwrap();
        let forbidden_response = app.oneshot(forbidden_request).await.unwrap();
        assert_eq!(forbidden_response.status(), StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn admin_topup_go_style_aliases_match_existing_routes() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        let app = crate::router_with_state(state);

        let list_request = axum::http::Request::builder()
            .uri("/api/user/topup")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let list_response = app.clone().oneshot(list_request).await.unwrap();
        assert_eq!(list_response.status(), StatusCode::OK);
        let list_body = to_bytes(list_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let list_payload: Value = serde_json::from_slice(&list_body).unwrap();
        assert_eq!(list_payload["data"]["total"], 2);
        assert_eq!(list_payload["data"]["items"][0]["trade_no"], "topup-1");

        let complete_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/topup/complete")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "trade_no": "topup-2"
                })
                .to_string(),
            ))
            .unwrap();
        let complete_response = app.clone().oneshot(complete_request).await.unwrap();
        assert_eq!(complete_response.status(), StatusCode::OK);
        let complete_body = to_bytes(complete_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let complete_payload: Value = serde_json::from_slice(&complete_body).unwrap();
        assert_eq!(complete_payload["data"]["status"], "success");
        assert_eq!(complete_payload["data"]["trade_no"], "topup-2");

        let search_request = axum::http::Request::builder()
            .uri("/api/user/topup?keyword=topup-1")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let search_response = app.oneshot(search_request).await.unwrap();
        assert_eq!(search_response.status(), StatusCode::OK);
        let search_body = to_bytes(search_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let search_payload: Value = serde_json::from_slice(&search_body).unwrap();
        assert_eq!(search_payload["data"]["total"], 1);
        assert_eq!(search_payload["data"]["items"][0]["trade_no"], "topup-1");
    }

    #[tokio::test]
    async fn admin_group_endpoint_returns_known_groups() {
        let app = crate::router();
        let request = axum::http::Request::builder()
            .uri("/api/group")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"], serde_json::json!(["default", "fallback"]));
    }

    #[tokio::test]
    async fn prefill_group_crud_routes_work() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        let app = crate::router_with_state(state);

        let list_request = axum::http::Request::builder()
            .uri("/api/prefill_group?type=models")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let list_response = app.clone().oneshot(list_request).await.unwrap();
        assert_eq!(list_response.status(), StatusCode::OK);
        let list_body = to_bytes(list_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let list_payload: Value = serde_json::from_slice(&list_body).unwrap();
        assert_eq!(list_payload["data"][0]["name"], "starter-models");

        let create_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/prefill_group")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "name": "starter-tags",
                    "type": "tags",
                    "items": ["primary", "fallback"],
                    "description": "Tag seed"
                })
                .to_string(),
            ))
            .unwrap();
        let create_response = app.clone().oneshot(create_request).await.unwrap();
        assert_eq!(create_response.status(), StatusCode::CREATED);
        let create_body = to_bytes(create_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let create_payload: Value = serde_json::from_slice(&create_body).unwrap();
        assert_eq!(create_payload["data"]["name"], "starter-tags");

        let update_request = axum::http::Request::builder()
            .method("PUT")
            .uri("/api/prefill_group")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "id": 2,
                    "name": "starter-tags-v2",
                    "type": "tags",
                    "items": ["primary", "fallback", "batch-tagged"],
                    "description": "Tag seed v2"
                })
                .to_string(),
            ))
            .unwrap();
        let update_response = app.clone().oneshot(update_request).await.unwrap();
        assert_eq!(update_response.status(), StatusCode::OK);

        let delete_request = axum::http::Request::builder()
            .method("DELETE")
            .uri("/api/prefill_group/2")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let delete_response = app.clone().oneshot(delete_request).await.unwrap();
        assert_eq!(delete_response.status(), StatusCode::OK);
        let delete_body = to_bytes(delete_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let delete_payload: Value = serde_json::from_slice(&delete_body).unwrap();
        assert_eq!(delete_payload["data"], serde_json::json!({}));
    }

    #[tokio::test]
    async fn prefill_group_routes_reject_duplicate_names() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        let app = crate::router_with_state(state);

        let duplicate_create = axum::http::Request::builder()
            .method("POST")
            .uri("/api/prefill_group")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "name": "starter-models",
                    "type": "models",
                    "items": ["gpt-4.1"]
                })
                .to_string(),
            ))
            .unwrap();
        let duplicate_create_response = app.clone().oneshot(duplicate_create).await.unwrap();
        assert_eq!(duplicate_create_response.status(), StatusCode::BAD_REQUEST);

        let create_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/prefill_group")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "name": "new-group",
                    "type": "tags",
                    "items": ["a", "b"]
                })
                .to_string(),
            ))
            .unwrap();
        let create_response = app.clone().oneshot(create_request).await.unwrap();
        assert_eq!(create_response.status(), StatusCode::CREATED);

        let duplicate_update = axum::http::Request::builder()
            .method("PUT")
            .uri("/api/prefill_group")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "id": 2,
                    "name": "starter-models",
                    "type": "tags",
                    "items": ["a", "b"]
                })
                .to_string(),
            ))
            .unwrap();
        let duplicate_update_response = app.oneshot(duplicate_update).await.unwrap();
        assert_eq!(duplicate_update_response.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn redemption_crud_routes_work() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        let app = crate::router_with_state(state);

        let list_request = axum::http::Request::builder()
            .uri("/api/redemption")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let list_response = app.clone().oneshot(list_request).await.unwrap();
        assert_eq!(list_response.status(), StatusCode::OK);

        let create_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/redemption")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "name": "promo-pack",
                    "quota": 200,
                    "count": 2,
                    "expired_time": 0
                })
                .to_string(),
            ))
            .unwrap();
        let create_response = app.clone().oneshot(create_request).await.unwrap();
        assert_eq!(create_response.status(), StatusCode::CREATED);
        let create_body = to_bytes(create_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let create_payload: Value = serde_json::from_slice(&create_body).unwrap();
        assert_eq!(create_payload["data"].as_array().unwrap().len(), 2);

        let update_request = axum::http::Request::builder()
            .method("PUT")
            .uri("/api/redemption")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "id": 1,
                    "name": "starter-pack-v2",
                    "quota": 150,
                    "expired_time": 0,
                    "status": 1
                })
                .to_string(),
            ))
            .unwrap();
        let update_response = app.clone().oneshot(update_request).await.unwrap();
        assert_eq!(update_response.status(), StatusCode::OK);

        let invalid_delete_request = axum::http::Request::builder()
            .method("DELETE")
            .uri("/api/redemption/invalid")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let invalid_delete_response = app.clone().oneshot(invalid_delete_request).await.unwrap();
        assert_eq!(invalid_delete_response.status(), StatusCode::OK);

        let delete_request = axum::http::Request::builder()
            .method("DELETE")
            .uri("/api/redemption/1")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let delete_response = app.clone().oneshot(delete_request).await.unwrap();
        assert_eq!(delete_response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn redemption_detail_and_search_routes_match_expected_shapes() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        let app = crate::router_with_state(state);

        let detail_request = axum::http::Request::builder()
            .uri("/api/redemption/1")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let detail_response = app.clone().oneshot(detail_request).await.unwrap();
        assert_eq!(detail_response.status(), StatusCode::OK);
        let detail_body = to_bytes(detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let detail_payload: Value = serde_json::from_slice(&detail_body).unwrap();
        assert_json_fixture(
            &detail_payload,
            include_str!("fixtures/redemption_detail_1.json"),
        );

        let search_request = axum::http::Request::builder()
            .uri("/api/redemption/search?keyword=starter&page=0&page_size=1")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let search_response = app.oneshot(search_request).await.unwrap();
        assert_eq!(search_response.status(), StatusCode::OK);
        let search_body = to_bytes(search_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let search_payload: Value = serde_json::from_slice(&search_body).unwrap();
        assert_json_fixture(
            &search_payload,
            include_str!("fixtures/redemption_search_starter.json"),
        );
    }

    #[tokio::test]
    async fn redemption_routes_reject_duplicate_names_and_invalid_quota() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        let app = crate::router_with_state(state);

        let duplicate_create = axum::http::Request::builder()
            .method("POST")
            .uri("/api/redemption")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "name": "starter-pack",
                    "quota": 100,
                    "count": 1,
                    "expired_time": 0
                })
                .to_string(),
            ))
            .unwrap();
        let duplicate_create_response = app.clone().oneshot(duplicate_create).await.unwrap();
        assert_eq!(duplicate_create_response.status(), StatusCode::BAD_REQUEST);

        let invalid_quota_create = axum::http::Request::builder()
            .method("POST")
            .uri("/api/redemption")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "name": "bad-pack",
                    "quota": 0,
                    "count": 1,
                    "expired_time": 0
                })
                .to_string(),
            ))
            .unwrap();
        let invalid_quota_create_response =
            app.clone().oneshot(invalid_quota_create).await.unwrap();
        assert_eq!(
            invalid_quota_create_response.status(),
            StatusCode::BAD_REQUEST
        );

        let duplicate_update = axum::http::Request::builder()
            .method("PUT")
            .uri("/api/redemption")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "id": 2,
                    "name": "starter-pack",
                    "quota": 100,
                    "expired_time": 0
                })
                .to_string(),
            ))
            .unwrap();
        let duplicate_update_response = app.oneshot(duplicate_update).await.unwrap();
        assert!(matches!(
            duplicate_update_response.status(),
            StatusCode::BAD_REQUEST | StatusCode::NOT_FOUND
        ));
    }

    #[tokio::test]
    async fn redemption_routes_validate_count_expiry_and_status_only_updates() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        let app = crate::router_with_state(state);

        let count_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/redemption")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "name": "too-many-pack",
                    "quota": 100,
                    "count": 101,
                    "expired_time": 0
                })
                .to_string(),
            ))
            .unwrap();
        let count_response = app.clone().oneshot(count_request).await.unwrap();
        assert_eq!(count_response.status(), StatusCode::BAD_REQUEST);

        let expired_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/redemption")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "name": "expired-pack",
                    "quota": 100,
                    "count": 1,
                    "expired_time": 1
                })
                .to_string(),
            ))
            .unwrap();
        let expired_response = app.clone().oneshot(expired_request).await.unwrap();
        assert_eq!(expired_response.status(), StatusCode::BAD_REQUEST);

        let status_only_request = axum::http::Request::builder()
            .method("PUT")
            .uri("/api/redemption?status_only=true")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "id": 1,
                    "name": "",
                    "quota": 0,
                    "expired_time": 0,
                    "status": 2
                })
                .to_string(),
            ))
            .unwrap();
        let status_only_response = app.clone().oneshot(status_only_request).await.unwrap();
        assert_eq!(status_only_response.status(), StatusCode::OK);
        let status_only_body = to_bytes(status_only_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let status_only_payload: Value = serde_json::from_slice(&status_only_body).unwrap();
        assert_eq!(status_only_payload["data"]["status"], 2);

        let invalid_cleanup_request = axum::http::Request::builder()
            .method("DELETE")
            .uri("/api/redemption/invalid")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let invalid_cleanup_response = app.oneshot(invalid_cleanup_request).await.unwrap();
        assert_eq!(invalid_cleanup_response.status(), StatusCode::OK);
        let invalid_cleanup_body = to_bytes(invalid_cleanup_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let invalid_cleanup_payload: Value = serde_json::from_slice(&invalid_cleanup_body).unwrap();
        assert_eq!(invalid_cleanup_payload["data"], 1);
    }

    #[tokio::test]
    async fn model_and_vendor_search_aliases_support_keyword_and_pagination() {
        let app = crate::router();

        let model_request = axum::http::Request::builder()
            .uri("/api/models/search?keyword=gpt&page=0&page_size=1")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let model_response = app.clone().oneshot(model_request).await.unwrap();
        assert_eq!(model_response.status(), StatusCode::OK);
        let model_body = to_bytes(model_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let model_payload: Value = serde_json::from_slice(&model_body).unwrap();
        assert_eq!(model_payload["data"]["total"], 1);
        assert_eq!(model_payload["data"]["items"][0]["name"], "gpt-4.1");

        let vendor_request = axum::http::Request::builder()
            .uri("/api/vendors/search?keyword=open&page=0&page_size=1")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let vendor_response = app.oneshot(vendor_request).await.unwrap();
        assert_eq!(vendor_response.status(), StatusCode::OK);
        let vendor_body = to_bytes(vendor_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let vendor_payload: Value = serde_json::from_slice(&vendor_body).unwrap();
        assert_eq!(vendor_payload["data"]["total"], 1);
        assert_eq!(vendor_payload["data"]["items"][0]["name"], "openai");
    }

    #[tokio::test]
    async fn model_and_vendor_delete_routes_remove_records() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        let app = crate::router_with_state(state);

        let delete_model_request = axum::http::Request::builder()
            .method("DELETE")
            .uri("/api/models/3")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let delete_model_response = app.clone().oneshot(delete_model_request).await.unwrap();
        assert_eq!(delete_model_response.status(), StatusCode::OK);

        let get_model_request = axum::http::Request::builder()
            .uri("/api/models/3")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let get_model_response = app.clone().oneshot(get_model_request).await.unwrap();
        assert_eq!(get_model_response.status(), StatusCode::NOT_FOUND);

        let delete_vendor_request = axum::http::Request::builder()
            .method("DELETE")
            .uri("/api/vendors/3")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let delete_vendor_response = app.clone().oneshot(delete_vendor_request).await.unwrap();
        assert_eq!(delete_vendor_response.status(), StatusCode::OK);

        let get_vendor_request = axum::http::Request::builder()
            .uri("/api/vendors/3")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let get_vendor_response = app.oneshot(get_vendor_request).await.unwrap();
        assert_eq!(get_vendor_response.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn token_and_channel_delete_routes_remove_records() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        let app = crate::router_with_state(state);

        let delete_token_request = axum::http::Request::builder()
            .method("DELETE")
            .uri("/api/token/2")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let delete_token_response = app.clone().oneshot(delete_token_request).await.unwrap();
        assert_eq!(delete_token_response.status(), StatusCode::OK);

        let get_token_request = axum::http::Request::builder()
            .uri("/api/token/2")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let get_token_response = app.clone().oneshot(get_token_request).await.unwrap();
        assert_eq!(get_token_response.status(), StatusCode::NOT_FOUND);

        let delete_channel_request = axum::http::Request::builder()
            .method("DELETE")
            .uri("/api/channel/2")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let delete_channel_response = app.clone().oneshot(delete_channel_request).await.unwrap();
        assert_eq!(delete_channel_response.status(), StatusCode::OK);

        let get_channel_request = axum::http::Request::builder()
            .uri("/api/channel/2")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let get_channel_response = app.oneshot(get_channel_request).await.unwrap();
        assert_eq!(get_channel_response.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn token_and_channel_batch_delete_routes_remove_multiple_records() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        let app = crate::router_with_state(state);

        let delete_token_batch = axum::http::Request::builder()
            .method("POST")
            .uri("/api/token/batch")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "ids": [1, 2]
                })
                .to_string(),
            ))
            .unwrap();
        let delete_token_batch_response = app.clone().oneshot(delete_token_batch).await.unwrap();
        assert_eq!(delete_token_batch_response.status(), StatusCode::OK);

        let list_tokens = axum::http::Request::builder()
            .uri("/api/token")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let list_tokens_response = app.clone().oneshot(list_tokens).await.unwrap();
        let list_tokens_body = to_bytes(list_tokens_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let list_tokens_payload: Value = serde_json::from_slice(&list_tokens_body).unwrap();
        assert_eq!(list_tokens_payload["data"]["total"], 0);

        let delete_channel_batch = axum::http::Request::builder()
            .method("POST")
            .uri("/api/channel/batch")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "ids": [1, 2]
                })
                .to_string(),
            ))
            .unwrap();
        let delete_channel_batch_response =
            app.clone().oneshot(delete_channel_batch).await.unwrap();
        assert_eq!(delete_channel_batch_response.status(), StatusCode::OK);

        let list_channels = axum::http::Request::builder()
            .uri("/api/channel")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let list_channels_response = app.oneshot(list_channels).await.unwrap();
        let list_channels_body = to_bytes(list_channels_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let list_channels_payload: Value = serde_json::from_slice(&list_channels_body).unwrap();
        assert_eq!(list_channels_payload["data"]["total"], 0);
    }

    #[tokio::test]
    async fn token_and_channel_search_aliases_support_keyword_and_pagination() {
        let app = crate::router();

        let token_request = axum::http::Request::builder()
            .uri("/api/token/search?keyword=default&page=0&page_size=1")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let token_response = app.clone().oneshot(token_request).await.unwrap();
        assert_eq!(token_response.status(), StatusCode::OK);
        let token_body = to_bytes(token_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let token_payload: Value = serde_json::from_slice(&token_body).unwrap();
        assert_json_fixture(
            &token_payload,
            include_str!("fixtures/token_search_default.json"),
        );

        let channel_request = axum::http::Request::builder()
            .uri("/api/channel/search?keyword=claude&page=0&page_size=1")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let channel_response = app.clone().oneshot(channel_request).await.unwrap();
        assert_eq!(channel_response.status(), StatusCode::OK);
        let channel_body = to_bytes(channel_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let channel_payload: Value = serde_json::from_slice(&channel_body).unwrap();
        assert_eq!(channel_payload["data"]["total"], 1);
        assert_eq!(
            channel_payload["data"]["items"][0]["name"],
            "anthropic-fallback"
        );

        let channel_typed_request = axum::http::Request::builder()
            .uri("/api/channel/search?type=1&status=enabled&id_sort=true")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let channel_typed_response = app.clone().oneshot(channel_typed_request).await.unwrap();
        assert_eq!(channel_typed_response.status(), StatusCode::OK);
        let channel_typed_body = to_bytes(channel_typed_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let channel_typed_payload: Value = serde_json::from_slice(&channel_typed_body).unwrap();
        assert_json_fixture(
            &channel_typed_payload,
            include_str!("fixtures/channel_search_typed.json"),
        );
        assert_eq!(channel_typed_payload["data"]["type_counts"]["1"], 1);

        let channel_go_style_page_request = axum::http::Request::builder()
            .uri("/api/channel/search?model=claude&p=1&page_size=1")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let channel_go_style_page_response =
            app.oneshot(channel_go_style_page_request).await.unwrap();
        assert_eq!(channel_go_style_page_response.status(), StatusCode::OK);
        let channel_go_style_page_body =
            to_bytes(channel_go_style_page_response.into_body(), usize::MAX)
                .await
                .unwrap();
        let channel_go_style_page_payload: Value =
            serde_json::from_slice(&channel_go_style_page_body).unwrap();
        assert_eq!(channel_go_style_page_payload["data"]["page"], 1);
        assert_eq!(
            channel_go_style_page_payload["data"]["items"][0]["name"],
            "anthropic-fallback"
        );
    }

    #[tokio::test]
    async fn channel_model_listing_endpoints_return_model_names() {
        let app = crate::router();

        let all_request = axum::http::Request::builder()
            .uri("/api/channel/models")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let all_response = app.clone().oneshot(all_request).await.unwrap();
        assert_eq!(all_response.status(), StatusCode::OK);
        let all_body = to_bytes(all_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let all_payload: Value = serde_json::from_slice(&all_body).unwrap();
        assert_json_fixture(
            &all_payload,
            include_str!("fixtures/channel_models_default.json"),
        );

        let enabled_request = axum::http::Request::builder()
            .uri("/api/channel/models_enabled")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let enabled_response = app.oneshot(enabled_request).await.unwrap();
        assert_eq!(enabled_response.status(), StatusCode::OK);
        let enabled_body = to_bytes(enabled_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let enabled_payload: Value = serde_json::from_slice(&enabled_body).unwrap();
        assert_json_fixture(
            &enabled_payload,
            include_str!("fixtures/channel_models_enabled_default.json"),
        );
    }

    #[tokio::test]
    async fn channel_tag_models_endpoint_returns_longest_models_string() {
        let app = crate::router();

        let request = axum::http::Request::builder()
            .uri("/api/channel/tag/models?tag=fallback")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_json_fixture(
            &payload,
            include_str!("fixtures/channel_tag_models_fallback.json"),
        );

        let invalid_request = axum::http::Request::builder()
            .uri("/api/channel/tag/models")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let invalid_response = app.oneshot(invalid_request).await.unwrap();
        assert_eq!(invalid_response.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn channel_key_endpoint_requires_root_and_returns_key() {
        let app = crate::router();

        let root_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/channel/1/key")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let root_response = app.clone().oneshot(root_request).await.unwrap();
        assert_eq!(root_response.status(), StatusCode::OK);
        let root_body = to_bytes(root_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let root_payload: Value = serde_json::from_slice(&root_body).unwrap();
        assert_eq!(root_payload["data"]["key"], "sk-channel-openai");

        let admin_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/channel/1/key")
            .header("x-user-id", "1")
            .header("x-user-name", "admin")
            .header("x-user-role", "admin")
            .body(Body::empty())
            .unwrap();
        let admin_response = app.oneshot(admin_request).await.unwrap();
        assert_eq!(admin_response.status(), StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn channel_test_endpoints_return_local_diagnostic_results() {
        let app = crate::router();

        let all_request = axum::http::Request::builder()
            .uri("/api/channel/test")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let all_response = app.clone().oneshot(all_request).await.unwrap();
        assert_eq!(all_response.status(), StatusCode::OK);
        let all_body = to_bytes(all_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let all_payload: Value = serde_json::from_slice(&all_body).unwrap();
        assert_json_fixture(
            &all_payload,
            include_str!("fixtures/channel_test_list.json"),
        );

        let one_request = axum::http::Request::builder()
            .uri("/api/channel/test/1")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let one_response = app.oneshot(one_request).await.unwrap();
        assert_eq!(one_response.status(), StatusCode::OK);
        let one_body = to_bytes(one_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let one_payload: Value = serde_json::from_slice(&one_body).unwrap();
        assert_json_fixture(
            &one_payload,
            include_str!("fixtures/channel_test_detail_1.json"),
        );
    }

    #[tokio::test]
    async fn channel_balance_update_endpoints_refresh_timestamps() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        let app = crate::router_with_state(state);

        let single_request = axum::http::Request::builder()
            .uri("/api/channel/update_balance/1")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let single_response = app.clone().oneshot(single_request).await.unwrap();
        assert_eq!(single_response.status(), StatusCode::OK);
        let single_body = to_bytes(single_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let single_payload: Value = serde_json::from_slice(&single_body).unwrap();
        assert!(
            single_payload["data"]["balance_updated_time"]
                .as_i64()
                .unwrap()
                > 0
        );

        let all_request = axum::http::Request::builder()
            .uri("/api/channel/update_balance")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let all_response = app.oneshot(all_request).await.unwrap();
        assert_eq!(all_response.status(), StatusCode::OK);
        let all_body = to_bytes(all_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let all_payload: Value = serde_json::from_slice(&all_body).unwrap();
        assert_eq!(all_payload["data"]["updated"], 2);
    }

    #[tokio::test]
    async fn channel_copy_route_clones_channel_with_new_id() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        let app = crate::router_with_state(state);

        let copy_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/channel/copy/1?suffix=_copy&reset_balance=true")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let copy_response = app.clone().oneshot(copy_request).await.unwrap();
        assert_eq!(copy_response.status(), StatusCode::OK);
        let copy_body = to_bytes(copy_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let copy_payload: Value = serde_json::from_slice(&copy_body).unwrap();
        assert_eq!(copy_payload["data"]["name"], "openai-primary_copy");
        assert_eq!(copy_payload["data"]["balance"], 0.0);
        assert_eq!(copy_payload["data"]["used_quota"], 0);
        assert_eq!(copy_payload["data"]["test_time"], 0);
        assert_eq!(copy_payload["data"]["response_time"], 0);

        let list_request = axum::http::Request::builder()
            .uri("/api/channel")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let list_response = app.oneshot(list_request).await.unwrap();
        let list_body = to_bytes(list_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let list_payload: Value = serde_json::from_slice(&list_body).unwrap();
        assert_eq!(list_payload["data"]["total"], 3);
    }

    #[tokio::test]
    async fn channel_multi_key_manage_route_supports_status_and_mutations() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        state
            .update_channel_with_audit(
                "root".into(),
                2,
                crate::repository::AdminChannelUpsert {
                    channel_type: 1,
                    name: "anthropic-fallback".into(),
                    key: "sk-one\nsk-two\nsk-three".into(),
                    openai_organization: String::new(),
                    test_model: "claude-3-7-sonnet".into(),
                    group: "fallback".into(),
                    status: "enabled".into(),
                    models: vec!["claude-3-7-sonnet".into()],
                    weight: 80,
                    priority: 5,
                    base_url: "https://api.anthropic.example".into(),
                    model_mapping: "{}".into(),
                    status_code_mapping: "{\"529\":503}".into(),
                    other_info: "{\"region\":\"fallback\"}".into(),
                    setting: "{\"proxy\":\"fallback\"}".into(),
                    settings: "{\"claude_beta_query\":false}".into(),
                    channel_info: serde_json::json!({
                        "is_multi_key": true,
                        "multi_key_mode": "random",
                        "multi_key_status_list": {"2": 3},
                        "multi_key_disabled_reason": {"2": "auto-disabled"},
                        "multi_key_disabled_time": {"2": 1710000600}
                    }),
                    param_override: "{}".into(),
                    header_override: "{\"x-env\":\"fallback\"}".into(),
                    remark: "fallback channel".into(),
                    tag: "fallback".into(),
                    auto_ban: 1,
                },
            )
            .await
            .unwrap();
        let app = crate::router_with_state(state);

        let list_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/channel/multi_key/manage")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "channel_id": 2,
                    "action": "get_key_status",
                    "page": 1,
                    "page_size": 10
                })
                .to_string(),
            ))
            .unwrap();
        let list_response = app.clone().oneshot(list_request).await.unwrap();
        assert_eq!(list_response.status(), StatusCode::OK);
        let list_body = to_bytes(list_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let list_payload: Value = serde_json::from_slice(&list_body).unwrap();
        assert_eq!(list_payload["data"]["total"], 3);
        assert_eq!(list_payload["data"]["enabled_count"], 2);
        assert_eq!(list_payload["data"]["auto_disabled_count"], 1);

        let disable_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/channel/multi_key/manage")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "channel_id": 2,
                    "action": "disable_key",
                    "key_index": 1
                })
                .to_string(),
            ))
            .unwrap();
        let disable_response = app.clone().oneshot(disable_request).await.unwrap();
        assert_eq!(disable_response.status(), StatusCode::OK);

        let filtered_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/channel/multi_key/manage")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "channel_id": 2,
                    "action": "get_key_status",
                    "status": 2
                })
                .to_string(),
            ))
            .unwrap();
        let filtered_response = app.clone().oneshot(filtered_request).await.unwrap();
        let filtered_body = to_bytes(filtered_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let filtered_payload: Value = serde_json::from_slice(&filtered_body).unwrap();
        assert_eq!(filtered_payload["data"]["total"], 1);
        assert_eq!(filtered_payload["data"]["keys"][0]["index"], 1);

        let delete_disabled_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/channel/multi_key/manage")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "channel_id": 2,
                    "action": "delete_disabled_keys"
                })
                .to_string(),
            ))
            .unwrap();
        let delete_disabled_response = app.clone().oneshot(delete_disabled_request).await.unwrap();
        assert_eq!(delete_disabled_response.status(), StatusCode::OK);
        let delete_disabled_body = to_bytes(delete_disabled_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let delete_disabled_payload: Value = serde_json::from_slice(&delete_disabled_body).unwrap();
        assert_eq!(delete_disabled_payload["data"], 1);
    }

    #[tokio::test]
    async fn channel_upstream_update_routes_support_local_detect_and_apply() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        state
            .update_channel_with_audit(
                "root".into(),
                1,
                crate::repository::AdminChannelUpsert {
                    channel_type: 0,
                    name: "openai-primary".into(),
                    key: "sk-channel-openai".into(),
                    openai_organization: "org-openai-main".into(),
                    test_model: "gpt-4.1".into(),
                    group: "default".into(),
                    status: "enabled".into(),
                    models: vec!["gpt-4.1".into()],
                    weight: 100,
                    priority: 10,
                    base_url: "https://api.openai.example".into(),
                    model_mapping: "{\"gpt-4o\":\"gpt-4o-2024-08-06\"}".into(),
                    status_code_mapping: "{\"429\":503}".into(),
                    other_info: "{\"region\":\"us-east-1\"}".into(),
                    setting: "{\"proxy\":\"direct\"}".into(),
                    settings: "{\"upstream_model_update_check_enabled\":true}".into(),
                    channel_info: serde_json::json!({}),
                    param_override: "{\"temperature\":0.2}".into(),
                    header_override: "{\"x-env\":\"prod\"}".into(),
                    remark: "primary production channel".into(),
                    tag: "primary".into(),
                    auto_ban: 1,
                },
            )
            .await
            .unwrap();
        let app = crate::router_with_state(state);

        let detect_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/channel/upstream_updates/detect")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(serde_json::json!({ "id": 1 }).to_string()))
            .unwrap();
        let detect_response = app.clone().oneshot(detect_request).await.unwrap();
        assert_eq!(detect_response.status(), StatusCode::OK);
        let detect_body = to_bytes(detect_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let detect_payload: Value = serde_json::from_slice(&detect_body).unwrap();
        assert_eq!(detect_payload["data"]["add_models"][0], "claude-3-7-sonnet");

        let apply_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/channel/upstream_updates/apply")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "id": 1,
                    "add_models": ["claude-3-7-sonnet"],
                    "ignore_models": ["gemini-2.5-pro"],
                    "remove_models": []
                })
                .to_string(),
            ))
            .unwrap();
        let apply_response = app.clone().oneshot(apply_request).await.unwrap();
        assert_eq!(apply_response.status(), StatusCode::OK);
        let apply_body = to_bytes(apply_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let apply_payload: Value = serde_json::from_slice(&apply_body).unwrap();
        assert_eq!(
            apply_payload["data"]["added_models"][0],
            "claude-3-7-sonnet"
        );
        assert!(
            apply_payload["data"]["settings"]
                .as_str()
                .unwrap()
                .contains("upstream_model_update_ignored_models")
        );

        let detect_all_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/channel/upstream_updates/detect_all")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let detect_all_response = app.oneshot(detect_all_request).await.unwrap();
        assert_eq!(detect_all_response.status(), StatusCode::OK);
        let detect_all_body = to_bytes(detect_all_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let detect_all_payload: Value = serde_json::from_slice(&detect_all_body).unwrap();
        assert_eq!(detect_all_payload["data"]["processed_channels"], 1);
    }

    #[tokio::test]
    async fn channel_codex_and_ollama_routes_return_local_compat_shapes() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        state
            .update_channel_with_audit(
                "root".into(),
                1,
                crate::repository::AdminChannelUpsert {
                    channel_type: 57,
                    name: "codex-primary".into(),
                    key: "{\"access_token\":\"tok\",\"account_id\":\"acct\"}".into(),
                    openai_organization: String::new(),
                    test_model: "codex-mini".into(),
                    group: "default".into(),
                    status: "enabled".into(),
                    models: vec!["codex-mini".into()],
                    weight: 100,
                    priority: 10,
                    base_url: "https://chatgpt.com".into(),
                    model_mapping: "{}".into(),
                    status_code_mapping: "{}".into(),
                    other_info: "{}".into(),
                    setting: "{}".into(),
                    settings: "{}".into(),
                    channel_info: serde_json::json!({}),
                    param_override: "{}".into(),
                    header_override: "{}".into(),
                    remark: "codex".into(),
                    tag: "codex".into(),
                    auto_ban: 1,
                },
            )
            .await
            .unwrap();
        state
            .update_channel_with_audit(
                "root".into(),
                2,
                crate::repository::AdminChannelUpsert {
                    channel_type: 4,
                    name: "ollama-local".into(),
                    key: "ollama-key".into(),
                    openai_organization: String::new(),
                    test_model: "llama3".into(),
                    group: "fallback".into(),
                    status: "enabled".into(),
                    models: vec!["llama3".into()],
                    weight: 80,
                    priority: 5,
                    base_url: "http://localhost:11434".into(),
                    model_mapping: "{}".into(),
                    status_code_mapping: "{}".into(),
                    other_info: "{}".into(),
                    setting: "{}".into(),
                    settings: "{}".into(),
                    channel_info: serde_json::json!({}),
                    param_override: "{}".into(),
                    header_override: "{}".into(),
                    remark: "ollama".into(),
                    tag: "ollama".into(),
                    auto_ban: 1,
                },
            )
            .await
            .unwrap();
        let app = crate::router_with_state(state);

        let usage_request = axum::http::Request::builder()
            .uri("/api/channel/1/codex/usage")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let usage_response = app.clone().oneshot(usage_request).await.unwrap();
        assert_eq!(usage_response.status(), StatusCode::OK);
        let usage_body = to_bytes(usage_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let usage_payload: Value = serde_json::from_slice(&usage_body).unwrap();
        assert_eq!(usage_payload["success"], true);
        assert_eq!(usage_payload["upstream_status"], 200);
        assert_eq!(usage_payload["data"]["rate_limit"]["allowed"], true);

        let start_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/channel/1/codex/oauth/start")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let start_response = app.clone().oneshot(start_request).await.unwrap();
        assert_eq!(start_response.status(), StatusCode::OK);
        let start_body = to_bytes(start_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let start_payload: Value = serde_json::from_slice(&start_body).unwrap();
        assert!(
            start_payload["data"]["authorize_url"]
                .as_str()
                .unwrap()
                .contains("oauth/codex")
        );
        let authorize_url = start_payload["data"]["authorize_url"].as_str().unwrap();
        let state_value = authorize_url
            .split('?')
            .nth(1)
            .and_then(|query| {
                query.split('&').find_map(|pair| {
                    let mut parts = pair.splitn(2, '=');
                    (parts.next() == Some("state"))
                        .then(|| parts.next().unwrap_or_default().to_string())
                })
            })
            .unwrap();

        let complete_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/channel/1/codex/oauth/complete")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({"input":format!("http://localhost/callback?code=abc&state={state_value}")}).to_string(),
            ))
            .unwrap();
        let complete_response = app.clone().oneshot(complete_request).await.unwrap();
        assert_eq!(complete_response.status(), StatusCode::OK);
        let complete_body = to_bytes(complete_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let complete_payload: Value = serde_json::from_slice(&complete_body).unwrap();
        assert!(
            complete_payload["key"]
                .as_str()
                .unwrap()
                .contains("access_token")
        );
        assert_eq!(complete_payload["account_id"], "acct_local_codex_1");

        let refresh_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/channel/1/codex/refresh")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::from("{}"))
            .unwrap();
        let refresh_response = app.clone().oneshot(refresh_request).await.unwrap();
        assert_eq!(refresh_response.status(), StatusCode::OK);
        let refresh_body = to_bytes(refresh_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let refresh_payload: Value = serde_json::from_slice(&refresh_body).unwrap();
        assert_eq!(refresh_payload["success"], true);
        assert!(refresh_payload["data"]["last_refresh"].as_i64().unwrap() > 0);

        let ollama_request = axum::http::Request::builder()
            .uri("/api/channel/ollama/version/2")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let ollama_response = app.clone().oneshot(ollama_request).await.unwrap();
        assert_eq!(ollama_response.status(), StatusCode::OK);
        let ollama_body = to_bytes(ollama_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let ollama_payload: Value = serde_json::from_slice(&ollama_body).unwrap();
        assert_eq!(ollama_payload["data"]["version"], "0.5.7-local");
        assert_eq!(ollama_payload["data"]["server_status"], "online");
        assert_eq!(ollama_payload["data"]["base_url"], "http://localhost:11434");
        assert_eq!(ollama_payload["data"]["model_count"], 1);
        assert!(ollama_payload["data"]["models"].is_array());

        let pull_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/channel/ollama/pull")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({"channel_id":2,"model_name":"qwen2.5:7b"}).to_string(),
            ))
            .unwrap();
        let pull_response = app.clone().oneshot(pull_request).await.unwrap();
        assert_eq!(pull_response.status(), StatusCode::OK);
        let pull_body = to_bytes(pull_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let pull_payload: Value = serde_json::from_slice(&pull_body).unwrap();
        assert_eq!(pull_payload["message"], "success");

        let ollama_version_after_pull_request = axum::http::Request::builder()
            .uri("/api/channel/ollama/version/2")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let ollama_version_after_pull_response = app
            .clone()
            .oneshot(ollama_version_after_pull_request)
            .await
            .unwrap();
        let ollama_version_after_pull_body =
            to_bytes(ollama_version_after_pull_response.into_body(), usize::MAX)
                .await
                .unwrap();
        let ollama_version_after_pull_payload: Value =
            serde_json::from_slice(&ollama_version_after_pull_body).unwrap();
        assert!(
            ollama_version_after_pull_payload["data"]["last_sync_at"]
                .as_i64()
                .unwrap()
                > 0
        );
        assert!(
            ollama_version_after_pull_payload["data"]["models"]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item["id"] == "qwen2.5:7b" && item["digest"].is_string())
        );

        let stream_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/channel/ollama/pull/stream")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({"channel_id":2,"model_name":"llama3.2"}).to_string(),
            ))
            .unwrap();
        let stream_response = app.clone().oneshot(stream_request).await.unwrap();
        assert_eq!(stream_response.status(), StatusCode::OK);
        let stream_body = to_bytes(stream_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let stream_text = std::str::from_utf8(&stream_body).unwrap();
        assert!(stream_text.contains("模型拉取成功"));
        assert!(stream_text.contains("[DONE]"));

        let delete_request = axum::http::Request::builder()
            .method("DELETE")
            .uri("/api/channel/ollama/delete")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({"channel_id":2,"model_name":"qwen2.5:7b"}).to_string(),
            ))
            .unwrap();
        let delete_response = app.clone().oneshot(delete_request).await.unwrap();
        assert_eq!(delete_response.status(), StatusCode::OK);
        let delete_body = to_bytes(delete_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let delete_payload: Value = serde_json::from_slice(&delete_body).unwrap();
        assert_eq!(delete_payload["success"], true);

        let detail_request = axum::http::Request::builder()
            .uri("/api/channel/2")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let detail_response = app.clone().oneshot(detail_request).await.unwrap();
        assert_eq!(detail_response.status(), StatusCode::OK);
        let detail_body = to_bytes(detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let detail_payload: Value = serde_json::from_slice(&detail_body).unwrap();
        let models = detail_payload["data"]["models"].as_array().unwrap();
        assert!(models.iter().any(|item| item == "llama3.2"));
        assert!(!models.iter().any(|item| item == "qwen2.5:7b"));

        let ollama_version_after_delete_request = axum::http::Request::builder()
            .uri("/api/channel/ollama/version/2")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let ollama_version_after_delete_response = app
            .oneshot(ollama_version_after_delete_request)
            .await
            .unwrap();
        let ollama_version_after_delete_body =
            to_bytes(ollama_version_after_delete_response.into_body(), usize::MAX)
                .await
                .unwrap();
        let ollama_version_after_delete_payload: Value =
            serde_json::from_slice(&ollama_version_after_delete_body).unwrap();
        assert!(
            !ollama_version_after_delete_payload["data"]["models"]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item["id"] == "qwen2.5:7b")
        );
    }

    #[tokio::test]
    async fn codex_usage_refreshes_expired_channels_when_refresh_token_exists() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        state
            .update_channel_with_audit(
                "root".into(),
                1,
                crate::repository::AdminChannelUpsert {
                    channel_type: 57,
                    name: "codex-expired".into(),
                    key: serde_json::json!({
                        "access_token": "expired-token",
                        "refresh_token": "refresh-token",
                        "account_id": "acct-expired",
                        "email": "expired@local.test",
                        "plan_type": "pro",
                        "type": "codex"
                    })
                    .to_string(),
                    openai_organization: String::new(),
                    test_model: "codex-mini".into(),
                    group: "default".into(),
                    status: "enabled".into(),
                    models: vec!["codex-mini".into()],
                    weight: 100,
                    priority: 10,
                    base_url: "https://chatgpt.com".into(),
                    model_mapping: "{}".into(),
                    status_code_mapping: "{}".into(),
                    other_info: "{}".into(),
                    setting: "{}".into(),
                    settings: "{}".into(),
                    channel_info: serde_json::json!({
                        "codex_last_refresh_at": 1,
                        "codex_expires_at": 1
                    }),
                    param_override: "{}".into(),
                    header_override: "{}".into(),
                    remark: "codex".into(),
                    tag: "codex".into(),
                    auto_ban: 1,
                },
            )
            .await
            .unwrap();
        let app = crate::router_with_state(state);

        let request = axum::http::Request::builder()
            .uri("/api/channel/1/codex/usage")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["success"], true);
        assert_eq!(payload["upstream_status"], 200);
        assert!(payload["data"]["last_refresh"].as_i64().unwrap() > 0);
    }

    #[tokio::test]
    async fn codex_usage_returns_401_shape_when_expired_without_refresh_token() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        state
            .update_channel_with_audit(
                "root".into(),
                1,
                crate::repository::AdminChannelUpsert {
                    channel_type: 57,
                    name: "codex-expired".into(),
                    key: serde_json::json!({
                        "access_token": "expired-token",
                        "account_id": "acct-expired",
                        "email": "expired@local.test",
                        "plan_type": "pro",
                        "type": "codex"
                    })
                    .to_string(),
                    openai_organization: String::new(),
                    test_model: "codex-mini".into(),
                    group: "default".into(),
                    status: "enabled".into(),
                    models: vec!["codex-mini".into()],
                    weight: 100,
                    priority: 10,
                    base_url: "https://chatgpt.com".into(),
                    model_mapping: "{}".into(),
                    status_code_mapping: "{}".into(),
                    other_info: "{}".into(),
                    setting: "{}".into(),
                    settings: "{}".into(),
                    channel_info: serde_json::json!({
                        "codex_last_refresh_at": 1,
                        "codex_expires_at": 1
                    }),
                    param_override: "{}".into(),
                    header_override: "{}".into(),
                    remark: "codex".into(),
                    tag: "codex".into(),
                    auto_ban: 1,
                },
            )
            .await
            .unwrap();
        let app = crate::router_with_state(state);

        let request = axum::http::Request::builder()
            .uri("/api/channel/1/codex/usage")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["success"], false);
        assert_eq!(payload["upstream_status"], 401);
    }

    #[tokio::test]
    async fn codex_refresh_fails_without_refresh_token() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        state
            .update_channel_with_audit(
                "root".into(),
                1,
                crate::repository::AdminChannelUpsert {
                    channel_type: 57,
                    name: "codex-no-refresh".into(),
                    key: serde_json::json!({
                        "access_token": "token-only",
                        "account_id": "acct-no-refresh",
                        "email": "norefresh@local.test",
                        "plan_type": "pro",
                        "type": "codex"
                    })
                    .to_string(),
                    openai_organization: String::new(),
                    test_model: "codex-mini".into(),
                    group: "default".into(),
                    status: "enabled".into(),
                    models: vec!["codex-mini".into()],
                    weight: 100,
                    priority: 10,
                    base_url: "https://chatgpt.com".into(),
                    model_mapping: "{}".into(),
                    status_code_mapping: "{}".into(),
                    other_info: "{}".into(),
                    setting: "{}".into(),
                    settings: "{}".into(),
                    channel_info: serde_json::json!({}),
                    param_override: "{}".into(),
                    header_override: "{}".into(),
                    remark: "codex".into(),
                    tag: "codex".into(),
                    auto_ban: 1,
                },
            )
            .await
            .unwrap();
        let app = crate::router_with_state(state);

        let request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/channel/1/codex/refresh")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::from("{}"))
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["success"], false);
        assert_eq!(payload["message"], "刷新凭证失败，请稍后重试");
    }

    #[tokio::test]
    async fn codex_oauth_complete_rejects_expired_flow_state() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        state
            .run_transaction(|executor| {
                executor.mutate_rows_as_for::<serde_json::Value, _, _>(
                    crate::db_queries::ADMIN_CODEX_OAUTH_FLOWS_LIST_QUERY,
                    |rows| {
                        rows.push(serde_json::json!({
                            "channel_id": 0,
                            "state": "expired-state",
                            "verifier": "expired-verifier",
                            "created_at": 1
                        }));
                        Ok(())
                    },
                )?;
                Ok(())
            })
            .await
            .unwrap();
        let app = crate::router_with_state(state.clone());

        let request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/channel/codex/oauth/complete")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "input": "http://localhost/callback?code=abc&state=expired-state"
                })
                .to_string(),
            ))
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["success"], true);
        assert_eq!(
            payload["data"]["message"],
            "oauth flow not started or session expired"
        );
        let flows: Vec<serde_json::Value> = crate::db_support::load_rows(
            state.db_pools.as_ref().unwrap(),
            crate::db_queries::ADMIN_CODEX_OAUTH_FLOWS_LIST_QUERY,
        )
        .unwrap();
        assert_eq!(flows.len(), 1);
        assert_eq!(flows[0]["state"], "expired-state");
    }

    #[tokio::test]
    async fn codex_oauth_complete_state_mismatch_does_not_consume_flow() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        state
            .run_transaction(|executor| {
                executor.mutate_rows_as_for::<serde_json::Value, _, _>(
                    crate::db_queries::ADMIN_CODEX_OAUTH_FLOWS_LIST_QUERY,
                    |rows| {
                        rows.push(serde_json::json!({
                            "channel_id": 0,
                            "state": "expected-state",
                            "verifier": "expected-verifier",
                            "created_at": 9999999999i64
                        }));
                        Ok(())
                    },
                )?;
                Ok(())
            })
            .await
            .unwrap();
        let app = crate::router_with_state(state.clone());

        let request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/channel/codex/oauth/complete")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "input": "http://localhost/callback?code=abc&state=wrong-state"
                })
                .to_string(),
            ))
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["success"], true);
        assert_eq!(payload["data"]["message"], "state mismatch");

        let flows: Vec<serde_json::Value> = crate::db_support::load_rows(
            state.db_pools.as_ref().unwrap(),
            crate::db_queries::ADMIN_CODEX_OAUTH_FLOWS_LIST_QUERY,
        )
        .unwrap();
        assert_eq!(flows.len(), 1);
        assert_eq!(flows[0]["state"], "expected-state");
    }

    #[tokio::test]
    async fn channel_tag_enable_disable_routes_update_matching_channels() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        let app = crate::router_with_state(state);

        let disable_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/channel/tag/disabled")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({ "tag": "fallback" }).to_string(),
            ))
            .unwrap();
        let disable_response = app.clone().oneshot(disable_request).await.unwrap();
        assert_eq!(disable_response.status(), StatusCode::OK);

        let get_request = axum::http::Request::builder()
            .uri("/api/channel/2")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let get_response = app.clone().oneshot(get_request).await.unwrap();
        let get_body = to_bytes(get_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let get_payload: Value = serde_json::from_slice(&get_body).unwrap();
        assert_eq!(get_payload["data"]["status"], "disabled");

        let enable_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/channel/tag/enabled")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({ "tag": "fallback" }).to_string(),
            ))
            .unwrap();
        let enable_response = app.clone().oneshot(enable_request).await.unwrap();
        assert_eq!(enable_response.status(), StatusCode::OK);

        let get_request = axum::http::Request::builder()
            .uri("/api/channel/2")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let get_response = app.oneshot(get_request).await.unwrap();
        let get_body = to_bytes(get_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let get_payload: Value = serde_json::from_slice(&get_body).unwrap();
        assert_eq!(get_payload["data"]["status"], "enabled");
    }

    #[tokio::test]
    async fn channel_tag_edit_route_updates_matching_channels() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        let app = crate::router_with_state(state);

        let edit_request = axum::http::Request::builder()
            .method("PUT")
            .uri("/api/channel/tag")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "tag": "fallback",
                    "new_tag": "fallback-v2",
                    "priority": 42,
                    "weight": 12,
                    "models": "claude-3-7-sonnet,claude-3-5-haiku",
                    "groups": "ops",
                    "model_mapping": "{\"claude-3-5-haiku\":\"claude-3-5-haiku-20241022\"}",
                    "param_override": "{\"temperature\":0.1}",
                    "header_override": "{\"x-env\":\"ops\"}"
                })
                .to_string(),
            ))
            .unwrap();
        let edit_response = app.clone().oneshot(edit_request).await.unwrap();
        assert_eq!(edit_response.status(), StatusCode::OK);

        let get_request = axum::http::Request::builder()
            .uri("/api/channel/2")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let get_response = app.oneshot(get_request).await.unwrap();
        let get_body = to_bytes(get_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let get_payload: Value = serde_json::from_slice(&get_body).unwrap();
        assert_eq!(get_payload["data"]["tag"], "fallback-v2");
        assert_eq!(get_payload["data"]["priority"], 42);
        assert_eq!(get_payload["data"]["weight"], 12);
        assert_eq!(get_payload["data"]["group"], "ops");
        assert_eq!(
            get_payload["data"]["models"],
            serde_json::json!(["claude-3-7-sonnet", "claude-3-5-haiku"])
        );
        assert_eq!(
            get_payload["data"]["model_mapping"],
            "{\"claude-3-5-haiku\":\"claude-3-5-haiku-20241022\"}"
        );
        assert_eq!(
            get_payload["data"]["param_override"],
            "{\"temperature\":0.1}"
        );
        assert_eq!(
            get_payload["data"]["header_override"],
            "{\"x-env\":\"ops\"}"
        );
    }

    #[tokio::test]
    async fn channel_tag_edit_route_rejects_invalid_json_fields() {
        let app = crate::router_with_state(AdminState::with_db(infra_db::DbPools::default()));

        let request = axum::http::Request::builder()
            .method("PUT")
            .uri("/api/channel/tag")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "tag": "fallback",
                    "param_override": "{bad"
                })
                .to_string(),
            ))
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn channel_batch_tag_route_updates_selected_channels() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        let app = crate::router_with_state(state);

        let batch_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/channel/batch/tag")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "ids": [1, 2],
                    "tag": "batch-tagged"
                })
                .to_string(),
            ))
            .unwrap();
        let batch_response = app.clone().oneshot(batch_request).await.unwrap();
        assert_eq!(batch_response.status(), StatusCode::OK);

        let get_first = axum::http::Request::builder()
            .uri("/api/channel/1")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let get_first_response = app.clone().oneshot(get_first).await.unwrap();
        let get_first_body = to_bytes(get_first_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let get_first_payload: Value = serde_json::from_slice(&get_first_body).unwrap();
        assert_eq!(get_first_payload["data"]["tag"], "batch-tagged");

        let get_second = axum::http::Request::builder()
            .uri("/api/channel/2")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let get_second_response = app.oneshot(get_second).await.unwrap();
        let get_second_body = to_bytes(get_second_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let get_second_payload: Value = serde_json::from_slice(&get_second_body).unwrap();
        assert_eq!(get_second_payload["data"]["tag"], "batch-tagged");
    }

    #[tokio::test]
    async fn channel_fix_route_repairs_missing_test_model_membership() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        let mut channels: Vec<crate::repository::AdminChannelRecord> =
            crate::db_support::load_rows(
                state.db_pools.as_ref().unwrap(),
                crate::db_queries::ADMIN_CHANNELS_LIST_QUERY,
            )
            .unwrap();
        let channel = channels.iter_mut().find(|row| row.id == 1).unwrap();
        channel.models = vec!["gpt-4o".to_string()];
        crate::db_support::replace_rows(
            state.db_pools.as_ref().unwrap(),
            crate::db_queries::ADMIN_CHANNELS_LIST_QUERY,
            channels,
        )
        .unwrap();
        let app = crate::router_with_state(state);

        let fix_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/channel/fix")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let fix_response = app.clone().oneshot(fix_request).await.unwrap();
        assert_eq!(fix_response.status(), StatusCode::OK);
        let fix_body = to_bytes(fix_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let fix_payload: Value = serde_json::from_slice(&fix_body).unwrap();
        assert_eq!(fix_payload["data"]["success"], 1);
        assert_eq!(fix_payload["data"]["fails"], 0);

        let get_request = axum::http::Request::builder()
            .uri("/api/channel/1")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let get_response = app.oneshot(get_request).await.unwrap();
        let get_body = to_bytes(get_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let get_payload: Value = serde_json::from_slice(&get_body).unwrap();
        assert_eq!(
            get_payload["data"]["models"],
            serde_json::json!(["gpt-4.1", "gpt-4o"])
        );
    }

    #[tokio::test]
    async fn delete_disabled_channels_route_removes_non_enabled_channels() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        state
            .update_channel_with_audit(
                "root".into(),
                2,
                crate::repository::AdminChannelUpsert {
                    channel_type: 1,
                    name: "anthropic-fallback".into(),
                    key: "sk-channel-anthropic".into(),
                    test_model: "claude-3-7-sonnet".into(),
                    group: "fallback".into(),
                    status: "disabled".into(),
                    models: vec!["claude-3-7-sonnet".into()],
                    base_url: "https://api.anthropic.example".into(),
                    model_mapping: "{}".into(),
                    status_code_mapping: "{\"529\":503}".into(),
                    other_info: "{\"region\":\"fallback\"}".into(),
                    setting: "{\"proxy\":\"fallback\"}".into(),
                    settings: "{\"claude_beta_query\":false}".into(),
                    param_override: "{}".into(),
                    header_override: "{\"x-env\":\"fallback\"}".into(),
                    remark: "fallback channel".into(),
                    tag: "fallback".into(),
                    auto_ban: 1,
                    weight: 80,
                    priority: 5,
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        let mut channels: Vec<crate::repository::AdminChannelRecord> =
            crate::db_support::load_rows(
                state.db_pools.as_ref().unwrap(),
                crate::db_queries::ADMIN_CHANNELS_LIST_QUERY,
            )
            .unwrap();
        let channel = channels.iter_mut().find(|row| row.id == 2).unwrap();
        channel.status = "disabled".to_string();
        crate::db_support::replace_rows(
            state.db_pools.as_ref().unwrap(),
            crate::db_queries::ADMIN_CHANNELS_LIST_QUERY,
            channels,
        )
        .unwrap();
        let app = crate::router_with_state(state);

        let delete_request = axum::http::Request::builder()
            .method("DELETE")
            .uri("/api/channel/disabled")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let delete_response = app.clone().oneshot(delete_request).await.unwrap();
        assert_eq!(delete_response.status(), StatusCode::OK);
        let delete_body = to_bytes(delete_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let delete_payload: Value = serde_json::from_slice(&delete_body).unwrap();
        assert_eq!(delete_payload["data"]["deleted"], 1);

        let list_request = axum::http::Request::builder()
            .uri("/api/channel")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let list_response = app.oneshot(list_request).await.unwrap();
        let list_body = to_bytes(list_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let list_payload: Value = serde_json::from_slice(&list_body).unwrap();
        assert_eq!(list_payload["data"]["total"], 1);
    }

    #[tokio::test]
    async fn channel_fetch_models_endpoints_return_local_model_sets() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        let app = crate::router_with_state(state);

        let by_id_request = axum::http::Request::builder()
            .uri("/api/channel/fetch_models/1")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let by_id_response = app.clone().oneshot(by_id_request).await.unwrap();
        assert_eq!(by_id_response.status(), StatusCode::OK);
        let by_id_body = to_bytes(by_id_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let by_id_payload: Value = serde_json::from_slice(&by_id_body).unwrap();
        assert_json_fixture(
            &by_id_payload,
            include_str!("fixtures/channel_fetch_models_1.json"),
        );

        let generic_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/channel/fetch_models")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "base_url": "https://example.test",
                    "type": 0,
                    "key": "sk-ignored"
                })
                .to_string(),
            ))
            .unwrap();
        let generic_response = app.clone().oneshot(generic_request).await.unwrap();
        assert_eq!(generic_response.status(), StatusCode::OK);
        let generic_body = to_bytes(generic_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let generic_payload: Value = serde_json::from_slice(&generic_body).unwrap();
        assert_eq!(
            generic_payload["data"],
            serde_json::json!(["gpt-4.1", "claude-3-7-sonnet", "gemini-2.5-pro"])
        );

        let ollama_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/channel/fetch_models")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "base_url": "http://localhost:11434",
                    "type": 4,
                    "key": "ollama-key"
                })
                .to_string(),
            ))
            .unwrap();
        let ollama_response = app.clone().oneshot(ollama_request).await.unwrap();
        assert_eq!(ollama_response.status(), StatusCode::OK);
        let ollama_body = to_bytes(ollama_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let ollama_payload: Value = serde_json::from_slice(&ollama_body).unwrap();
        assert!(ollama_payload["data"].is_array());
        assert_eq!(ollama_payload["data"][0]["owned_by"], "ollama");
        assert!(ollama_payload["data"][0]["digest"].is_string());

        let ollama_state = AdminState::with_db(infra_db::DbPools::default());
        ollama_state
            .update_channel_with_audit(
                "root".into(),
                2,
                crate::repository::AdminChannelUpsert {
                    channel_type: 4,
                    name: "ollama-local".into(),
                    key: String::new(),
                    openai_organization: String::new(),
                    test_model: "llama3.2".into(),
                    group: "default".into(),
                    status: "enabled".into(),
                    models: vec!["llama3.2".into()],
                    weight: 1,
                    priority: 1,
                    base_url: "http://localhost:11434".into(),
                    model_mapping: "{}".into(),
                    status_code_mapping: "{}".into(),
                    other_info: "{}".into(),
                    setting: "{}".into(),
                    settings: "{}".into(),
                    channel_info: serde_json::json!({
                        "ollama_base_url": "http://localhost:11434",
                        "ollama_version": "0.5.7-local",
                        "ollama_server_status": "online",
                        "ollama_last_sync_at": 1710000000,
                        "ollama_models": [{
                            "id": "llama3.2",
                            "owned_by": "ollama",
                            "digest": "sha256:llama32",
                            "size": 4294967296i64
                        }]
                    }),
                    param_override: "{}".into(),
                    header_override: "{}".into(),
                    remark: "ollama".into(),
                    tag: "ollama".into(),
                    auto_ban: 1,
                },
            )
            .await
            .unwrap();
        let ollama_app = crate::router_with_state(ollama_state);

        let ollama_by_id_request = axum::http::Request::builder()
            .uri("/api/channel/fetch_models/2")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let ollama_by_id_response = ollama_app.oneshot(ollama_by_id_request).await.unwrap();
        assert_eq!(ollama_by_id_response.status(), StatusCode::OK);
        let ollama_by_id_body = to_bytes(ollama_by_id_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let ollama_by_id_payload: Value = serde_json::from_slice(&ollama_by_id_body).unwrap();
        assert!(ollama_by_id_payload["data"].is_array());
        assert_eq!(ollama_by_id_payload["data"][0]["owned_by"], "ollama");
        assert!(ollama_by_id_payload["data"][0]["digest"].is_string());
    }

    #[tokio::test]
    async fn usage_token_endpoint_returns_credit_summary_or_unauthorized() {
        let app = crate::router();

        let request = axum::http::Request::builder()
            .uri("/usage/token")
            .header("authorization", "Bearer sk-default")
            .header("x-forwarded-for", "127.0.0.1")
            .body(Body::empty())
            .unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_json_fixture(&payload, include_str!("fixtures/usage_token_default.json"));

        let missing_header_request = axum::http::Request::builder()
            .uri("/usage/token")
            .body(Body::empty())
            .unwrap();
        let missing_header_response = app.clone().oneshot(missing_header_request).await.unwrap();
        assert_eq!(missing_header_response.status(), StatusCode::UNAUTHORIZED);

        let invalid_header_request = axum::http::Request::builder()
            .uri("/usage/token")
            .header("authorization", "Token nope")
            .body(Body::empty())
            .unwrap();
        let invalid_header_response = app.clone().oneshot(invalid_header_request).await.unwrap();
        assert_eq!(invalid_header_response.status(), StatusCode::UNAUTHORIZED);

        let forbidden_ip_request = axum::http::Request::builder()
            .uri("/usage/token")
            .header("authorization", "Bearer sk-default")
            .header("x-forwarded-for", "10.0.0.2")
            .body(Body::empty())
            .unwrap();
        let forbidden_ip_response = app.oneshot(forbidden_ip_request).await.unwrap();
        assert_eq!(forbidden_ip_response.status(), StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn log_stat_endpoints_return_aggregated_quota_rpm_and_tpm() {
        let app = crate::router();

        let admin_request = axum::http::Request::builder()
            .uri("/api/log/stat?username=root")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let admin_response = app.clone().oneshot(admin_request).await.unwrap();
        assert_eq!(admin_response.status(), StatusCode::OK);
        let admin_body = to_bytes(admin_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let admin_payload: Value = serde_json::from_slice(&admin_body).unwrap();
        assert_json_fixture(&admin_payload, include_str!("fixtures/log_stat_root.json"));

        let self_request = axum::http::Request::builder()
            .uri("/api/log/self/stat?model_name=gpt")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let self_response = app.oneshot(self_request).await.unwrap();
        assert_eq!(self_response.status(), StatusCode::OK);
        let self_body = to_bytes(self_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let self_payload: Value = serde_json::from_slice(&self_body).unwrap();
        assert_json_fixture(
            &self_payload,
            include_str!("fixtures/log_self_stat_gpt.json"),
        );
    }

    #[tokio::test]
    async fn channel_affinity_usage_cache_endpoint_returns_go_style_shape() {
        let app = crate::router();

        let request = axum::http::Request::builder()
            .uri("/api/log/channel_affinity_usage_cache?rule_name=claude-cache&using_group=fallback&key_fp=fp_123")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"]["rule_name"], "claude-cache");
        assert_eq!(payload["data"]["using_group"], "fallback");
        assert_eq!(payload["data"]["key_fp"], "fp_123");
        assert_eq!(
            payload["data"]["cached_token_rate_mode"],
            "cached_over_prompt_plus_cached"
        );
        assert_eq!(payload["data"]["hit"], 1);
        assert_eq!(payload["data"]["total_tokens"], 18);

        let missing_request = axum::http::Request::builder()
            .uri("/api/log/channel_affinity_usage_cache?rule_name=missing-only")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let missing_response = app.oneshot(missing_request).await.unwrap();
        assert_eq!(missing_response.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn delete_history_logs_removes_rows_up_to_target_timestamp() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        let app = crate::router_with_state(state);

        let delete_request = axum::http::Request::builder()
            .method("DELETE")
            .uri("/api/log?target_timestamp=1710000000")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let delete_response = app.clone().oneshot(delete_request).await.unwrap();
        assert_eq!(delete_response.status(), StatusCode::OK);
        let delete_body = to_bytes(delete_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let delete_payload: Value = serde_json::from_slice(&delete_body).unwrap();
        assert_eq!(delete_payload["data"], 1);

        let list_request = axum::http::Request::builder()
            .uri("/api/log")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let list_response = app.oneshot(list_request).await.unwrap();
        let list_body = to_bytes(list_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let list_payload: Value = serde_json::from_slice(&list_body).unwrap();
        assert_eq!(list_payload["data"]["total"], 1);
        assert_eq!(list_payload["data"]["items"][0]["request_id"], "req-log-2");
    }

    #[tokio::test]
    async fn deprecated_log_search_endpoints_return_explicit_deprecated_message() {
        let app = crate::router();

        let admin_request = axum::http::Request::builder()
            .uri("/api/log/search")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let admin_response = app.clone().oneshot(admin_request).await.unwrap();
        assert_eq!(admin_response.status(), StatusCode::OK);
        let admin_body = to_bytes(admin_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let admin_payload: Value = serde_json::from_slice(&admin_body).unwrap();
        assert_eq!(admin_payload["success"], false);

        let self_request = axum::http::Request::builder()
            .uri("/api/log/self/search")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let self_response = app.oneshot(self_request).await.unwrap();
        assert_eq!(self_response.status(), StatusCode::OK);
        let self_body = to_bytes(self_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let self_payload: Value = serde_json::from_slice(&self_body).unwrap();
        assert_eq!(self_payload["success"], false);
    }

    #[tokio::test]
    async fn log_self_endpoint_returns_session_scoped_logs() {
        let app = crate::router();
        let request = axum::http::Request::builder()
            .uri("/api/log/self?model_name=claude&page=0&page_size=1")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"]["total"], 1);
        assert_eq!(payload["data"]["items"][0]["request_id"], "req-log-2");
        assert_eq!(payload["data"]["items"][0]["user"], "root");
    }

    #[tokio::test]
    async fn log_list_supports_go_style_page_query_and_new_fields() {
        let app = crate::router();
        let request = axum::http::Request::builder()
            .uri("/api/log?p=1&page_size=1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"]["page"], 1);
        assert_eq!(payload["data"]["page_size"], 1);
        assert_eq!(payload["data"]["total"], 2);
        assert_eq!(
            payload["data"]["items"][0]["channel_name"],
            "OpenAI Primary"
        );
        assert_eq!(payload["data"]["items"][0]["ip"], "127.0.0.1");
    }

    #[tokio::test]
    async fn log_token_endpoint_returns_token_scoped_logs_or_bad_request() {
        let app = crate::router();

        let request = axum::http::Request::builder()
            .uri("/api/log/token")
            .header("authorization", "Bearer sk-fallback")
            .body(Body::empty())
            .unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"][0]["token_id"], 2);
        assert_eq!(payload["data"][0]["request_id"], "req-log-2");

        let invalid_request = axum::http::Request::builder()
            .uri("/api/log/token")
            .body(Body::empty())
            .unwrap();
        let invalid_response = app.oneshot(invalid_request).await.unwrap();
        assert_eq!(invalid_response.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn quota_data_endpoints_return_hour_bucket_aggregates() {
        let app = crate::router();

        let self_request = axum::http::Request::builder()
            .uri("/api/data/self?start_timestamp=1709990000&end_timestamp=1710003600")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let self_response = app.clone().oneshot(self_request).await.unwrap();
        assert_eq!(self_response.status(), StatusCode::OK);
        let self_body = to_bytes(self_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let self_payload: Value = serde_json::from_slice(&self_body).unwrap();
        assert_json_fixture(&self_payload, include_str!("fixtures/data_self_root.json"));

        let admin_request = axum::http::Request::builder()
            .uri("/api/data?username=root&start_timestamp=1709990000&end_timestamp=1710003600")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let admin_response = app.clone().oneshot(admin_request).await.unwrap();
        assert_eq!(admin_response.status(), StatusCode::OK);
        let admin_body = to_bytes(admin_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let admin_payload: Value = serde_json::from_slice(&admin_body).unwrap();
        assert_json_fixture(
            &admin_payload,
            include_str!("fixtures/data_admin_root.json"),
        );

        let too_wide_request = axum::http::Request::builder()
            .uri("/api/data/self?start_timestamp=0&end_timestamp=3000000")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let too_wide_response = app.oneshot(too_wide_request).await.unwrap();
        assert_eq!(too_wide_response.status(), StatusCode::BAD_REQUEST);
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
        let response = app.clone().oneshot(request).await.unwrap();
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
        let response = app.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"]["active"], true);
        assert_eq!(payload["data"]["plan"]["name"], "basic");
    }

    #[tokio::test]
    async fn expired_subscription_is_not_returned_as_active_self_subscription() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        state
            .replace_options_with_audit(
                "root".into(),
                state.option_repo.list_options().await.unwrap(),
                "noop".into(),
            )
            .await
            .unwrap();
        state
            .run_transaction(|executor| {
                executor.mutate_rows_as_for::<domain_subscription::UserSubscription, _, _>(
                    crate::db_queries::ADMIN_USER_SUBSCRIPTIONS_LIST_QUERY,
                    |rows| {
                        if let Some(item) = rows.iter_mut().find(|row| row.user_id == 1000) {
                            item.start_time = 10;
                            item.end_time = Some(20);
                        }
                        Ok(())
                    },
                )?;
                Ok(())
            })
            .await
            .unwrap();

        let app = crate::router_with_state(state);
        let request = axum::http::Request::builder()
            .uri("/api/user/self/subscription")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert!(payload["data"].is_null());
    }

    #[tokio::test]
    async fn user_self_subscription_plans_endpoint_returns_expected_shape() {
        let app = crate::router();
        let request = axum::http::Request::builder()
            .uri("/api/user/self/subscription/plans")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"]["plans"][0]["name"], "basic");
        assert_eq!(payload["data"]["plans"][0]["quota_amount"], 100);
        assert_eq!(payload["data"]["plans"][0]["price_amount"], 9.99);
        assert_eq!(payload["data"]["plans"][0]["currency"], "USD");
        assert_eq!(payload["data"]["plans"][0]["subtitle"], "Starter plan");
        assert_eq!(payload["data"]["plans"][0]["sort_order"], 100);
        assert_eq!(payload["data"]["plans"][0]["max_purchase_per_user"], 1);
        assert_eq!(payload["data"]["plans"][0]["upgrade_group"], "default");
        assert_eq!(payload["data"]["plans"][0]["quota_reset_period"], "monthly");
        assert_eq!(payload["data"]["plans"][0]["quota_reset_custom_seconds"], 0);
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
        assert_eq!(payload["success"], true);
        assert_eq!(payload["data"]["require_2fa"], true);
    }

    #[tokio::test]
    async fn login_two_fa_and_passkey_login_routes_return_local_compat_shapes() {
        let app = crate::router();

        let password_login_request = axum::http::Request::builder()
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
        let password_login_response = app.clone().oneshot(password_login_request).await.unwrap();
        assert_eq!(password_login_response.status(), StatusCode::OK);

        let two_fa_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/login/2fa")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "code": "123456"
                })
                .to_string(),
            ))
            .unwrap();
        let two_fa_response = app.clone().oneshot(two_fa_request).await.unwrap();
        assert_eq!(two_fa_response.status(), StatusCode::OK);
        let two_fa_body = to_bytes(two_fa_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let two_fa_payload: Value = serde_json::from_slice(&two_fa_body).unwrap();
        assert_eq!(two_fa_payload["success"], true);
        assert_eq!(two_fa_payload["data"]["user"]["username"], "root");

        let missing_pending_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/login/2fa")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "code": "123456"
                })
                .to_string(),
            ))
            .unwrap();
        let missing_pending_response = app.clone().oneshot(missing_pending_request).await.unwrap();
        assert_eq!(missing_pending_response.status(), StatusCode::OK);
        let missing_pending_body = to_bytes(missing_pending_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let missing_pending_payload: Value = serde_json::from_slice(&missing_pending_body).unwrap();
        assert_eq!(missing_pending_payload["success"], false);

        let passkey_begin_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/passkey/login/begin")
            .body(Body::empty())
            .unwrap();
        let passkey_begin_response = app.clone().oneshot(passkey_begin_request).await.unwrap();
        assert_eq!(passkey_begin_response.status(), StatusCode::OK);
        let passkey_begin_body = to_bytes(passkey_begin_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let passkey_begin_payload: Value = serde_json::from_slice(&passkey_begin_body).unwrap();
        assert_eq!(passkey_begin_payload["success"], true);
        assert_eq!(
            passkey_begin_payload["data"]["options"]["challenge"],
            "local-passkey-challenge"
        );

        let passkey_finish_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/passkey/login/finish")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "id": "credential-id"
                })
                .to_string(),
            ))
            .unwrap();
        let passkey_finish_response = app.oneshot(passkey_finish_request).await.unwrap();
        assert_eq!(passkey_finish_response.status(), StatusCode::OK);
        let passkey_finish_body = to_bytes(passkey_finish_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let passkey_finish_payload: Value = serde_json::from_slice(&passkey_finish_body).unwrap();
        assert_eq!(passkey_finish_payload["success"], true);
        assert_eq!(passkey_finish_payload["data"]["user"]["username"], "root");
    }

    #[tokio::test]
    async fn passkey_register_and_verify_routes_return_local_compat_shapes() {
        let app = crate::router();

        let register_begin_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/passkey/register/begin")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let register_begin_response = app.clone().oneshot(register_begin_request).await.unwrap();
        assert_eq!(register_begin_response.status(), StatusCode::OK);
        let register_begin_body = to_bytes(register_begin_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let register_begin_payload: Value = serde_json::from_slice(&register_begin_body).unwrap();
        assert_eq!(register_begin_payload["success"], true);
        assert_eq!(
            register_begin_payload["data"]["options"]["challenge"],
            "local-passkey-register-challenge"
        );

        let register_finish_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/passkey/register/finish")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(serde_json::json!({"id":"cred"}).to_string()))
            .unwrap();
        let register_finish_response = app.clone().oneshot(register_finish_request).await.unwrap();
        assert_eq!(register_finish_response.status(), StatusCode::OK);

        let verify_begin_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/passkey/verify/begin")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let verify_begin_response = app.clone().oneshot(verify_begin_request).await.unwrap();
        assert_eq!(verify_begin_response.status(), StatusCode::OK);
        let verify_begin_body = to_bytes(verify_begin_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let verify_begin_payload: Value = serde_json::from_slice(&verify_begin_body).unwrap();
        assert_eq!(verify_begin_payload["success"], true);

        let verify_finish_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/passkey/verify/finish")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(serde_json::json!({"id":"cred"}).to_string()))
            .unwrap();
        let verify_finish_response = app.oneshot(verify_finish_request).await.unwrap();
        assert_eq!(verify_finish_response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn universal_verify_route_supports_two_fa_and_passkey_methods() {
        let app = crate::router();

        let two_fa_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/verify")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "method": "2fa",
                    "code": "123456"
                })
                .to_string(),
            ))
            .unwrap();
        let two_fa_response = app.clone().oneshot(two_fa_request).await.unwrap();
        assert_eq!(two_fa_response.status(), StatusCode::OK);
        let two_fa_body = to_bytes(two_fa_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let two_fa_payload: Value = serde_json::from_slice(&two_fa_body).unwrap();
        assert_eq!(two_fa_payload["success"], true);
        assert_eq!(two_fa_payload["data"]["verified"], true);

        let missing_passkey_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/verify")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "method": "passkey"
                })
                .to_string(),
            ))
            .unwrap();
        let missing_passkey_response = app.clone().oneshot(missing_passkey_request).await.unwrap();
        assert_eq!(missing_passkey_response.status(), StatusCode::OK);
        let missing_passkey_body = to_bytes(missing_passkey_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let missing_passkey_payload: Value = serde_json::from_slice(&missing_passkey_body).unwrap();
        assert_eq!(missing_passkey_payload["success"], false);

        let passkey_ready_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/passkey/verify/finish")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(serde_json::json!({"id":"cred"}).to_string()))
            .unwrap();
        let passkey_ready_response = app.clone().oneshot(passkey_ready_request).await.unwrap();
        assert_eq!(passkey_ready_response.status(), StatusCode::OK);

        let passkey_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/verify")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "method": "passkey"
                })
                .to_string(),
            ))
            .unwrap();
        let passkey_response = app.clone().oneshot(passkey_request).await.unwrap();
        assert_eq!(passkey_response.status(), StatusCode::OK);
        let passkey_body = to_bytes(passkey_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let passkey_payload: Value = serde_json::from_slice(&passkey_body).unwrap();
        assert_eq!(passkey_payload["success"], true);
        assert_eq!(passkey_payload["data"]["verified"], true);

        let consumed_passkey_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/verify")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "method": "passkey"
                })
                .to_string(),
            ))
            .unwrap();
        let consumed_passkey_response = app.oneshot(consumed_passkey_request).await.unwrap();
        assert_eq!(consumed_passkey_response.status(), StatusCode::OK);
        let consumed_passkey_body = to_bytes(consumed_passkey_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let consumed_passkey_payload: Value =
            serde_json::from_slice(&consumed_passkey_body).unwrap();
        assert_eq!(consumed_passkey_payload["success"], false);
    }

    #[tokio::test]
    async fn oauth_routes_support_local_login_and_binding_flows() {
        let app = crate::router_with_state(AdminState::with_db(infra_db::DbPools::default()));

        let state_request = axum::http::Request::builder()
            .uri("/api/oauth/state?aff=AFFROOT")
            .body(Body::empty())
            .unwrap();
        let state_response = app.clone().oneshot(state_request).await.unwrap();
        assert_eq!(state_response.status(), StatusCode::OK);
        let state_body = to_bytes(state_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let state_payload: Value = serde_json::from_slice(&state_body).unwrap();
        assert!(
            state_payload["data"]
                .as_str()
                .unwrap()
                .starts_with("oauth-state-")
        );

        let oauth_request = axum::http::Request::builder()
            .uri(&format!(
                "/api/oauth/github?code=abc&state={}",
                state_payload["data"].as_str().unwrap()
            ))
            .body(Body::empty())
            .unwrap();
        let oauth_response = app.clone().oneshot(oauth_request).await.unwrap();
        assert_eq!(oauth_response.status(), StatusCode::OK);
        let oauth_body = to_bytes(oauth_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let oauth_payload: Value = serde_json::from_slice(&oauth_body).unwrap();
        assert_eq!(oauth_payload["success"], true);
        assert_eq!(oauth_payload["data"]["username"], "root");

        let invalid_oauth_request = axum::http::Request::builder()
            .uri("/api/oauth/github?code=abc&state=oauth-state-local")
            .body(Body::empty())
            .unwrap();
        let invalid_oauth_response = app.clone().oneshot(invalid_oauth_request).await.unwrap();
        assert_eq!(invalid_oauth_response.status(), StatusCode::FORBIDDEN);

        let bind_state_request = axum::http::Request::builder()
            .uri("/api/oauth/state")
            .body(Body::empty())
            .unwrap();
        let bind_state_response = app.clone().oneshot(bind_state_request).await.unwrap();
        let bind_state_body = to_bytes(bind_state_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let bind_state_payload: Value = serde_json::from_slice(&bind_state_body).unwrap();
        let bind_oauth_request = axum::http::Request::builder()
            .uri(&format!(
                "/api/oauth/github?code=bind-code&state={}",
                bind_state_payload["data"].as_str().unwrap()
            ))
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let bind_oauth_response = app.clone().oneshot(bind_oauth_request).await.unwrap();
        assert_eq!(bind_oauth_response.status(), StatusCode::OK);
        let bind_oauth_body = to_bytes(bind_oauth_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let bind_oauth_payload: Value = serde_json::from_slice(&bind_oauth_body).unwrap();
        assert_eq!(bind_oauth_payload["data"]["bound"], true);
        assert_eq!(bind_oauth_payload["data"]["provider"], "github");

        let wechat_request = axum::http::Request::builder()
            .uri("/api/oauth/wechat?code=wx-code")
            .body(Body::empty())
            .unwrap();
        let wechat_response = app.clone().oneshot(wechat_request).await.unwrap();
        assert_eq!(wechat_response.status(), StatusCode::OK);

        let email_bind_request = axum::http::Request::builder()
            .uri("/api/oauth/email/bind?email=bind@example.com&code=1234")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let email_bind_response = app.clone().oneshot(email_bind_request).await.unwrap();
        assert_eq!(email_bind_response.status(), StatusCode::OK);

        let wechat_bind_request = axum::http::Request::builder()
            .uri("/api/oauth/wechat/bind?code=wx-bind")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let wechat_bind_response = app.clone().oneshot(wechat_bind_request).await.unwrap();
        assert_eq!(wechat_bind_response.status(), StatusCode::OK);

        let telegram_bind_request = axum::http::Request::builder()
            .uri("/api/oauth/telegram/bind?id=1&hash=abc")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let telegram_bind_response = app.oneshot(telegram_bind_request).await.unwrap();
        assert_eq!(telegram_bind_response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn public_misc_routes_support_content_pricing_and_reset_flows() {
        let app = crate::router_with_state(AdminState::with_db(infra_db::DbPools::default()));

        let agreement_request = axum::http::Request::builder()
            .uri("/api/user-agreement")
            .body(Body::empty())
            .unwrap();
        let agreement_response = app.clone().oneshot(agreement_request).await.unwrap();
        assert_eq!(agreement_response.status(), StatusCode::OK);

        let pricing_request = axum::http::Request::builder()
            .uri("/api/pricing")
            .body(Body::empty())
            .unwrap();
        let pricing_response = app.clone().oneshot(pricing_request).await.unwrap();
        assert_eq!(pricing_response.status(), StatusCode::OK);
        let pricing_body = to_bytes(pricing_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let pricing_payload: Value = serde_json::from_slice(&pricing_body).unwrap();
        assert!(pricing_payload["data"]["data"]["top_up_link"].is_string());

        let verification_request = axum::http::Request::builder()
            .uri("/api/verification?email=test@example.com")
            .body(Body::empty())
            .unwrap();
        let verification_response = app.clone().oneshot(verification_request).await.unwrap();
        assert_eq!(verification_response.status(), StatusCode::OK);

        let reset_mail_request = axum::http::Request::builder()
            .uri("/api/reset_password?email=test@example.com")
            .body(Body::empty())
            .unwrap();
        let reset_mail_response = app.clone().oneshot(reset_mail_request).await.unwrap();
        assert_eq!(reset_mail_response.status(), StatusCode::OK);

        let state_request = axum::http::Request::builder()
            .uri("/api/verification?email=test@example.com")
            .body(Body::empty())
            .unwrap();
        let _ = app.clone().oneshot(state_request).await.unwrap();

        let reset_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/reset")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "email": "test@example.com",
                    "token": "reset-invalid"
                })
                .to_string(),
            ))
            .unwrap();
        let reset_response = app.oneshot(reset_request).await.unwrap();
        assert_eq!(reset_response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn subscription_plans_endpoint_returns_expected_shape() {
        let app = crate::router();
        let request = axum::http::Request::builder()
            .uri("/api/subscription/plans")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"][0]["plan"]["title"], "basic");
        assert_eq!(payload["data"][0]["plan"]["total_amount"], 100);
        assert_eq!(payload["data"][0]["plan"]["price_amount"], 9.99);
        assert_eq!(payload["data"][0]["plan"]["subtitle"], "Starter plan");
        assert_eq!(payload["data"][0]["plan"]["quota_reset_period"], "monthly");
        assert_eq!(payload["data"][0]["plan"]["enabled"], true);
        assert_eq!(payload["data"][0]["plan"]["custom_seconds"], 0);
        assert_eq!(payload["data"][0]["plan"]["stripe_price_id"], "price_basic");
        assert_eq!(
            payload["data"][0]["plan"]["creem_product_id"],
            "creem_basic"
        );
        assert_eq!(payload["data"][0]["plan"]["created_at"], 1710000000);
    }

    #[tokio::test]
    async fn user_topup_endpoints_return_expected_shape() {
        let app = crate::router();

        let info_request = axum::http::Request::builder()
            .uri("/api/user/topup/info")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let info_response = app.clone().oneshot(info_request).await.unwrap();
        assert_eq!(info_response.status(), StatusCode::OK);
        let info_body = to_bytes(info_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let info_payload: Value = serde_json::from_slice(&info_body).unwrap();
        assert_eq!(info_payload["data"]["enable_online_topup"], true);
        assert_eq!(info_payload["data"]["enable_stripe_topup"], true);
        assert_eq!(info_payload["data"]["amount_options"][0], 10);
        assert_eq!(info_payload["data"]["discount"]["100"], 0.95);
        assert_eq!(info_payload["data"]["pay_methods"][0]["type"], "stripe");

        let history_request = axum::http::Request::builder()
            .uri("/api/user/topup/self")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let history_response = app.clone().oneshot(history_request).await.unwrap();
        assert_eq!(history_response.status(), StatusCode::OK);

        let create_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/topup")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "amount": 300,
                    "payment_method": "stripe"
                })
                .to_string(),
            ))
            .unwrap();
        let create_response = app.oneshot(create_request).await.unwrap();
        assert_eq!(create_response.status(), StatusCode::CREATED);
        let create_body = to_bytes(create_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let create_payload: Value = serde_json::from_slice(&create_body).unwrap();
        assert_eq!(create_payload["data"]["money"], 21.6);
    }

    #[tokio::test]
    async fn create_topup_validates_payment_method_and_min_topup() {
        let app = crate::router();
        let invalid_method_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/topup")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "amount": 300,
                    "payment_method": "unknown"
                })
                .to_string(),
            ))
            .unwrap();
        let invalid_method_response = app.clone().oneshot(invalid_method_request).await.unwrap();
        assert_eq!(
            invalid_method_response.status(),
            StatusCode::INTERNAL_SERVER_ERROR
        );

        let min_topup_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/topup")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "amount": 5,
                    "payment_method": "epay"
                })
                .to_string(),
            ))
            .unwrap();
        let min_topup_response = app.oneshot(min_topup_request).await.unwrap();
        assert_eq!(
            min_topup_response.status(),
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }

    #[tokio::test]
    async fn subscription_plan_rejects_unknown_upgrade_group() {
        let app = crate::router();
        let request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/subscription/plans")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "name": "bad-group-plan",
                    "subtitle": "Bad group",
                    "quota_amount": 100,
                    "price_amount": 9.99,
                    "currency": "USD",
                    "duration_unit": "month",
                    "duration_value": 1,
                    "sort_order": 1,
                    "max_purchase_per_user": 1,
                    "upgrade_group": "missing-group",
                    "status": "active"
                })
                .to_string(),
            ))
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn option_updates_change_topup_info_and_pricing() {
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
                        "Notice": "Rust rewrite bootstrap notice",
                        "SystemName": "new-api-rust",
                        "AboutTitle": "New API Rust",
                        "AboutDescription": "Compatibility-oriented backend rewrite bootstrap",
                        "Initialized": "true",
                        "TopupEnableOnline": "true",
                        "TopupEnableStripe": "true",
                        "TopupEnableCreem": "false",
                        "TopupEnableWaffo": "false",
                        "TopupMinTopup": "50",
                        "TopupStripeMinTopup": "2",
                        "TopupWaffoMinTopup": "3",
                        "TopupSupportedMethods": "stripe,epay",
                        "TopupAmountOptions": "[50,100]",
                        "TopupDiscount": "{\"100\":0.5}",
                        "TopupPayMethods": "[{\"name\":\"Stripe\",\"type\":\"stripe\",\"color\":\"purple\",\"min_topup\":2},{\"name\":\"Epay\",\"type\":\"epay\",\"color\":\"blue\",\"min_topup\":50}]"
                    }
                })
                .to_string(),
            ))
            .unwrap();
        let option_response = app.clone().oneshot(option_request).await.unwrap();
        assert_eq!(option_response.status(), StatusCode::OK);

        let info_request = axum::http::Request::builder()
            .uri("/api/user/topup/info")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let info_response = app.clone().oneshot(info_request).await.unwrap();
        assert_eq!(info_response.status(), StatusCode::OK);
        let info_body = to_bytes(info_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let info_payload: Value = serde_json::from_slice(&info_body).unwrap();
        assert_eq!(info_payload["data"]["min_topup"], 50);
        assert_eq!(info_payload["data"]["stripe_min_topup"], 2);
        assert_eq!(info_payload["data"]["amount_options"][0], 50);
        assert_eq!(info_payload["data"]["pay_methods"][0]["color"], "purple");

        let create_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/topup")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "amount": 100,
                    "payment_method": "epay"
                })
                .to_string(),
            ))
            .unwrap();
        let create_response = app.oneshot(create_request).await.unwrap();
        assert_eq!(create_response.status(), StatusCode::CREATED);
        let create_body = to_bytes(create_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let create_payload: Value = serde_json::from_slice(&create_body).unwrap();
        assert_eq!(create_payload["data"]["money"], 3.65);
    }

    #[tokio::test]
    async fn go_style_topup_payment_aliases_return_frontend_compatible_shapes() {
        let app = crate::router();

        let amount_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/amount")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "amount": 100
                })
                .to_string(),
            ))
            .unwrap();
        let amount_response = app.clone().oneshot(amount_request).await.unwrap();
        assert_eq!(amount_response.status(), StatusCode::OK);
        let amount_body = to_bytes(amount_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let amount_payload: Value = serde_json::from_slice(&amount_body).unwrap();
        assert_eq!(amount_payload["message"], "success");
        assert_eq!(amount_payload["data"], "6.93");

        let stripe_amount_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/stripe/amount")
            .header("x-user-id", "2")
            .header("x-user-name", "admin")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "amount": 100
                })
                .to_string(),
            ))
            .unwrap();
        let stripe_amount_response = app.clone().oneshot(stripe_amount_request).await.unwrap();
        assert_eq!(stripe_amount_response.status(), StatusCode::OK);
        let stripe_amount_body = to_bytes(stripe_amount_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let stripe_amount_payload: Value = serde_json::from_slice(&stripe_amount_body).unwrap();
        assert_eq!(stripe_amount_payload["message"], "success");
        assert_eq!(stripe_amount_payload["data"], "7.60");

        let pay_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/pay")
            .header("x-user-id", "2")
            .header("x-user-name", "admin")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "amount": 100,
                    "payment_method": "epay"
                })
                .to_string(),
            ))
            .unwrap();
        let pay_response = app.clone().oneshot(pay_request).await.unwrap();
        assert_eq!(pay_response.status(), StatusCode::OK);
        let pay_body = to_bytes(pay_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let pay_payload: Value = serde_json::from_slice(&pay_body).unwrap();
        assert_eq!(pay_payload["message"], "success");
        assert_eq!(pay_payload["data"]["payment_method"], "epay");
        assert!(pay_payload["url"].as_str().unwrap().contains("/epay/"));

        let stripe_pay_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/stripe/pay")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "amount": 100,
                    "payment_method": "stripe"
                })
                .to_string(),
            ))
            .unwrap();
        let stripe_pay_response = app.clone().oneshot(stripe_pay_request).await.unwrap();
        assert_eq!(stripe_pay_response.status(), StatusCode::OK);
        let stripe_pay_body = to_bytes(stripe_pay_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let stripe_pay_payload: Value = serde_json::from_slice(&stripe_pay_body).unwrap();
        assert_eq!(stripe_pay_payload["message"], "success");
        assert!(
            stripe_pay_payload["data"]["pay_link"]
                .as_str()
                .unwrap()
                .contains("/stripe/")
        );
    }

    #[tokio::test]
    async fn public_platform_helper_routes_return_local_compat_shapes() {
        let app = crate::router();

        let ratio_request = axum::http::Request::builder()
            .uri("/api/ratio_config")
            .body(Body::empty())
            .unwrap();
        let ratio_response = app.clone().oneshot(ratio_request).await.unwrap();
        assert_eq!(ratio_response.status(), StatusCode::OK);
        let ratio_body = to_bytes(ratio_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let ratio_payload: Value = serde_json::from_slice(&ratio_body).unwrap();
        assert!(ratio_payload["data"]["model_ratio"].is_object());

        let uptime_request = axum::http::Request::builder()
            .uri("/api/uptime/status")
            .body(Body::empty())
            .unwrap();
        let uptime_response = app.clone().oneshot(uptime_request).await.unwrap();
        assert_eq!(uptime_response.status(), StatusCode::OK);
        let uptime_body = to_bytes(uptime_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let uptime_payload: Value = serde_json::from_slice(&uptime_body).unwrap();
        assert!(uptime_payload["data"].is_array());

        let status_test_request = axum::http::Request::builder()
            .uri("/api/status/test")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let status_test_response = app.oneshot(status_test_request).await.unwrap();
        assert_eq!(status_test_response.status(), StatusCode::OK);
        let status_test_body = to_bytes(status_test_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let status_test_payload: Value = serde_json::from_slice(&status_test_body).unwrap();
        assert_eq!(status_test_payload["message"], "Server is running");
        assert!(status_test_payload["http_stats"].is_object());
    }

    #[tokio::test]
    async fn register_route_supports_basic_go_style_self_signup_flow() {
        let app = crate::router();

        let register_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/register?turnstile=test-token")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "username": "new-user",
                    "password": "password123",
                    "password2": "password123",
                    "email": "new-user@example.com",
                    "verification_code": "verify-1",
                    "aff_code": "AFF123"
                })
                .to_string(),
            ))
            .unwrap();
        let register_response = app.clone().oneshot(register_request).await.unwrap();
        assert_eq!(register_response.status(), StatusCode::OK);
        let register_body = to_bytes(register_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let register_payload: Value = serde_json::from_slice(&register_body).unwrap();
        assert_eq!(register_payload["success"], true);
        assert_eq!(register_payload["message"], "");

        let login_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/login")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "username": "new-user",
                    "password": "password123"
                })
                .to_string(),
            ))
            .unwrap();
        let login_response = app.oneshot(login_request).await.unwrap();
        assert_eq!(login_response.status(), StatusCode::OK);
        let login_body = to_bytes(login_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let login_payload: Value = serde_json::from_slice(&login_body).unwrap();
        assert_eq!(login_payload["data"]["user"]["username"], "new-user");
    }

    #[tokio::test]
    async fn go_style_creem_topup_alias_returns_checkout_shape_when_enabled() {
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
                        "TopupEnableCreem": "true",
                        "TopupSupportedMethods": "stripe,epay,creem"
                    }
                })
                .to_string(),
            ))
            .unwrap();
        assert_eq!(
            app.clone().oneshot(option_request).await.unwrap().status(),
            StatusCode::OK
        );

        let request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/creem/pay")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "product_id": "starter",
                    "payment_method": "creem"
                })
                .to_string(),
            ))
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["message"], "success");
        assert!(
            payload["data"]["checkout_url"]
                .as_str()
                .unwrap()
                .contains("/creem/")
        );
        assert!(
            payload["data"]["order_id"]
                .as_str()
                .unwrap()
                .starts_with("topup-")
        );
    }

    #[tokio::test]
    async fn admin_topup_complete_endpoint_returns_expected_shape() {
        let app = crate::router();
        let request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/topup/complete")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "trade_no": "topup-1"
                })
                .to_string(),
            ))
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn topup_callback_completes_created_topup() {
        let app = crate::router();

        let create_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/topup")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "amount": 300,
                    "payment_method": "stripe"
                })
                .to_string(),
            ))
            .unwrap();
        let create_response = app.clone().oneshot(create_request).await.unwrap();
        assert_eq!(create_response.status(), StatusCode::CREATED);
        let create_body = to_bytes(create_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let create_payload: Value = serde_json::from_slice(&create_body).unwrap();
        let trade_no = create_payload["data"]["trade_no"]
            .as_str()
            .unwrap()
            .to_string();

        let callback_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/topup/callback")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "trade_no": trade_no,
                    "status": "success"
                })
                .to_string(),
            ))
            .unwrap();
        let callback_response = app.clone().oneshot(callback_request).await.unwrap();
        assert_eq!(callback_response.status(), StatusCode::OK);

        let history_request = axum::http::Request::builder()
            .uri("/api/user/topup/self")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let history_response = app.oneshot(history_request).await.unwrap();
        assert_eq!(history_response.status(), StatusCode::OK);
        let history_body = to_bytes(history_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let history_payload: Value = serde_json::from_slice(&history_body).unwrap();
        assert!(
            history_payload["data"]["items"]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item["status"] == "success")
        );
        let completed = history_payload["data"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["trade_no"] == trade_no)
            .unwrap();
        assert!(completed["create_time"].as_i64().unwrap() > 0);
        assert!(completed["complete_time"].as_i64().unwrap() > 0);
    }

    #[tokio::test]
    async fn epay_notify_alias_and_waffo_pay_route_match_go_style_entry_points() {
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
                        "TopupEnableWaffo": "true",
                        "TopupWaffoMinTopup": "3"
                    }
                })
                .to_string(),
            ))
            .unwrap();
        assert_eq!(
            app.clone().oneshot(option_request).await.unwrap().status(),
            StatusCode::OK
        );

        let create_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/topup")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "amount": 300,
                    "payment_method": "epay"
                })
                .to_string(),
            ))
            .unwrap();
        let create_response = app.clone().oneshot(create_request).await.unwrap();
        assert_eq!(create_response.status(), StatusCode::CREATED);
        let create_body = to_bytes(create_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let create_payload: Value = serde_json::from_slice(&create_body).unwrap();
        let trade_no = create_payload["data"]["trade_no"].as_str().unwrap();

        let epay_notify_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/epay/notify")
            .header("content-type", "application/x-www-form-urlencoded")
            .body(Body::from(format!(
                "out_trade_no={trade_no}&trade_status=TRADE_SUCCESS"
            )))
            .unwrap();
        let epay_notify_response = app.clone().oneshot(epay_notify_request).await.unwrap();
        assert_eq!(epay_notify_response.status(), StatusCode::OK);
        let epay_notify_body = to_bytes(epay_notify_response.into_body(), usize::MAX)
            .await
            .unwrap();
        assert_eq!(std::str::from_utf8(&epay_notify_body).unwrap(), "success");

        let waffo_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/waffo/pay")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "amount": 10,
                    "pay_method_index": 0
                })
                .to_string(),
            ))
            .unwrap();
        let waffo_response = app.oneshot(waffo_request).await.unwrap();
        assert_eq!(waffo_response.status(), StatusCode::OK);
        let waffo_body = to_bytes(waffo_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let waffo_payload: Value = serde_json::from_slice(&waffo_body).unwrap();
        assert_eq!(waffo_payload["message"], "success");
        assert!(
            waffo_payload["data"]["payment_url"]
                .as_str()
                .unwrap()
                .contains("/waffo/")
        );
    }

    #[tokio::test]
    async fn user_topup_history_supports_status_filter() {
        let app = crate::router();
        let request = axum::http::Request::builder()
            .uri("/api/user/topup/self?status=success")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert!(
            payload["data"]["items"]
                .as_array()
                .unwrap()
                .iter()
                .all(|item| item["status"] == "success")
        );
    }

    #[tokio::test]
    async fn user_topup_history_supports_keyword_filter() {
        let app = crate::router();
        let request = axum::http::Request::builder()
            .uri("/api/user/topup/self?keyword=topup-1")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"]["total"], 1);
        assert_eq!(payload["data"]["items"][0]["trade_no"], "topup-1");
    }

    #[tokio::test]
    async fn user_topup_history_supports_pagination_metadata() {
        let app = crate::router();

        let create_first = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/topup")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "amount": 300,
                    "payment_method": "stripe"
                })
                .to_string(),
            ))
            .unwrap();
        let create_second = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/topup")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "amount": 400,
                    "payment_method": "stripe"
                })
                .to_string(),
            ))
            .unwrap();
        assert_eq!(
            app.clone().oneshot(create_first).await.unwrap().status(),
            StatusCode::CREATED
        );
        assert_eq!(
            app.clone().oneshot(create_second).await.unwrap().status(),
            StatusCode::CREATED
        );

        let request = axum::http::Request::builder()
            .uri("/api/user/topup/self?page=0&page_size=1")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"]["page"], 0);
        assert_eq!(payload["data"]["page_size"], 1);
        assert_eq!(payload["data"]["items"].as_array().unwrap().len(), 1);
        assert!(payload["data"]["total"].as_u64().unwrap() >= 3);
    }

    #[tokio::test]
    async fn admin_topup_history_supports_keyword_filter_and_detail() {
        let app = crate::router();
        let list_request = axum::http::Request::builder()
            .uri("/api/topup?keyword=topup-2")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let list_response = app.clone().oneshot(list_request).await.unwrap();
        assert_eq!(list_response.status(), StatusCode::OK);
        let list_body = to_bytes(list_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let list_payload: Value = serde_json::from_slice(&list_body).unwrap();
        assert_eq!(list_payload["data"]["total"], 1);
        assert_eq!(list_payload["data"]["items"][0]["trade_no"], "topup-2");

        let detail_request = axum::http::Request::builder()
            .uri("/api/topup/topup-1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let detail_response = app.clone().oneshot(detail_request).await.unwrap();
        assert_eq!(detail_response.status(), StatusCode::OK);
        let detail_body = to_bytes(detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let detail_payload: Value = serde_json::from_slice(&detail_body).unwrap();
        assert_eq!(detail_payload["data"]["trade_no"], "topup-1");
        assert_eq!(detail_payload["data"]["status"], "success");
    }

    #[tokio::test]
    async fn admin_topup_history_supports_pagination() {
        let app = crate::router();
        let request = axum::http::Request::builder()
            .uri("/api/topup?page=0&page_size=1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"]["page"], 0);
        assert_eq!(payload["data"]["page_size"], 1);
        assert_eq!(payload["data"]["items"].as_array().unwrap().len(), 1);
        assert!(payload["data"]["total"].as_u64().unwrap() >= 2);
    }

    #[tokio::test]
    async fn topup_callback_can_mark_topup_failed() {
        let app = crate::router();
        let request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/topup/callback")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "trade_no": "topup-2",
                    "status": "failed"
                })
                .to_string(),
            ))
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"]["status"], "failed");
        assert!(payload["data"]["complete_time"].as_i64().unwrap() > 0);
    }

    #[tokio::test]
    async fn repeated_topup_success_callback_does_not_double_credit_user() {
        let app = crate::router();

        let create_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/topup")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "amount": 300,
                    "payment_method": "stripe"
                })
                .to_string(),
            ))
            .unwrap();
        let create_response = app.clone().oneshot(create_request).await.unwrap();
        let create_body = to_bytes(create_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let create_payload: Value = serde_json::from_slice(&create_body).unwrap();
        let trade_no = create_payload["data"]["trade_no"]
            .as_str()
            .unwrap()
            .to_string();

        let callback_body = serde_json::json!({
            "trade_no": trade_no,
            "status": "success"
        })
        .to_string();

        let first_callback = axum::http::Request::builder()
            .method("POST")
            .uri("/api/topup/callback")
            .header("content-type", "application/json")
            .body(Body::from(callback_body.clone()))
            .unwrap();
        let second_callback = axum::http::Request::builder()
            .method("POST")
            .uri("/api/topup/callback")
            .header("content-type", "application/json")
            .body(Body::from(callback_body))
            .unwrap();
        let first_response = app.clone().oneshot(first_callback).await.unwrap();
        let second_response = app.clone().oneshot(second_callback).await.unwrap();
        assert_eq!(first_response.status(), StatusCode::OK);
        assert_eq!(second_response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn payment_webhook_routes_complete_local_topup_and_subscription_orders() {
        let app = crate::router();

        let topup_create_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/topup")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "amount": 300,
                    "payment_method": "stripe"
                })
                .to_string(),
            ))
            .unwrap();
        let topup_create_response = app.clone().oneshot(topup_create_request).await.unwrap();
        assert_eq!(topup_create_response.status(), StatusCode::CREATED);
        let topup_create_body = to_bytes(topup_create_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let topup_create_payload: Value = serde_json::from_slice(&topup_create_body).unwrap();
        let topup_trade_no = topup_create_payload["data"]["trade_no"].as_str().unwrap();

        let stripe_webhook_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/stripe/webhook")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "type": "checkout.session.completed",
                    "data": {
                        "object": {
                            "client_reference_id": topup_trade_no,
                            "status": "complete"
                        }
                    }
                })
                .to_string(),
            ))
            .unwrap();
        let stripe_webhook_response = app.clone().oneshot(stripe_webhook_request).await.unwrap();
        assert_eq!(stripe_webhook_response.status(), StatusCode::OK);

        let topup_history_request = axum::http::Request::builder()
            .uri("/api/user/topup/self")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let topup_history_response = app.clone().oneshot(topup_history_request).await.unwrap();
        let topup_history_body = to_bytes(topup_history_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let topup_history_payload: Value = serde_json::from_slice(&topup_history_body).unwrap();
        assert!(
            topup_history_payload["data"]["items"]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item["trade_no"] == topup_trade_no && item["status"] == "success")
        );

        let subscription_create_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/subscription/stripe/pay")
            .header("x-user-id", "2")
            .header("x-user-name", "admin")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(serde_json::json!({"plan_id": 1}).to_string()))
            .unwrap();
        let subscription_create_response = app
            .clone()
            .oneshot(subscription_create_request)
            .await
            .unwrap();
        assert_eq!(subscription_create_response.status(), StatusCode::OK);
        let subscription_create_body =
            to_bytes(subscription_create_response.into_body(), usize::MAX)
                .await
                .unwrap();
        let subscription_create_payload: Value =
            serde_json::from_slice(&subscription_create_body).unwrap();
        let subscription_trade_no = subscription_create_payload["data"]["trade_no"]
            .as_str()
            .unwrap();

        let creem_webhook_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/creem/webhook")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "eventType": "checkout.completed",
                    "object": {
                        "request_id": subscription_trade_no,
                        "status": "completed"
                    }
                })
                .to_string(),
            ))
            .unwrap();
        let creem_webhook_response = app.clone().oneshot(creem_webhook_request).await.unwrap();
        assert_eq!(creem_webhook_response.status(), StatusCode::OK);

        let subscription_orders_request = axum::http::Request::builder()
            .uri("/api/subscription/orders/self")
            .header("x-user-id", "2")
            .header("x-user-name", "admin")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let subscription_orders_response = app
            .clone()
            .oneshot(subscription_orders_request)
            .await
            .unwrap();
        let subscription_orders_body =
            to_bytes(subscription_orders_response.into_body(), usize::MAX)
                .await
                .unwrap();
        let subscription_orders_payload: Value =
            serde_json::from_slice(&subscription_orders_body).unwrap();
        assert!(
            subscription_orders_payload["data"]["items"]
                .as_array()
                .unwrap()
                .iter()
                .any(
                    |item| item["trade_no"] == subscription_trade_no && item["status"] == "success"
                )
        );
    }

    #[tokio::test]
    async fn subscription_payment_aliases_and_preference_alias_match_go_frontend_expectations() {
        let app = crate::router();

        let preference_request = axum::http::Request::builder()
            .method("PUT")
            .uri("/api/subscription/self/preference")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "billing_preference": "subscription_only"
                })
                .to_string(),
            ))
            .unwrap();
        let preference_response = app.clone().oneshot(preference_request).await.unwrap();
        assert_eq!(preference_response.status(), StatusCode::OK);
        let preference_body = to_bytes(preference_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let preference_payload: Value = serde_json::from_slice(&preference_body).unwrap();
        assert_eq!(
            preference_payload["data"]["billing_preference"],
            "subscription_only"
        );

        let stripe_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/subscription/stripe/pay")
            .header("x-user-id", "2")
            .header("x-user-name", "admin")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "plan_id": 1
                })
                .to_string(),
            ))
            .unwrap();
        let stripe_response = app.clone().oneshot(stripe_request).await.unwrap();
        assert_eq!(stripe_response.status(), StatusCode::OK);
        let stripe_body = to_bytes(stripe_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let stripe_payload: Value = serde_json::from_slice(&stripe_body).unwrap();
        assert_eq!(stripe_payload["message"], "success");
        assert!(
            stripe_payload["data"]["pay_link"]
                .as_str()
                .unwrap()
                .contains("/subscription/stripe/")
        );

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
                        "TopupEnableCreem": "true",
                        "TopupSupportedMethods": "stripe,epay,creem"
                    }
                })
                .to_string(),
            ))
            .unwrap();
        assert_eq!(
            app.clone().oneshot(option_request).await.unwrap().status(),
            StatusCode::OK
        );

        let creem_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/subscription/creem/pay")
            .header("x-user-id", "2")
            .header("x-user-name", "admin")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "plan_id": 1
                })
                .to_string(),
            ))
            .unwrap();
        let creem_response = app.oneshot(creem_request).await.unwrap();
        assert_eq!(creem_response.status(), StatusCode::OK);
        let creem_body = to_bytes(creem_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let creem_payload: Value = serde_json::from_slice(&creem_body).unwrap();
        assert_eq!(creem_payload["message"], "success");
        assert!(
            creem_payload["data"]["checkout_url"]
                .as_str()
                .unwrap()
                .contains("/subscription/creem/")
        );
    }

    #[tokio::test]
    async fn subscription_admin_plan_patch_toggles_enabled_status() {
        let app = crate::router();
        let request = axum::http::Request::builder()
            .method("PATCH")
            .uri("/api/subscription/admin/plans/1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "enabled": false
                })
                .to_string(),
            ))
            .unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["message"], "updated");
        assert_eq!(payload["data"]["status"], "disabled");

        let detail_request = axum::http::Request::builder()
            .uri("/api/subscription/admin/plans/1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let detail_response = app.oneshot(detail_request).await.unwrap();
        assert_eq!(detail_response.status(), StatusCode::OK);
        let detail_body = to_bytes(detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let detail_payload: Value = serde_json::from_slice(&detail_body).unwrap();
        assert_eq!(detail_payload["data"]["status"], "disabled");
    }

    #[tokio::test]
    async fn completed_topup_cannot_be_marked_failed() {
        let app = crate::router();
        let request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/topup/callback")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "trade_no": "topup-1",
                    "status": "failed"
                })
                .to_string(),
            ))
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    }

    #[tokio::test]
    async fn subscription_plan_detail_endpoint_returns_expected_shape() {
        let app = crate::router();
        let request = axum::http::Request::builder()
            .uri("/api/subscription/plans/1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"]["name"], "basic");
        assert_eq!(payload["data"]["quota_amount"], 100);
        assert_eq!(payload["data"]["custom_seconds"], 0);
        assert_eq!(payload["data"]["stripe_price_id"], "price_basic");
        assert_eq!(payload["data"]["creem_product_id"], "creem_basic");
    }

    #[tokio::test]
    async fn subscription_plan_create_and_update_endpoints_return_expected_shape() {
        let app = crate::router();
        let create_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/subscription/plans")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "plan": {
                        "title": "enterprise",
                        "subtitle": "Enterprise plan",
                        "total_amount": 5000,
                        "price_amount": 99.99,
                        "currency": "USD",
                        "duration_unit": "month",
                        "duration_value": 12,
                        "sort_order": 500,
                        "max_purchase_per_user": 3,
                        "upgrade_group": "default",
                        "quota_reset_period": "custom",
                        "quota_reset_custom_seconds": 3600,
                        "enabled": true,
                        "custom_seconds": 0,
                        "stripe_price_id": "price_enterprise",
                        "creem_product_id": "creem_enterprise"
                    }
                })
                .to_string(),
            ))
            .unwrap();
        let create_response = app.clone().oneshot(create_request).await.unwrap();
        assert_eq!(create_response.status(), StatusCode::CREATED);
        let create_body = to_bytes(create_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let create_payload: Value = serde_json::from_slice(&create_body).unwrap();
        assert_eq!(create_payload["data"]["price_amount"], 99.99);
        assert_eq!(create_payload["data"]["duration_value"], 12);
        assert_eq!(create_payload["data"]["subtitle"], "Enterprise plan");
        assert_eq!(create_payload["data"]["sort_order"], 500);
        assert_eq!(create_payload["data"]["max_purchase_per_user"], 3);
        assert_eq!(create_payload["data"]["upgrade_group"], "default");
        assert_eq!(create_payload["data"]["quota_reset_period"], "custom");
        assert_eq!(create_payload["data"]["quota_reset_custom_seconds"], 3600);
        assert!(create_payload["data"]["created_at"].as_i64().unwrap() > 0);
        assert!(create_payload["data"]["updated_at"].as_i64().unwrap() > 0);

        let update_request = axum::http::Request::builder()
            .method("PUT")
            .uri("/api/subscription/plans")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "plan": {
                        "id": 1,
                        "title": "basic-plus",
                        "subtitle": "Basic plus plan",
                        "total_amount": 200,
                        "price_amount": 19.99,
                        "currency": "USD",
                        "duration_unit": "month",
                        "duration_value": 2,
                        "sort_order": 200,
                        "max_purchase_per_user": 2,
                        "upgrade_group": "fallback",
                        "quota_reset_period": "weekly",
                        "quota_reset_custom_seconds": 0,
                        "enabled": true,
                        "custom_seconds": 0
                    }
                })
                .to_string(),
            ))
            .unwrap();
        let update_response = app.oneshot(update_request).await.unwrap();
        assert_eq!(update_response.status(), StatusCode::OK);
        let update_body = to_bytes(update_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let update_payload: Value = serde_json::from_slice(&update_body).unwrap();
        assert_eq!(update_payload["data"]["price_amount"], 19.99);
        assert_eq!(update_payload["data"]["duration_value"], 2);
        assert_eq!(update_payload["data"]["subtitle"], "Basic plus plan");
        assert_eq!(update_payload["data"]["sort_order"], 200);
        assert_eq!(update_payload["data"]["max_purchase_per_user"], 2);
        assert_eq!(update_payload["data"]["upgrade_group"], "fallback");
        assert_eq!(update_payload["data"]["quota_reset_period"], "weekly");
        assert_eq!(update_payload["data"]["created_at"], 1710000000);
        assert!(update_payload["data"]["updated_at"].as_i64().unwrap() > 0);
    }

    #[tokio::test]
    async fn model_sync_routes_support_local_missing_preview_and_sync() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        state
            .update_channel_with_audit(
                "root".into(),
                1,
                crate::repository::AdminChannelUpsert {
                    channel_type: 0,
                    name: "openai-primary".into(),
                    key: "sk-channel-openai".into(),
                    openai_organization: "org-openai-main".into(),
                    test_model: "gpt-4.1".into(),
                    group: "default".into(),
                    status: "enabled".into(),
                    models: vec!["gpt-4.1".into(), "gpt-4o-mini-local".into()],
                    weight: 100,
                    priority: 10,
                    base_url: "https://api.openai.example".into(),
                    model_mapping: "{}".into(),
                    status_code_mapping: "{}".into(),
                    other_info: "{}".into(),
                    setting: "{}".into(),
                    settings: "{}".into(),
                    channel_info: serde_json::json!({}),
                    param_override: "{}".into(),
                    header_override: "{}".into(),
                    remark: "primary".into(),
                    tag: "primary".into(),
                    auto_ban: 1,
                },
            )
            .await
            .unwrap();
        let app = crate::router_with_state(state);

        let missing_request = axum::http::Request::builder()
            .uri("/api/models/missing")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let missing_response = app.clone().oneshot(missing_request).await.unwrap();
        assert_eq!(missing_response.status(), StatusCode::OK);
        let missing_body = to_bytes(missing_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let missing_payload: Value = serde_json::from_slice(&missing_body).unwrap();
        assert_eq!(missing_payload["data"][0], "gpt-4o-mini-local");

        let preview_request = axum::http::Request::builder()
            .uri("/api/models/sync_upstream/preview")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let preview_response = app.clone().oneshot(preview_request).await.unwrap();
        assert_eq!(preview_response.status(), StatusCode::OK);
        let preview_body = to_bytes(preview_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let preview_payload: Value = serde_json::from_slice(&preview_body).unwrap();
        assert_eq!(preview_payload["data"]["missing"][0], "gpt-4o-mini-local");
        assert_eq!(preview_payload["data"]["conflicts"], serde_json::json!([]));

        let sync_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/models/sync_upstream")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(serde_json::json!({}).to_string()))
            .unwrap();
        let sync_response = app.clone().oneshot(sync_request).await.unwrap();
        assert_eq!(sync_response.status(), StatusCode::OK);
        let sync_body = to_bytes(sync_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let sync_payload: Value = serde_json::from_slice(&sync_body).unwrap();
        assert_eq!(sync_payload["data"]["created_models"], 1);

        let list_request = axum::http::Request::builder()
            .uri("/api/models?keyword=gpt-4o-mini-local")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let list_response = app.oneshot(list_request).await.unwrap();
        let list_body = to_bytes(list_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let list_payload: Value = serde_json::from_slice(&list_body).unwrap();
        assert_eq!(list_payload["data"]["total"], 1);
    }

    #[tokio::test]
    async fn performance_routes_return_local_compat_shapes() {
        let app = crate::router();

        let stats_request = axum::http::Request::builder()
            .uri("/api/performance/stats")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let stats_response = app.clone().oneshot(stats_request).await.unwrap();
        assert_eq!(stats_response.status(), StatusCode::OK);
        let stats_body = to_bytes(stats_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let stats_payload: Value = serde_json::from_slice(&stats_body).unwrap();
        assert_eq!(
            stats_payload["data"]["config"]["disk_cache_threshold_mb"],
            10
        );
        assert_eq!(stats_payload["data"]["cache_stats"]["disk_cache_hits"], 0);

        let clear_request = axum::http::Request::builder()
            .method("DELETE")
            .uri("/api/performance/disk_cache")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let clear_response = app.clone().oneshot(clear_request).await.unwrap();
        assert_eq!(clear_response.status(), StatusCode::OK);

        let reset_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/performance/reset_stats")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let reset_response = app.clone().oneshot(reset_request).await.unwrap();
        assert_eq!(reset_response.status(), StatusCode::OK);

        let gc_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/performance/gc")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let gc_response = app.oneshot(gc_request).await.unwrap();
        assert_eq!(gc_response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn ratio_sync_routes_return_local_compat_shapes() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        state
            .update_channel_with_audit(
                "root".into(),
                1,
                crate::repository::AdminChannelUpsert {
                    channel_type: 0,
                    name: "openai-primary".into(),
                    key: "sk-channel-openai".into(),
                    openai_organization: "org-openai-main".into(),
                    test_model: "gpt-4.1".into(),
                    group: "default".into(),
                    status: "enabled".into(),
                    models: vec!["gpt-4.1".into(), "gpt-4o-mini-local".into()],
                    weight: 100,
                    priority: 10,
                    base_url: "https://api.openai.example".into(),
                    model_mapping: "{}".into(),
                    status_code_mapping: "{}".into(),
                    other_info: "{}".into(),
                    setting: "{}".into(),
                    settings: "{}".into(),
                    channel_info: serde_json::json!({}),
                    param_override: "{}".into(),
                    header_override: "{}".into(),
                    remark: "primary".into(),
                    tag: "primary".into(),
                    auto_ban: 1,
                },
            )
            .await
            .unwrap();
        let app = crate::router_with_state(state);

        let channels_request = axum::http::Request::builder()
            .uri("/api/ratio_sync/channels")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let channels_response = app.clone().oneshot(channels_request).await.unwrap();
        assert_eq!(channels_response.status(), StatusCode::OK);
        let channels_body = to_bytes(channels_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let channels_payload: Value = serde_json::from_slice(&channels_body).unwrap();
        assert_eq!(channels_payload["data"][0]["id"], 1);
        assert_eq!(
            channels_payload["data"][0]["base_url"],
            "https://api.openai.example"
        );

        let fetch_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/ratio_sync/fetch")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "upstreams": [{
                        "id": 1,
                        "name": "openai-primary",
                        "base_url": "https://api.openai.example",
                        "endpoint": "/api/ratio_config"
                    }],
                    "timeout": 10
                })
                .to_string(),
            ))
            .unwrap();
        let fetch_response = app.clone().oneshot(fetch_request).await.unwrap();
        assert_eq!(fetch_response.status(), StatusCode::OK);
        let fetch_body = to_bytes(fetch_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let fetch_payload: Value = serde_json::from_slice(&fetch_body).unwrap();
        assert_eq!(fetch_payload["data"]["test_results"][0]["status"], "ok");
        assert!(fetch_payload["data"]["differences"]["gpt-4o-mini-local"].is_object());

        let forbidden_request = axum::http::Request::builder()
            .uri("/api/ratio_sync/channels")
            .header("x-user-id", "1")
            .header("x-user-name", "admin")
            .header("x-user-role", "admin")
            .body(Body::empty())
            .unwrap();
        let forbidden_response = app.oneshot(forbidden_request).await.unwrap();
        assert_eq!(forbidden_response.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn custom_oauth_provider_routes_support_root_crud_and_discovery() {
        let app = crate::router_with_state(AdminState::with_db(infra_db::DbPools::default()));

        let discovery_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/custom-oauth-provider/discovery")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "issuer_url": "https://git.example.com"
                })
                .to_string(),
            ))
            .unwrap();
        let discovery_response = app.clone().oneshot(discovery_request).await.unwrap();
        assert_eq!(discovery_response.status(), StatusCode::OK);
        let discovery_body = to_bytes(discovery_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let discovery_payload: Value = serde_json::from_slice(&discovery_body).unwrap();
        assert!(
            discovery_payload["data"]["well_known_url"]
                .as_str()
                .unwrap()
                .contains(".well-known/openid-configuration")
        );

        let create_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/custom-oauth-provider/")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "name": "GitLab SSO",
                    "slug": "gitlab-sso",
                    "enabled": true,
                    "client_id": "client-id",
                    "client_secret": "client-secret",
                    "authorization_endpoint": "https://git.example.com/oauth/authorize",
                    "token_endpoint": "https://git.example.com/oauth/token",
                    "user_info_endpoint": "https://git.example.com/oauth/userinfo"
                })
                .to_string(),
            ))
            .unwrap();
        let create_response = app.clone().oneshot(create_request).await.unwrap();
        assert_eq!(create_response.status(), StatusCode::OK);
        let create_body = to_bytes(create_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let create_payload: Value = serde_json::from_slice(&create_body).unwrap();
        assert_eq!(create_payload["data"]["slug"], "gitlab-sso");
        assert_eq!(create_payload["data"]["enabled"], true);

        let list_request = axum::http::Request::builder()
            .uri("/api/custom-oauth-provider/")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let list_response = app.clone().oneshot(list_request).await.unwrap();
        assert_eq!(list_response.status(), StatusCode::OK);
        let list_body = to_bytes(list_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let list_payload: Value = serde_json::from_slice(&list_body).unwrap();
        assert_eq!(list_payload["data"][0]["name"], "GitLab SSO");

        let update_request = axum::http::Request::builder()
            .method("PUT")
            .uri("/api/custom-oauth-provider/1")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "name": "GitLab SSO Updated",
                    "enabled": false
                })
                .to_string(),
            ))
            .unwrap();
        let update_response = app.clone().oneshot(update_request).await.unwrap();
        assert_eq!(update_response.status(), StatusCode::OK);

        let get_request = axum::http::Request::builder()
            .uri("/api/custom-oauth-provider/1")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let get_response = app.clone().oneshot(get_request).await.unwrap();
        let get_body = to_bytes(get_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let get_payload: Value = serde_json::from_slice(&get_body).unwrap();
        assert_eq!(get_payload["data"]["name"], "GitLab SSO Updated");
        assert_eq!(get_payload["data"]["enabled"], false);

        let delete_request = axum::http::Request::builder()
            .method("DELETE")
            .uri("/api/custom-oauth-provider/1")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let delete_response = app.clone().oneshot(delete_request).await.unwrap();
        assert_eq!(delete_response.status(), StatusCode::OK);

        let forbidden_request = axum::http::Request::builder()
            .uri("/api/custom-oauth-provider/")
            .header("x-user-id", "1")
            .header("x-user-name", "admin")
            .header("x-user-role", "admin")
            .body(Body::empty())
            .unwrap();
        let forbidden_response = app.oneshot(forbidden_request).await.unwrap();
        assert_eq!(forbidden_response.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn checkin_routes_support_status_and_daily_checkin_flow() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        let app = crate::router_with_state(state);

        let enable_option_request = axum::http::Request::builder()
            .method("PUT")
            .uri("/api/option")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "options": {
                        "checkin_setting.enabled": "true",
                        "checkin_setting.min_quota": "1000",
                        "checkin_setting.max_quota": "2000"
                    }
                })
                .to_string(),
            ))
            .unwrap();
        assert_eq!(
            app.clone()
                .oneshot(enable_option_request)
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );

        let status_request = axum::http::Request::builder()
            .uri("/api/status")
            .body(Body::empty())
            .unwrap();
        let status_response = app.clone().oneshot(status_request).await.unwrap();
        let status_body = to_bytes(status_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let status_payload: Value = serde_json::from_slice(&status_body).unwrap();
        assert_eq!(status_payload["data"]["checkin_enabled"], true);

        let get_request = axum::http::Request::builder()
            .uri("/api/user/checkin")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let get_response = app.clone().oneshot(get_request).await.unwrap();
        assert_eq!(get_response.status(), StatusCode::OK);
        let get_body = to_bytes(get_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let get_payload: Value = serde_json::from_slice(&get_body).unwrap();
        assert_eq!(get_payload["data"]["enabled"], true);
        assert_eq!(get_payload["data"]["stats"]["checked_in_today"], false);

        let post_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/checkin")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let post_response = app.clone().oneshot(post_request).await.unwrap();
        assert_eq!(post_response.status(), StatusCode::OK);
        let post_body = to_bytes(post_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let post_payload: Value = serde_json::from_slice(&post_body).unwrap();
        assert_eq!(post_payload["data"]["quota_awarded"], 1000);

        let get_after_request = axum::http::Request::builder()
            .uri("/api/user/checkin")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let get_after_response = app.clone().oneshot(get_after_request).await.unwrap();
        let get_after_body = to_bytes(get_after_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let get_after_payload: Value = serde_json::from_slice(&get_after_body).unwrap();
        assert_eq!(get_after_payload["data"]["stats"]["checked_in_today"], true);
        assert_eq!(get_after_payload["data"]["stats"]["total_checkins"], 1);

        let duplicate_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/user/checkin")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let duplicate_response = app.oneshot(duplicate_request).await.unwrap();
        let duplicate_body = to_bytes(duplicate_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let duplicate_payload: Value = serde_json::from_slice(&duplicate_body).unwrap();
        assert_eq!(duplicate_payload["success"], false);
    }

    #[tokio::test]
    async fn deployment_routes_support_local_admin_flow() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        let app = crate::router_with_state(state);

        let settings_request = axum::http::Request::builder()
            .uri("/api/deployments/settings")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let settings_response = app.clone().oneshot(settings_request).await.unwrap();
        assert_eq!(settings_response.status(), StatusCode::OK);
        let settings_body = to_bytes(settings_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let settings_payload: Value = serde_json::from_slice(&settings_body).unwrap();
        assert_eq!(settings_payload["data"]["provider"], "io.net");
        assert_eq!(settings_payload["data"]["enabled"], true);
        assert_eq!(settings_payload["data"]["configured"], true);
        assert_eq!(settings_payload["data"]["can_connect"], true);

        let test_connection_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/deployments/settings/test-connection")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({"api_key":"test-key"}).to_string(),
            ))
            .unwrap();
        let test_connection_response = app.clone().oneshot(test_connection_request).await.unwrap();
        assert_eq!(test_connection_response.status(), StatusCode::OK);
        let test_connection_body = to_bytes(test_connection_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let test_connection_payload: Value = serde_json::from_slice(&test_connection_body).unwrap();
        assert_eq!(test_connection_payload["data"]["provider"], "io.net");
        assert_eq!(test_connection_payload["data"]["validated"], true);
        assert_eq!(test_connection_payload["data"]["total_available"], 12);

        let stored_key_test_connection_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/deployments/test-connection")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from("{}"))
            .unwrap();
        let stored_key_test_connection_response = app
            .clone()
            .oneshot(stored_key_test_connection_request)
            .await
            .unwrap();
        assert_eq!(stored_key_test_connection_response.status(), StatusCode::OK);
        let stored_key_test_connection_body =
            to_bytes(stored_key_test_connection_response.into_body(), usize::MAX)
                .await
                .unwrap();
        let stored_key_test_connection_payload: Value =
            serde_json::from_slice(&stored_key_test_connection_body).unwrap();
        assert_eq!(
            stored_key_test_connection_payload["data"]["provider"],
            "io.net"
        );
        assert_eq!(
            stored_key_test_connection_payload["data"]["validated"],
            true
        );

        let create_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/deployments")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "resource_private_name": "io-gpt",
                    "container_name": "io-gpt-1",
                    "model_name": "gpt-4.1",
                    "provider": "io.net",
                    "hardware_id": "gpu-standard",
                    "location_ids": ["us", "sg"],
                    "gpus_per_container": 1,
                    "duration_hours": 2,
                    "container_config": {
                        "replica_count": 1,
                        "traffic_port": 11434,
                        "env_variables": {
                            "FOO": "bar"
                        },
                        "secret_env_variables": {
                            "OLLAMA_API_KEY": "secret-key"
                        },
                        "entrypoint": ["/bin/ollama"],
                        "args": ["serve"]
                    },
                    "registry_config": {
                        "image_url": "ollama/ollama:latest"
                    }
                })
                .to_string(),
            ))
            .unwrap();
        let create_response = app.clone().oneshot(create_request).await.unwrap();
        assert_eq!(create_response.status(), StatusCode::OK);
        let create_body = to_bytes(create_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let create_payload: Value = serde_json::from_slice(&create_body).unwrap();
        assert_eq!(create_payload["data"]["deployment_name"], "io-gpt");
        assert_eq!(create_payload["data"]["type"], "Container");
        assert!(create_payload["data"]["time_remaining"].is_string());
        assert_eq!(create_payload["data"]["deployment_id"], 1);
        assert_eq!(
            create_payload["data"]["message"],
            "Deployment created successfully"
        );

        let list_request = axum::http::Request::builder()
            .uri("/api/deployments?p=1&page_size=10")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let list_response = app.clone().oneshot(list_request).await.unwrap();
        assert_eq!(list_response.status(), StatusCode::OK);
        let list_body = to_bytes(list_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let list_payload: Value = serde_json::from_slice(&list_body).unwrap();
        assert_eq!(list_payload["data"]["total"], 1);
        assert_eq!(list_payload["data"]["items"][0]["type"], "Container");
        assert!(list_payload["data"]["items"][0]["time_remaining"].is_string());
        assert_eq!(list_payload["data"]["items"][0]["brand_name"], "io.net");
        assert_eq!(list_payload["data"]["status_counts"]["all"], 1);
        assert_eq!(
            list_payload["data"]["status_counts"]["deployment requested"],
            1
        );
        assert_eq!(list_payload["data"]["status_counts"]["running"], 0);
        assert_eq!(list_payload["data"]["status_counts"]["completed"], 0);

        let rename_request = axum::http::Request::builder()
            .method("PUT")
            .uri("/api/deployments/1/name")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({"name":"io-gpt-renamed"}).to_string(),
            ))
            .unwrap();
        let rename_response = app.clone().oneshot(rename_request).await.unwrap();
        assert_eq!(rename_response.status(), StatusCode::OK);
        let rename_body = to_bytes(rename_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let rename_payload: Value = serde_json::from_slice(&rename_body).unwrap();
        assert_eq!(rename_payload["data"]["deployment_name"], "io-gpt-renamed");
        assert_eq!(rename_payload["data"]["name"], "io-gpt-renamed");
        assert_eq!(rename_payload["data"]["message"], "deployment renamed");

        let check_name_request = axum::http::Request::builder()
            .uri("/api/deployments/check-name?name=io-gpt-renamed")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let check_name_response = app.clone().oneshot(check_name_request).await.unwrap();
        assert_eq!(check_name_response.status(), StatusCode::OK);
        let check_name_body = to_bytes(check_name_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let check_name_payload: Value = serde_json::from_slice(&check_name_body).unwrap();
        assert_eq!(check_name_payload["data"]["available"], false);
        assert_eq!(check_name_payload["data"]["name"], "io-gpt-renamed");

        let detail_request = axum::http::Request::builder()
            .uri("/api/deployments/1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let detail_response = app.clone().oneshot(detail_request).await.unwrap();
        let detail_body = to_bytes(detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let detail_payload: Value = serde_json::from_slice(&detail_body).unwrap();
        assert_eq!(detail_payload["data"]["deployment_name"], "io-gpt-renamed");
        assert_eq!(detail_payload["data"]["type"], "Container");
        assert_eq!(detail_payload["data"]["total_containers"], 1);
        assert!(detail_payload["data"]["started_at"].is_number());
        assert!(detail_payload["data"]["container_config"].is_object());
        assert_eq!(
            detail_payload["data"]["container_config"]["traffic_port"],
            11434
        );
        assert_eq!(
            detail_payload["data"]["container_config"]["env_variables"]["FOO"],
            "bar"
        );
        assert_eq!(
            detail_payload["data"]["hardware_info"]["hardware_id"],
            "gpu-standard"
        );
        assert_eq!(detail_payload["data"]["hardware_id"], "gpu-standard");
        assert_eq!(detail_payload["data"]["locations"][0]["id"], "us");

        let hardware_request = axum::http::Request::builder()
            .uri("/api/deployments/hardware-types")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let hardware_response = app.clone().oneshot(hardware_request).await.unwrap();
        assert_eq!(hardware_response.status(), StatusCode::OK);
        let hardware_body = to_bytes(hardware_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let hardware_payload: Value = serde_json::from_slice(&hardware_body).unwrap();
        assert!(hardware_payload["data"]["hardware_types"].is_array());
        assert_eq!(hardware_payload["data"]["total"], 2);
        assert_eq!(hardware_payload["data"]["total_available"], 11);

        let locations_request = axum::http::Request::builder()
            .uri("/api/deployments/locations")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let locations_response = app.clone().oneshot(locations_request).await.unwrap();
        assert_eq!(locations_response.status(), StatusCode::OK);
        let locations_body = to_bytes(locations_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let locations_payload: Value = serde_json::from_slice(&locations_body).unwrap();
        assert!(locations_payload["data"]["locations"].is_array());
        assert_eq!(locations_payload["data"]["total"], 2);
        assert_eq!(locations_payload["data"]["locations"][0]["available"], 7);

        let price_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/deployments/price-estimation")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({"duration_hours":2,"instance_count":2}).to_string(),
            ))
            .unwrap();
        let price_response = app.clone().oneshot(price_request).await.unwrap();
        let price_body = to_bytes(price_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let price_payload: Value = serde_json::from_slice(&price_body).unwrap();
        assert_eq!(price_payload["data"]["total_price"], 3.15);
        assert_eq!(price_payload["data"]["currency"], "USDC");
        assert!(price_payload["data"]["breakdown"].is_object());

        let config_update_request = axum::http::Request::builder()
            .method("PUT")
            .uri("/api/deployments/1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "image_url": "ghcr.io/acme/ollama-custom:latest",
                    "traffic_port": 8080,
                    "registry_username": "registry-user",
                    "registry_secret": "registry-secret",
                    "entrypoint": ["/app/start"],
                    "command": "serve",
                    "env_variables": {
                        "MODE": "prod"
                    },
                    "secret_env_variables": {
                        "API_KEY": "secret"
                    }
                })
                .to_string(),
            ))
            .unwrap();
        let config_update_response = app.clone().oneshot(config_update_request).await.unwrap();
        assert_eq!(config_update_response.status(), StatusCode::OK);
        let config_update_body = to_bytes(config_update_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let config_update_payload: Value = serde_json::from_slice(&config_update_body).unwrap();
        assert_eq!(config_update_payload["data"]["deployment_id"], 1);

        let updated_detail_request = axum::http::Request::builder()
            .uri("/api/deployments/1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let updated_detail_response = app.clone().oneshot(updated_detail_request).await.unwrap();
        let updated_detail_body = to_bytes(updated_detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let updated_detail_payload: Value = serde_json::from_slice(&updated_detail_body).unwrap();
        assert_eq!(
            updated_detail_payload["data"]["container_config"]["image_url"],
            "ghcr.io/acme/ollama-custom:latest"
        );
        assert_eq!(
            updated_detail_payload["data"]["container_config"]["traffic_port"],
            8080
        );
        assert_eq!(
            updated_detail_payload["data"]["container_config"]["registry_username"],
            "registry-user"
        );
        assert_eq!(
            updated_detail_payload["data"]["container_config"]["registry_secret"],
            "registry-secret"
        );
        assert_eq!(
            updated_detail_payload["data"]["container_config"]["entrypoint"][0],
            "/app/start"
        );
        assert_eq!(
            updated_detail_payload["data"]["container_config"]["env_variables"]["MODE"],
            "prod"
        );

        let delete_request = axum::http::Request::builder()
            .method("DELETE")
            .uri("/api/deployments/1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let delete_response = app.clone().oneshot(delete_request).await.unwrap();
        assert_eq!(delete_response.status(), StatusCode::OK);
        let delete_body = to_bytes(delete_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let delete_payload: Value = serde_json::from_slice(&delete_body).unwrap();
        assert_eq!(delete_payload["data"]["deleted"], true);

        let detail_after_delete_request = axum::http::Request::builder()
            .uri("/api/deployments/1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let detail_after_delete_response = app
            .clone()
            .oneshot(detail_after_delete_request)
            .await
            .unwrap();
        let detail_after_delete_body =
            to_bytes(detail_after_delete_response.into_body(), usize::MAX)
                .await
                .unwrap();
        let detail_after_delete_payload: Value =
            serde_json::from_slice(&detail_after_delete_body).unwrap();
        assert_eq!(
            detail_after_delete_payload["data"]["status"],
            "termination requested"
        );
        assert_eq!(
            detail_after_delete_payload["data"]["events"]
                .as_array()
                .unwrap()
                .last()
                .unwrap()["level"],
            "warn"
        );
    }

    #[tokio::test]
    async fn deployment_create_and_rename_reject_duplicate_names() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        let app = crate::router_with_state(state);

        let create_first = axum::http::Request::builder()
            .method("POST")
            .uri("/api/deployments")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "deployment_name": "duplicate-name",
                    "container_name": "dup-1",
                    "model_name": "gpt-4.1",
                    "provider": "io.net"
                })
                .to_string(),
            ))
            .unwrap();
        assert_eq!(
            app.clone().oneshot(create_first).await.unwrap().status(),
            StatusCode::OK
        );

        let create_second = axum::http::Request::builder()
            .method("POST")
            .uri("/api/deployments")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "deployment_name": "other-name",
                    "container_name": "dup-2",
                    "model_name": "gpt-4.1",
                    "provider": "io.net"
                })
                .to_string(),
            ))
            .unwrap();
        let create_second_response = app.clone().oneshot(create_second).await.unwrap();
        assert_eq!(create_second_response.status(), StatusCode::OK);

        let create_duplicate = axum::http::Request::builder()
            .method("POST")
            .uri("/api/deployments")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "deployment_name": "duplicate-name",
                    "container_name": "dup-3",
                    "model_name": "gpt-4.1",
                    "provider": "io.net"
                })
                .to_string(),
            ))
            .unwrap();
        let create_duplicate_response = app.clone().oneshot(create_duplicate).await.unwrap();
        assert_eq!(create_duplicate_response.status(), StatusCode::BAD_REQUEST);

        let rename_conflict = axum::http::Request::builder()
            .method("PUT")
            .uri("/api/deployments/1/name")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({"name":"other-name"}).to_string(),
            ))
            .unwrap();
        let rename_conflict_response = app.clone().oneshot(rename_conflict).await.unwrap();
        assert_eq!(rename_conflict_response.status(), StatusCode::BAD_REQUEST);

        let invalid_name_request = axum::http::Request::builder()
            .uri("/api/deployments/check-name?name=invalid%20name%21")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let invalid_name_response = app.clone().oneshot(invalid_name_request).await.unwrap();
        assert_eq!(invalid_name_response.status(), StatusCode::BAD_REQUEST);

        let invalid_create = axum::http::Request::builder()
            .method("POST")
            .uri("/api/deployments")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "deployment_name": "invalid name!",
                    "container_name": "dup-4",
                    "model_name": "gpt-4.1",
                    "provider": "io.net"
                })
                .to_string(),
            ))
            .unwrap();
        let invalid_create_response = app.oneshot(invalid_create).await.unwrap();
        assert_eq!(invalid_create_response.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn deployment_full_update_respects_name_validation_and_uniqueness() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        let app = crate::router_with_state(state);

        let create_first = axum::http::Request::builder()
            .method("POST")
            .uri("/api/deployments")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "deployment_name": "update-name-a",
                    "container_name": "update-a",
                    "model_name": "gpt-4.1",
                    "provider": "io.net"
                })
                .to_string(),
            ))
            .unwrap();
        let create_second = axum::http::Request::builder()
            .method("POST")
            .uri("/api/deployments")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "deployment_name": "update-name-b",
                    "container_name": "update-b",
                    "model_name": "gpt-4.1",
                    "provider": "io.net"
                })
                .to_string(),
            ))
            .unwrap();
        assert_eq!(
            app.clone().oneshot(create_first).await.unwrap().status(),
            StatusCode::OK
        );
        assert_eq!(
            app.clone().oneshot(create_second).await.unwrap().status(),
            StatusCode::OK
        );

        let invalid_update = axum::http::Request::builder()
            .method("PUT")
            .uri("/api/deployments/1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({"deployment_name":"bad name!"}).to_string(),
            ))
            .unwrap();
        let invalid_update_response = app.clone().oneshot(invalid_update).await.unwrap();
        assert_eq!(invalid_update_response.status(), StatusCode::BAD_REQUEST);

        let duplicate_update = axum::http::Request::builder()
            .method("PUT")
            .uri("/api/deployments/1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({"deployment_name":"update-name-b"}).to_string(),
            ))
            .unwrap();
        let duplicate_update_response = app.oneshot(duplicate_update).await.unwrap();
        assert_eq!(duplicate_update_response.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn deployment_update_rejects_capacity_overcommit() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        let app = crate::router_with_state(state);

        let create_first = axum::http::Request::builder()
            .method("POST")
            .uri("/api/deployments")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "deployment_name": "cap-a",
                    "hardware_id": "gpu-standard",
                    "location_ids": ["us"],
                    "container_config": {"replica_count": 4},
                    "gpus_per_container": 1
                })
                .to_string(),
            ))
            .unwrap();
        assert_eq!(
            app.clone().oneshot(create_first).await.unwrap().status(),
            StatusCode::OK
        );

        let create_second = axum::http::Request::builder()
            .method("POST")
            .uri("/api/deployments")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "deployment_name": "cap-b",
                    "hardware_id": "gpu-standard",
                    "location_ids": ["us"],
                    "container_config": {"replica_count": 1},
                    "gpus_per_container": 1
                })
                .to_string(),
            ))
            .unwrap();
        assert_eq!(
            app.clone().oneshot(create_second).await.unwrap().status(),
            StatusCode::OK
        );

        let update_request = axum::http::Request::builder()
            .method("PUT")
            .uri("/api/deployments/2")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "instance_count": 5,
                    "gpus_per_container": 1,
                    "hardware_id": "gpu-standard",
                    "location_ids": ["us"]
                })
                .to_string(),
            ))
            .unwrap();
        let update_response = app.oneshot(update_request).await.unwrap();
        assert_eq!(update_response.status(), StatusCode::BAD_REQUEST);
        let update_body = to_bytes(update_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let update_payload: Value = serde_json::from_slice(&update_body).unwrap();
        assert_eq!(update_payload["message"], "insufficient hardware capacity");
    }

    #[tokio::test]
    async fn deployment_update_rejects_terminal_state_changes() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        state
            .run_transaction(|executor| {
                executor.mutate_rows_as_for::<serde_json::Value, _, _>(
                    crate::db_queries::ADMIN_DEPLOYMENTS_LIST_QUERY,
                    |rows| {
                        rows.push(serde_json::json!({
                            "id": 1,
                            "deployment_name": "done-deploy",
                            "container_name": "done-ctr",
                            "model_name": "gpt-4.1",
                            "provider": "io.net",
                            "status": "completed",
                            "instance_count": 1,
                            "resource_config": {"gpu": 1},
                            "hardware_info": {"hardware_id": "gpu-standard", "location": "us"},
                            "created_at": 100,
                            "updated_at": 100,
                            "started_at": 100,
                            "expires_at": 101,
                            "finished_at": 101,
                            "completed_percent": 100,
                            "compute_minutes_served": 10,
                            "compute_minutes_remaining": 0,
                            "amount_paid": 10.0,
                            "gpus_per_container": 1,
                            "total_gpus": 1,
                            "container_config": {},
                            "events": []
                        }));
                        Ok(())
                    },
                )?;
                Ok(())
            })
            .await
            .unwrap();
        let app = crate::router_with_state(state);

        let update_request = axum::http::Request::builder()
            .method("PUT")
            .uri("/api/deployments/1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({"deployment_name":"done-deploy-renamed"}).to_string(),
            ))
            .unwrap();
        let update_response = app.oneshot(update_request).await.unwrap();
        assert_eq!(update_response.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn deployment_create_rejects_when_local_capacity_is_exhausted() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        let app = crate::router_with_state(state);

        let request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/deployments")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "deployment_name": "too-big",
                    "container_name": "too-big-1",
                    "model_name": "gpt-4.1",
                    "provider": "io.net",
                    "hardware_id": "gpu-large",
                    "gpus_per_container": 4,
                    "container_config": {
                        "replica_count": 2
                    }
                })
                .to_string(),
            ))
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["message"], "insufficient hardware capacity");
    }

    #[tokio::test]
    async fn deployment_create_rejects_when_selected_locations_lack_capacity() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        let app = crate::router_with_state(state);

        let request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/deployments")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "deployment_name": "too-many-us",
                    "container_name": "too-many-us-1",
                    "model_name": "gpt-4.1",
                    "provider": "io.net",
                    "hardware_id": "gpu-standard",
                    "location_ids": ["sg"],
                    "gpus_per_container": 1,
                    "container_config": {
                        "replica_count": 5
                    }
                })
                .to_string(),
            ))
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(
            payload["message"],
            "insufficient replica capacity for selected locations"
        );
    }

    #[tokio::test]
    async fn expired_deployment_reads_as_completed_in_detail_and_list() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        state
            .run_transaction(|executor| {
                executor.mutate_rows_as_for::<serde_json::Value, _, _>(
                    crate::db_queries::ADMIN_DEPLOYMENTS_LIST_QUERY,
                    |rows| {
                        rows.push(serde_json::json!({
                            "id": 1,
                            "deployment_name": "expired-deploy",
                            "container_name": "expired-ctr",
                            "model_name": "gpt-4.1",
                            "provider": "io.net",
                            "status": "running",
                            "instance_count": 1,
                            "resource_config": {"gpu": 1},
                            "hardware_info": {"hardware_id": "gpu-standard", "location": "us"},
                            "created_at": 100,
                            "updated_at": 100,
                            "started_at": 100,
                            "expires_at": 101,
                            "finished_at": 101,
                            "completed_percent": 50,
                            "compute_minutes_served": 10,
                            "compute_minutes_remaining": 0,
                            "amount_paid": 10.0,
                            "gpus_per_container": 1,
                            "total_gpus": 1,
                            "container_config": {},
                            "events": []
                        }));
                        Ok(())
                    },
                )?;
                Ok(())
            })
            .await
            .unwrap();

        let app = crate::router_with_state(state);

        let detail_request = axum::http::Request::builder()
            .uri("/api/deployments/1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let detail_response = app.clone().oneshot(detail_request).await.unwrap();
        let detail_body = to_bytes(detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let detail_payload: Value = serde_json::from_slice(&detail_body).unwrap();
        assert_eq!(detail_payload["data"]["status"], "completed");

        let list_request = axum::http::Request::builder()
            .uri("/api/deployments")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let list_response = app.oneshot(list_request).await.unwrap();
        let list_body = to_bytes(list_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let list_payload: Value = serde_json::from_slice(&list_body).unwrap();
        assert_eq!(list_payload["data"]["items"][0]["status"], "completed");
        assert_eq!(list_payload["data"]["status_counts"]["completed"], 1);
    }

    #[tokio::test]
    async fn requested_deployment_ages_into_running_on_read() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        state
            .run_transaction(|executor| {
                executor.mutate_rows_as_for::<serde_json::Value, _, _>(
                    crate::db_queries::ADMIN_DEPLOYMENTS_LIST_QUERY,
                    |rows| {
                        rows.push(serde_json::json!({
                            "id": 1,
                            "deployment_name": "requested-deploy",
                            "container_name": "requested-ctr",
                            "model_name": "gpt-4.1",
                            "provider": "io.net",
                            "status": "deployment requested",
                            "instance_count": 1,
                            "resource_config": {"gpu": 1},
                            "hardware_info": {"hardware_id": "gpu-standard", "location": "us"},
                            "created_at": 100,
                            "updated_at": 100,
                            "started_at": 100,
                            "expires_at": 9999999999i64,
                            "finished_at": 9999999999i64,
                            "completed_percent": 0,
                            "compute_minutes_served": 0,
                            "compute_minutes_remaining": 60,
                            "amount_paid": 10.0,
                            "gpus_per_container": 1,
                            "total_gpus": 1,
                            "container_config": {},
                            "events": []
                        }));
                        Ok(())
                    },
                )?;
                Ok(())
            })
            .await
            .unwrap();

        let app = crate::router_with_state(state.clone());

        let detail_request = axum::http::Request::builder()
            .uri("/api/deployments/1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let detail_response = app.clone().oneshot(detail_request).await.unwrap();
        let detail_body = to_bytes(detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let detail_payload: Value = serde_json::from_slice(&detail_body).unwrap();
        assert_eq!(detail_payload["data"]["status"], "running");

        let persisted: Vec<serde_json::Value> = crate::db_support::load_rows(
            state.db_pools.as_ref().unwrap(),
            crate::db_queries::ADMIN_DEPLOYMENTS_LIST_QUERY,
        )
        .unwrap();
        assert_eq!(persisted[0]["status"], "running");
        assert_eq!(
            persisted[0]["events"].as_array().unwrap().last().unwrap()["message"],
            "deployment is now running"
        );

        let containers_request = axum::http::Request::builder()
            .uri("/api/deployments/1/containers")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let containers_response = app.oneshot(containers_request).await.unwrap();
        let containers_body = to_bytes(containers_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let containers_payload: Value = serde_json::from_slice(&containers_body).unwrap();
        assert_eq!(
            containers_payload["data"]["containers"][0]["status"],
            "running"
        );
    }

    #[tokio::test]
    async fn deployment_running_projection_is_persisted_into_event_history() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        state
            .run_transaction(|executor| {
                executor.replace_rows_as_for(
                    crate::db_queries::ADMIN_DEPLOYMENTS_LIST_QUERY,
                    vec![serde_json::json!({
                        "id": 1,
                        "deployment_name": "requested-deploy",
                        "container_name": "requested-ctr",
                        "model_name": "gpt-4.1",
                        "provider": "io.net",
                        "status": "deployment requested",
                        "instance_count": 1,
                        "resource_config": {"gpu": 1},
                        "hardware_info": {"hardware_id": "gpu-standard", "location": "us"},
                        "created_at": 100,
                        "updated_at": 100,
                        "started_at": 100,
                        "expires_at": 9999999999i64,
                        "finished_at": 9999999999i64,
                        "completed_percent": 0,
                        "compute_minutes_served": 0,
                        "compute_minutes_remaining": 60,
                        "amount_paid": 10.0,
                        "gpus_per_container": 1,
                        "total_gpus": 1,
                        "container_config": {},
                        "events": [{"time":100,"message":"deployment created","level":"info"}]
                    })],
                )?;
                Ok(())
            })
            .await
            .unwrap();

        let app = crate::router_with_state(state);

        let detail_request = axum::http::Request::builder()
            .uri("/api/deployments/1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let detail_response = app.clone().oneshot(detail_request).await.unwrap();
        let detail_body = to_bytes(detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let detail_payload: Value = serde_json::from_slice(&detail_body).unwrap();
        assert_eq!(detail_payload["data"]["status"], "running");

        let logs_request = axum::http::Request::builder()
            .uri("/api/deployments/1/logs?container_id=ctr-1-1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let logs_response = app.oneshot(logs_request).await.unwrap();
        let logs_body = to_bytes(logs_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let logs_text = std::str::from_utf8(&logs_body).unwrap();
        assert!(logs_text.contains("deployment is now running"));
        assert!(logs_text.contains("status=running"));
    }

    #[tokio::test]
    async fn completed_deployment_can_be_restarted_into_requested_state() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        state
            .run_transaction(|executor| {
                executor.mutate_rows_as_for::<serde_json::Value, _, _>(
                    crate::db_queries::ADMIN_DEPLOYMENTS_LIST_QUERY,
                    |rows| {
                        rows.push(serde_json::json!({
                            "id": 1,
                            "deployment_name": "restartable-deploy",
                            "container_name": "restartable-ctr",
                            "model_name": "gpt-4.1",
                            "provider": "io.net",
                            "status": "completed",
                            "instance_count": 1,
                            "resource_config": {"gpu": 1},
                            "hardware_info": {"hardware_id": "gpu-standard", "location": "us"},
                            "created_at": 100,
                            "updated_at": 100,
                            "started_at": 100,
                            "expires_at": 101,
                            "finished_at": 101,
                            "completed_percent": 100,
                            "compute_minutes_served": 10,
                            "compute_minutes_remaining": 0,
                            "amount_paid": 10.0,
                            "gpus_per_container": 1,
                            "total_gpus": 1,
                            "container_config": {},
                            "events": []
                        }));
                        Ok(())
                    },
                )?;
                Ok(())
            })
            .await
            .unwrap();

        let app = crate::router_with_state(state);

        let restart_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/deployments/1/restart")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let restart_response = app.clone().oneshot(restart_request).await.unwrap();
        assert_eq!(restart_response.status(), StatusCode::OK);
        let restart_body = to_bytes(restart_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let restart_payload: Value = serde_json::from_slice(&restart_body).unwrap();
        assert_eq!(restart_payload["data"]["status"], "deployment requested");

        let detail_request = axum::http::Request::builder()
            .uri("/api/deployments/1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let detail_response = app.oneshot(detail_request).await.unwrap();
        let detail_body = to_bytes(detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let detail_payload: Value = serde_json::from_slice(&detail_body).unwrap();
        assert_eq!(detail_payload["data"]["status"], "deployment requested");
        assert!(detail_payload["data"]["expires_at"].as_i64().unwrap() > 101);
    }

    #[tokio::test]
    async fn termination_requested_deployment_ages_into_destroyed_on_read() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        state
            .run_transaction(|executor| {
                executor.mutate_rows_as_for::<serde_json::Value, _, _>(
                    crate::db_queries::ADMIN_DEPLOYMENTS_LIST_QUERY,
                    |rows| {
                        rows.push(serde_json::json!({
                            "id": 1,
                            "deployment_name": "terminating-deploy",
                            "container_name": "terminating-ctr",
                            "model_name": "gpt-4.1",
                            "provider": "io.net",
                            "status": "termination requested",
                            "instance_count": 1,
                            "resource_config": {"gpu": 1},
                            "hardware_info": {"hardware_id": "gpu-standard", "location": "us"},
                            "created_at": 100,
                            "updated_at": 100,
                            "started_at": 100,
                            "expires_at": 101,
                            "finished_at": 101,
                            "completed_percent": 90,
                            "compute_minutes_served": 10,
                            "compute_minutes_remaining": 1,
                            "amount_paid": 10.0,
                            "gpus_per_container": 1,
                            "total_gpus": 1,
                            "container_config": {},
                            "events": [{"time":100,"message":"deployment termination requested","level":"warn"}]
                        }));
                        Ok(())
                    },
                )?;
                Ok(())
            })
            .await
            .unwrap();

        let app = crate::router_with_state(state);
        let detail_request = axum::http::Request::builder()
            .uri("/api/deployments/1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let detail_response = app.oneshot(detail_request).await.unwrap();
        let detail_body = to_bytes(detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let detail_payload: Value = serde_json::from_slice(&detail_body).unwrap();
        assert_eq!(detail_payload["data"]["status"], "destroyed");
    }

    #[tokio::test]
    async fn deployment_destroyed_projection_is_persisted_into_event_history() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        state
            .run_transaction(|executor| {
                executor.replace_rows_as_for(
                    crate::db_queries::ADMIN_DEPLOYMENTS_LIST_QUERY,
                    vec![serde_json::json!({
                        "id": 1,
                        "deployment_name": "terminating-deploy",
                        "container_name": "terminating-ctr",
                        "model_name": "gpt-4.1",
                        "provider": "io.net",
                        "status": "termination requested",
                        "instance_count": 1,
                        "resource_config": {"gpu": 1},
                        "hardware_info": {"hardware_id": "gpu-standard", "location": "us"},
                        "created_at": 100,
                        "updated_at": 100,
                        "started_at": 100,
                        "expires_at": 101,
                        "finished_at": 101,
                        "completed_percent": 90,
                        "compute_minutes_served": 10,
                        "compute_minutes_remaining": 1,
                        "amount_paid": 10.0,
                        "gpus_per_container": 1,
                        "total_gpus": 1,
                        "container_config": {},
                        "events": [{"time":100,"message":"deployment termination requested","level":"warn"}]
                    })],
                )?;
                Ok(())
            })
            .await
            .unwrap();

        let app = crate::router_with_state(state);

        let detail_request = axum::http::Request::builder()
            .uri("/api/deployments/1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let detail_response = app.clone().oneshot(detail_request).await.unwrap();
        let detail_body = to_bytes(detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let detail_payload: Value = serde_json::from_slice(&detail_body).unwrap();
        assert_eq!(detail_payload["data"]["status"], "destroyed");

        let logs_request = axum::http::Request::builder()
            .uri("/api/deployments/1/logs?container_id=ctr-1-1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let logs_response = app.clone().oneshot(logs_request).await.unwrap();
        let logs_body = to_bytes(logs_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let logs_text = std::str::from_utf8(&logs_body).unwrap();
        assert!(logs_text.contains("deployment destroyed"));
        assert!(logs_text.contains("status=destroyed"));

        let list_request = axum::http::Request::builder()
            .uri("/api/deployments")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let list_response = app.oneshot(list_request).await.unwrap();
        let list_body = to_bytes(list_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let list_payload: Value = serde_json::from_slice(&list_body).unwrap();
        assert_eq!(list_payload["data"]["status_counts"]["destroyed"], 1);
    }

    #[tokio::test]
    async fn deployment_detail_subroutes_return_local_compat_shapes() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        let app = crate::router_with_state(state);

        let create_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/deployments/")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "deployment_name": "io-gpt",
                    "container_name": "io-gpt-1",
                    "model_name": "gpt-4.1",
                    "provider": "io.net"
                })
                .to_string(),
            ))
            .unwrap();
        assert_eq!(
            app.clone().oneshot(create_request).await.unwrap().status(),
            StatusCode::OK
        );

        let containers_request = axum::http::Request::builder()
            .uri("/api/deployments/1/containers")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let containers_response = app.clone().oneshot(containers_request).await.unwrap();
        assert_eq!(containers_response.status(), StatusCode::OK);
        let containers_body = to_bytes(containers_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let containers_payload: Value = serde_json::from_slice(&containers_body).unwrap();
        assert_eq!(containers_payload["data"]["total"], 1);
        assert_eq!(
            containers_payload["data"]["containers"][0]["container_id"],
            "ctr-1-1"
        );
        assert_eq!(
            containers_payload["data"]["containers"][0]["gpus_per_container"],
            1
        );

        let replicas_request = axum::http::Request::builder()
            .uri("/api/deployments/available-replicas?hardware_id=gpu-standard&gpu_count=1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let replicas_response = app.clone().oneshot(replicas_request).await.unwrap();
        assert_eq!(replicas_response.status(), StatusCode::OK);
        let replicas_body = to_bytes(replicas_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let replicas_payload: Value = serde_json::from_slice(&replicas_body).unwrap();
        assert!(replicas_payload["data"]["replicas"].is_array());
        assert_eq!(replicas_payload["data"]["total_available"], 7);

        let container_detail_request = axum::http::Request::builder()
            .uri("/api/deployments/1/containers/ctr-1-1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let container_detail_response =
            app.clone().oneshot(container_detail_request).await.unwrap();
        assert_eq!(container_detail_response.status(), StatusCode::OK);
        let container_detail_body = to_bytes(container_detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let container_detail_payload: Value =
            serde_json::from_slice(&container_detail_body).unwrap();
        assert_eq!(container_detail_payload["data"]["container_id"], "ctr-1-1");
        assert!(container_detail_payload["data"]["started_at"].is_number());
        assert!(container_detail_payload["data"]["events"].is_array());
        assert_eq!(
            container_detail_payload["data"]["status"],
            "deployment requested"
        );
        assert!(container_detail_payload["data"]["hardware"].is_string());
        assert!(container_detail_payload["data"]["time_remaining"].is_string());
        assert!(container_detail_payload["data"]["container_config"].is_object());

        let logs_request = axum::http::Request::builder()
            .uri("/api/deployments/1/logs?container_id=ctr-1-1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let logs_response = app.oneshot(logs_request).await.unwrap();
        assert_eq!(logs_response.status(), StatusCode::OK);
        let logs_body = to_bytes(logs_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let logs_payload: Value = serde_json::from_slice(&logs_body).unwrap();
        assert!(
            logs_payload["data"]
                .as_str()
                .unwrap()
                .contains("deployment created")
        );
        assert!(
            logs_payload["data"]
                .as_str()
                .unwrap()
                .contains("status=deployment requested")
        );
    }

    #[tokio::test]
    async fn deployment_action_routes_support_local_state_transitions() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        let app = crate::router_with_state(state);

        let create_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/deployments/")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "deployment_name": "io-gpt",
                    "container_name": "io-gpt-1",
                    "model_name": "gpt-4.1",
                    "provider": "io.net"
                })
                .to_string(),
            ))
            .unwrap();
        assert_eq!(
            app.clone().oneshot(create_request).await.unwrap().status(),
            StatusCode::OK
        );

        let start_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/deployments/1/start")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let start_response = app.clone().oneshot(start_request).await.unwrap();
        assert_eq!(start_response.status(), StatusCode::OK);
        let start_body = to_bytes(start_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let start_payload: Value = serde_json::from_slice(&start_body).unwrap();
        assert_eq!(start_payload["data"]["status"], "deployment requested");

        let restart_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/deployments/1/restart")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let restart_response = app.clone().oneshot(restart_request).await.unwrap();
        assert_eq!(restart_response.status(), StatusCode::OK);
        let restart_body = to_bytes(restart_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let restart_payload: Value = serde_json::from_slice(&restart_body).unwrap();
        assert_eq!(restart_payload["data"]["status"], "deployment requested");

        let extend_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/deployments/1/extend")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(serde_json::json!({"hours": 48}).to_string()))
            .unwrap();
        let extend_response = app.clone().oneshot(extend_request).await.unwrap();
        assert_eq!(extend_response.status(), StatusCode::OK);
        let extend_body = to_bytes(extend_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let extend_payload: Value = serde_json::from_slice(&extend_body).unwrap();
        assert_eq!(extend_payload["data"]["status"], "deployment requested");
        assert_eq!(
            extend_payload["data"]["message"],
            "deployment duration extended"
        );

        let detail_after_extend_request = axum::http::Request::builder()
            .uri("/api/deployments/1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let detail_after_extend_response = app
            .clone()
            .oneshot(detail_after_extend_request)
            .await
            .unwrap();
        let detail_after_extend_body =
            to_bytes(detail_after_extend_response.into_body(), usize::MAX)
                .await
                .unwrap();
        let detail_after_extend_payload: Value =
            serde_json::from_slice(&detail_after_extend_body).unwrap();
        assert!(
            detail_after_extend_payload["data"]["expires_at"]
                .as_i64()
                .unwrap()
                > 0
        );

        let batch_delete_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/deployments/batch_delete")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(serde_json::json!({"ids": [1]}).to_string()))
            .unwrap();
        let batch_delete_response = app.clone().oneshot(batch_delete_request).await.unwrap();
        assert_eq!(batch_delete_response.status(), StatusCode::OK);
        let batch_delete_body = to_bytes(batch_delete_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let batch_delete_payload: Value = serde_json::from_slice(&batch_delete_body).unwrap();
        assert_eq!(batch_delete_payload["data"]["deleted"], 1);
        assert_eq!(batch_delete_payload["data"]["deleted_ids"][0], 1);
        assert!(
            batch_delete_payload["data"]["skipped_ids"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        assert!(
            batch_delete_payload["data"]["not_found_ids"]
                .as_array()
                .unwrap()
                .is_empty()
        );
    }

    #[tokio::test]
    async fn deployment_extend_accepts_duration_hours_alias() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        let app = crate::router_with_state(state);

        let create_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/deployments")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "deployment_name": "alias-test",
                    "container_name": "alias-test-1",
                    "model_name": "gpt-4.1",
                    "provider": "io.net"
                })
                .to_string(),
            ))
            .unwrap();
        assert_eq!(
            app.clone().oneshot(create_request).await.unwrap().status(),
            StatusCode::OK
        );

        let extend_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/deployments/1/extend")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({"duration_hours": 12}).to_string(),
            ))
            .unwrap();
        let extend_response = app.clone().oneshot(extend_request).await.unwrap();
        assert_eq!(extend_response.status(), StatusCode::OK);

        let detail_request = axum::http::Request::builder()
            .uri("/api/deployments/1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let detail_response = app.oneshot(detail_request).await.unwrap();
        let detail_body = to_bytes(detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let detail_payload: Value = serde_json::from_slice(&detail_body).unwrap();
        assert!(detail_payload["data"]["expires_at"].as_i64().unwrap() > 0);
    }

    #[tokio::test]
    async fn deployment_extend_rejects_terminal_states() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        state
            .run_transaction(|executor| {
                executor.mutate_rows_as_for::<serde_json::Value, _, _>(
                    crate::db_queries::ADMIN_DEPLOYMENTS_LIST_QUERY,
                    |rows| {
                        rows.push(serde_json::json!({
                            "id": 1,
                            "deployment_name": "done-deploy",
                            "container_name": "done-ctr",
                            "model_name": "gpt-4.1",
                            "provider": "io.net",
                            "status": "completed",
                            "instance_count": 1,
                            "resource_config": {"gpu": 1},
                            "hardware_info": {"hardware_id": "gpu-standard", "location": "us"},
                            "created_at": 100,
                            "updated_at": 100,
                            "started_at": 100,
                            "expires_at": 101,
                            "finished_at": 101,
                            "completed_percent": 100,
                            "compute_minutes_served": 10,
                            "compute_minutes_remaining": 0,
                            "amount_paid": 10.0,
                            "gpus_per_container": 1,
                            "total_gpus": 1,
                            "container_config": {},
                            "events": []
                        }));
                        Ok(())
                    },
                )?;
                Ok(())
            })
            .await
            .unwrap();
        let app = crate::router_with_state(state);

        let extend_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/deployments/1/extend")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({"duration_hours": 12}).to_string(),
            ))
            .unwrap();
        let extend_response = app.oneshot(extend_request).await.unwrap();
        assert_eq!(extend_response.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn termination_requested_deployment_still_consumes_capacity_and_cannot_extend() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        state
            .run_transaction(|executor| {
                executor.mutate_rows_as_for::<serde_json::Value, _, _>(
                    crate::db_queries::ADMIN_DEPLOYMENTS_LIST_QUERY,
                    |rows| {
                        rows.push(serde_json::json!({
                            "id": 1,
                            "deployment_name": "terminating-deploy",
                            "container_name": "terminating-ctr",
                            "model_name": "gpt-4.1",
                            "provider": "io.net",
                            "status": "termination requested",
                            "instance_count": 4,
                            "resource_config": {"gpu": 1},
                            "hardware_info": {"hardware_id": "gpu-standard", "location": "us", "location_ids": ["us"]},
                            "created_at": 100,
                            "updated_at": 100,
                            "started_at": 100,
                            "expires_at": 9999999999i64,
                            "finished_at": 9999999999i64,
                            "completed_percent": 90,
                            "compute_minutes_served": 10,
                            "compute_minutes_remaining": 1,
                            "amount_paid": 10.0,
                            "gpus_per_container": 1,
                            "total_gpus": 4,
                            "container_config": {},
                            "events": []
                        }));
                        Ok(())
                    },
                )?;
                Ok(())
            })
            .await
            .unwrap();
        let app = crate::router_with_state(state);

        let capacity_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/deployments")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "deployment_name": "too-many-while-terminating",
                    "container_name": "too-many-while-terminating-1",
                    "model_name": "gpt-4.1",
                    "provider": "io.net",
                    "hardware_id": "gpu-standard",
                    "location_ids": ["us"],
                    "gpus_per_container": 1,
                    "container_config": {
                        "replica_count": 5
                    }
                })
                .to_string(),
            ))
            .unwrap();
        let capacity_response = app.clone().oneshot(capacity_request).await.unwrap();
        assert_eq!(capacity_response.status(), StatusCode::BAD_REQUEST);

        let extend_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/deployments/1/extend")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({"duration_hours": 12}).to_string(),
            ))
            .unwrap();
        let extend_response = app.oneshot(extend_request).await.unwrap();
        assert_eq!(extend_response.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn deployment_batch_delete_is_idempotent_and_reports_not_found() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        let app = crate::router_with_state(state);

        let create_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/deployments")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({"deployment_name": "delete-target"}).to_string(),
            ))
            .unwrap();
        assert_eq!(
            app.clone().oneshot(create_request).await.unwrap().status(),
            StatusCode::OK
        );

        let delete_request = axum::http::Request::builder()
            .method("DELETE")
            .uri("/api/deployments/1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let delete_response = app.clone().oneshot(delete_request).await.unwrap();
        assert_eq!(delete_response.status(), StatusCode::OK);

        let batch_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/deployments/batch_delete")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(serde_json::json!({"ids": [1, 999]}).to_string()))
            .unwrap();
        let batch_response = app.oneshot(batch_request).await.unwrap();
        assert_eq!(batch_response.status(), StatusCode::OK);
        let batch_body = to_bytes(batch_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let batch_payload: Value = serde_json::from_slice(&batch_body).unwrap();
        assert_eq!(batch_payload["data"]["deleted"], 0);
        assert_eq!(batch_payload["data"]["skipped_ids"][0], 1);
        assert_eq!(batch_payload["data"]["not_found_ids"][0], 999);
    }

    #[tokio::test]
    async fn task_and_mj_routes_return_paginated_local_compat_shapes() {
        let app = crate::router_with_state(AdminState::with_db(infra_db::DbPools::default()));

        let task_request = axum::http::Request::builder()
            .uri("/api/task/?p=1&page_size=10&task_id=task-1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let task_response = app.clone().oneshot(task_request).await.unwrap();
        assert_eq!(task_response.status(), StatusCode::OK);
        let task_body = to_bytes(task_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let task_payload: Value = serde_json::from_slice(&task_body).unwrap();
        assert_eq!(task_payload["data"]["total"], 1);
        assert_eq!(task_payload["data"]["items"][0]["task_id"], "task-1");

        let task_self_request = axum::http::Request::builder()
            .uri("/api/task/self?p=1&page_size=10&task_id=task-1")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let task_self_response = app.clone().oneshot(task_self_request).await.unwrap();
        assert_eq!(task_self_response.status(), StatusCode::OK);

        let mj_request = axum::http::Request::builder()
            .uri("/api/mj/?p=1&page_size=10&mj_id=mj-1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let mj_response = app.clone().oneshot(mj_request).await.unwrap();
        assert_eq!(mj_response.status(), StatusCode::OK);
        let mj_body = to_bytes(mj_response.into_body(), usize::MAX).await.unwrap();
        let mj_payload: Value = serde_json::from_slice(&mj_body).unwrap();
        assert_eq!(mj_payload["data"]["total"], 1);
        assert_eq!(mj_payload["data"]["items"][0]["mj_id"], "mj-1");

        let mj_self_request = axum::http::Request::builder()
            .uri("/api/mj/self/?p=1&page_size=10&mj_id=mj-1")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let mj_self_response = app.oneshot(mj_self_request).await.unwrap();
        assert_eq!(mj_self_response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn admin_user_subscriptions_endpoint_returns_expected_shape() {
        let app = crate::router();
        let request = axum::http::Request::builder()
            .uri("/api/subscription/users/1000")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"][0]["subscription"]["plan_id"], 1);
        assert_eq!(payload["data"][0]["subscription"]["status"], "active");
        assert_eq!(payload["data"][0]["subscription"]["source"], "purchase");
    }

    #[tokio::test]
    async fn subscription_admin_plans_endpoint_returns_go_style_plan_wrappers() {
        let app = crate::router();
        let request = axum::http::Request::builder()
            .uri("/api/subscription/admin/plans")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"][0]["plan"]["id"], 1);
        assert_eq!(payload["data"][0]["plan"]["title"], "basic");
        assert_eq!(payload["data"][0]["plan"]["stripe_price_id"], "price_basic");
        assert_eq!(payload["data"][0]["plan"]["enabled"], true);
        assert_eq!(payload["data"][0]["plan"]["updated_at"], 1710000300);
    }

    #[tokio::test]
    async fn bind_user_subscription_endpoint_returns_expected_shape() {
        let app = crate::router();
        let plan_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/subscription/plans")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "name": "group-bind-plan",
                    "subtitle": "Group bind plan",
                    "quota_amount": 100,
                    "price_amount": 9.99,
                    "currency": "USD",
                    "duration_unit": "month",
                    "duration_value": 1,
                    "sort_order": 1,
                    "max_purchase_per_user": 0,
                    "upgrade_group": "fallback",
                    "status": "active"
                })
                .to_string(),
            ))
            .unwrap();
        let plan_response = app.clone().oneshot(plan_request).await.unwrap();
        assert_eq!(plan_response.status(), StatusCode::CREATED);
        let plan_body = to_bytes(plan_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let plan_payload: Value = serde_json::from_slice(&plan_body).unwrap();
        let plan_id = plan_payload["data"]["id"].as_i64().unwrap();

        let request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/subscription/bind")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "user_id": 1,
                    "plan_id": plan_id,
                    "cycle": "monthly"
                })
                .to_string(),
            ))
            .unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::CREATED);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"]["active"], true);
        assert_eq!(payload["data"]["plan"]["id"], plan_id);

        let admin_create_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/subscription/admin/users/1/subscriptions")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "plan_id": plan_id
                })
                .to_string(),
            ))
            .unwrap();
        let admin_create_response = app.clone().oneshot(admin_create_request).await.unwrap();
        assert_eq!(admin_create_response.status(), StatusCode::CREATED);
        let admin_create_body = to_bytes(admin_create_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let admin_create_payload: Value = serde_json::from_slice(&admin_create_body).unwrap();
        assert_eq!(admin_create_payload["data"]["cycle"], "monthly");

        let groups_request = axum::http::Request::builder()
            .uri("/api/user/self/groups")
            .header("x-user-id", "1")
            .header("x-user-name", "admin")
            .header("x-user-role", "admin")
            .body(Body::empty())
            .unwrap();
        let groups_response = app.oneshot(groups_request).await.unwrap();
        let groups_body = to_bytes(groups_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let groups_payload: Value = serde_json::from_slice(&groups_body).unwrap();
        assert_eq!(groups_payload["data"]["default_group"], "fallback");
    }

    #[tokio::test]
    async fn subscription_epay_order_callback_activates_user_subscription() {
        let app = crate::router();
        let plan_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/subscription/plans")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "name": "callback-plan",
                    "subtitle": "Callback plan",
                    "quota_amount": 800,
                    "price_amount": 18.88,
                    "currency": "USD",
                    "duration_unit": "month",
                    "duration_value": 1,
                    "sort_order": 10,
                    "max_purchase_per_user": 2,
                    "upgrade_group": "fallback",
                    "quota_reset_period": "custom",
                    "quota_reset_custom_seconds": 3600,
                    "status": "active"
                })
                .to_string(),
            ))
            .unwrap();
        let plan_response = app.clone().oneshot(plan_request).await.unwrap();
        assert_eq!(plan_response.status(), StatusCode::CREATED);
        let plan_body = to_bytes(plan_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let plan_payload: Value = serde_json::from_slice(&plan_body).unwrap();
        let plan_id = plan_payload["data"]["id"].as_i64().unwrap();

        let create_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/subscription/epay/pay")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "plan_id": plan_id
                })
                .to_string(),
            ))
            .unwrap();
        let create_response = app.clone().oneshot(create_request).await.unwrap();
        assert_eq!(create_response.status(), StatusCode::CREATED);
        let create_body = to_bytes(create_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let create_payload: Value = serde_json::from_slice(&create_body).unwrap();
        let trade_no = create_payload["data"]["trade_no"]
            .as_str()
            .unwrap()
            .to_string();
        assert_eq!(create_payload["data"]["money"], 18.88);

        let callback_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/subscription/callback")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "trade_no": trade_no,
                    "status": "success",
                    "provider_payload": "{\"provider\":\"epay\"}"
                })
                .to_string(),
            ))
            .unwrap();
        let callback_response = app.clone().oneshot(callback_request).await.unwrap();
        assert_eq!(callback_response.status(), StatusCode::OK);

        let orders_request = axum::http::Request::builder()
            .uri("/api/subscription/orders/self")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let orders_response = app.clone().oneshot(orders_request).await.unwrap();
        assert_eq!(orders_response.status(), StatusCode::OK);
        let orders_body = to_bytes(orders_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let orders_payload: Value = serde_json::from_slice(&orders_body).unwrap();
        assert!(
            orders_payload["data"]["items"]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item["status"] == "success")
        );

        let subscription_request = axum::http::Request::builder()
            .uri("/api/subscription/self")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let subscription_response = app.clone().oneshot(subscription_request).await.unwrap();
        assert_eq!(subscription_response.status(), StatusCode::OK);
        let subscription_body = to_bytes(subscription_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let subscription_payload: Value = serde_json::from_slice(&subscription_body).unwrap();
        assert_eq!(
            subscription_payload["data"]["billing_preference"],
            "subscription_first"
        );
        assert_eq!(subscription_payload["data"]["subscription"]["active"], true);
        assert_eq!(
            subscription_payload["data"]["subscription"]["plan"]["id"],
            plan_id
        );
        assert_eq!(
            subscription_payload["data"]["subscription"]["amount_total"],
            800
        );
        assert_eq!(
            subscription_payload["data"]["subscription"]["amount_used"],
            0
        );
        assert!(
            subscription_payload["data"]["subscription"]["start_time"]
                .as_i64()
                .unwrap()
                > 0
        );
        assert!(
            subscription_payload["data"]["subscription"]["end_time"]
                .as_i64()
                .unwrap()
                > subscription_payload["data"]["subscription"]["start_time"]
                    .as_i64()
                    .unwrap()
        );
        assert!(
            subscription_payload["data"]["subscription"]["end_time"]
                .as_i64()
                .unwrap()
                > subscription_payload["data"]["subscription"]["start_time"]
                    .as_i64()
                    .unwrap()
                    + 3600
        );

        let groups_request = axum::http::Request::builder()
            .uri("/api/user/self/groups")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let groups_response = app.oneshot(groups_request).await.unwrap();
        let groups_body = to_bytes(groups_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let groups_payload: Value = serde_json::from_slice(&groups_body).unwrap();
        assert_eq!(groups_payload["data"]["default_group"], "fallback");
    }

    #[tokio::test]
    async fn repeated_subscription_success_callback_is_idempotent() {
        let app = crate::router();
        let plan_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/subscription/plans")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "name": "idempotent-plan",
                    "subtitle": "Idempotent plan",
                    "quota_amount": 250,
                    "price_amount": 5.55,
                    "currency": "USD",
                    "duration_unit": "month",
                    "duration_value": 1,
                    "sort_order": 10,
                    "max_purchase_per_user": 0,
                    "upgrade_group": "default",
                    "status": "active"
                })
                .to_string(),
            ))
            .unwrap();
        let plan_response = app.clone().oneshot(plan_request).await.unwrap();
        assert_eq!(plan_response.status(), StatusCode::CREATED);
        let plan_body = to_bytes(plan_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let plan_payload: Value = serde_json::from_slice(&plan_body).unwrap();
        let plan_id = plan_payload["data"]["id"].as_i64().unwrap();

        let create_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/subscription/epay/pay")
            .header("x-user-id", "1")
            .header("x-user-name", "admin")
            .header("x-user-role", "admin")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "plan_id": plan_id
                })
                .to_string(),
            ))
            .unwrap();
        let create_response = app.clone().oneshot(create_request).await.unwrap();
        assert_eq!(create_response.status(), StatusCode::CREATED);
        let create_body = to_bytes(create_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let create_payload: Value = serde_json::from_slice(&create_body).unwrap();
        let trade_no = create_payload["data"]["trade_no"]
            .as_str()
            .unwrap()
            .to_string();

        let callback_body = serde_json::json!({
            "trade_no": trade_no,
            "status": "success",
            "provider_payload": "{\"provider\":\"epay\",\"attempt\":1}"
        })
        .to_string();
        let first_callback = axum::http::Request::builder()
            .method("POST")
            .uri("/api/subscription/callback")
            .header("content-type", "application/json")
            .body(Body::from(callback_body.clone()))
            .unwrap();
        let second_callback = axum::http::Request::builder()
            .method("POST")
            .uri("/api/subscription/callback")
            .header("content-type", "application/json")
            .body(Body::from(callback_body))
            .unwrap();
        let first_response = app.clone().oneshot(first_callback).await.unwrap();
        let second_response = app.clone().oneshot(second_callback).await.unwrap();
        assert_eq!(first_response.status(), StatusCode::OK);
        assert_eq!(second_response.status(), StatusCode::OK);

        let orders_request = axum::http::Request::builder()
            .uri("/api/subscription/orders/self")
            .header("x-user-id", "1")
            .header("x-user-name", "admin")
            .header("x-user-role", "admin")
            .body(Body::empty())
            .unwrap();
        let orders_response = app.clone().oneshot(orders_request).await.unwrap();
        let orders_body = to_bytes(orders_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let orders_payload: Value = serde_json::from_slice(&orders_body).unwrap();
        assert_eq!(orders_payload["data"]["total"], 1);
        assert_eq!(orders_payload["data"]["items"][0]["status"], "success");

        let subscription_request = axum::http::Request::builder()
            .uri("/api/subscription/self")
            .header("x-user-id", "1")
            .header("x-user-name", "admin")
            .header("x-user-role", "admin")
            .body(Body::empty())
            .unwrap();
        let subscription_response = app.oneshot(subscription_request).await.unwrap();
        let subscription_body = to_bytes(subscription_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let subscription_payload: Value = serde_json::from_slice(&subscription_body).unwrap();
        assert_eq!(
            subscription_payload["data"]["subscription"]["plan"]["id"],
            plan_id
        );
        assert_eq!(
            subscription_payload["data"]["subscription"]["amount_total"],
            250
        );
    }

    #[tokio::test]
    async fn failed_subscription_callback_does_not_activate_subscription() {
        let app = crate::router();
        let plan_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/subscription/plans")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "name": "failed-callback-plan",
                    "subtitle": "Failed callback plan",
                    "quota_amount": 180,
                    "price_amount": 6.66,
                    "currency": "USD",
                    "duration_unit": "month",
                    "duration_value": 1,
                    "sort_order": 10,
                    "max_purchase_per_user": 0,
                    "upgrade_group": "default",
                    "status": "active"
                })
                .to_string(),
            ))
            .unwrap();
        let plan_response = app.clone().oneshot(plan_request).await.unwrap();
        assert_eq!(plan_response.status(), StatusCode::CREATED);
        let plan_body = to_bytes(plan_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let plan_payload: Value = serde_json::from_slice(&plan_body).unwrap();
        let plan_id = plan_payload["data"]["id"].as_i64().unwrap();

        let create_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/subscription/epay/pay")
            .header("x-user-id", "1")
            .header("x-user-name", "admin")
            .header("x-user-role", "admin")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "plan_id": plan_id
                })
                .to_string(),
            ))
            .unwrap();
        let create_response = app.clone().oneshot(create_request).await.unwrap();
        let create_body = to_bytes(create_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let create_payload: Value = serde_json::from_slice(&create_body).unwrap();
        let trade_no = create_payload["data"]["trade_no"]
            .as_str()
            .unwrap()
            .to_string();

        let callback_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/subscription/callback")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "trade_no": trade_no,
                    "status": "failed",
                    "provider_payload": "{\"provider\":\"epay\",\"status\":\"failed\"}"
                })
                .to_string(),
            ))
            .unwrap();
        let callback_response = app.clone().oneshot(callback_request).await.unwrap();
        assert_eq!(callback_response.status(), StatusCode::OK);
        let callback_body = to_bytes(callback_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let callback_payload: Value = serde_json::from_slice(&callback_body).unwrap();
        assert_eq!(callback_payload["data"]["status"], "failed");

        let orders_request = axum::http::Request::builder()
            .uri("/api/subscription/orders/self")
            .header("x-user-id", "1")
            .header("x-user-name", "admin")
            .header("x-user-role", "admin")
            .body(Body::empty())
            .unwrap();
        let orders_response = app.clone().oneshot(orders_request).await.unwrap();
        let orders_body = to_bytes(orders_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let orders_payload: Value = serde_json::from_slice(&orders_body).unwrap();
        assert_eq!(orders_payload["data"]["items"][0]["status"], "failed");

        let subscription_request = axum::http::Request::builder()
            .uri("/api/subscription/self")
            .header("x-user-id", "1")
            .header("x-user-name", "admin")
            .header("x-user-role", "admin")
            .body(Body::empty())
            .unwrap();
        let subscription_response = app.clone().oneshot(subscription_request).await.unwrap();
        let subscription_body = to_bytes(subscription_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let subscription_payload: Value = serde_json::from_slice(&subscription_body).unwrap();
        assert_eq!(
            subscription_payload["data"]["all_subscriptions"][0]["subscription"]["source"],
            "admin_bind"
        );
        assert_ne!(
            subscription_payload["data"]["subscription"]["plan"]["id"],
            plan_id
        );
        assert_ne!(
            subscription_payload["data"]["subscription"]["amount_total"],
            180
        );

        let success_after_fail = axum::http::Request::builder()
            .method("POST")
            .uri("/api/subscription/callback")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "trade_no": orders_payload["data"]["items"][0]["trade_no"],
                    "status": "success"
                })
                .to_string(),
            ))
            .unwrap();
        let success_after_fail_response = app.oneshot(success_after_fail).await.unwrap();
        assert_eq!(success_after_fail_response.status(), StatusCode::CONFLICT);
    }

    #[tokio::test]
    async fn subscription_self_exposes_and_updates_billing_preference() {
        let app = crate::router();

        let get_request = axum::http::Request::builder()
            .uri("/api/subscription/self")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let get_response = app.clone().oneshot(get_request).await.unwrap();
        assert_eq!(get_response.status(), StatusCode::OK);
        let get_body = to_bytes(get_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let get_payload: Value = serde_json::from_slice(&get_body).unwrap();
        assert_eq!(
            get_payload["data"]["billing_preference"],
            "subscription_first"
        );
        assert_eq!(
            get_payload["data"]["subscriptions"][0]["subscription"]["plan_id"],
            1
        );
        assert_eq!(
            get_payload["data"]["all_subscriptions"][0]["subscription"]["status"],
            "active"
        );

        let update_request = axum::http::Request::builder()
            .method("PUT")
            .uri("/api/subscription/self")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "billing_preference": "wallet_first"
                })
                .to_string(),
            ))
            .unwrap();
        let update_response = app.clone().oneshot(update_request).await.unwrap();
        assert_eq!(update_response.status(), StatusCode::OK);

        let get_request = axum::http::Request::builder()
            .uri("/api/subscription/self")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let get_response = app.oneshot(get_request).await.unwrap();
        assert_eq!(get_response.status(), StatusCode::OK);
        let get_body = to_bytes(get_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let get_payload: Value = serde_json::from_slice(&get_body).unwrap();
        assert_eq!(get_payload["data"]["billing_preference"], "wallet_first");
    }

    #[tokio::test]
    async fn subscription_order_respects_max_purchase_per_user_limit() {
        let app = crate::router();
        let request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/subscription/epay/pay")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "plan_id": 1
                })
                .to_string(),
            ))
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["message"], "subscription purchase limit reached");
    }

    #[tokio::test]
    async fn subscription_order_rejects_inactive_plan() {
        let app = crate::router();
        let plan_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/subscription/plans")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "name": "disabled-plan",
                    "subtitle": "Disabled plan",
                    "quota_amount": 200,
                    "price_amount": 9.99,
                    "currency": "USD",
                    "duration_unit": "month",
                    "duration_value": 1,
                    "sort_order": 1,
                    "max_purchase_per_user": 0,
                    "upgrade_group": "default",
                    "status": "disabled"
                })
                .to_string(),
            ))
            .unwrap();
        let plan_response = app.clone().oneshot(plan_request).await.unwrap();
        assert_eq!(plan_response.status(), StatusCode::CREATED);
        let plan_body = to_bytes(plan_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let plan_payload: Value = serde_json::from_slice(&plan_body).unwrap();
        let plan_id = plan_payload["data"]["id"].as_i64().unwrap();

        let create_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/subscription/epay/pay")
            .header("x-user-id", "1")
            .header("x-user-name", "admin")
            .header("x-user-role", "admin")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "plan_id": plan_id
                })
                .to_string(),
            ))
            .unwrap();
        let create_response = app.oneshot(create_request).await.unwrap();
        assert_eq!(create_response.status(), StatusCode::BAD_REQUEST);
        let create_body = to_bytes(create_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let create_payload: Value = serde_json::from_slice(&create_body).unwrap();
        assert_eq!(create_payload["message"], "subscription plan is not active");
    }

    #[tokio::test]
    async fn subscription_orders_support_user_keyword_and_pagination() {
        let app = crate::router();

        let create_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/subscription/epay/pay")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "plan_id": 1
                })
                .to_string(),
            ))
            .unwrap();
        let _ = app.clone().oneshot(create_request).await.unwrap();

        let request = axum::http::Request::builder()
            .uri("/api/subscription/orders/self?keyword=sub&page=0&page_size=1")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"]["page"], 0);
        assert_eq!(payload["data"]["page_size"], 1);
        assert_eq!(payload["data"]["items"].as_array().unwrap().len(), 1);
        assert!(payload["data"]["total"].as_u64().unwrap() >= 1);
    }

    #[tokio::test]
    async fn admin_subscription_orders_support_keyword_pagination_and_detail() {
        let app = crate::router();

        let list_request = axum::http::Request::builder()
            .uri("/api/subscription/admin/orders?keyword=basic&page=0&page_size=1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let list_response = app.clone().oneshot(list_request).await.unwrap();
        assert_eq!(list_response.status(), StatusCode::OK);
        let list_body = to_bytes(list_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let list_payload: Value = serde_json::from_slice(&list_body).unwrap();
        assert_eq!(list_payload["data"]["page"], 0);
        assert_eq!(list_payload["data"]["page_size"], 1);
        assert_eq!(list_payload["data"]["items"].as_array().unwrap().len(), 1);
        assert_eq!(list_payload["data"]["items"][0]["trade_no"], "sub-1");

        let detail_request = axum::http::Request::builder()
            .uri("/api/subscription/admin/orders/sub-1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let detail_response = app.clone().oneshot(detail_request).await.unwrap();
        assert_eq!(detail_response.status(), StatusCode::OK);
        let detail_body = to_bytes(detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let detail_payload: Value = serde_json::from_slice(&detail_body).unwrap();
        assert_eq!(detail_payload["data"]["trade_no"], "sub-1");
        assert_eq!(detail_payload["data"]["plan_name"], "basic");
        assert_eq!(
            detail_payload["data"]["provider_payload"],
            "{\"provider\":\"seed\"}"
        );
    }

    #[tokio::test]
    async fn admin_subscription_reservations_support_list_and_detail() {
        let state = AdminState::with_db(infra_db::DbPools::default());
        state
            .reserve_subscription_for_request(1000, "req-admin-1", 5)
            .await
            .unwrap();
        state
            .reserve_subscription_for_request(1000, "req-admin-2", 4)
            .await
            .unwrap();
        state
            .settle_subscription_request_delta(1000, "req-admin-2", 2)
            .await
            .unwrap();
        crate::db_support::mutate_rows::<crate::repository::AdminSubscriptionReservationRecord, _, _>(
            state.db_pools.as_ref().unwrap(),
            crate::db_queries::ADMIN_SUBSCRIPTION_RESERVATIONS_LIST_QUERY,
            |rows| {
                if let Some(row) = rows.iter_mut().find(|row| row.request_id == "req-admin-1") {
                    row.created_time -= 7200;
                }
                Ok(())
            },
        )
        .unwrap();
        let app = crate::router_with_state(state);

        let list_request = axum::http::Request::builder()
            .uri("/api/subscription/admin/reservations?keyword=req-admin&page=0&page_size=10")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let list_response = app.clone().oneshot(list_request).await.unwrap();
        assert_eq!(list_response.status(), StatusCode::OK);
        let list_body = to_bytes(list_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let list_payload: Value = serde_json::from_slice(&list_body).unwrap();
        assert_eq!(list_payload["data"]["total"], 2);
        assert_eq!(list_payload["data"]["counts_by_status"]["reserved"], 1);
        assert_eq!(list_payload["data"]["counts_by_status"]["settled"], 1);
        assert_eq!(list_payload["data"]["amounts_by_status"]["reserved"], 5);
        assert_eq!(list_payload["data"]["amounts_by_status"]["settled"], 6);
        assert_eq!(list_payload["data"]["counts_by_user"]["root"], 2);
        assert_eq!(list_payload["data"]["counts_by_plan"]["basic"], 2);
        assert_eq!(list_payload["data"]["amounts_by_user"]["root"], 11);
        assert_eq!(list_payload["data"]["amounts_by_plan"]["basic"], 11);
        let created_day_bucket = ((list_payload["data"]["items"][0]["created_time"]
            .as_i64()
            .unwrap()
            / 86_400)
            * 86_400)
            .to_string();
        assert!(
            list_payload["data"]["counts_by_created_day"][&created_day_bucket]
                .as_u64()
                .unwrap()
                >= 1
        );
        assert!(
            list_payload["data"]["amounts_by_created_day"][&created_day_bucket]
                .as_i64()
                .unwrap()
                >= 6
        );
        assert!(
            list_payload["data"]["status_counts_by_created_day"][&created_day_bucket]["settled"]
                .as_u64()
                .unwrap()
                >= 1
        );
        assert!(
            list_payload["data"]["status_amounts_by_created_day"][&created_day_bucket]["settled"]
                .as_i64()
                .unwrap()
                >= 6
        );
        let finalized_day_bucket = ((list_payload["data"]["items"][0]["finalized_time"]
            .as_i64()
            .unwrap()
            / 86_400)
            * 86_400)
            .to_string();
        assert_eq!(
            list_payload["data"]["counts_by_finalized_day"][&finalized_day_bucket],
            1
        );
        assert_eq!(
            list_payload["data"]["amounts_by_finalized_day"][&finalized_day_bucket],
            6
        );
        assert_eq!(
            list_payload["data"]["status_counts_by_finalized_day"][&finalized_day_bucket]["settled"],
            1
        );
        assert_eq!(
            list_payload["data"]["status_amounts_by_finalized_day"][&finalized_day_bucket]["settled"],
            6
        );
        assert_eq!(list_payload["data"]["total_amount"], 11);
        assert_eq!(list_payload["data"]["settled_amount_total"], 6);
        assert!(
            list_payload["data"]["oldest_created_time"]
                .as_i64()
                .unwrap()
                > 0
        );
        assert!(
            list_payload["data"]["newest_created_time"]
                .as_i64()
                .unwrap()
                > 0
        );
        assert!(
            list_payload["data"]["oldest_finalized_time"]
                .as_i64()
                .unwrap()
                > 0
        );
        assert!(
            list_payload["data"]["newest_finalized_time"]
                .as_i64()
                .unwrap()
                > 0
        );
        assert_eq!(
            list_payload["data"]["items"][0]["request_id"],
            "req-admin-2"
        );
        assert_eq!(list_payload["data"]["items"][0]["username"], "root");
        assert_eq!(list_payload["data"]["items"][0]["plan_name"], "basic");
        assert_eq!(list_payload["data"]["items"][0]["amount"], 6);
        assert_eq!(list_payload["data"]["items"][0]["amount_total"], 100);
        assert_eq!(list_payload["data"]["items"][0]["amount_used"], 11);
        assert!(
            list_payload["data"]["items"][0]["created_time"]
                .as_i64()
                .unwrap()
                > 0
        );
        assert_eq!(list_payload["data"]["items"][0]["status"], "settled");
        assert!(
            list_payload["data"]["items"][0]["anomaly_flags"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        assert_eq!(list_payload["data"]["anomalous_total"], 1);
        assert_eq!(
            list_payload["data"]["counts_by_anomaly"]["stale_reserved"],
            1
        );
        assert_eq!(
            list_payload["data"]["amounts_by_anomaly"]["stale_reserved"],
            5
        );

        let detail_request = axum::http::Request::builder()
            .uri("/api/subscription/admin/reservations/req-admin-1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let detail_response = app.clone().oneshot(detail_request).await.unwrap();
        assert_eq!(detail_response.status(), StatusCode::OK);
        let detail_body = to_bytes(detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let detail_payload: Value = serde_json::from_slice(&detail_body).unwrap();
        assert_eq!(detail_payload["data"]["request_id"], "req-admin-1");
        assert_eq!(detail_payload["data"]["user_id"], 1000);
        assert_eq!(detail_payload["data"]["username"], "root");
        assert_eq!(detail_payload["data"]["plan_id"], 1);
        assert_eq!(detail_payload["data"]["plan_name"], "basic");
        assert!(detail_payload["data"]["created_time"].as_i64().unwrap() > 0);
        assert_eq!(detail_payload["data"]["status"], "reserved");
        assert_eq!(detail_payload["data"]["anomaly_flags"][0], "stale_reserved");

        let settled_request = axum::http::Request::builder()
            .uri("/api/subscription/admin/reservations?status=settled")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let settled_response = app.clone().oneshot(settled_request).await.unwrap();
        assert_eq!(settled_response.status(), StatusCode::OK);
        let settled_body = to_bytes(settled_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let settled_payload: Value = serde_json::from_slice(&settled_body).unwrap();
        assert_eq!(settled_payload["data"]["total"], 1);
        assert_eq!(
            settled_payload["data"]["items"][0]["request_id"],
            "req-admin-2"
        );
        assert_eq!(settled_payload["data"]["items"][0]["status"], "settled");

        let filtered_request = axum::http::Request::builder()
            .uri("/api/subscription/admin/reservations?user_id=1000&plan_id=1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let filtered_response = app.clone().oneshot(filtered_request).await.unwrap();
        assert_eq!(filtered_response.status(), StatusCode::OK);
        let filtered_body = to_bytes(filtered_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let filtered_payload: Value = serde_json::from_slice(&filtered_body).unwrap();
        assert_eq!(filtered_payload["data"]["total"], 2);

        let finalized_request = axum::http::Request::builder()
            .uri("/api/subscription/admin/reservations?finalized_from=1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let finalized_response = app.clone().oneshot(finalized_request).await.unwrap();
        assert_eq!(finalized_response.status(), StatusCode::OK);
        let finalized_body = to_bytes(finalized_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let finalized_payload: Value = serde_json::from_slice(&finalized_body).unwrap();
        assert_eq!(finalized_payload["data"]["total"], 1);
        assert_eq!(finalized_payload["data"]["items"][0]["status"], "settled");
        assert_eq!(finalized_payload["data"]["counts_by_status"]["settled"], 1);

        let created_from = list_payload["data"]["items"][0]["created_time"]
            .as_i64()
            .unwrap();
        let created_filtered_request = axum::http::Request::builder()
            .uri(&format!(
                "/api/subscription/admin/reservations?created_from={created_from}"
            ))
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let created_filtered_response =
            app.clone().oneshot(created_filtered_request).await.unwrap();
        assert_eq!(created_filtered_response.status(), StatusCode::OK);
        let created_filtered_body = to_bytes(created_filtered_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let created_filtered_payload: Value =
            serde_json::from_slice(&created_filtered_body).unwrap();
        assert!(created_filtered_payload["data"]["total"].as_u64().unwrap() >= 1);

        let anomalies_request = axum::http::Request::builder()
            .uri("/api/subscription/admin/reservations?anomalies_only=true")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let anomalies_response = app.clone().oneshot(anomalies_request).await.unwrap();
        assert_eq!(anomalies_response.status(), StatusCode::OK);
        let anomalies_body = to_bytes(anomalies_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let anomalies_payload: Value = serde_json::from_slice(&anomalies_body).unwrap();
        assert_eq!(anomalies_payload["data"]["total"], 1);
        assert_eq!(
            anomalies_payload["data"]["items"][0]["request_id"],
            "req-admin-1"
        );
        assert_eq!(
            anomalies_payload["data"]["items"][0]["anomaly_flags"][0],
            "stale_reserved"
        );

        let summary_request = axum::http::Request::builder()
            .uri("/api/subscription/admin/reservations/summary?status=settled")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let summary_response = app.clone().oneshot(summary_request).await.unwrap();
        assert_eq!(summary_response.status(), StatusCode::OK);
        let summary_body = to_bytes(summary_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let summary_payload: Value = serde_json::from_slice(&summary_body).unwrap();
        assert_eq!(summary_payload["data"]["total"], 1);
        assert_eq!(summary_payload["data"]["counts_by_status"]["settled"], 1);
        assert_eq!(summary_payload["data"]["amounts_by_status"]["settled"], 6);
        assert_eq!(summary_payload["data"]["top_users"][0]["key"], "root");
        assert_eq!(summary_payload["data"]["top_users"][0]["amount"], 6);
        assert_eq!(summary_payload["data"]["top_plans"][0]["key"], "basic");
        assert_eq!(summary_payload["data"]["top_plans"][0]["count"], 1);
        assert_eq!(summary_payload["data"]["anomalous_total"], 0);
        assert!(
            summary_payload["data"]["timeline"]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item["bucket"] == created_day_bucket
                    && item["created_count"].as_u64().unwrap_or(0) >= 1)
        );
        assert!(
            summary_payload["data"]["timeline"]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item["finalized_count"].as_u64().unwrap_or(0) == 1)
        );

        let anomaly_summary_request = axum::http::Request::builder()
            .uri("/api/subscription/admin/reservations/summary?anomalies_only=true")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let anomaly_summary_response = app.oneshot(anomaly_summary_request).await.unwrap();
        assert_eq!(anomaly_summary_response.status(), StatusCode::OK);
        let anomaly_summary_body = to_bytes(anomaly_summary_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let anomaly_summary_payload: Value = serde_json::from_slice(&anomaly_summary_body).unwrap();
        assert_eq!(anomaly_summary_payload["data"]["total"], 1);
        assert_eq!(anomaly_summary_payload["data"]["anomalous_total"], 1);
        assert_eq!(
            anomaly_summary_payload["data"]["counts_by_anomaly"]["stale_reserved"],
            1
        );
        assert_eq!(
            anomaly_summary_payload["data"]["amounts_by_anomaly"]["stale_reserved"],
            5
        );
    }

    #[tokio::test]
    async fn admin_user_subscriptions_support_global_list_and_detail() {
        let app = crate::router();

        let list_request = axum::http::Request::builder()
            .uri("/api/subscription/admin/user_subscriptions?keyword=root&page=0&page_size=1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let list_response = app.clone().oneshot(list_request).await.unwrap();
        assert_eq!(list_response.status(), StatusCode::OK);
        let list_body = to_bytes(list_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let list_payload: Value = serde_json::from_slice(&list_body).unwrap();
        assert_eq!(list_payload["data"]["page"], 0);
        assert_eq!(list_payload["data"]["page_size"], 1);
        assert_eq!(
            list_payload["data"]["items"][0]["subscription"]["user_id"],
            1000
        );
        assert_eq!(
            list_payload["data"]["items"][0]["subscription"]["plan_id"],
            1
        );
        assert_eq!(
            list_payload["data"]["items"][0]["subscription"]["source"],
            "purchase"
        );

        let detail_request = axum::http::Request::builder()
            .uri("/api/subscription/admin/user_subscriptions/1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let detail_response = app.clone().oneshot(detail_request).await.unwrap();
        assert_eq!(detail_response.status(), StatusCode::OK);
        let detail_body = to_bytes(detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let detail_payload: Value = serde_json::from_slice(&detail_body).unwrap();
        assert_eq!(detail_payload["data"]["subscription"]["id"], 1);
        assert_eq!(detail_payload["data"]["subscription"]["user_id"], 1000);
        assert_eq!(detail_payload["data"]["subscription"]["plan_id"], 1);
        assert_eq!(detail_payload["data"]["subscription"]["status"], "active");
        assert_eq!(detail_payload["data"]["subscription"]["source"], "purchase");
    }

    #[tokio::test]
    async fn admin_subscription_invalidate_and_delete_endpoints_work() {
        let app = crate::router();

        let invalidate_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/subscription/admin/user_subscriptions/1/invalidate")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let invalidate_response = app.clone().oneshot(invalidate_request).await.unwrap();
        assert_eq!(invalidate_response.status(), StatusCode::OK);
        let invalidate_body = to_bytes(invalidate_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let invalidate_payload: Value = serde_json::from_slice(&invalidate_body).unwrap();
        assert_eq!(invalidate_payload["data"]["state"], "cancelled");

        let delete_request = axum::http::Request::builder()
            .method("DELETE")
            .uri("/api/subscription/admin/user_subscriptions/1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let delete_response = app.oneshot(delete_request).await.unwrap();
        assert_eq!(delete_response.status(), StatusCode::OK);
        let delete_body = to_bytes(delete_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let delete_payload: Value = serde_json::from_slice(&delete_body).unwrap();
        assert_eq!(delete_payload["data"]["deleted"], true);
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
        let groups_body = to_bytes(groups_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let groups_payload: Value = serde_json::from_slice(&groups_body).unwrap();
        assert_json_fixture(
            &groups_payload,
            include_str!("fixtures/user_groups_root.json"),
        );

        let token_request = axum::http::Request::builder()
            .uri("/api/user/token")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let token_response = app.clone().oneshot(token_request).await.unwrap();
        assert_eq!(token_response.status(), StatusCode::OK);
        let token_body = to_bytes(token_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let token_payload: Value = serde_json::from_slice(&token_body).unwrap();
        let first_token = token_payload["data"]["access_token"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(!first_token.is_empty());

        let token_request_repeat = axum::http::Request::builder()
            .uri("/api/user/token")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let token_response_repeat = app.oneshot(token_request_repeat).await.unwrap();
        assert_eq!(token_response_repeat.status(), StatusCode::OK);
        let token_body_repeat = to_bytes(token_response_repeat.into_body(), usize::MAX)
            .await
            .unwrap();
        let token_payload_repeat: Value = serde_json::from_slice(&token_body_repeat).unwrap();
        assert_eq!(token_payload_repeat["data"]["access_token"], first_token);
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
        let setup_body = to_bytes(setup_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let setup_payload: Value = serde_json::from_slice(&setup_body).unwrap();
        assert_eq!(setup_payload["data"]["initialized"], true);

        let notice_request = axum::http::Request::builder()
            .uri("/api/notice")
            .body(Body::empty())
            .unwrap();
        let notice_response = app.clone().oneshot(notice_request).await.unwrap();
        assert_eq!(notice_response.status(), StatusCode::OK);
        let notice_body = to_bytes(notice_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let notice_payload: Value = serde_json::from_slice(&notice_body).unwrap();
        assert_eq!(
            notice_payload["data"]["content"],
            "Rust rewrite bootstrap notice"
        );

        let about_request = axum::http::Request::builder()
            .uri("/api/about")
            .body(Body::empty())
            .unwrap();
        let about_response = app.oneshot(about_request).await.unwrap();
        assert_eq!(about_response.status(), StatusCode::OK);
        let about_body = to_bytes(about_response.into_body(), usize::MAX)
            .await
            .unwrap();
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
        let option_body = to_bytes(option_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let option_payload: Value = serde_json::from_slice(&option_body).unwrap();
        assert_eq!(
            option_payload["data"]["options"]["SystemName"],
            "new-api-rust"
        );

        let option_cache_request = axum::http::Request::builder()
            .uri("/api/option/channel_affinity_cache")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let option_cache_response = app.clone().oneshot(option_cache_request).await.unwrap();
        assert_eq!(option_cache_response.status(), StatusCode::OK);
        let option_cache_body = to_bytes(option_cache_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let option_cache_payload: Value = serde_json::from_slice(&option_cache_body).unwrap();
        assert!(option_cache_payload["data"]["by_rule_name"].is_object());

        let reset_ratio_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/option/rest_model_ratio")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let reset_ratio_response = app.clone().oneshot(reset_ratio_request).await.unwrap();
        assert_eq!(reset_ratio_response.status(), StatusCode::OK);
        let reset_ratio_body = to_bytes(reset_ratio_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let reset_ratio_payload: Value = serde_json::from_slice(&reset_ratio_body).unwrap();
        assert_eq!(reset_ratio_payload["data"]["message"], "重置模型倍率成功");

        let log_request = axum::http::Request::builder()
            .uri("/api/log")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let log_response = app.clone().oneshot(log_request).await.unwrap();
        assert_eq!(log_response.status(), StatusCode::OK);
        let log_body = to_bytes(log_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let log_payload: Value = serde_json::from_slice(&log_body).unwrap();
        assert_eq!(log_payload["data"]["items"][0]["model"], "gpt-4.1");
        assert_eq!(log_payload["data"]["total"], 3);
        assert_eq!(log_payload["data"]["page"], 0);
        assert_eq!(log_payload["data"]["page_size"], 20);

        let filtered_log_request = axum::http::Request::builder()
            .uri("/api/log?model=claude&page=0&page_size=1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let filtered_log_response = app.clone().oneshot(filtered_log_request).await.unwrap();
        assert_eq!(filtered_log_response.status(), StatusCode::OK);
        let filtered_log_body = to_bytes(filtered_log_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let filtered_log_payload: Value = serde_json::from_slice(&filtered_log_body).unwrap();
        assert_json_fixture(
            &filtered_log_payload,
            include_str!("fixtures/log_list_filtered_claude.json"),
        );

        let status_log_request = axum::http::Request::builder()
            .uri("/api/log?status=success")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let status_log_response = app.clone().oneshot(status_log_request).await.unwrap();
        assert_eq!(status_log_response.status(), StatusCode::OK);
        let status_log_body = to_bytes(status_log_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let status_log_payload: Value = serde_json::from_slice(&status_log_body).unwrap();
        assert_eq!(status_log_payload["data"]["total"], 3);

        let request_id_log_request = axum::http::Request::builder()
            .uri("/api/log?request_id=req-log-2")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let request_id_log_response = app.clone().oneshot(request_id_log_request).await.unwrap();
        assert_eq!(request_id_log_response.status(), StatusCode::OK);
        let request_id_log_body = to_bytes(request_id_log_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let request_id_log_payload: Value = serde_json::from_slice(&request_id_log_body).unwrap();
        assert_eq!(request_id_log_payload["data"]["total"], 1);
        assert_eq!(
            request_id_log_payload["data"]["items"][0]["request_id"],
            "req-log-2"
        );

        let user_log_request = axum::http::Request::builder()
            .uri("/api/log?user=root")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let user_log_response = app.clone().oneshot(user_log_request).await.unwrap();
        assert_eq!(user_log_response.status(), StatusCode::OK);
        let user_log_body = to_bytes(user_log_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let user_log_payload: Value = serde_json::from_slice(&user_log_body).unwrap();
        assert_eq!(user_log_payload["data"]["total"], 3);

        let time_window_log_request = axum::http::Request::builder()
            .uri("/api/log?created_from=1710000050&created_to=1710000200")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let time_window_log_response = app.clone().oneshot(time_window_log_request).await.unwrap();
        assert_eq!(time_window_log_response.status(), StatusCode::OK);
        let time_window_log_body = to_bytes(time_window_log_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let time_window_log_payload: Value = serde_json::from_slice(&time_window_log_body).unwrap();
        assert_json_fixture(
            &time_window_log_payload,
            include_str!("fixtures/log_list_filtered_time_window.json"),
        );

        let channel_group_log_request = axum::http::Request::builder()
            .uri("/api/log?type=2&channel_id=2&token_id=2&group=fallback")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let channel_group_log_response = app
            .clone()
            .oneshot(channel_group_log_request)
            .await
            .unwrap();
        assert_eq!(channel_group_log_response.status(), StatusCode::OK);
        let channel_group_log_body = to_bytes(channel_group_log_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let channel_group_log_payload: Value =
            serde_json::from_slice(&channel_group_log_body).unwrap();
        assert_json_fixture(
            &channel_group_log_payload,
            include_str!("fixtures/log_list_filtered_channel_group.json"),
        );

        let created_from_request = axum::http::Request::builder()
            .uri("/api/log?created_from=1710000050")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let created_from_response = app.clone().oneshot(created_from_request).await.unwrap();
        assert_eq!(created_from_response.status(), StatusCode::OK);
        let created_from_body = to_bytes(created_from_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let created_from_payload: Value = serde_json::from_slice(&created_from_body).unwrap();
        assert!(created_from_payload["data"]["total"].as_i64().unwrap() >= 1);
        assert!(
            created_from_payload["data"]["items"]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item["request_id"] == "req-log-2")
        );

        let created_to_request = axum::http::Request::builder()
            .uri("/api/log?created_to=1710000000")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let created_to_response = app.clone().oneshot(created_to_request).await.unwrap();
        assert_eq!(created_to_response.status(), StatusCode::OK);
        let created_to_body = to_bytes(created_to_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let created_to_payload: Value = serde_json::from_slice(&created_to_body).unwrap();
        assert_eq!(created_to_payload["data"]["total"], 1);
        assert_eq!(
            created_to_payload["data"]["items"][0]["request_id"],
            "req-log-1"
        );

        let contains_group_request = axum::http::Request::builder()
            .uri("/api/log?group=fall")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let contains_group_response = app.clone().oneshot(contains_group_request).await.unwrap();
        assert_eq!(contains_group_response.status(), StatusCode::OK);
        let contains_group_body = to_bytes(contains_group_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let contains_group_payload: Value = serde_json::from_slice(&contains_group_body).unwrap();
        assert_eq!(contains_group_payload["data"]["total"], 1);
        assert_eq!(
            contains_group_payload["data"]["items"][0]["group"],
            "fallback"
        );

        let exact_status_request = axum::http::Request::builder()
            .uri("/api/log?status=succ")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let exact_status_response = app.clone().oneshot(exact_status_request).await.unwrap();
        assert_eq!(exact_status_response.status(), StatusCode::OK);
        let exact_status_body = to_bytes(exact_status_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let exact_status_payload: Value = serde_json::from_slice(&exact_status_body).unwrap();
        assert_eq!(exact_status_payload["data"]["total"], 0);
        assert_eq!(exact_status_payload["data"]["items"], serde_json::json!([]));

        let empty_page_request = axum::http::Request::builder()
            .uri("/api/log?channel_id=999&page=3&page_size=0")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let empty_page_response = app.clone().oneshot(empty_page_request).await.unwrap();
        assert_eq!(empty_page_response.status(), StatusCode::OK);
        let empty_page_body = to_bytes(empty_page_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let empty_page_payload: Value = serde_json::from_slice(&empty_page_body).unwrap();
        assert_eq!(empty_page_payload["data"]["total"], 0);
        assert_eq!(empty_page_payload["data"]["page"], 3);
        assert_eq!(empty_page_payload["data"]["page_size"], 1);
        assert_eq!(empty_page_payload["data"]["items"], serde_json::json!([]));

        let invalid_type_request = axum::http::Request::builder()
            .uri("/api/log?type=abc")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let invalid_type_response = app.clone().oneshot(invalid_type_request).await.unwrap();
        assert_eq!(invalid_type_response.status(), StatusCode::BAD_REQUEST);

        let go_alias_request = axum::http::Request::builder()
            .uri("/api/log?username=root&token_name=fallback-token&model_name=claude&channel=2&start_timestamp=1710000050&end_timestamp=1710000200")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let go_alias_response = app.oneshot(go_alias_request).await.unwrap();
        assert_eq!(go_alias_response.status(), StatusCode::OK);
        let go_alias_body = to_bytes(go_alias_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let go_alias_payload: Value = serde_json::from_slice(&go_alias_body).unwrap();
        assert_eq!(go_alias_payload["data"]["total"], 1);
        assert_eq!(
            go_alias_payload["data"]["items"][0]["request_id"],
            "req-log-2"
        );
    }

    #[tokio::test]
    async fn admin_user_endpoints_support_filtering_updates_and_permission_checks() {
        let app = crate::router();

        let filtered_request = axum::http::Request::builder()
            .uri("/api/user?keyword=root&group=default&page=0&page_size=1")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let filtered_response = app.clone().oneshot(filtered_request).await.unwrap();
        assert_eq!(filtered_response.status(), StatusCode::OK);
        let filtered_body = to_bytes(filtered_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let filtered_payload: Value = serde_json::from_slice(&filtered_body).unwrap();
        assert_eq!(filtered_payload["data"]["total"], 1);
        assert_eq!(filtered_payload["data"]["items"][0]["username"], "root");

        let search_alias_request = axum::http::Request::builder()
            .uri("/api/user/search?keyword=root&group=default&page=0&page_size=1")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let search_alias_response = app.clone().oneshot(search_alias_request).await.unwrap();
        assert_eq!(search_alias_response.status(), StatusCode::OK);
        let search_alias_body = to_bytes(search_alias_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let search_alias_payload: Value = serde_json::from_slice(&search_alias_body).unwrap();
        assert_eq!(search_alias_payload["data"]["total"], 1);
        assert_eq!(search_alias_payload["data"]["items"][0]["username"], "root");

        let forbidden_request = axum::http::Request::builder()
            .uri("/api/user/1000")
            .header("x-user-id", "1")
            .header("x-user-name", "admin")
            .header("x-user-role", "admin")
            .body(Body::empty())
            .unwrap();
        let forbidden_response = app.clone().oneshot(forbidden_request).await.unwrap();
        assert_eq!(forbidden_response.status(), StatusCode::FORBIDDEN);

        let update_request = axum::http::Request::builder()
            .method("PUT")
            .uri("/api/user")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "id": 1,
                    "username": "admin",
                    "display_name": "Admin Ops",
                    "role": 50,
                    "status": 2,
                    "email": "admin-ops@example.com",
                    "github_id": "gh_admin_ops",
                    "discord_id": "discord_admin_ops",
                    "oidc_id": "oidc_admin_ops",
                    "wechat_id": "wechat_admin_ops",
                    "telegram_id": "telegram_admin_ops",
                    "group": "ops",
                    "groups": ["default", "ops"],
                    "quota": 2048,
                    "used_quota": 512,
                    "request_count": 21,
                    "aff_code": "AFFOPS1",
                    "aff_count": 4,
                    "aff_quota": 55,
                    "aff_history_quota": 144,
                    "inviter_id": 1000,
                    "remark": "ops owner",
                    "stripe_customer": "cus_admin_ops",
                    "linux_do_id": "linuxdo_admin_ops",
                    "billing_preference": "wallet_first",
                    "setting": "{\"theme\":\"light\",\"language\":\"en\",\"notifications\":false}"
                })
                .to_string(),
            ))
            .unwrap();
        let update_response = app.clone().oneshot(update_request).await.unwrap();
        assert_eq!(update_response.status(), StatusCode::OK);
        let update_body = to_bytes(update_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let update_payload: Value = serde_json::from_slice(&update_body).unwrap();
        assert_eq!(update_payload["data"]["display_name"], "Admin Ops");
        assert_eq!(update_payload["data"]["group"], "ops");
        assert_eq!(update_payload["data"]["quota"], 2048);

        let detail_request = axum::http::Request::builder()
            .uri("/api/user/1")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let detail_response = app.clone().oneshot(detail_request).await.unwrap();
        assert_eq!(detail_response.status(), StatusCode::OK);
        let detail_body = to_bytes(detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let detail_payload: Value = serde_json::from_slice(&detail_body).unwrap();
        assert_eq!(detail_payload["data"]["status"], 2);
        assert_eq!(detail_payload["data"]["email"], "admin-ops@example.com");
        assert_eq!(
            detail_payload["data"]["groups"],
            serde_json::json!(["default", "ops"])
        );
        assert_eq!(detail_payload["data"]["used_quota"], 512);
        assert_eq!(detail_payload["data"]["request_count"], 21);
        assert_eq!(detail_payload["data"]["aff_code"], "AFFOPS1");
        assert_eq!(detail_payload["data"]["inviter_id"], 1000);
        assert_eq!(detail_payload["data"]["remark"], "ops owner");
        assert_eq!(detail_payload["data"]["stripe_customer"], "cus_admin_ops");
        assert_eq!(detail_payload["data"]["github_id"], "gh_admin_ops");
        assert_eq!(detail_payload["data"]["linux_do_id"], "linuxdo_admin_ops");

        let clear_binding_request = axum::http::Request::builder()
            .method("DELETE")
            .uri("/api/user/1/bindings/github")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let clear_binding_response = app.clone().oneshot(clear_binding_request).await.unwrap();
        assert_eq!(clear_binding_response.status(), StatusCode::OK);
        let clear_binding_body = to_bytes(clear_binding_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let clear_binding_payload: Value = serde_json::from_slice(&clear_binding_body).unwrap();
        assert_eq!(clear_binding_payload["data"]["github_id"], "");

        let invalid_binding_request = axum::http::Request::builder()
            .method("DELETE")
            .uri("/api/user/1/bindings/unknown")
            .header("x-user-id", "1000")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let invalid_binding_response = app.clone().oneshot(invalid_binding_request).await.unwrap();
        assert_eq!(invalid_binding_response.status(), StatusCode::BAD_REQUEST);

        let forbidden_clear_request = axum::http::Request::builder()
            .method("DELETE")
            .uri("/api/user/1000/bindings/github")
            .header("x-user-id", "1")
            .header("x-user-name", "admin")
            .header("x-user-role", "admin")
            .body(Body::empty())
            .unwrap();
        let forbidden_clear_response = app.oneshot(forbidden_clear_request).await.unwrap();
        assert_eq!(forbidden_clear_response.status(), StatusCode::FORBIDDEN);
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
        let log_body = to_bytes(log_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let log_payload: Value = serde_json::from_slice(&log_body).unwrap();
        assert_eq!(log_payload["data"]["total"], 3);
        assert_eq!(
            log_payload["data"]["items"][2]["model"],
            "token:create:audit-token"
        );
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
        let option_get_body = to_bytes(option_get_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let option_get_payload: Value = serde_json::from_slice(&option_get_body).unwrap();
        assert_eq!(
            option_get_payload["data"]["options"]["Notice"],
            "Updated notice"
        );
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
        let log_body = to_bytes(log_response.into_body(), usize::MAX)
            .await
            .unwrap();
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
        let detail_body = to_bytes(detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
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
        let create_token_body = to_bytes(create_token_response.into_body(), usize::MAX)
            .await
            .unwrap();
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
        let token_detail_body = to_bytes(token_detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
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
                    "channel": {
                        "type": 5,
                        "name": "gemini-primary",
                        "key": "sk-gemini-primary",
                        "openai_organization": "org-gemini",
                        "group": "default",
                        "models": "gemini-2.5-pro",
                        "status": "enabled",
                        "test_model": "gemini-2.5-pro",
                        "base_url": "https://gemini.example",
                        "priority": 7,
                        "weight": 11,
                        "tag": "gemini",
                        "remark": "gemini prod",
                        "model_mapping": "{\"gemini-2.5-pro\":\"gemini-2.5-pro-latest\"}",
                        "status_code_mapping": "{\"500\":503}",
                        "other_info": "{\"region\":\"ap-sg\"}",
                        "setting": "{\"proxy\":\"gemini\"}",
                        "settings": "{\"vertex_key_type\":\"json\"}",
                        "param_override": "{\"temperature\":0.1}",
                        "header_override": "{\"x-provider\":\"gemini\"}",
                        "auto_ban": 0
                    }
                })
                .to_string(),
            ))
            .unwrap();
        let create_channel_response = app.clone().oneshot(create_channel).await.unwrap();
        assert_eq!(create_channel_response.status(), StatusCode::CREATED);
        let create_channel_body = to_bytes(create_channel_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let create_channel_payload: Value = serde_json::from_slice(&create_channel_body).unwrap();
        assert_eq!(create_channel_payload["data"]["name"], "gemini-primary");
        assert_eq!(create_channel_payload["data"]["type"], 5);
        assert_eq!(
            create_channel_payload["data"]["settings"],
            "{\"vertex_key_type\":\"json\"}"
        );
        assert_eq!(create_channel_payload["data"]["auto_ban"], 0);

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
                    "models": ["gemini-2.5-pro"],
                    "type": 5,
                    "key": "sk-gemini-primary-v2",
                    "test_model": "gemini-2.5-pro",
                    "status": "disabled",
                    "base_url": "https://gemini-v2.example",
                    "priority": 9,
                    "weight": 15,
                    "tag": "ops-gemini",
                    "remark": "rotated",
                    "settings": "{\"vertex_key_type\":\"pem\"}",
                    "auto_ban": 1
                })
                .to_string(),
            ))
            .unwrap();
        let update_channel_response = app.clone().oneshot(update_channel).await.unwrap();
        assert_eq!(update_channel_response.status(), StatusCode::OK);
        let update_channel_body = to_bytes(update_channel_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let update_channel_payload: Value = serde_json::from_slice(&update_channel_body).unwrap();
        assert_eq!(update_channel_payload["data"]["status"], "disabled");
        assert_eq!(
            update_channel_payload["data"]["settings"],
            "{\"vertex_key_type\":\"pem\"}"
        );

        let channel_list = axum::http::Request::builder()
            .uri("/api/channel")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let channel_list_response = app.clone().oneshot(channel_list).await.unwrap();
        assert_eq!(channel_list_response.status(), StatusCode::OK);
        let channel_list_body = to_bytes(channel_list_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let channel_list_payload: Value = serde_json::from_slice(&channel_list_body).unwrap();
        assert_eq!(channel_list_payload["data"]["total"], 3);
        assert_eq!(channel_list_payload["data"]["type_counts"]["5"], 1);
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
        let token_list_body = to_bytes(token_list_response.into_body(), usize::MAX)
            .await
            .unwrap();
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
        let token_detail_body = to_bytes(token_detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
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
        let token_key_body = to_bytes(token_key_response.into_body(), usize::MAX)
            .await
            .unwrap();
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
        let channel_list_body = to_bytes(channel_list_response.into_body(), usize::MAX)
            .await
            .unwrap();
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
        let channel_detail_body = to_bytes(channel_detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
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
        let create_body = to_bytes(create_response.into_body(), usize::MAX)
            .await
            .unwrap();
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
        let update_body = to_bytes(update_response.into_body(), usize::MAX)
            .await
            .unwrap();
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
        let detail_body = to_bytes(detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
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
        let create_body = to_bytes(create_response.into_body(), usize::MAX)
            .await
            .unwrap();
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
        let update_body = to_bytes(update_response.into_body(), usize::MAX)
            .await
            .unwrap();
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
        let channel_list_body = to_bytes(channel_list_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let channel_list_payload: Value = serde_json::from_slice(&channel_list_body).unwrap();
        assert_eq!(channel_list_payload["data"]["total"], 3);
        assert_eq!(
            channel_list_payload["data"]["items"][2]["name"],
            "gemini-primary-v2"
        );
    }

    #[tokio::test]
    async fn channel_write_routes_reject_invalid_json_payload_fields() {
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
                    "name": "bad-json-channel",
                    "group": "default",
                    "models": ["gpt-4.1"],
                    "status_code_mapping": "{\"oops\":\"bad\"}"
                })
                .to_string(),
            ))
            .unwrap();
        let create_response = app.clone().oneshot(create).await.unwrap();
        assert_eq!(create_response.status(), StatusCode::BAD_REQUEST);

        let update = axum::http::Request::builder()
            .method("PUT")
            .uri("/api/channel")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "id": 1,
                    "name": "openai-primary",
                    "group": "default",
                    "models": ["gpt-4.1"],
                    "param_override": "{bad"
                })
                .to_string(),
            ))
            .unwrap();
        let update_response = app.oneshot(update).await.unwrap();
        assert_eq!(update_response.status(), StatusCode::BAD_REQUEST);
    }
}
