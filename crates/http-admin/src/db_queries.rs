use infra_db::{InMemoryQueryStore, QueryKey};
use serde_json::json;
use serde_json::Value;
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
pub const ADMIN_OPTIONS_LIST_QUERY: QueryKey = QueryKey::new("admin.options.list");
pub const ADMIN_LOGS_LIST_QUERY: QueryKey = QueryKey::new("admin.logs.list");

pub fn default_admin_seed_rows() -> HashMap<String, Vec<Value>> {
    HashMap::from([
        (
            ADMIN_TOKENS_LIST_QUERY.as_str().to_string(),
            vec![
                json!({"id": 1, "name": "default-token", "key": "sk-default", "group": "default", "status": "enabled"}),
                json!({"id": 2, "name": "fallback-token", "key": "sk-fallback", "group": "fallback", "status": "enabled"}),
            ],
        ),
        (
            ADMIN_CHANNELS_LIST_QUERY.as_str().to_string(),
            vec![
                json!({"id": 1, "name": "openai-primary", "group": "default", "status": "enabled", "models": ["gpt-4.1", "gpt-4o"], "priority": 10, "weight": 100, "base_url": "https://channel-1.invalid", "credentials": ["openai-primary-key"]}),
                json!({"id": 2, "name": "anthropic-fallback", "group": "fallback", "status": "enabled", "models": ["claude-3-7-sonnet"], "priority": 5, "weight": 50, "base_url": "https://channel-2.invalid", "credentials": ["anthropic-fallback-key"]}),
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
                json!({"id": 1, "username": "admin", "role": "admin", "default_group": "default", "groups": ["default", "fallback"]}),
                json!({"id": 1000, "username": "root", "role": "root", "default_group": "default", "groups": ["default", "fallback"]}),
            ],
        ),
        (
            ADMIN_SUBSCRIPTION_PLANS_LIST_QUERY.as_str().to_string(),
            vec![
                json!({"id": 1, "name": "basic", "quota_amount": 100, "status": "Active"}),
                json!({"id": 2, "name": "pro", "quota_amount": 1000, "status": "Draft"}),
            ],
        ),
        (
            ADMIN_USER_SUBSCRIPTIONS_LIST_QUERY.as_str().to_string(),
            vec![
                json!({"id": 1, "user_id": 1000, "plan_id": 1, "state": "Active", "cycle": "Monthly"}),
                json!({"id": 2, "user_id": 1, "plan_id": 1, "state": "Active", "cycle": "Monthly"}),
            ],
        ),
        (
            ADMIN_OPTIONS_LIST_QUERY.as_str().to_string(),
            vec![
                json!({"key": "Notice", "value": "Rust rewrite bootstrap notice"}),
                json!({"key": "SystemName", "value": "new-api-rust"}),
                json!({"key": "AboutTitle", "value": "New API Rust"}),
                json!({"key": "AboutDescription", "value": "Compatibility-oriented backend rewrite bootstrap"}),
                json!({"key": "Initialized", "value": "true"}),
            ],
        ),
        (
            ADMIN_LOGS_LIST_QUERY.as_str().to_string(),
            vec![
                json!({"id": 1, "model": "gpt-4.1", "user": "root", "quota": 42, "status": "success"}),
                json!({"id": 2, "model": "claude-3-7-sonnet", "user": "root", "quota": 18, "status": "success"}),
            ],
        ),
    ])
}

pub fn default_admin_query_store() -> InMemoryQueryStore {
    InMemoryQueryStore::new(default_admin_seed_rows())
}

#[cfg(test)]
mod tests {
    use super::{
        default_admin_query_store, default_admin_seed_rows, ADMIN_CHANNELS_LIST_QUERY,
        ADMIN_LOGS_LIST_QUERY, ADMIN_MODELS_LIST_QUERY, ADMIN_OPTIONS_LIST_QUERY,
        ADMIN_SUBSCRIPTION_PLANS_LIST_QUERY, ADMIN_TOKENS_LIST_QUERY, ADMIN_USERS_LIST_QUERY,
        ADMIN_USER_SUBSCRIPTIONS_LIST_QUERY, ADMIN_VENDORS_LIST_QUERY,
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
                .query_rows_for(ADMIN_OPTIONS_LIST_QUERY)
                .unwrap()
                .len(),
            5
        );
        assert_eq!(
            store.query_rows_for(ADMIN_LOGS_LIST_QUERY).unwrap().len(),
            2
        );
        assert_eq!(default_admin_seed_rows().len(), 9);
    }
}
