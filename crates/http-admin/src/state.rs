use crate::db_queries::{
    ADMIN_CHANNELS_LIST_QUERY, ADMIN_LOGS_LIST_QUERY, ADMIN_MODELS_LIST_QUERY,
    ADMIN_OPTIONS_LIST_QUERY, ADMIN_SUBSCRIPTION_ORDERS_LIST_QUERY,
    ADMIN_SUBSCRIPTION_PLANS_LIST_QUERY, ADMIN_TOKENS_LIST_QUERY, ADMIN_VENDORS_LIST_QUERY,
    default_admin_query_store, default_admin_seed_rows,
};
use crate::repository::{
    AdminChannelRecord, AdminChannelRepository, AdminChannelUpsert, AdminLogRecord,
    AdminLogRepository, AdminOptionRecord, AdminOptionRepository, AdminSubscriptionOrderRecord,
    AdminSubscriptionOrderRepository, AdminTokenRecord, AdminTokenRepository, AdminTopUpRepository,
    MemoryAdminChannelRepository, MemoryAdminTokenRepository,
};
use crate::{
    channel_db::DbBackedChannelRepository,
    log_db::DbBackedLogRepository,
    model_db::DbBackedModelRepository,
    option_db::DbBackedOptionRepository,
    subscription_db::{DbBackedSubscriptionPlanRepository, DbBackedSubscriptionRepository},
    subscription_order_db::DbBackedSubscriptionOrderRepository,
    token_db::DbBackedTokenRepository,
    topup_db::DbBackedTopUpRepository,
    user_db::DbBackedUserRepository,
    vendor_db::DbBackedVendorRepository,
};
use async_trait::async_trait;
use domain_channel::ChannelSnapshot;
use domain_model::{ModelMeta, ModelRepository, VendorMeta, VendorRepository};
use domain_subscription::{SubscriptionBillingCycle, SubscriptionState, UserSubscription};
use domain_subscription::{SubscriptionPlan, SubscriptionPlanRepository, SubscriptionRepository};
use domain_user::UserRepository;
use domain_user::{TokenIdentity, TokenPolicy};
use infra_db::{DbExecutor, DbPools, InMemoryTransactionRunner, TransactionRunner};
use kernel::AppError;
use serde_json::{Map, Value};
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Clone)]
pub struct AdminState {
    pub(crate) token_repo: Arc<dyn AdminTokenRepository>,
    pub(crate) channel_repo: Arc<dyn AdminChannelRepository>,
    pub(crate) model_repo: Arc<dyn ModelRepository>,
    pub(crate) vendor_repo: Arc<dyn VendorRepository>,
    pub(crate) user_repo: Arc<dyn UserRepository>,
    pub(crate) subscription_plan_repo: Arc<dyn SubscriptionPlanRepository>,
    pub(crate) subscription_repo: Arc<dyn SubscriptionRepository>,
    pub(crate) option_repo: Arc<dyn AdminOptionRepository>,
    pub(crate) log_repo: Arc<dyn AdminLogRepository>,
    pub(crate) topup_repo: Arc<dyn AdminTopUpRepository>,
    pub(crate) subscription_order_repo: Arc<dyn AdminSubscriptionOrderRepository>,
    pub(crate) db_pools: Option<DbPools>,
    pub(crate) runtime_sync: Arc<dyn AdminRuntimeSync>,
    backend_label: &'static str,
    persistent: bool,
    backend_path: Option<String>,
}

#[async_trait]
pub trait AdminRuntimeSync: Send + Sync {
    async fn refresh_after_channel_write(&self) -> Result<(), String>;
}

#[derive(Debug, Default)]
struct NoopAdminRuntimeSync;

#[async_trait]
impl AdminRuntimeSync for NoopAdminRuntimeSync {
    async fn refresh_after_channel_write(&self) -> Result<(), String> {
        Ok(())
    }
}

impl AdminState {
    pub fn new() -> Self {
        Self::with_db(Self::default_db_pools())
    }

    pub fn with_repositories(
        token_repo: Arc<dyn AdminTokenRepository>,
        channel_repo: Arc<dyn AdminChannelRepository>,
        model_repo: Arc<dyn ModelRepository>,
        vendor_repo: Arc<dyn VendorRepository>,
    ) -> Self {
        let default_pools = DbPools::default().with_query_store(default_admin_query_store());
        Self {
            token_repo,
            channel_repo,
            model_repo,
            vendor_repo,
            user_repo: Arc::new(DbBackedUserRepository::new(default_pools.clone())),
            subscription_plan_repo: Arc::new(DbBackedSubscriptionPlanRepository::new(
                default_pools.clone(),
            )),
            option_repo: Arc::new(DbBackedOptionRepository::new(default_pools.clone())),
            log_repo: Arc::new(DbBackedLogRepository::new(default_pools.clone())),
            topup_repo: Arc::new(DbBackedTopUpRepository::new(default_pools.clone())),
            subscription_order_repo: Arc::new(DbBackedSubscriptionOrderRepository::new(
                default_pools.clone(),
            )),
            subscription_repo: Arc::new(DbBackedSubscriptionRepository::new(default_pools)),
            db_pools: None,
            runtime_sync: Arc::new(NoopAdminRuntimeSync),
            backend_label: "custom",
            persistent: false,
            backend_path: None,
        }
    }

    pub fn with_db(pools: DbPools) -> Self {
        let pools = pools.with_query_store(default_admin_query_store());
        let backend_label = pools.query_backend_label();
        let persistent = pools.query_backend_is_persistent();
        let backend_path = pools
            .query_backend_path()
            .map(|path| path.display().to_string());
        Self::from_db_pools(pools, backend_label, persistent, backend_path)
    }

    pub fn with_file_db(pools: DbPools, path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let pools = pools.with_file_query_store(path.clone(), default_admin_seed_rows());
        let backend_label = pools.query_backend_label();
        let persistent = pools.query_backend_is_persistent();
        let backend_path = pools
            .query_backend_path()
            .map(|path| path.display().to_string());
        Self::from_db_pools(pools, backend_label, persistent, backend_path)
    }

    pub fn with_sql_stub_db(pools: DbPools) -> Self {
        let pools = pools.with_sql_stub_query_backend(default_admin_seed_rows());
        let backend_label = pools.query_backend_label();
        let persistent = pools.query_backend_is_persistent();
        let backend_path = pools
            .query_backend_path()
            .map(|path| path.display().to_string());
        Self::from_db_pools(pools, backend_label, persistent, backend_path)
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn with_model_vendor_db(pools: DbPools) -> Self {
        let pools = pools.with_query_store(default_admin_query_store());
        Self {
            token_repo: Arc::new(MemoryAdminTokenRepository::seeded()),
            channel_repo: Arc::new(MemoryAdminChannelRepository::seeded()),
            model_repo: Arc::new(DbBackedModelRepository::new(pools.clone())),
            vendor_repo: Arc::new(DbBackedVendorRepository::new(pools.clone())),
            user_repo: Arc::new(DbBackedUserRepository::new(pools.clone())),
            subscription_plan_repo: Arc::new(DbBackedSubscriptionPlanRepository::new(
                pools.clone(),
            )),
            option_repo: Arc::new(DbBackedOptionRepository::new(pools.clone())),
            log_repo: Arc::new(DbBackedLogRepository::new(pools.clone())),
            topup_repo: Arc::new(DbBackedTopUpRepository::new(pools.clone())),
            subscription_order_repo: Arc::new(DbBackedSubscriptionOrderRepository::new(
                pools.clone(),
            )),
            subscription_repo: Arc::new(DbBackedSubscriptionRepository::new(pools.clone())),
            db_pools: Some(pools),
            runtime_sync: Arc::new(NoopAdminRuntimeSync),
            backend_label: "mixed",
            persistent: false,
            backend_path: None,
        }
    }

    fn from_db_pools(
        pools: DbPools,
        backend_label: &'static str,
        persistent: bool,
        backend_path: Option<String>,
    ) -> Self {
        Self {
            token_repo: Arc::new(DbBackedTokenRepository::new(pools.clone())),
            channel_repo: Arc::new(DbBackedChannelRepository::new(pools.clone())),
            model_repo: Arc::new(DbBackedModelRepository::new(pools.clone())),
            vendor_repo: Arc::new(DbBackedVendorRepository::new(pools.clone())),
            user_repo: Arc::new(DbBackedUserRepository::new(pools.clone())),
            subscription_plan_repo: Arc::new(DbBackedSubscriptionPlanRepository::new(
                pools.clone(),
            )),
            subscription_repo: Arc::new(DbBackedSubscriptionRepository::new(pools.clone())),
            option_repo: Arc::new(DbBackedOptionRepository::new(pools.clone())),
            log_repo: Arc::new(DbBackedLogRepository::new(pools.clone())),
            topup_repo: Arc::new(DbBackedTopUpRepository::new(pools.clone())),
            subscription_order_repo: Arc::new(DbBackedSubscriptionOrderRepository::new(
                pools.clone(),
            )),
            db_pools: Some(pools),
            runtime_sync: Arc::new(NoopAdminRuntimeSync),
            backend_label,
            persistent,
            backend_path,
        }
    }

    pub fn with_runtime_sync(mut self, runtime_sync: Arc<dyn AdminRuntimeSync>) -> Self {
        self.runtime_sync = runtime_sync;
        self
    }

    fn default_db_pools() -> DbPools {
        DbPools::default().with_query_store(default_admin_query_store())
    }

    pub fn backend_label(&self) -> &'static str {
        self.backend_label
    }

    pub fn is_persistent(&self) -> bool {
        self.persistent
    }

    pub fn backend_path(&self) -> Option<&str> {
        self.backend_path.as_deref()
    }

    pub async fn expire_due_subscriptions(&self) -> Result<u64, String> {
        self.subscription_repo
            .expire_due_subscriptions()
            .await
            .map_err(|err| err.to_string())
    }

