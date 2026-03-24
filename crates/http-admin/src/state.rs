use crate::db_queries::{
    ADMIN_CHANNELS_LIST_QUERY, ADMIN_LOGS_LIST_QUERY, ADMIN_MODELS_LIST_QUERY,
    ADMIN_OPTIONS_LIST_QUERY, ADMIN_TOKENS_LIST_QUERY, ADMIN_VENDORS_LIST_QUERY,
    default_admin_query_store, default_admin_seed_rows,
};
use crate::repository::{
    AdminChannelRecord, AdminChannelRepository, AdminLogRecord, AdminLogRepository,
    AdminOptionRecord, AdminOptionRepository, AdminTokenRecord, AdminTokenRepository,
    MemoryAdminChannelRepository, MemoryAdminTokenRepository,
};
use async_trait::async_trait;
use crate::{
    channel_db::DbBackedChannelRepository, model_db::DbBackedModelRepository,
    log_db::DbBackedLogRepository, option_db::DbBackedOptionRepository,
    subscription_db::{DbBackedSubscriptionPlanRepository, DbBackedSubscriptionRepository},
    token_db::DbBackedTokenRepository, user_db::DbBackedUserRepository,
    vendor_db::DbBackedVendorRepository,
};
use domain_model::{ModelMeta, ModelRepository, VendorMeta, VendorRepository};
use domain_subscription::{SubscriptionPlanRepository, SubscriptionRepository};
use domain_user::UserRepository;
use infra_db::{DbExecutor, DbPools, InMemoryTransactionRunner, TransactionRunner};
use kernel::AppError;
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

    pub async fn create_token_with_audit(
        &self,
        actor_name: String,
        name: String,
        group: String,
    ) -> Result<AdminTokenRecord, String> {
        self.run_transaction(move |executor| {
            let record = executor.mutate_rows_as_for::<AdminTokenRecord, _, _>(
                ADMIN_TOKENS_LIST_QUERY,
                |rows| {
                    let id = rows.iter().map(|token| token.id).max().unwrap_or_default() + 1;
                    let record = AdminTokenRecord {
                        id,
                        key: format!("sk-{}-{id}", slugify(&name)),
                        name,
                        group,
                        status: "enabled".into(),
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
    ) -> Result<Option<AdminTokenRecord>, String> {
        self.run_transaction(move |executor| {
            let record = executor.mutate_rows_as_for::<AdminTokenRecord, _, _>(
                ADMIN_TOKENS_LIST_QUERY,
                |rows| {
                    if let Some(token) = rows.iter_mut().find(|token| token.id == id) {
                        token.name = name;
                        token.group = group;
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

    pub async fn create_channel_with_audit(
        &self,
        actor_name: String,
        name: String,
        group: String,
        models: Vec<String>,
        priority: i64,
        weight: u32,
        base_url: Option<String>,
        credential: Option<String>,
    ) -> Result<AdminChannelRecord, String> {
        self.run_transaction(move |executor| {
            let record = executor.mutate_rows_as_for::<AdminChannelRecord, _, _>(
                ADMIN_CHANNELS_LIST_QUERY,
                |rows| {
                    let id = rows.iter().map(|channel| channel.id).max().unwrap_or_default() + 1;
                    let record = AdminChannelRecord {
                        id,
                        name,
                        group,
                        status: "enabled".into(),
                        models,
                        priority,
                        weight,
                        base_url,
                        credentials: credential.into_iter().collect(),
                        credential: None,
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

    pub async fn update_channel_with_audit(
        &self,
        actor_name: String,
        id: i64,
        name: String,
        group: String,
        models: Vec<String>,
        priority: i64,
        weight: u32,
        base_url: Option<String>,
        credential: Option<String>,
    ) -> Result<Option<AdminChannelRecord>, String> {
        self.run_transaction(move |executor| {
            let record = executor.mutate_rows_as_for::<AdminChannelRecord, _, _>(
                ADMIN_CHANNELS_LIST_QUERY,
                |rows| {
                    if let Some(channel) = rows.iter_mut().find(|channel| channel.id == id) {
                        channel.name = name;
                        channel.group = group;
                        channel.models = models;
                        channel.priority = priority;
                        channel.weight = weight;
                        channel.base_url = base_url;
                        channel.credentials = credential.into_iter().collect();
                        channel.credential = None;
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
                    if let Some(existing) = rows.iter_mut().find(|existing| existing.id == vendor.id)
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
            model,
            user,
            quota: 0,
            status,
        };
        rows.push(record.clone());
        Ok(record)
    })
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

impl Default for AdminState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::AdminState;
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
        assert_eq!(state.vendor_repo.list_vendors(100, 0).await.unwrap().len(), 3);
    }

    #[tokio::test]
    async fn default_state_uses_db_backed_model_and_vendor_data() {
        let state = AdminState::new();
        assert_eq!(state.backend_label(), "memory");
        assert!(state.backend_path().is_none());
        assert_eq!(state.token_repo.list_tokens().await.unwrap().len(), 2);
        assert_eq!(state.channel_repo.list_channels().await.unwrap().len(), 2);
        assert_eq!(state.model_repo.list_models(100, 0).await.unwrap().len(), 3);
        assert_eq!(state.vendor_repo.list_vendors(100, 0).await.unwrap().len(), 3);
    }

    #[tokio::test]
    async fn with_db_exposes_db_backed_read_paths_for_all_admin_resources() {
        let state = AdminState::with_db(DbPools::default());
        assert_eq!(state.token_repo.list_tokens().await.unwrap().len(), 2);
        assert_eq!(state.channel_repo.list_channels().await.unwrap().len(), 2);
        assert_eq!(state.model_repo.list_models(100, 0).await.unwrap().len(), 3);
        assert_eq!(state.vendor_repo.list_vendors(100, 0).await.unwrap().len(), 3);
    }

    #[tokio::test]
    async fn with_model_vendor_db_keeps_memory_token_and_channel_paths() {
        let state = AdminState::with_model_vendor_db(DbPools::default());
        assert_eq!(state.backend_label(), "mixed");
        assert!(state.backend_path().is_none());
        assert_eq!(state.token_repo.list_tokens().await.unwrap().len(), 2);
        assert_eq!(state.channel_repo.list_channels().await.unwrap().len(), 2);
        assert_eq!(state.model_repo.list_models(100, 0).await.unwrap().len(), 3);
        assert_eq!(state.vendor_repo.list_vendors(100, 0).await.unwrap().len(), 3);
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
        assert_eq!(state.backend_path(), Some(path.display().to_string().as_str()));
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
            .create_token("persist-token".into(), "ops".into())
            .await
            .unwrap();
        assert_eq!(created_token.id, 3);

        let created_channel = state
            .channel_repo
            .create_channel(
                "persist-channel".into(),
                "ops".into(),
                vec!["gpt-4.1".into()],
                7,
                60,
                Some("https://persist-channel.invalid".into()),
                Some("persist-channel-key".into()),
            )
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
        assert_eq!(state.vendor_repo.list_vendors(100, 0).await.unwrap().len(), 3);
    }
}
