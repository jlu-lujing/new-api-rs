use infra_db::{InMemoryQueryStore, QueryKey};
use serde_json::Value;
use serde_json::json;
use std::collections::HashMap;

pub const ADMIN_MODELS_LIST_QUERY: QueryKey = QueryKey::new("admin.models.list");
pub const ADMIN_VENDORS_LIST_QUERY: QueryKey = QueryKey::new("admin.vendors.list");
pub const ADMIN_TOKENS_LIST_QUERY: QueryKey = QueryKey::new("admin.tokens.list");
pub const ADMIN_CHANNELS_LIST_QUERY: QueryKey = QueryKey::new("admin.channels.list");
pub const ADMIN_USERS_LIST_QUERY: QueryKey = QueryKey::new("admin.users.list");
pub const ADMIN_SUBSCRIPTION_PLANS_LIST_QUERY: QueryKey =
    QueryKey::new("admin.subscription_plans.list");
pub const ADMIN_USER_SUBSCRIPTIONS_LIST_QUERY: QueryKey =
    QueryKey::new("admin.user_subscriptions.list");
pub const ADMIN_SUBSCRIPTION_RESERVATIONS_LIST_QUERY: QueryKey =
    QueryKey::new("admin.subscription_reservations.list");
pub const ADMIN_SUBSCRIPTION_ORDERS_LIST_QUERY: QueryKey =
    QueryKey::new("admin.subscription_orders.list");
pub const ADMIN_TOPUPS_LIST_QUERY: QueryKey = QueryKey::new("admin.topups.list");
pub const ADMIN_OPTIONS_LIST_QUERY: QueryKey = QueryKey::new("admin.options.list");
pub const ADMIN_LOGS_LIST_QUERY: QueryKey = QueryKey::new("admin.logs.list");
pub const ADMIN_PREFILL_GROUPS_LIST_QUERY: QueryKey = QueryKey::new("admin.prefill_groups.list");
pub const ADMIN_REDEMPTIONS_LIST_QUERY: QueryKey = QueryKey::new("admin.redemptions.list");
pub const ADMIN_CUSTOM_OAUTH_PROVIDERS_LIST_QUERY: QueryKey =
    QueryKey::new("admin.custom_oauth_providers.list");
pub const ADMIN_CHECKINS_LIST_QUERY: QueryKey = QueryKey::new("admin.checkins.list");
pub const ADMIN_DEPLOYMENTS_LIST_QUERY: QueryKey = QueryKey::new("admin.deployments.list");
pub const ADMIN_TASKS_LIST_QUERY: QueryKey = QueryKey::new("admin.tasks.list");
pub const ADMIN_MJ_LIST_QUERY: QueryKey = QueryKey::new("admin.mj.list");
pub const ADMIN_OAUTH_STATES_LIST_QUERY: QueryKey = QueryKey::new("admin.oauth_states.list");
pub const ADMIN_PENDING_TWO_FA_LOGINS_LIST_QUERY: QueryKey =
    QueryKey::new("admin.pending_two_fa_logins.list");
pub const ADMIN_CODEX_OAUTH_FLOWS_LIST_QUERY: QueryKey =
    QueryKey::new("admin.codex_oauth_flows.list");
pub const ADMIN_VERIFICATIONS_LIST_QUERY: QueryKey = QueryKey::new("admin.verifications.list");