    pub async fn reset_due_subscriptions(&self) -> Result<u64, String> {
        self.subscription_repo
            .reset_due_subscriptions()
            .await
            .map_err(|err| err.to_string())
    }

    pub async fn reserve_subscription_for_request(
        &self,
        actor_id: i64,
        request_id: &str,
        amount: i64,
    ) -> Result<Option<i64>, String> {
        self.subscription_repo
            .reserve_for_request(actor_id, request_id, amount)
            .await
            .map(|reservation| reservation.map(|reservation| reservation.amount))
            .map_err(|err| err.to_string())
    }

    pub async fn settle_subscription_request_delta(
        &self,
        actor_id: i64,
        request_id: &str,
        delta: i64,
    ) -> Result<(), String> {
        self.subscription_repo
            .settle_request_delta(actor_id, request_id, delta)
            .await
            .map_err(|err| err.to_string())
    }

    pub async fn refund_subscription_request(
        &self,
        actor_id: i64,
        request_id: &str,
    ) -> Result<(), String> {
        self.subscription_repo
            .refund_request(actor_id, request_id)
            .await
            .map_err(|err| err.to_string())
    }

    pub async fn cleanup_stale_subscription_reservations(&self) -> Result<u64, String> {
        self.subscription_repo
            .cleanup_stale_reservations()
            .await
            .map_err(|err| err.to_string())
    }

    pub async fn billing_preference_for_user(&self, actor_id: i64) -> Result<String, String> {
        crate::admin_service::AdminReadService
            .billing_preference_view(self, actor_id)
            .await
    }

    pub async fn relay_token_snapshot(
        &self,
    ) -> Result<
        (
            std::collections::HashMap<String, TokenIdentity>,
            std::collections::HashMap<String, TokenPolicy>,
        ),
        String,
    > {
        let tokens = self.token_repo.list_tokens().await?;
        let identities = tokens
            .iter()
            .map(|token| {
                (
                    token.key.clone(),
                    TokenIdentity {
                        token_id: token.id,
                        token_name: Some(token.name.clone()),
                        token_group: Some(token.group.clone()),
                        specific_channel_id: None,
                    },
                )
            })
            .collect::<std::collections::HashMap<_, _>>();
        let policies = tokens
            .into_iter()
            .map(|token| {
                (
                    token.key,
                    TokenPolicy {
                        cross_group_retry: token.cross_group_retry,
                        model_limits: if token.model_limits_enabled {
                            token.model_limits
                        } else {
                            Vec::new()
                        },
                        allowed_ips: token.allowed_ips,
                    },
                )
            })
            .collect::<std::collections::HashMap<_, _>>();
        Ok((identities, policies))
    }

    pub async fn relay_channel_snapshots(&self) -> Result<Vec<ChannelSnapshot>, String> {
        Ok(self
            .channel_repo
            .list_channels()
            .await?
            .into_iter()
            .filter(|channel| channel.status == "enabled")
            .map(|channel| {
                let credentials = channel
                    .key
                    .lines()
                    .map(str::trim)
                    .filter(|line| !line.is_empty())
                    .map(ToString::to_string)
                    .collect::<Vec<_>>();
                ChannelSnapshot {
                    channel_id: channel.id,
                    name: channel.name,
                    groups: vec![channel.group],
                    models: channel.models,
                    priority: channel.priority,
                    weight: channel.weight,
                    base_url: if channel.base_url.trim().is_empty() {
                        None
                    } else {
                        Some(channel.base_url)
                    },
                    credentials: credentials.clone(),
                    credential: credentials.first().cloned(),
                }
            })
            .collect())
    }

    pub async fn update_user_billing_preference(
        &self,
        actor_id: i64,
        billing_preference: String,
    ) -> Result<String, String> {
        self.run_transaction(move |executor| {
            executor.mutate_rows_as_for::<crate::user_db::AdminUserRecord, _, _>(
                crate::db_queries::ADMIN_USERS_LIST_QUERY,
                |rows| {
                    let Some(user) = rows.iter_mut().find(|row| row.id == actor_id) else {
                        return Err("user not found for billing preference".to_string());
                    };
                    user.billing_preference = billing_preference.clone();
                    Ok(())
                },
            )?;
            Ok(billing_preference)
        })
        .await
    }

    pub(crate) async fn update_self_profile(
        &self,
        actor_id: i64,
        username: Option<String>,
        display_name: Option<String>,
        language: Option<String>,
        sidebar_modules: Option<Vec<String>>,
    ) -> Result<Option<crate::user_db::AdminUserRecord>, String> {
        self.run_transaction(move |executor| {
            executor.mutate_rows_as_for::<crate::user_db::AdminUserRecord, _, _>(
                crate::db_queries::ADMIN_USERS_LIST_QUERY,
                |rows| {
                    let Some(user) = rows.iter_mut().find(|row| row.id == actor_id) else {
                        return Ok(None);
                    };
                    if let Some(username) = username.as_ref() {
                        user.username = username.clone();
                    }
                    if let Some(display_name) = display_name.as_ref() {
                        user.display_name = display_name.clone();
                    }
                    if language.is_some() || sidebar_modules.is_some() {
                        let mut setting = parse_setting_json(&user.setting);
                        if let Some(language) = language.as_ref() {
                            setting.insert("language".to_string(), Value::String(language.clone()));
                        }
                        if let Some(sidebar_modules) = sidebar_modules.as_ref() {
                            setting.insert(
                                "sidebar_modules".to_string(),
                                Value::Array(
                                    sidebar_modules.iter().cloned().map(Value::String).collect(),
                                ),
                            );
                        }
                        user.setting = Value::Object(setting).to_string();
                    }
                    Ok(Some(user.clone()))
                },
            )
        })
        .await
    }

    pub(crate) async fn get_or_create_aff_code(
        &self,
        actor_id: i64,
    ) -> Result<Option<String>, String> {
        self.run_transaction(move |executor| {
            executor.mutate_rows_as_for::<crate::user_db::AdminUserRecord, _, _>(
                crate::db_queries::ADMIN_USERS_LIST_QUERY,
                |rows| {
                    let Some(user) = rows.iter_mut().find(|row| row.id == actor_id) else {
                        return Ok(None);
                    };
                    if user.aff_code.trim().is_empty() {
                        user.aff_code = generate_aff_code(actor_id);
                    }
                    Ok(Some(user.aff_code.clone()))
                },
            )
        })
        .await
    }

    pub(crate) async fn get_or_create_access_token(
        &self,
        actor_id: i64,
    ) -> Result<Option<String>, String> {
        self.run_transaction(move |executor| {
            executor.mutate_rows_as_for::<crate::user_db::AdminUserRecord, _, _>(
                crate::db_queries::ADMIN_USERS_LIST_QUERY,
                |rows| {
                    let Some(user) = rows.iter_mut().find(|row| row.id == actor_id) else {
                        return Ok(None);
                    };
                    if user.access_token.trim().is_empty() {
                        user.access_token = generate_access_token(actor_id);
                    }
                    Ok(Some(user.access_token.clone()))
                },
            )
        })
        .await
    }

    pub(crate) async fn transfer_aff_quota(
        &self,
        actor_id: i64,
        quota: i64,
    ) -> Result<Option<crate::user_db::AdminUserRecord>, String> {
        if quota <= 0 {
            return Err("quota must be > 0".to_string());
        }
        self.run_transaction(move |executor| {
            executor.mutate_rows_as_for::<crate::user_db::AdminUserRecord, _, _>(
                crate::db_queries::ADMIN_USERS_LIST_QUERY,
                |rows| {
                    let Some(user) = rows.iter_mut().find(|row| row.id == actor_id) else {
                        return Ok(None);
                    };
                    if user.aff_quota < quota {
                        return Err("insufficient affiliate quota".to_string());
                    }
                    user.aff_quota -= quota;
                    user.quota += quota;
                    Ok(Some(user.clone()))
                },
            )
        })
        .await
    }

    pub(crate) async fn create_user_with_audit(
        &self,
        actor_name: String,
        username: String,
        display_name: String,
        role: String,
        email: String,
        group: String,
    ) -> Result<crate::user_db::AdminUserRecord, String> {
        self.run_transaction(move |executor| {
            let record = executor.mutate_rows_as_for::<crate::user_db::AdminUserRecord, _, _>(
                crate::db_queries::ADMIN_USERS_LIST_QUERY,
                |rows| {
                    if rows.iter().any(|row| row.username == username) {
                        return Err("username already exists".to_string());
                    }
                    let id = rows.iter().map(|row| row.id).max().unwrap_or_default() + 1;
                    let record = crate::user_db::AdminUserRecord {
                        id,
                        username: username.clone(),
                        display_name: if display_name.trim().is_empty() {
                            username.clone()
                        } else {
                            display_name.clone()
                        },
                        role: role.clone(),
                        status: 1,
                        email: email.clone(),
                        github_id: String::new(),
                        discord_id: String::new(),
                        oidc_id: String::new(),
                        wechat_id: String::new(),
                        telegram_id: String::new(),
                        default_group: Some(group.clone()),
                        groups: vec![group.clone()],
                        quota: 0,
                        used_quota: 0,
                        request_count: 0,
                        aff_code: String::new(),
                        aff_count: 0,
                        aff_quota: 0,
                        aff_history_quota: 0,
                        inviter_id: 0,
                        remark: String::new(),
                        stripe_customer: String::new(),
                        linux_do_id: String::new(),
                        access_token: String::new(),
                        passkey_enabled: false,
                        passkey_last_used_at: None,
                        two_fa_enabled: false,
                        two_fa_locked: false,
                        backup_codes_remaining: 0,
                        billing_preference: "subscription_first".to_string(),
                        setting: "{\"theme\":\"light\",\"language\":\"en\",\"notifications\":true}"
                            .to_string(),
                    };
                    rows.push(record.clone());
                    Ok(record)
                },
            )?;
            append_audit_row(
                &executor,
                format!("user:create:{}", record.username),
                actor_name,
                "success".to_string(),
            )?;
            Ok(record)
        })
        .await
    }

    pub(crate) async fn update_user_with_audit(
        &self,
        actor_name: String,
        id: i64,
        username: String,
        display_name: String,
        role: String,
        status: i32,
        email: String,
        github_id: String,
        discord_id: String,
        oidc_id: String,
        wechat_id: String,
        telegram_id: String,
        group: String,
        groups: Vec<String>,
        quota: i64,
        used_quota: i64,
        request_count: i64,
        aff_code: String,
        aff_count: i64,
        aff_quota: i64,
        aff_history_quota: i64,
        inviter_id: i64,
        remark: String,
        stripe_customer: String,
        linux_do_id: String,
        billing_preference: String,
        setting: String,
    ) -> Result<Option<crate::user_db::AdminUserRecord>, String> {
        self.run_transaction(move |executor| {
            let record = executor.mutate_rows_as_for::<crate::user_db::AdminUserRecord, _, _>(
                crate::db_queries::ADMIN_USERS_LIST_QUERY,
                |rows| {
                    let Some(user) = rows.iter_mut().find(|row| row.id == id) else {
                        return Ok(None);
                    };
                    user.username = username.clone();
                    user.display_name = display_name.clone();
                    user.role = role.clone();
                    user.status = status;
                    user.email = email.clone();
                    user.github_id = github_id.clone();
                    user.discord_id = discord_id.clone();
                    user.oidc_id = oidc_id.clone();
                    user.wechat_id = wechat_id.clone();
                    user.telegram_id = telegram_id.clone();
                    user.default_group = Some(group.clone());
                    user.groups = groups.clone();
                    user.quota = quota;
                    user.used_quota = used_quota;
                    user.request_count = request_count;
                    user.aff_code = aff_code.clone();
                    user.aff_count = aff_count;
                    user.aff_quota = aff_quota;
                    user.aff_history_quota = aff_history_quota;
                    user.inviter_id = inviter_id;
                    user.remark = remark.clone();
                    user.stripe_customer = stripe_customer.clone();
                    user.linux_do_id = linux_do_id.clone();
                    user.billing_preference = billing_preference.clone();
                    user.setting = setting.clone();
                    Ok(Some(user.clone()))
                },
            )?;
            if let Some(ref user) = record {
                append_audit_row(
                    &executor,
                    format!("user:update:{}", user.username),
                    actor_name,
                    "success".to_string(),
                )?;
            }
            Ok(record)
        })
        .await
    }

    pub(crate) async fn clear_user_binding_with_audit(
        &self,
        actor_name: String,
        id: i64,
        binding_type: String,
    ) -> Result<Option<crate::user_db::AdminUserRecord>, String> {
        self.run_transaction(move |executor| {
            let record = executor.mutate_rows_as_for::<crate::user_db::AdminUserRecord, _, _>(
                crate::db_queries::ADMIN_USERS_LIST_QUERY,
                |rows| {
                    let Some(user) = rows.iter_mut().find(|row| row.id == id) else {
                        return Ok(None);
                    };
                    match binding_type.as_str() {
                        "github" => user.github_id.clear(),
                        "discord" => user.discord_id.clear(),
                        "oidc" => user.oidc_id.clear(),
                        "wechat" => user.wechat_id.clear(),
                        "telegram" => user.telegram_id.clear(),
                        "linuxdo" => user.linux_do_id.clear(),
                        other => return Err(format!("unsupported binding type: {other}")),
                    }
                    Ok(Some(user.clone()))
                },
            )?;
            if let Some(ref user) = record {
                append_audit_row(
                    &executor,
                    format!("user:clear_binding:{}:{}", binding_type, user.username),
                    actor_name,
                    "success".to_string(),
                )?;
            }
            Ok(record)
        })
        .await
    }

    pub(crate) async fn delete_user_with_audit(
        &self,
        actor_name: String,
        id: i64,
    ) -> Result<Option<crate::user_db::AdminUserRecord>, String> {
        self.run_transaction(move |executor| {
            let record = executor.mutate_rows_as_for::<crate::user_db::AdminUserRecord, _, _>(
                crate::db_queries::ADMIN_USERS_LIST_QUERY,
                |rows| {
                    let Some(index) = rows.iter().position(|row| row.id == id) else {
                        return Ok(None);
                    };
                    Ok(Some(rows.remove(index)))
                },
            )?;
            if let Some(ref user) = record {
                append_audit_row(
                    &executor,
                    format!("user:delete:{}", user.username),
                    actor_name,
                    "success".to_string(),
                )?;
            }
            Ok(record)
        })
        .await
    }

    pub(crate) async fn reset_passkey_with_audit(
        &self,
        actor_name: String,
        id: i64,
    ) -> Result<Option<crate::user_db::AdminUserRecord>, String> {
        self.run_transaction(move |executor| {
            let record = executor.mutate_rows_as_for::<crate::user_db::AdminUserRecord, _, _>(
                crate::db_queries::ADMIN_USERS_LIST_QUERY,
                |rows| {
                    let Some(user) = rows.iter_mut().find(|row| row.id == id) else {
                        return Ok(None);
                    };
                    user.passkey_enabled = false;
                    user.passkey_last_used_at = None;
                    Ok(Some(user.clone()))
                },
            )?;
            if let Some(ref user) = record {
                append_audit_row(
                    &executor,
                    format!("user:reset_passkey:{}", user.username),
                    actor_name,
                    "success".to_string(),
                )?;
            }
            Ok(record)
        })
        .await
    }

    pub(crate) async fn disable_two_fa_with_audit(
        &self,
        actor_name: String,
        id: i64,
    ) -> Result<Option<crate::user_db::AdminUserRecord>, String> {
        self.run_transaction(move |executor| {
            let record = executor.mutate_rows_as_for::<crate::user_db::AdminUserRecord, _, _>(
                crate::db_queries::ADMIN_USERS_LIST_QUERY,
                |rows| {
                    let Some(user) = rows.iter_mut().find(|row| row.id == id) else {
                        return Ok(None);
                    };
                    user.two_fa_enabled = false;
                    user.two_fa_locked = false;
                    user.backup_codes_remaining = 0;
                    Ok(Some(user.clone()))
                },
            )?;
            if let Some(ref user) = record {
                append_audit_row(
                    &executor,
                    format!("user:disable_2fa:{}", user.username),
                    actor_name,
                    "success".to_string(),
                )?;
            }
            Ok(record)
        })
        .await
    }

    pub(crate) async fn setup_two_fa_for_user(
        &self,
        actor_id: i64,
        backup_code_count: i64,
    ) -> Result<Option<crate::user_db::AdminUserRecord>, String> {
        self.run_transaction(move |executor| {
            executor.mutate_rows_as_for::<crate::user_db::AdminUserRecord, _, _>(
                crate::db_queries::ADMIN_USERS_LIST_QUERY,
                |rows| {
                    let Some(user) = rows.iter_mut().find(|row| row.id == actor_id) else {
                        return Ok(None);
                    };
                    user.two_fa_enabled = false;
                    user.two_fa_locked = false;
                    user.backup_codes_remaining = backup_code_count.max(0);
                    Ok(Some(user.clone()))
                },
            )
        })
        .await
    }

    pub(crate) async fn enable_two_fa_for_user(
        &self,
        actor_id: i64,
    ) -> Result<Option<crate::user_db::AdminUserRecord>, String> {
        self.run_transaction(move |executor| {
            executor.mutate_rows_as_for::<crate::user_db::AdminUserRecord, _, _>(
                crate::db_queries::ADMIN_USERS_LIST_QUERY,
                |rows| {
                    let Some(user) = rows.iter_mut().find(|row| row.id == actor_id) else {
                        return Ok(None);
                    };
                    user.two_fa_enabled = true;
                    user.two_fa_locked = false;
                    if user.backup_codes_remaining <= 0 {
                        user.backup_codes_remaining = 8;
                    }
                    Ok(Some(user.clone()))
                },
            )
        })
        .await
    }

    pub(crate) async fn regenerate_backup_codes_for_user(
        &self,
        actor_id: i64,
        backup_code_count: i64,
    ) -> Result<Option<crate::user_db::AdminUserRecord>, String> {
        self.run_transaction(move |executor| {
            executor.mutate_rows_as_for::<crate::user_db::AdminUserRecord, _, _>(
                crate::db_queries::ADMIN_USERS_LIST_QUERY,
                |rows| {
                    let Some(user) = rows.iter_mut().find(|row| row.id == actor_id) else {
                        return Ok(None);
                    };
                    if !user.two_fa_enabled {
                        return Err("用户未启用2FA".to_string());
                    }
                    user.backup_codes_remaining = backup_code_count.max(0);
                    Ok(Some(user.clone()))
                },
            )
        })
        .await
    }

    pub(crate) async fn manage_user_with_audit(
        &self,
        actor_name: String,
        id: i64,
        action: String,
    ) -> Result<Option<crate::user_db::AdminUserRecord>, String> {
        self.run_transaction(move |executor| {
            let action_for_error = action.clone();
            let record = executor.mutate_rows_as_for::<crate::user_db::AdminUserRecord, _, _>(
                crate::db_queries::ADMIN_USERS_LIST_QUERY,
                move |rows| {
                    let Some(index) = rows.iter().position(|row| row.id == id) else {
                        return Ok(None);
                    };
                    match action.as_str() {
                        "enable" => {
                            rows[index].status = 1;
                            Ok(Some(rows[index].clone()))
                        }
                        "disable" => {
                            rows[index].status = 2;
                            Ok(Some(rows[index].clone()))
                        }
                        "promote" => {
                            rows[index].role = "admin".to_string();
                            Ok(Some(rows[index].clone()))
                        }
                        "demote" => {
                            rows[index].role = "user".to_string();
                            Ok(Some(rows[index].clone()))
                        }
                        "delete" => Ok(Some(rows.remove(index))),
                        other => Err(format!("unsupported manage action: {other}")),
                    }
                },
            )?;
            if let Some(ref user) = record {
                append_audit_row(
                    &executor,
                    format!("user:manage:{}:{}", action_for_error, user.username),
                    actor_name,
                    "success".to_string(),
                )?;
            }
            Ok(record)
        })
        .await
    }