pub fn default_admin_seed_rows() -> HashMap<String, Vec<Value>> {
    HashMap::from([
        (
            ADMIN_TOKENS_LIST_QUERY.as_str().to_string(),
            vec![
                json!({"id": 1, "user_id": 1000, "name": "default-token", "key": "sk-default", "group": "default", "status": "enabled", "created_time": 1710000000, "accessed_time": 1710000100, "expired_time": -1, "remain_quota": 5000, "unlimited_quota": false, "model_limits_enabled": true, "model_limits": ["gpt-4.1", "gpt-4o"], "used_quota": 42, "cross_group_retry": false, "allowed_ips": ["127.0.0.1"]}),
                json!({"id": 2, "user_id": 1, "name": "fallback-token", "key": "sk-fallback", "group": "fallback", "status": "enabled", "created_time": 1710000200, "accessed_time": 1710000300, "expired_time": -1, "remain_quota": 1000, "unlimited_quota": false, "model_limits_enabled": false, "model_limits": [], "used_quota": 18, "cross_group_retry": true, "allowed_ips": []}),
            ],
        ),
        (
            ADMIN_CHANNELS_LIST_QUERY.as_str().to_string(),
            vec![
                json!({"id": 1, "type": 0, "name": "openai-primary", "key": "sk-channel-openai", "openai_organization": "org-openai-main", "test_model": "gpt-4.1", "group": "default", "status": "enabled", "models": ["gpt-4.1", "gpt-4o"], "weight": 100, "priority": 10, "created_time": 1710000000, "base_url": "https://api.openai.example", "balance": 12.5, "balance_updated_time": 1710000400, "used_quota": 512, "test_time": 1710000450, "response_time": 1200, "auto_ban": 1, "model_mapping": "{\"gpt-4o\":\"gpt-4o-2024-08-06\"}", "status_code_mapping": "{\"429\":503}", "other_info": "{\"region\":\"us-east-1\"}", "setting": "{\"proxy\":\"direct\"}", "settings": "{\"allow_service_tier\":true}", "channel_info": {}, "param_override": "{\"temperature\":0.2}", "header_override": "{\"x-env\":\"prod\"}", "remark": "primary production channel", "tag": "primary"}),
                json!({"id": 2, "type": 1, "name": "anthropic-fallback", "key": "sk-channel-anthropic", "openai_organization": "", "test_model": "claude-3-7-sonnet", "group": "fallback", "status": "enabled", "models": ["claude-3-7-sonnet"], "weight": 80, "priority": 5, "created_time": 1710000200, "base_url": "https://api.anthropic.example", "balance": 0.0, "balance_updated_time": 1710000500, "used_quota": 128, "test_time": 1710000550, "response_time": 900, "auto_ban": 1, "model_mapping": "{}", "status_code_mapping": "{\"529\":503}", "other_info": "{\"region\":\"fallback\"}", "setting": "{\"proxy\":\"fallback\"}", "settings": "{\"claude_beta_query\":false}", "channel_info": {"is_multi_key": true, "multi_key_mode": "random"}, "param_override": "{}", "header_override": "{\"x-env\":\"fallback\"}", "remark": "fallback channel", "tag": "fallback"}),
            ],
        ),
        (
            ADMIN_MODELS_LIST_QUERY.as_str().to_string(),
            vec![
                json!({"id": 1, "name": "gpt-4.1", "vendor_id": 1, "status": "Enabled"}),
                json!({"id": 2, "name": "claude-3-7-sonnet", "vendor_id": 2, "status": "Enabled"}),
                json!({"id": 3, "name": "gemini-2.5-pro", "vendor_id": 3, "status": "Enabled"}),
            ],
        ),
        (
            ADMIN_VENDORS_LIST_QUERY.as_str().to_string(),
            vec![
                json!({"id": 1, "name": "openai", "description": "OpenAI"}),
                json!({"id": 2, "name": "anthropic", "description": "Anthropic"}),
                json!({"id": 3, "name": "google", "description": "Google"}),
            ],
        ),
        (
            ADMIN_USERS_LIST_QUERY.as_str().to_string(),
            vec![
                json!({"id": 1, "username": "admin", "display_name": "Admin", "role": "admin", "status": 1, "email": "admin@example.com", "github_id": "gh_admin_1", "discord_id": "discord_admin_1", "oidc_id": "oidc_admin_1", "wechat_id": "wechat_admin_1", "telegram_id": "telegram_admin_1", "default_group": "default", "groups": ["default", "fallback"], "quota": 1000, "used_quota": 256, "request_count": 12, "aff_code": "AFFADM1", "aff_count": 1, "aff_quota": 40, "aff_history_quota": 80, "inviter_id": 1000, "remark": "finance owner", "stripe_customer": "cus_admin_001", "linux_do_id": "linuxdo_admin_1", "access_token": "", "passkey_enabled": false, "passkey_last_used_at": null, "two_fa_enabled": false, "two_fa_locked": false, "backup_codes_remaining": 0, "billing_preference": "wallet_first", "setting": "{\"theme\":\"light\",\"language\":\"en\",\"notifications\":true}"}),
                json!({"id": 1000, "username": "root", "display_name": "Root", "role": "root", "status": 1, "email": "root@example.com", "github_id": "gh_root_1", "discord_id": "discord_root_1", "oidc_id": "oidc_root_1", "wechat_id": "wechat_root_1", "telegram_id": "telegram_root_1", "default_group": "default", "groups": ["default", "fallback"], "quota": 5000, "used_quota": 2048, "request_count": 88, "aff_code": "AFFROOT", "aff_count": 3, "aff_quota": 120, "aff_history_quota": 360, "inviter_id": 0, "remark": "platform owner", "stripe_customer": "cus_root_001", "linux_do_id": "linuxdo_root_1", "access_token": "", "passkey_enabled": true, "passkey_last_used_at": 1710000200, "two_fa_enabled": true, "two_fa_locked": false, "backup_codes_remaining": 6, "billing_preference": "subscription_first", "setting": "{\"theme\":\"dark\",\"language\":\"zh-CN\",\"notifications\":false}"}),
            ],
        ),
        (
            ADMIN_SUBSCRIPTION_PLANS_LIST_QUERY.as_str().to_string(),
            vec![
                json!({"id": 1, "name": "basic", "subtitle": "Starter plan", "quota_amount": 100, "price_amount": 9.99, "currency": "USD", "duration_unit": "month", "duration_value": 1, "custom_seconds": 0, "sort_order": 100, "stripe_price_id": "price_basic", "creem_product_id": "creem_basic", "max_purchase_per_user": 1, "upgrade_group": "default", "quota_reset_period": "monthly", "quota_reset_custom_seconds": 0, "created_at": 1710000000, "updated_at": 1710000300, "status": "Active"}),
                json!({"id": 2, "name": "pro", "subtitle": "Professional plan", "quota_amount": 1000, "price_amount": 29.99, "currency": "USD", "duration_unit": "custom", "duration_value": 3600, "custom_seconds": 3600, "sort_order": 90, "stripe_price_id": "", "creem_product_id": "", "max_purchase_per_user": 0, "upgrade_group": "fallback", "quota_reset_period": "never", "quota_reset_custom_seconds": 0, "created_at": 1710000400, "updated_at": 1710000500, "status": "Draft"}),
            ],
        ),
        (
            ADMIN_USER_SUBSCRIPTIONS_LIST_QUERY.as_str().to_string(),
            vec![
                json!({"id": 1, "user_id": 1000, "plan_id": 1, "state": "Active", "cycle": "Monthly", "source": "purchase", "amount_total": 100, "amount_used": 0}),
                json!({"id": 2, "user_id": 1, "plan_id": 1, "state": "Active", "cycle": "Monthly", "source": "admin_bind", "amount_total": 100, "amount_used": 0}),
            ],
        ),
        (
            ADMIN_SUBSCRIPTION_RESERVATIONS_LIST_QUERY
                .as_str()
                .to_string(),
            vec![],
        ),
        (
            ADMIN_SUBSCRIPTION_ORDERS_LIST_QUERY.as_str().to_string(),
            vec![json!({
                "id": 1,
                "user_id": 1000,
                "username": "root",
                "plan_id": 1,
                "plan_name": "basic",
                "money": 9.99,
                "trade_no": "sub-1",
                "payment_method": "stripe",
                "status": "success",
                "create_time": 1_710_000_000,
                "complete_time": 1_710_000_060,
                "provider_payload": "{\"provider\":\"seed\"}"
            })],
        ),
        (
            ADMIN_TOPUPS_LIST_QUERY.as_str().to_string(),
            vec![
                json!({"id": 1, "user_id": 1000, "username": "root", "amount": 100, "money": 9.99, "status": "success", "payment_method": "stripe", "trade_no": "topup-1", "create_time": 1710000000, "complete_time": 1710000060}),
                json!({"id": 2, "user_id": 1, "username": "admin", "amount": 200, "money": 19.99, "status": "pending", "payment_method": "epay", "trade_no": "topup-2", "create_time": 1710000100, "complete_time": null}),
            ],
        ),
        (
            ADMIN_OPTIONS_LIST_QUERY.as_str().to_string(),
            vec![
                json!({"key": "Notice", "value": "Rust rewrite bootstrap notice"}),
                json!({"key": "SystemName", "value": "new-api-rust"}),
                json!({"key": "AboutTitle", "value": "New API Rust"}),
                json!({"key": "AboutDescription", "value": "Compatibility-oriented backend rewrite bootstrap"}),
                json!({"key": "TopupEnableOnline", "value": "true"}),
                json!({"key": "TopupEnableStripe", "value": "true"}),
                json!({"key": "TopupEnableCreem", "value": "false"}),
                json!({"key": "TopupEnableWaffo", "value": "false"}),
                json!({"key": "TopupMinTopup", "value": "10"}),
                json!({"key": "TopupStripeMinTopup", "value": "1"}),
                json!({"key": "TopupWaffoMinTopup", "value": "1"}),
                json!({"key": "TopupSupportedMethods", "value": "stripe,epay,codex"}),
                json!({"key": "TopupAmountOptions", "value": "[10,20,50,100,300,500]"}),
                json!({"key": "TopupDiscount", "value": "{\"100\":0.95,\"300\":0.9,\"500\":0.85}"}),
                json!({"key": "TopupPayMethods", "value": "[{\"name\":\"Stripe\",\"type\":\"stripe\",\"color\":\"rgba(var(--semi-purple-5), 1)\",\"min_topup\":1},{\"name\":\"Epay\",\"type\":\"epay\",\"color\":\"rgba(var(--semi-blue-5), 1)\",\"min_topup\":10},{\"name\":\"Codex\",\"type\":\"codex\",\"color\":\"rgba(var(--semi-green-5), 1)\",\"min_topup\":10}]"}),
                json!({"key": "checkin_setting.enabled", "value": "false"}),
                json!({"key": "checkin_setting.min_quota", "value": "1000"}),
                json!({"key": "checkin_setting.max_quota", "value": "10000"}),
                json!({"key": "UserAgreement", "value": "User agreement content"}),
                json!({"key": "PrivacyPolicy", "value": "Privacy policy content"}),
                json!({"key": "HomePageContent", "value": "Welcome to new-api-rust"}),
                json!({"key": "TopUpLink", "value": "https://example.com/topup"}),
                json!({"key": "model_deployment.ionet.enabled", "value": "true"}),
                json!({"key": "model_deployment.ionet.api_key", "value": "ionet-local-key"}),
                json!({"key": "Initialized", "value": "true"}),
            ],
        ),
        (
            ADMIN_LOGS_LIST_QUERY.as_str().to_string(),
            vec![
                json!({"id": 1, "user_id": 1000, "created_at": 1710000000, "type": 2, "content": "chat completion success", "model": "gpt-4.1", "user": "root", "token_name": "default-token", "model_name": "gpt-4.1", "quota": 42, "prompt_tokens": 21, "completion_tokens": 21, "use_time": 3, "is_stream": false, "channel_id": 1, "channel_name": "OpenAI Primary", "token_id": 1, "group": "default", "request_id": "req-log-1", "ip": "127.0.0.1", "other": "{\"source\":\"seed\"}", "status": "success"}),
                json!({"id": 2, "user_id": 1000, "created_at": 1710000100, "type": 2, "content": "fallback consume", "model": "claude-3-7-sonnet", "user": "root", "token_name": "fallback-token", "model_name": "claude-3-7-sonnet", "quota": 18, "prompt_tokens": 10, "completion_tokens": 8, "use_time": 2, "is_stream": true, "channel_id": 2, "channel_name": "Claude Fallback", "token_id": 2, "group": "fallback", "request_id": "req-log-2", "ip": "10.0.0.2", "other": "{\"source\":\"seed-fallback\"}", "status": "success"}),
            ],
        ),
        (
            ADMIN_PREFILL_GROUPS_LIST_QUERY.as_str().to_string(),
            vec![json!({
                "id": 1,
                "name": "starter-models",
                "type": "models",
                "items": ["gpt-4.1", "claude-3-7-sonnet"],
                "description": "Seed prefill model group",
                "created_time": 1710000000,
                "updated_time": 1710000000
            })],
        ),
        (
            ADMIN_REDEMPTIONS_LIST_QUERY.as_str().to_string(),
            vec![json!({
                "id": 1,
                "user_id": 1000,
                "key": "redeem-seed-1",
                "status": 1,
                "name": "starter-pack",
                "quota": 100,
                "created_time": 1710000000,
                "redeemed_time": 0,
                "used_user_id": 0,
                "expired_time": 0
            })],
        ),
        (
            ADMIN_CUSTOM_OAUTH_PROVIDERS_LIST_QUERY.as_str().to_string(),
            vec![],
        ),
        (ADMIN_CHECKINS_LIST_QUERY.as_str().to_string(), vec![]),
        (ADMIN_DEPLOYMENTS_LIST_QUERY.as_str().to_string(), vec![]),
        (
            ADMIN_TASKS_LIST_QUERY.as_str().to_string(),
            vec![json!({
                "id": 1,
                "user_id": 1000,
                "username": "root",
                "platform": "suno",
                "task_id": "task-1",
                "status": "success",
                "action": "generate",
                "channel_id": "1",
                "created_at": 1710000000
            })],
        ),
        (
            ADMIN_MJ_LIST_QUERY.as_str().to_string(),
            vec![json!({
                "id": 1,
                "user_id": 1000,
                "mj_id": "mj-1",
                "channel_id": "1",
                "image_url": "https://example.com/mj-1.png",
                "progress": "100%",
                "status": "SUCCESS",
                "created_at": 1710000000
            })],
        ),
        (ADMIN_OAUTH_STATES_LIST_QUERY.as_str().to_string(), vec![]),
        (
            ADMIN_PENDING_TWO_FA_LOGINS_LIST_QUERY.as_str().to_string(),
            vec![],
        ),
        (
            ADMIN_CODEX_OAUTH_FLOWS_LIST_QUERY.as_str().to_string(),
            vec![],
        ),
        (ADMIN_VERIFICATIONS_LIST_QUERY.as_str().to_string(), vec![]),
    ])
}