    pub(crate) async fn delete_history_logs(&self, target_timestamp: i64) -> Result<u64, String> {
        if target_timestamp <= 0 {
            return Err("target timestamp is required".to_string());
        }
        self.run_transaction(move |executor| {
            executor.mutate_rows_as_for::<crate::repository::AdminLogRecord, _, _>(
                crate::db_queries::ADMIN_LOGS_LIST_QUERY,
                |rows| {
                    let before = rows.len();
                    rows.retain(|row| row.created_at > target_timestamp);
                    Ok((before - rows.len()) as u64)
                },
            )
        })
        .await
    }

    pub async fn create_token_with_audit(
        &self,
        actor_name: String,
        name: String,
        group: String,
        allowed_ips: Vec<String>,
    ) -> Result<AdminTokenRecord, String> {
        self.run_transaction(move |executor| {
            let record = executor.mutate_rows_as_for::<AdminTokenRecord, _, _>(
                ADMIN_TOKENS_LIST_QUERY,
                |rows| {
                    let id = rows.iter().map(|token| token.id).max().unwrap_or_default() + 1;
                    let now = unix_timestamp();
                    let record = AdminTokenRecord {
                        id,
                        user_id: 0,
                        key: format!("sk-{}-{id}", slugify(&name)),
                        name,
                        group,
                        status: "enabled".into(),
                        created_time: now,
                        accessed_time: 0,
                        expired_time: -1,
                        remain_quota: 0,
                        unlimited_quota: false,
                        model_limits_enabled: false,
                        model_limits: Vec::new(),
                        used_quota: 0,
                        cross_group_retry: false,
                        allowed_ips,
                    };
                    rows.push(record.clone());
                    Ok(record)
                },
            )?;
            append_audit_row(
                &executor,
                format!("token:create:{}", record.name),
                actor_name,
                "success".to_string(),
            )?;
            Ok(record)
        })
        .await
    }

    pub async fn update_token_with_audit(
        &self,
        actor_name: String,
        id: i64,
        name: String,
        group: String,
        allowed_ips: Vec<String>,
    ) -> Result<Option<AdminTokenRecord>, String> {
        self.run_transaction(move |executor| {
            let record = executor.mutate_rows_as_for::<AdminTokenRecord, _, _>(
                ADMIN_TOKENS_LIST_QUERY,
                |rows| {
                    if let Some(token) = rows.iter_mut().find(|token| token.id == id) {
                        token.name = name;
                        token.group = group;
                        token.allowed_ips = allowed_ips;
                        return Ok(Some(token.clone()));
                    }
                    Ok(None)
                },
            )?;
            if let Some(record) = &record {
                append_audit_row(
                    &executor,
                    format!("token:update:{}", record.name),
                    actor_name,
                    "success".to_string(),
                )?;
            }
            Ok(record)
        })
        .await
    }

    pub async fn delete_token_with_audit(
        &self,
        actor_name: String,
        id: i64,
    ) -> Result<Option<AdminTokenRecord>, String> {
        self.run_transaction(move |executor| {
            let record = executor.mutate_rows_as_for::<AdminTokenRecord, _, _>(
                ADMIN_TOKENS_LIST_QUERY,
                |rows| {
                    let Some(index) = rows.iter().position(|token| token.id == id) else {
                        return Ok(None);
                    };
                    Ok(Some(rows.remove(index)))
                },
            )?;
            if let Some(ref token) = record {
                append_audit_row(
                    &executor,
                    format!("token:delete:{}", token.name),
                    actor_name,
                    "success".to_string(),
                )?;
            }
            Ok(record)
        })
        .await
    }

    pub async fn delete_tokens_with_audit(
        &self,
        actor_name: String,
        ids: Vec<i64>,
    ) -> Result<u64, String> {
        self.run_transaction(move |executor| {
            let mut deleted_names = Vec::new();
            let count = executor.mutate_rows_as_for::<AdminTokenRecord, _, _>(
                ADMIN_TOKENS_LIST_QUERY,
                |rows| {
                    let before = rows.len();
                    rows.retain(|token| {
                        let remove = ids.contains(&token.id);
                        if remove {
                            deleted_names.push(token.name.clone());
                        }
                        !remove
                    });
                    Ok((before - rows.len()) as u64)
                },
            )?;
            for name in deleted_names {
                append_audit_row(
                    &executor,
                    format!("token:delete:{name}"),
                    actor_name.clone(),
                    "success".to_string(),
                )?;
            }
            Ok(count)
        })
        .await
    }

    pub async fn create_channel_with_audit(
        &self,
        actor_name: String,
        input: AdminChannelUpsert,
    ) -> Result<AdminChannelRecord, String> {
        self.run_transaction(move |executor| {
            let record = executor.mutate_rows_as_for::<AdminChannelRecord, _, _>(
                ADMIN_CHANNELS_LIST_QUERY,
                |rows| {
                    let id = rows
                        .iter()
                        .map(|channel| channel.id)
                        .max()
                        .unwrap_or_default()
                        + 1;
                    let now = unix_timestamp();
                    let record = AdminChannelRecord {
                        id,
                        channel_type: input.channel_type,
                        name: input.name.clone(),
                        key: input.key.clone(),
                        openai_organization: input.openai_organization.clone(),
                        test_model: input.test_model.clone(),
                        group: input.group.clone(),
                        status: input.status.clone(),
                        models: input.models.clone(),
                        weight: input.weight,
                        priority: input.priority,
                        created_time: now,
                        base_url: input.base_url.clone(),
                        balance: 0.0,
                        balance_updated_time: 0,
                        used_quota: 0,
                        test_time: 0,
                        response_time: 0,
                        auto_ban: input.auto_ban,
                        model_mapping: input.model_mapping.clone(),
                        status_code_mapping: input.status_code_mapping.clone(),
                        other_info: input.other_info.clone(),
                        setting: input.setting.clone(),
                        settings: input.settings.clone(),
                        channel_info: input.channel_info.clone(),
                        param_override: input.param_override.clone(),
                        header_override: input.header_override.clone(),
                        remark: input.remark.clone(),
                        tag: input.tag.clone(),
                    };
                    rows.push(record.clone());
                    Ok(record)
                },
            )?;
            append_audit_row(
                &executor,
                format!("channel:create:{}", record.name),
                actor_name,
                "success".to_string(),
            )?;
            Ok(record)
        })
        .await
    }

    pub async fn copy_channel_with_audit(
        &self,
        actor_name: String,
        id: i64,
        suffix: String,
        reset_balance: bool,
    ) -> Result<Option<AdminChannelRecord>, String> {
        self.run_transaction(move |executor| {
            let record = executor.mutate_rows_as_for::<AdminChannelRecord, _, _>(
                ADMIN_CHANNELS_LIST_QUERY,
                |rows| {
                    let Some(source) = rows.iter().find(|channel| channel.id == id).cloned() else {
                        return Ok(None);
                    };
                    let next_id = rows
                        .iter()
                        .map(|channel| channel.id)
                        .max()
                        .unwrap_or_default()
                        + 1;
                    let mut copy = source;
                    copy.id = next_id;
                    copy.name = format!("{}{}", copy.name, suffix);
                    copy.created_time = unix_timestamp();
                    copy.test_time = 0;
                    copy.response_time = 0;
                    if reset_balance {
                        copy.balance = 0.0;
                        copy.used_quota = 0;
                    }
                    rows.push(copy.clone());
                    Ok(Some(copy))
                },
            )?;
            if let Some(ref channel) = record {
                append_audit_row(
                    &executor,
                    format!("channel:copy:{}", channel.name),
                    actor_name,
                    "success".to_string(),
                )?;
            }
            Ok(record)
        })
        .await
    }

    pub async fn update_channel_with_audit(
        &self,
        actor_name: String,
        id: i64,
        input: AdminChannelUpsert,
    ) -> Result<Option<AdminChannelRecord>, String> {
        self.run_transaction(move |executor| {
            let record = executor.mutate_rows_as_for::<AdminChannelRecord, _, _>(
                ADMIN_CHANNELS_LIST_QUERY,
                |rows| {
                    if let Some(channel) = rows.iter_mut().find(|channel| channel.id == id) {
                        channel.channel_type = input.channel_type;
                        channel.name = input.name.clone();
                        channel.key = input.key.clone();
                        channel.openai_organization = input.openai_organization.clone();
                        channel.test_model = input.test_model.clone();
                        channel.group = input.group.clone();
                        channel.status = input.status.clone();
                        channel.models = input.models.clone();
                        channel.weight = input.weight;
                        channel.priority = input.priority;
                        channel.base_url = input.base_url.clone();
                        channel.model_mapping = input.model_mapping.clone();
                        channel.status_code_mapping = input.status_code_mapping.clone();
                        channel.other_info = input.other_info.clone();
                        channel.setting = input.setting.clone();
                        channel.settings = input.settings.clone();
                        channel.channel_info = input.channel_info.clone();
                        channel.param_override = input.param_override.clone();
                        channel.header_override = input.header_override.clone();
                        channel.remark = input.remark.clone();
                        channel.tag = input.tag.clone();
                        channel.auto_ban = input.auto_ban;
                        return Ok(Some(channel.clone()));
                    }
                    Ok(None)
                },
            )?;
            if let Some(record) = &record {
                append_audit_row(
                    &executor,
                    format!("channel:update:{}", record.name),
                    actor_name,
                    "success".to_string(),
                )?;
            }
            Ok(record)
        })
        .await
    }

    pub async fn delete_channel_with_audit(
        &self,
        actor_name: String,
        id: i64,
    ) -> Result<Option<AdminChannelRecord>, String> {
        self.run_transaction(move |executor| {
            let record = executor.mutate_rows_as_for::<AdminChannelRecord, _, _>(
                ADMIN_CHANNELS_LIST_QUERY,
                |rows| {
                    let Some(index) = rows.iter().position(|channel| channel.id == id) else {
                        return Ok(None);
                    };
                    Ok(Some(rows.remove(index)))
                },
            )?;
            if let Some(ref channel) = record {
                append_audit_row(
                    &executor,
                    format!("channel:delete:{}", channel.name),
                    actor_name,
                    "success".to_string(),
                )?;
            }
            Ok(record)
        })
        .await
    }

    pub async fn refresh_channel_balance_with_audit(
        &self,
        actor_name: String,
        id: i64,
    ) -> Result<Option<AdminChannelRecord>, String> {
        self.run_transaction(move |executor| {
            let now = unix_timestamp();
            let record = executor.mutate_rows_as_for::<AdminChannelRecord, _, _>(
                ADMIN_CHANNELS_LIST_QUERY,
                |rows| {
                    let Some(channel) = rows.iter_mut().find(|channel| channel.id == id) else {
                        return Ok(None);
                    };
                    channel.balance_updated_time = now;
                    Ok(Some(channel.clone()))
                },
            )?;
            if let Some(ref channel) = record {
                append_audit_row(
                    &executor,
                    format!("channel:update_balance:{}", channel.name),
                    actor_name,
                    "success".to_string(),
                )?;
            }
            Ok(record)
        })
        .await
    }

    pub async fn refresh_all_channel_balances_with_audit(
        &self,
        actor_name: String,
    ) -> Result<u64, String> {
        self.run_transaction(move |executor| {
            let now = unix_timestamp();
            let count = executor.mutate_rows_as_for::<AdminChannelRecord, _, _>(
                ADMIN_CHANNELS_LIST_QUERY,
                |rows| {
                    for channel in rows.iter_mut() {
                        channel.balance_updated_time = now;
                    }
                    Ok(rows.len() as u64)
                },
            )?;
            append_audit_row(
                &executor,
                "channel:update_balance_all".to_string(),
                actor_name,
                "success".to_string(),
            )?;
            Ok(count)
        })
        .await
    }

    pub async fn delete_disabled_channels_with_audit(
        &self,
        actor_name: String,
    ) -> Result<u64, String> {
        self.run_transaction(move |executor| {
            let mut deleted_names = Vec::new();
            let count = executor.mutate_rows_as_for::<AdminChannelRecord, _, _>(
                ADMIN_CHANNELS_LIST_QUERY,
                |rows| {
                    let before = rows.len();
                    rows.retain(|channel| {
                        let remove = channel.status != "enabled";
                        if remove {
                            deleted_names.push(channel.name.clone());
                        }
                        !remove
                    });
                    Ok((before - rows.len()) as u64)
                },
            )?;
            for name in deleted_names {
                append_audit_row(
                    &executor,
                    format!("channel:delete_disabled:{name}"),
                    actor_name.clone(),
                    "success".to_string(),
                )?;
            }
            Ok(count)
        })
        .await
    }

    pub async fn set_channel_tag_status_with_audit(
        &self,
        actor_name: String,
        tag: String,
        status: String,
    ) -> Result<u64, String> {
        self.run_transaction(move |executor| {
            let count = executor.mutate_rows_as_for::<AdminChannelRecord, _, _>(
                ADMIN_CHANNELS_LIST_QUERY,
                |rows| {
                    let mut count = 0_u64;
                    for channel in rows.iter_mut().filter(|channel| channel.tag == tag) {
                        channel.status = status.clone();
                        count += 1;
                    }
                    Ok(count)
                },
            )?;
            append_audit_row(
                &executor,
                format!("channel:tag_status:{}:{}", status, tag),
                actor_name,
                "success".to_string(),
            )?;
            Ok(count)
        })
        .await
    }

    pub async fn edit_channel_tag_with_audit(
        &self,
        actor_name: String,
        tag: String,
        new_tag: Option<String>,
        priority: Option<i64>,
        weight: Option<u32>,
        models: Option<Vec<String>>,
        group: Option<String>,
        model_mapping: Option<String>,
        param_override: Option<String>,
        header_override: Option<String>,
    ) -> Result<u64, String> {
        self.run_transaction(move |executor| {
            let count = executor.mutate_rows_as_for::<AdminChannelRecord, _, _>(
                ADMIN_CHANNELS_LIST_QUERY,
                |rows| {
                    let mut count = 0_u64;
                    for channel in rows.iter_mut().filter(|channel| channel.tag == tag) {
                        if let Some(new_tag) = new_tag.as_ref() {
                            channel.tag = new_tag.clone();
                        }
                        if let Some(priority) = priority {
                            channel.priority = priority;
                        }
                        if let Some(weight) = weight {
                            channel.weight = weight;
                        }
                        if let Some(models) = models.as_ref() {
                            channel.models = models.clone();
                        }
                        if let Some(group) = group.as_ref() {
                            channel.group = group.clone();
                        }
                        if let Some(model_mapping) = model_mapping.as_ref() {
                            channel.model_mapping = model_mapping.clone();
                        }
                        if let Some(param_override) = param_override.as_ref() {
                            channel.param_override = param_override.clone();
                        }
                        if let Some(header_override) = header_override.as_ref() {
                            channel.header_override = header_override.clone();
                        }
                        count += 1;
                    }
                    Ok(count)
                },
            )?;
            append_audit_row(
                &executor,
                format!("channel:edit_tag:{}", tag),
                actor_name,
                "success".to_string(),
            )?;
            Ok(count)
        })
        .await
    }

    pub async fn batch_set_channel_tag_with_audit(
        &self,
        actor_name: String,
        ids: Vec<i64>,
        tag: String,
    ) -> Result<u64, String> {
        self.run_transaction(move |executor| {
            let count = executor.mutate_rows_as_for::<AdminChannelRecord, _, _>(
                ADMIN_CHANNELS_LIST_QUERY,
                |rows| {
                    let mut count = 0_u64;
                    for channel in rows.iter_mut().filter(|channel| ids.contains(&channel.id)) {
                        channel.tag = tag.clone();
                        count += 1;
                    }
                    Ok(count)
                },
            )?;
            append_audit_row(
                &executor,
                format!("channel:batch_set_tag:{}", tag),
                actor_name,
                "success".to_string(),
            )?;
            Ok(count)
        })
        .await
    }

    pub async fn fix_channels_with_audit(&self, actor_name: String) -> Result<(u64, u64), String> {
        self.run_transaction(move |executor| {
            let (success, fails) = executor.mutate_rows_as_for::<AdminChannelRecord, _, _>(
                ADMIN_CHANNELS_LIST_QUERY,
                |rows| {
                    let mut success = 0_u64;
                    let mut fails = 0_u64;
                    for channel in rows.iter_mut() {
                        if channel.test_model.trim().is_empty() {
                            continue;
                        }
                        if channel
                            .models
                            .iter()
                            .any(|model| model == &channel.test_model)
                        {
                            continue;
                        }
                        if channel.models.is_empty() {
                            fails += 1;
                            continue;
                        }
                        channel.models.push(channel.test_model.clone());
                        channel.models.sort();
                        channel.models.dedup();
                        success += 1;
                    }
                    Ok((success, fails))
                },
            )?;
            append_audit_row(
                &executor,
                "channel:fix".to_string(),
                actor_name,
                "success".to_string(),
            )?;
            Ok((success, fails))
        })
        .await
    }

    pub async fn delete_channels_with_audit(
        &self,
        actor_name: String,
        ids: Vec<i64>,
    ) -> Result<u64, String> {
        self.run_transaction(move |executor| {
            let mut deleted_names = Vec::new();
            let count = executor.mutate_rows_as_for::<AdminChannelRecord, _, _>(
                ADMIN_CHANNELS_LIST_QUERY,
                |rows| {
                    let before = rows.len();
                    rows.retain(|channel| {
                        let remove = ids.contains(&channel.id);
                        if remove {
                            deleted_names.push(channel.name.clone());
                        }
                        !remove
                    });
                    Ok((before - rows.len()) as u64)
                },
            )?;
            for name in deleted_names {
                append_audit_row(
                    &executor,
                    format!("channel:delete:{name}"),
                    actor_name.clone(),
                    "success".to_string(),
                )?;
            }
            Ok(count)
        })
        .await
    }

    pub async fn upsert_model_with_audit(
        &self,
        actor_name: String,
        model: ModelMeta,
        action: &'static str,
    ) -> Result<ModelMeta, String> {
        self.run_transaction(move |executor| {
            let model = executor.mutate_rows_as_for::<ModelMeta, _, _>(
                ADMIN_MODELS_LIST_QUERY,
                |rows| {
                    if let Some(existing) = rows.iter_mut().find(|existing| existing.id == model.id)
                    {
                        *existing = model.clone();
                    } else {
                        rows.push(model.clone());
                    }
                    Ok(model.clone())
                },
            )?;
            append_audit_row(
                &executor,
                format!("model:{action}:{}", model.name),
                actor_name,
                "success".to_string(),
            )?;
            Ok(model)
        })
        .await
    }

    pub async fn upsert_vendor_with_audit(
        &self,
        actor_name: String,
        vendor: VendorMeta,
        action: &'static str,
    ) -> Result<VendorMeta, String> {
        self.run_transaction(move |executor| {
            let vendor = executor.mutate_rows_as_for::<VendorMeta, _, _>(
                ADMIN_VENDORS_LIST_QUERY,
                |rows| {
                    if let Some(existing) =
                        rows.iter_mut().find(|existing| existing.id == vendor.id)
                    {
                        *existing = vendor.clone();
                    } else {
                        rows.push(vendor.clone());
                    }
                    Ok(vendor.clone())
                },
            )?;
            append_audit_row(
                &executor,
                format!("vendor:{action}:{}", vendor.name),
                actor_name,
                "success".to_string(),
            )?;
            Ok(vendor)
        })
        .await
    }