pub fn default_admin_query_store() -> InMemoryQueryStore {
    InMemoryQueryStore::new(default_admin_seed_rows())
}

#[cfg(test)]
mod tests {
    use super::{
        ADMIN_CHANNELS_LIST_QUERY, ADMIN_CODEX_OAUTH_FLOWS_LIST_QUERY,
        ADMIN_CUSTOM_OAUTH_PROVIDERS_LIST_QUERY, ADMIN_DEPLOYMENTS_LIST_QUERY,
        ADMIN_LOGS_LIST_QUERY, ADMIN_MJ_LIST_QUERY, ADMIN_MODELS_LIST_QUERY,
        ADMIN_OAUTH_STATES_LIST_QUERY, ADMIN_OPTIONS_LIST_QUERY,
        ADMIN_PENDING_TWO_FA_LOGINS_LIST_QUERY, ADMIN_PREFILL_GROUPS_LIST_QUERY,
        ADMIN_REDEMPTIONS_LIST_QUERY, ADMIN_SUBSCRIPTION_ORDERS_LIST_QUERY,
        ADMIN_SUBSCRIPTION_PLANS_LIST_QUERY, ADMIN_SUBSCRIPTION_RESERVATIONS_LIST_QUERY,
        ADMIN_TASKS_LIST_QUERY, ADMIN_TOKENS_LIST_QUERY, ADMIN_TOPUPS_LIST_QUERY,
        ADMIN_USER_SUBSCRIPTIONS_LIST_QUERY, ADMIN_USERS_LIST_QUERY, ADMIN_VENDORS_LIST_QUERY,
        ADMIN_VERIFICATIONS_LIST_QUERY, default_admin_query_store, default_admin_seed_rows,
    };