    pub async fn delete_model_with_audit(
        &self,
        actor_name: String,
        id: i64,
    ) -> Result<Option<ModelMeta>, String> {
        self.run_transaction(move |executor| {
            let model = executor.mutate_rows_as_for::<ModelMeta, _, _>(
                ADMIN_MODELS_LIST_QUERY,
                |rows| {
                    let Some(index) = rows.iter().position(|existing| existing.id == id) else {
                        return Ok(None);
                    };
                    Ok(Some(rows.remove(index)))
                },
            )?;
            if let Some(ref model) = model {
                append_audit_row(
                    &executor,
                    format!("model:delete:{}", model.name),
                    actor_name,
                    "success".to_string(),
                )?;
            }
            Ok(model)
        })
        .await
    }

    pub async fn delete_vendor_with_audit(
        &self,
        actor_name: String,
        id: i64,
    ) -> Result<Option<VendorMeta>, String> {
        self.run_transaction(move |executor| {
            let vendor = executor.mutate_rows_as_for::<VendorMeta, _, _>(
                ADMIN_VENDORS_LIST_QUERY,
                |rows| {
                    let Some(index) = rows.iter().position(|existing| existing.id == id) else {
                        return Ok(None);
                    };
                    Ok(Some(rows.remove(index)))
                },
            )?;
            if let Some(ref vendor) = vendor {
                append_audit_row(
                    &executor,
                    format!("vendor:delete:{}", vendor.name),
                    actor_name,
                    "success".to_string(),
                )?;
            }
            Ok(vendor)
        })
        .await
    }

    pub async fn upsert_subscription_plan_with_audit(
        &self,
        actor_name: String,
        plan: SubscriptionPlan,
        action: &'static str,
    ) -> Result<SubscriptionPlan, String> {
        self.run_transaction(move |executor| {
            let plan = executor.mutate_rows_as_for::<SubscriptionPlan, _, _>(
                ADMIN_SUBSCRIPTION_PLANS_LIST_QUERY,
                |rows| {
                    if let Some(existing) = rows.iter_mut().find(|existing| existing.id == plan.id)
                    {
                        *existing = plan.clone();
                    } else {
                        rows.push(plan.clone());
                    }
                    Ok(plan.clone())
                },
            )?;
            append_audit_row(
                &executor,
                format!("subscription-plan:{action}:{}", plan.name),
                actor_name,
                "success".to_string(),
            )?;
            Ok(plan)
        })
        .await
    }

    pub async fn bind_subscription_with_audit(
        &self,
        actor_name: String,
        user_id: i64,
        plan_id: i64,
        cycle: SubscriptionBillingCycle,
    ) -> Result<UserSubscription, String> {
        self.run_transaction(move |executor| {
            let start_time = unix_timestamp();
            let plan = executor
                .query_rows_as_for::<SubscriptionPlan>(ADMIN_SUBSCRIPTION_PLANS_LIST_QUERY)?
                .into_iter()
                .find(|row| row.id == plan_id)
                .ok_or_else(|| "subscription plan not found".to_string())?;
            let end_time = calculate_subscription_end_time(start_time, &plan)?;
            let next_reset_time =
                calculate_subscription_next_reset_time(start_time, end_time, &plan, cycle);
            let record = executor.mutate_rows_as_for::<UserSubscription, _, _>(
                crate::db_queries::ADMIN_USER_SUBSCRIPTIONS_LIST_QUERY,
                |rows| {
                    if let Some(existing) = rows.iter_mut().find(|row| row.user_id == user_id) {
                        existing.plan_id = plan_id;
                        existing.state = SubscriptionState::Active;
                        existing.cycle = cycle;
                        existing.amount_total = plan.quota_amount;
                        existing.amount_used = 0;
                        existing.start_time = start_time;
                        existing.end_time = Some(end_time);
                        existing.last_reset_time = start_time;
                        existing.next_reset_time = next_reset_time;
                        return Ok(existing.clone());
                    }
                    let id = rows.iter().map(|row| row.id).max().unwrap_or_default() + 1;
                    let record = UserSubscription {
                        id,
                        user_id,
                        plan_id,
                        state: SubscriptionState::Active,
                        cycle,
                        source: "admin_bind".into(),
                        amount_total: plan.quota_amount,
                        amount_used: 0,
                        start_time,
                        end_time: Some(end_time),
                        last_reset_time: start_time,
                        next_reset_time,
                    };
                    rows.push(record.clone());
                    Ok(record)
                },
            )?;
            if !plan.upgrade_group.is_empty() {
                apply_subscription_upgrade_group(&executor, user_id, &plan.upgrade_group)?;
            }
            append_audit_row(
                &executor,
                format!("subscription:bind:user={user_id}:plan={plan_id}"),
                actor_name,
                "success".to_string(),
            )?;
            Ok(record)
        })
        .await
    }

    pub async fn create_subscription_order_with_audit(
        &self,
        actor_name: String,
        user_id: i64,
        username: String,
        plan_id: i64,
        plan_name: String,
        money: f64,
        payment_method: String,
    ) -> Result<AdminSubscriptionOrderRecord, String> {
        self.run_transaction(move |executor| {
            let now = unix_timestamp();
            let order = executor.mutate_rows_as_for::<AdminSubscriptionOrderRecord, _, _>(
                ADMIN_SUBSCRIPTION_ORDERS_LIST_QUERY,
                |rows| {
                    let id = rows.iter().map(|row| row.id).max().unwrap_or_default() + 1;
                    let order = AdminSubscriptionOrderRecord {
                        id,
                        user_id,
                        username,
                        plan_id,
                        plan_name,
                        money,
                        status: "pending".into(),
                        payment_method,
                        trade_no: format!("sub-{id}"),
                        provider_payload: None,
                        create_time: now,
                        complete_time: None,
                    };
                    rows.push(order.clone());
                    Ok(order)
                },
            )?;
            append_audit_row(
                &executor,
                format!("subscription-order:create:{}", order.trade_no),
                actor_name,
                "success".to_string(),
            )?;
            Ok(order)
        })
        .await
    }

    pub async fn complete_subscription_order_with_audit(
        &self,
        actor_name: String,
        trade_no: String,
        provider_payload: Option<String>,
    ) -> Result<Option<AdminSubscriptionOrderRecord>, String> {
        self.run_transaction(move |executor| {
            let now = unix_timestamp();
            let order = executor.mutate_rows_as_for::<AdminSubscriptionOrderRecord, _, _>(
                ADMIN_SUBSCRIPTION_ORDERS_LIST_QUERY,
                |rows| {
                    if let Some(order) = rows.iter_mut().find(|row| row.trade_no == trade_no) {
                        if order.status == "success" {
                            return Ok(Some(order.clone()));
                        }
                        if order.status != "pending" {
                            return Err("subscription order is not pending".to_string());
                        }
                        order.status = "success".into();
                        order.complete_time = Some(now);
                        order.provider_payload = provider_payload.clone();
                        return Ok(Some(order.clone()));
                    }
                    Ok(None)
                },
            )?;
            if let Some(order) = &order {
                let plan = executor
                    .query_rows_as_for::<SubscriptionPlan>(ADMIN_SUBSCRIPTION_PLANS_LIST_QUERY)?
                    .into_iter()
                    .find(|row| row.id == order.plan_id)
                    .ok_or_else(|| "subscription plan not found".to_string())?;
                let start_time = now;
                let end_time = calculate_subscription_end_time(start_time, &plan)?;
                let next_reset_time = calculate_subscription_next_reset_time(
                    start_time,
                    end_time,
                    &plan,
                    SubscriptionBillingCycle::Monthly,
                );
                executor.mutate_rows_as_for::<UserSubscription, _, _>(
                    crate::db_queries::ADMIN_USER_SUBSCRIPTIONS_LIST_QUERY,
                    |rows| {
                        if let Some(existing) =
                            rows.iter_mut().find(|row| row.user_id == order.user_id)
                        {
                            existing.plan_id = order.plan_id;
                            existing.state = SubscriptionState::Active;
                            existing.cycle = SubscriptionBillingCycle::Monthly;
                            existing.source = "purchase".into();
                            existing.amount_total = plan.quota_amount;
                            existing.amount_used = 0;
                            existing.start_time = start_time;
                            existing.end_time = Some(end_time);
                            existing.last_reset_time = start_time;
                            existing.next_reset_time = next_reset_time;
                            return Ok(());
                        }
                        let id = rows.iter().map(|row| row.id).max().unwrap_or_default() + 1;
                        rows.push(UserSubscription {
                            id,
                            user_id: order.user_id,
                            plan_id: order.plan_id,
                            state: SubscriptionState::Active,
                            cycle: SubscriptionBillingCycle::Monthly,
                            source: "purchase".into(),
                            amount_total: plan.quota_amount,
                            amount_used: 0,
                            start_time,
                            end_time: Some(end_time),
                            last_reset_time: start_time,
                            next_reset_time,
                        });
                        Ok(())
                    },
                )?;
                if !plan.upgrade_group.is_empty() {
                    apply_subscription_upgrade_group(
                        &executor,
                        order.user_id,
                        &plan.upgrade_group,
                    )?;
                }
                append_audit_row(
                    &executor,
                    format!("subscription-order:complete:{}", order.trade_no),
                    actor_name,
                    "success".to_string(),
                )?;
            }
            Ok(order)
        })
        .await
    }

    pub async fn fail_subscription_order_with_audit(
        &self,
        actor_name: String,
        trade_no: String,
        provider_payload: Option<String>,
    ) -> Result<Option<AdminSubscriptionOrderRecord>, String> {
        self.run_transaction(move |executor| {
            let now = unix_timestamp();
            let order = executor.mutate_rows_as_for::<AdminSubscriptionOrderRecord, _, _>(
                ADMIN_SUBSCRIPTION_ORDERS_LIST_QUERY,
                |rows| {
                    if let Some(order) = rows.iter_mut().find(|row| row.trade_no == trade_no) {
                        if order.status == "success" {
                            return Err("subscription order is already success".to_string());
                        }
                        order.status = "failed".into();
                        order.complete_time = Some(now);
                        order.provider_payload = provider_payload.clone();
                        return Ok(Some(order.clone()));
                    }
                    Ok(None)
                },
            )?;
            if let Some(order) = &order {
                append_audit_row(
                    &executor,
                    format!("subscription-order:fail:{}", order.trade_no),
                    actor_name,
                    "success".to_string(),
                )?;
            }
            Ok(order)
        })
        .await
    }

    pub async fn invalidate_subscription_with_audit(
        &self,
        actor_name: String,
        subscription_id: i64,
    ) -> Result<Option<UserSubscription>, String> {
        self.run_transaction(move |executor| {
            let subscription = executor.mutate_rows_as_for::<UserSubscription, _, _>(
                crate::db_queries::ADMIN_USER_SUBSCRIPTIONS_LIST_QUERY,
                |rows| {
                    if let Some(existing) = rows.iter_mut().find(|row| row.id == subscription_id) {
                        existing.state = SubscriptionState::Cancelled;
                        return Ok(Some(existing.clone()));
                    }
                    Ok(None)
                },
            )?;
            if subscription.is_some() {
                append_audit_row(
                    &executor,
                    format!("subscription:invalidate:{subscription_id}"),
                    actor_name,
                    "success".to_string(),
                )?;
            }
            Ok(subscription)
        })
        .await
    }

    pub async fn delete_subscription_with_audit(
        &self,
        actor_name: String,
        subscription_id: i64,
    ) -> Result<Option<UserSubscription>, String> {
        self.run_transaction(move |executor| {
            let subscription = executor.mutate_rows_as_for::<UserSubscription, _, _>(
                crate::db_queries::ADMIN_USER_SUBSCRIPTIONS_LIST_QUERY,
                |rows| {
                    if let Some(index) = rows.iter().position(|row| row.id == subscription_id) {
                        return Ok(Some(rows.remove(index)));
                    }
                    Ok(None)
                },
            )?;
            if subscription.is_some() {
                append_audit_row(
                    &executor,
                    format!("subscription:delete:{subscription_id}"),
                    actor_name,
                    "success".to_string(),
                )?;
            }
            Ok(subscription)
        })
        .await
    }

    pub async fn replace_options_with_audit(
        &self,
        actor_name: String,
        options: Vec<AdminOptionRecord>,
        audit_model: String,
    ) -> Result<Vec<AdminOptionRecord>, String> {
        self.run_transaction(move |executor| {
            executor.replace_rows_as_for(ADMIN_OPTIONS_LIST_QUERY, options.clone())?;
            append_audit_row(&executor, audit_model, actor_name, "success".to_string())?;
            Ok(options)
        })
        .await
    }

    pub async fn complete_topup_with_credit(
        &self,
        actor_name: String,
        trade_no: String,
    ) -> Result<Option<crate::repository::AdminTopUpRecord>, String> {
        use crate::repository::AdminTopUpRecord;
        use crate::user_db::AdminUserRecord;
        self.run_transaction(move |executor| {
            let now = unix_timestamp();
            let mut should_credit = false;
            let topup = executor.mutate_rows_as_for::<AdminTopUpRecord, _, _>(
                crate::db_queries::ADMIN_TOPUPS_LIST_QUERY,
                |rows| {
                    if let Some(record) = rows.iter_mut().find(|row| row.trade_no == trade_no) {
                        if record.status == "success" {
                            return Ok(Some(record.clone()));
                        }
                        if record.status != "pending" {
                            return Err("topup is not pending".to_string());
                        }
                        record.status = "success".into();
                        record.complete_time = Some(now);
                        should_credit = true;
                        return Ok(Some(record.clone()));
                    }
                    Ok(None)
                },
            )?;

            if should_credit {
                if let Some(record) = &topup {
                    executor.mutate_rows_as_for::<AdminUserRecord, _, _>(
                        crate::db_queries::ADMIN_USERS_LIST_QUERY,
                        |rows| {
                            if let Some(user) = rows.iter_mut().find(|row| row.id == record.user_id)
                            {
                                user.quota += record.amount;
                                Ok(())
                            } else {
                                Err("user not found for topup".to_string())
                            }
                        },
                    )?;
                    append_audit_row(
                        &executor,
                        format!("topup:complete:{}", record.trade_no),
                        actor_name,
                        "success".to_string(),
                    )?;
                }
            }
            Ok(topup)
        })
        .await
    }

    pub async fn fail_topup_with_audit(
        &self,
        actor_name: String,
        trade_no: String,
    ) -> Result<Option<crate::repository::AdminTopUpRecord>, String> {
        use crate::repository::AdminTopUpRecord;
        self.run_transaction(move |executor| {
            let now = unix_timestamp();
            let topup = executor.mutate_rows_as_for::<AdminTopUpRecord, _, _>(
                crate::db_queries::ADMIN_TOPUPS_LIST_QUERY,
                |rows| {
                    if let Some(record) = rows.iter_mut().find(|row| row.trade_no == trade_no) {
                        if record.status == "failed" {
                            return Ok(Some(record.clone()));
                        }
                        if record.status != "pending" {
                            return Err("topup is not pending".to_string());
                        }
                        record.status = "failed".into();
                        record.complete_time = Some(now);
                        return Ok(Some(record.clone()));
                    }
                    Ok(None)
                },
            )?;
            if let Some(record) = &topup {
                append_audit_row(
                    &executor,
                    format!("topup:fail:{}", record.trade_no),
                    actor_name,
                    "success".to_string(),
                )?;
            }
            Ok(topup)
        })
        .await
    }

    pub async fn run_transaction<T, F>(&self, f: F) -> Result<T, String>
    where
        T: Send + 'static,
        F: Send + FnOnce(DbExecutor<'_>) -> Result<T, String> + 'static,
    {
        let Some(pools) = &self.db_pools else {
            return Err("transactional db pools unavailable".to_string());
        };
        InMemoryTransactionRunner::with_pools(pools.clone())
            .run_in_transaction(|executor| f(executor).map_err(AppError::Internal))
            .await
            .map_err(|err| err.to_string())
    }
}

fn append_audit_row(
    executor: &DbExecutor<'_>,
    model: String,
    user: String,
    status: String,
) -> Result<AdminLogRecord, String> {
    executor.mutate_rows_as_for::<AdminLogRecord, _, _>(ADMIN_LOGS_LIST_QUERY, |rows| {
        let id = rows.iter().map(|row| row.id).max().unwrap_or_default() + 1;
        let record = AdminLogRecord {
            id,
            user_id: 0,
            created_at: unix_timestamp(),
            log_type: 3,
            content: String::new(),
            model,
            user,
            token_name: String::new(),
            model_name: String::new(),
            quota: 0,
            prompt_tokens: 0,
            completion_tokens: 0,
            use_time: 0,
            is_stream: false,
            channel_id: 0,
            channel_name: String::new(),
            token_id: 0,
            group: String::new(),
            request_id: String::new(),
            ip: String::new(),
            other: String::new(),
            status,
        };
        rows.push(record.clone());
        Ok(record)
    })
}

fn unix_timestamp() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};

    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or_default()
}

fn parse_setting_json(raw: &str) -> Map<String, Value> {
    if raw.trim().is_empty() {
        return Map::new();
    }
    serde_json::from_str::<Value>(raw)
        .ok()
        .and_then(|value| value.as_object().cloned())
        .unwrap_or_default()
}

fn calculate_subscription_end_time(
    start_time: i64,
    plan: &SubscriptionPlan,
) -> Result<i64, String> {
    const HOUR: i64 = 60 * 60;
    const DAY: i64 = 24 * HOUR;

    let duration = match plan.duration_unit.as_str() {
        "hour" => plan.duration_value * HOUR,
        "day" => plan.duration_value * DAY,
        "week" => plan.duration_value * 7 * DAY,
        "month" => plan.duration_value * 30 * DAY,
        "year" => plan.duration_value * 365 * DAY,
        "custom" => plan.duration_value,
        other => return Err(format!("unsupported subscription duration_unit: {other}")),
    };
    if duration <= 0 {
        return Err("subscription duration must be > 0".to_string());
    }
    Ok(start_time + duration)
}

fn calculate_subscription_next_reset_time(
    start_time: i64,
    end_time: i64,
    plan: &SubscriptionPlan,
    cycle: SubscriptionBillingCycle,
) -> Option<i64> {
    const DAY: i64 = 24 * 60 * 60;
    let next = match plan.quota_reset_period.as_str() {
        "never" => None,
        "daily" => Some(start_time + DAY),
        "weekly" => Some(start_time + 7 * DAY),
        "monthly" => Some(start_time + 30 * DAY),
        "custom" => {
            if plan.quota_reset_custom_seconds > 0 {
                Some(start_time + plan.quota_reset_custom_seconds)
            } else {
                None
            }
        }
        _ => match cycle {
            SubscriptionBillingCycle::Daily => Some(start_time + DAY),
            SubscriptionBillingCycle::Weekly => Some(start_time + 7 * DAY),
            SubscriptionBillingCycle::Monthly => Some(start_time + 30 * DAY),
            SubscriptionBillingCycle::Custom => None,
        },
    };
    next.filter(|next_reset_time| *next_reset_time < end_time)
}