    #[test]
    fn default_admin_query_store_seeds_admin_queries() {
        let store = default_admin_query_store();
        assert_eq!(
            store.query_rows_for(ADMIN_TOKENS_LIST_QUERY).unwrap().len(),
            2
        );
        assert_eq!(
            store
                .query_rows_for(ADMIN_CHANNELS_LIST_QUERY)
                .unwrap()
                .len(),
            2
        );
        assert_eq!(
            store.query_rows_for(ADMIN_MODELS_LIST_QUERY).unwrap().len(),
            3
        );
        assert_eq!(
            store
                .query_rows_for(ADMIN_VENDORS_LIST_QUERY)
                .unwrap()
                .len(),
            3
        );
        assert_eq!(
            store.query_rows_for(ADMIN_USERS_LIST_QUERY).unwrap().len(),
            2
        );
        assert_eq!(
            store
                .query_rows_for(ADMIN_SUBSCRIPTION_PLANS_LIST_QUERY)
                .unwrap()
                .len(),
            2
        );
        assert_eq!(
            store
                .query_rows_for(ADMIN_USER_SUBSCRIPTIONS_LIST_QUERY)
                .unwrap()
                .len(),
            2
        );
        assert_eq!(
            store
                .query_rows_for(ADMIN_SUBSCRIPTION_RESERVATIONS_LIST_QUERY)
                .unwrap()
                .len(),
            0
        );
        assert_eq!(
            store
                .query_rows_for(ADMIN_SUBSCRIPTION_ORDERS_LIST_QUERY)
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            store.query_rows_for(ADMIN_TOPUPS_LIST_QUERY).unwrap().len(),
            2
        );
        assert_eq!(
            store
                .query_rows_for(ADMIN_OPTIONS_LIST_QUERY)
                .unwrap()
                .len(),
            25
        );
        assert_eq!(
            store.query_rows_for(ADMIN_LOGS_LIST_QUERY).unwrap().len(),
            2
        );
        assert_eq!(
            store
                .query_rows_for(ADMIN_PREFILL_GROUPS_LIST_QUERY)
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            store
                .query_rows_for(ADMIN_REDEMPTIONS_LIST_QUERY)
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            store
                .query_rows_for(ADMIN_CUSTOM_OAUTH_PROVIDERS_LIST_QUERY)
                .unwrap()
                .len(),
            0
        );
        assert_eq!(
            store
                .query_rows_for(ADMIN_DEPLOYMENTS_LIST_QUERY)
                .unwrap()
                .len(),
            0
        );
        assert_eq!(
            store
                .query_rows_for(ADMIN_OAUTH_STATES_LIST_QUERY)
                .unwrap()
                .len(),
            0
        );
        assert_eq!(
            store
                .query_rows_for(ADMIN_PENDING_TWO_FA_LOGINS_LIST_QUERY)
                .unwrap()
                .len(),
            0
        );
        assert_eq!(
            store
                .query_rows_for(ADMIN_CODEX_OAUTH_FLOWS_LIST_QUERY)
                .unwrap()
                .len(),
            0
        );
        assert_eq!(
            store
                .query_rows_for(ADMIN_VERIFICATIONS_LIST_QUERY)
                .unwrap()
                .len(),
            0
        );
        assert_eq!(
            store.query_rows_for(ADMIN_TASKS_LIST_QUERY).unwrap().len(),
            1
        );
        assert_eq!(store.query_rows_for(ADMIN_MJ_LIST_QUERY).unwrap().len(), 1);
        assert_eq!(default_admin_seed_rows().len(), 23);
    }
}