fn apply_subscription_upgrade_group(
    executor: &DbExecutor<'_>,
    user_id: i64,
    upgrade_group: &str,
) -> Result<(), String> {
    use crate::user_db::AdminUserRecord;

    executor.mutate_rows_as_for::<AdminUserRecord, _, _>(
        crate::db_queries::ADMIN_USERS_LIST_QUERY,
        |rows| {
            let Some(user) = rows.iter_mut().find(|row| row.id == user_id) else {
                return Err("user not found for subscription upgrade group".to_string());
            };
            user.default_group = Some(upgrade_group.to_string());
            if !user.groups.iter().any(|group| group == upgrade_group) {
                user.groups.push(upgrade_group.to_string());
            }
            Ok(())
        },
    )?;
    Ok(())
}

fn slugify(value: &str) -> String {
    let slug = value
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() {
                ch.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect::<String>();
    slug.trim_matches('-').to_string()
}

fn generate_aff_code(actor_id: i64) -> String {
    let token = unix_timestamp().unsigned_abs() ^ (actor_id as u64).wrapping_mul(1_103_515_245);
    let mut value = token;
    let alphabet = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut code = String::with_capacity(6);
    for _ in 0..6 {
        code.push(alphabet[(value % alphabet.len() as u64) as usize] as char);
        value /= alphabet.len() as u64;
    }
    code
}

fn generate_access_token(actor_id: i64) -> String {
    let token = unix_timestamp().unsigned_abs().wrapping_mul(1_315_423_911)
        ^ (actor_id as u64).wrapping_mul(2_654_435_761);
    let alphabet = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    let mut value = token;
    let mut out = String::with_capacity(32);
    for _ in 0..32 {
        out.push(alphabet[(value % alphabet.len() as u64) as usize] as char);
        value = value / alphabet.len() as u64 + 17;
    }
    out
}

impl Default for AdminState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::AdminState;
    use crate::repository::AdminChannelUpsert;
    use domain_model::{ModelMeta, ModelService, ModelStatus, VendorMeta, VendorService};
    use infra_db::DbPools;

    #[tokio::test]
    async fn with_db_builds_state() {
        let state = AdminState::with_db(DbPools::default());
        assert_eq!(state.backend_label(), "memory");
        assert!(!state.is_persistent());
        assert!(state.backend_path().is_none());
        assert_eq!(state.token_repo.list_tokens().await.unwrap().len(), 2);
        assert_eq!(state.channel_repo.list_channels().await.unwrap().len(), 2);
        assert_eq!(state.model_repo.list_models(100, 0).await.unwrap().len(), 3);
        assert_eq!(
            state.vendor_repo.list_vendors(100, 0).await.unwrap().len(),
            3
        );
    }

    #[tokio::test]
    async fn default_state_uses_db_backed_model_and_vendor_data() {
        let state = AdminState::new();
        assert_eq!(state.backend_label(), "memory");
        assert!(state.backend_path().is_none());
        assert_eq!(state.token_repo.list_tokens().await.unwrap().len(), 2);
        assert_eq!(state.channel_repo.list_channels().await.unwrap().len(), 2);
        assert_eq!(state.model_repo.list_models(100, 0).await.unwrap().len(), 3);
        assert_eq!(
            state.vendor_repo.list_vendors(100, 0).await.unwrap().len(),
            3
        );
    }

    #[tokio::test]
    async fn with_db_exposes_db_backed_read_paths_for_all_admin_resources() {
        let state = AdminState::with_db(DbPools::default());
        assert_eq!(state.token_repo.list_tokens().await.unwrap().len(), 2);
        assert_eq!(state.channel_repo.list_channels().await.unwrap().len(), 2);
        assert_eq!(state.model_repo.list_models(100, 0).await.unwrap().len(), 3);
        assert_eq!(
            state.vendor_repo.list_vendors(100, 0).await.unwrap().len(),
            3
        );
    }

    #[tokio::test]
    async fn with_model_vendor_db_keeps_memory_token_and_channel_paths() {
        let state = AdminState::with_model_vendor_db(DbPools::default());
        assert_eq!(state.backend_label(), "mixed");
        assert!(state.backend_path().is_none());
        assert_eq!(state.token_repo.list_tokens().await.unwrap().len(), 2);
        assert_eq!(state.channel_repo.list_channels().await.unwrap().len(), 2);
        assert_eq!(state.model_repo.list_models(100, 0).await.unwrap().len(), 3);
        assert_eq!(
            state.vendor_repo.list_vendors(100, 0).await.unwrap().len(),
            3
        );
    }

    #[tokio::test]
    async fn with_file_db_builds_state() {
        let path = std::env::temp_dir().join(format!(
            "new-api-rs-admin-state-{}.json",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        let state = AdminState::with_file_db(DbPools::default(), &path);
        assert_eq!(state.backend_label(), "file");
        assert!(state.is_persistent());
        assert_eq!(
            state.backend_path(),
            Some(path.display().to_string().as_str())
        );
        assert_eq!(state.token_repo.list_tokens().await.unwrap().len(), 2);
        assert_eq!(state.channel_repo.list_channels().await.unwrap().len(), 2);
        assert_eq!(state.model_repo.list_models(100, 0).await.unwrap().len(), 3);
        let _ = std::fs::remove_file(path);
    }

    #[tokio::test]
    async fn with_file_db_persists_admin_resources_across_instances() {
        let path = std::env::temp_dir().join(format!(
            "new-api-rs-admin-state-persist-{}.json",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);

        let state = AdminState::with_file_db(DbPools::default(), &path);
        let created_token = state
            .token_repo
            .create_token(
                "persist-token".into(),
                "ops".into(),
                vec!["127.0.0.1".into()],
            )
            .await
            .unwrap();
        assert_eq!(created_token.id, 3);
        assert_eq!(created_token.allowed_ips, vec!["127.0.0.1".to_string()]);

        let created_channel = state
            .channel_repo
            .create_channel(AdminChannelUpsert {
                name: "persist-channel".into(),
                group: "ops".into(),
                status: "enabled".into(),
                models: vec!["gpt-4.1".into()],
                model_mapping: "{}".into(),
                status_code_mapping: "{}".into(),
                other_info: "{}".into(),
                setting: "{}".into(),
                settings: "{}".into(),
                channel_info: serde_json::json!({}),
                param_override: "{}".into(),
                header_override: "{}".into(),
                ..Default::default()
            })
            .await
            .unwrap();
        assert_eq!(created_channel.id, 3);

        let model_service = ModelService;
        model_service
            .upsert_model(
                &*state.model_repo,
                &ModelMeta {
                    id: 4,
                    name: "persist-model".into(),
                    vendor_id: Some(1),
                    status: ModelStatus::Enabled,
                },
            )
            .await
            .unwrap();

        let vendor_service = VendorService;
        vendor_service
            .upsert_vendor(
                &*state.vendor_repo,
                &VendorMeta {
                    id: 4,
                    name: "persist-vendor".into(),
                    description: Some("Persist Vendor".into()),
                },
            )
            .await
            .unwrap();

        let reloaded = AdminState::with_file_db(DbPools::default(), &path);
        assert_eq!(
            reloaded
                .token_repo
                .find_token(3)
                .await
                .unwrap()
                .unwrap()
                .name,
            "persist-token"
        );
        assert_eq!(
            reloaded
                .channel_repo
                .find_channel(3)
                .await
                .unwrap()
                .unwrap()
                .name,
            "persist-channel"
        );
        assert_eq!(
            reloaded
                .model_repo
                .find_model(4)
                .await
                .unwrap()
                .unwrap()
                .name,
            "persist-model"
        );
        assert_eq!(
            reloaded
                .vendor_repo
                .find_vendor(4)
                .await
                .unwrap()
                .unwrap()
                .name,
            "persist-vendor"
        );

        let _ = std::fs::remove_file(path);
    }

    #[tokio::test]
    async fn with_sql_stub_db_builds_state() {
        let state = AdminState::with_sql_stub_db(DbPools::default());
        assert_eq!(state.backend_label(), "sql-stub");
        assert!(!state.is_persistent());
        assert!(state.backend_path().is_none());
        assert_eq!(state.token_repo.list_tokens().await.unwrap().len(), 2);
        assert_eq!(state.channel_repo.list_channels().await.unwrap().len(), 2);
        assert_eq!(state.model_repo.list_models(100, 0).await.unwrap().len(), 3);
        assert_eq!(
            state.vendor_repo.list_vendors(100, 0).await.unwrap().len(),
            3
        );
    }

    #[tokio::test]
    async fn complete_topup_with_credit_updates_user_quota_and_status() {
        let state = AdminState::with_db(DbPools::default());
        let record = state
            .complete_topup_with_credit("root".into(), "topup-2".into())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(record.status, "success");
        assert!(record.complete_time.is_some());

        let users: Vec<crate::user_db::AdminUserRecord> = crate::db_support::load_rows(
            state.db_pools.as_ref().unwrap(),
            crate::db_queries::ADMIN_USERS_LIST_QUERY,
        )
        .unwrap();
        let admin = users.into_iter().find(|row| row.id == 1).unwrap();
        assert_eq!(admin.quota, 1200);
    }

    #[tokio::test]
    async fn complete_topup_with_credit_is_idempotent_after_success() {
        let state = AdminState::with_db(DbPools::default());
        state
            .complete_topup_with_credit("root".into(), "topup-2".into())
            .await
            .unwrap();
        state
            .complete_topup_with_credit("root".into(), "topup-2".into())
            .await
            .unwrap();

        let users: Vec<crate::user_db::AdminUserRecord> = crate::db_support::load_rows(
            state.db_pools.as_ref().unwrap(),
            crate::db_queries::ADMIN_USERS_LIST_QUERY,
        )
        .unwrap();
        let admin = users.into_iter().find(|row| row.id == 1).unwrap();
        assert_eq!(admin.quota, 1200);
    }

    #[tokio::test]
    async fn fail_topup_with_audit_rejects_success_record() {
        let state = AdminState::with_db(DbPools::default());
        let err = state
            .fail_topup_with_audit("root".into(), "topup-1".into())
            .await
            .unwrap_err();
        assert!(err.contains("not pending"));
    }
}
