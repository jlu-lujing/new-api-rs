use async_trait::async_trait;
use domain_model::{ModelMeta, ModelRepository, ModelStatus, VendorMeta, VendorRepository};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::{Arc, RwLock};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminTokenRecord {
    pub id: i64,
    #[serde(default)]
    pub user_id: i64,
    pub name: String,
    pub key: String,
    pub group: String,
    pub status: String,
    #[serde(default)]
    pub created_time: i64,
    #[serde(default)]
    pub accessed_time: i64,
    #[serde(default = "default_expired_time")]
    pub expired_time: i64,
    #[serde(default)]
    pub remain_quota: i64,
    #[serde(default)]
    pub unlimited_quota: bool,
    #[serde(default)]
    pub model_limits_enabled: bool,
    #[serde(default)]
    pub model_limits: Vec<String>,
    #[serde(default)]
    pub used_quota: i64,
    #[serde(default)]
    pub cross_group_retry: bool,
    #[serde(default)]
    pub allowed_ips: Vec<String>,
}

fn default_expired_time() -> i64 {
    -1
}

fn default_auto_ban() -> i32 {
    1
}

fn default_json_object() -> Value {
    Value::Object(Default::default())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminChannelRecord {
    pub id: i64,
    #[serde(rename = "type", default)]
    pub channel_type: i32,
    pub name: String,
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub openai_organization: String,
    #[serde(default)]
    pub test_model: String,
    pub group: String,
    pub status: String,
    pub models: Vec<String>,
    #[serde(default)]
    pub weight: u32,
    #[serde(default)]
    pub priority: i64,
    #[serde(default)]
    pub created_time: i64,
    #[serde(default)]
    pub base_url: String,
    #[serde(default)]
    pub balance: f64,
    #[serde(default)]
    pub balance_updated_time: i64,
    #[serde(default)]
    pub used_quota: i64,
    #[serde(default)]
    pub test_time: i64,
    #[serde(default)]
    pub response_time: i64,
    #[serde(default = "default_auto_ban")]
    pub auto_ban: i32,
    #[serde(default)]
    pub model_mapping: String,
    #[serde(default)]
    pub status_code_mapping: String,
    #[serde(default)]
    pub other_info: String,
    #[serde(default)]
    pub setting: String,
    #[serde(default)]
    pub settings: String,
    #[serde(default = "default_json_object")]
    pub channel_info: Value,
    #[serde(default)]
    pub param_override: String,
    #[serde(default)]
    pub header_override: String,
    #[serde(default)]
    pub remark: String,
    #[serde(default)]
    pub tag: String,
}

#[derive(Debug, Clone, Default)]
pub struct AdminChannelUpsert {
    pub channel_type: i32,
    pub name: String,
    pub key: String,
    pub openai_organization: String,
    pub test_model: String,
    pub group: String,
    pub status: String,
    pub models: Vec<String>,
    pub weight: u32,
    pub priority: i64,
    pub base_url: String,
    pub model_mapping: String,
    pub status_code_mapping: String,
    pub other_info: String,
    pub setting: String,
    pub settings: String,
    pub channel_info: Value,
    pub param_override: String,
    pub header_override: String,
    pub remark: String,
    pub tag: String,
    pub auto_ban: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminOptionRecord {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminLogRecord {
    pub id: i64,
    #[serde(default)]
    pub user_id: i64,
    #[serde(default)]
    pub created_at: i64,
    #[serde(rename = "type", default)]
    pub log_type: i32,
    #[serde(default)]
    pub content: String,
    pub model: String,
    pub user: String,
    #[serde(default)]
    pub token_name: String,
    #[serde(default)]
    pub model_name: String,
    pub quota: i64,
    #[serde(default)]
    pub prompt_tokens: i64,
    #[serde(default)]
    pub completion_tokens: i64,
    #[serde(default)]
    pub use_time: i64,
    #[serde(default)]
    pub is_stream: bool,
    #[serde(default)]
    pub channel_id: i64,
    #[serde(default)]
    pub channel_name: String,
    #[serde(default)]
    pub token_id: i64,
    #[serde(default)]
    pub group: String,
    #[serde(default)]
    pub request_id: String,
    #[serde(default)]
    pub ip: String,
    #[serde(default)]
    pub other: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminTopUpRecord {
    pub id: i64,
    pub user_id: i64,
    pub username: String,
    pub amount: i64,
    pub money: f64,
    pub status: String,
    pub payment_method: String,
    pub trade_no: String,
    pub create_time: i64,
    pub complete_time: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminSubscriptionOrderRecord {
    pub id: i64,
    pub user_id: i64,
    pub username: String,
    pub plan_id: i64,
    pub plan_name: String,
    pub money: f64,
    pub trade_no: String,
    pub payment_method: String,
    pub status: String,
    pub create_time: i64,
    pub complete_time: Option<i64>,
    pub provider_payload: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminSubscriptionReservationRecord {
    pub request_id: String,
    pub user_id: i64,
    pub user_subscription_id: i64,
    pub amount: i64,
    pub created_time: i64,
    #[serde(default = "default_subscription_reservation_status")]
    pub status: String,
    #[serde(default)]
    pub settled_amount: Option<i64>,
    #[serde(default)]
    pub finalized_time: Option<i64>,
}

fn default_subscription_reservation_status() -> String {
    "reserved".to_string()
}

#[async_trait]
pub trait AdminTokenRepository: Send + Sync {
    async fn list_tokens(&self) -> Result<Vec<AdminTokenRecord>, String>;
    async fn find_token(&self, id: i64) -> Result<Option<AdminTokenRecord>, String>;
    async fn create_token(
        &self,
        name: String,
        group: String,
        allowed_ips: Vec<String>,
    ) -> Result<AdminTokenRecord, String>;
    async fn update_token(
        &self,
        id: i64,
        name: String,
        group: String,
        allowed_ips: Vec<String>,
    ) -> Result<Option<AdminTokenRecord>, String>;
}

#[async_trait]
pub trait AdminChannelRepository: Send + Sync {
    async fn list_channels(&self) -> Result<Vec<AdminChannelRecord>, String>;
    async fn find_channel(&self, id: i64) -> Result<Option<AdminChannelRecord>, String>;
    async fn create_channel(&self, input: AdminChannelUpsert)
    -> Result<AdminChannelRecord, String>;
    async fn update_channel(
        &self,
        id: i64,
        input: AdminChannelUpsert,
    ) -> Result<Option<AdminChannelRecord>, String>;
}

#[async_trait]
pub trait AdminOptionRepository: Send + Sync {
    async fn list_options(&self) -> Result<Vec<AdminOptionRecord>, String>;
    async fn replace_options(
        &self,
        options: Vec<AdminOptionRecord>,
    ) -> Result<Vec<AdminOptionRecord>, String>;
}

#[async_trait]
pub trait AdminLogRepository: Send + Sync {
    async fn list_logs(&self) -> Result<Vec<AdminLogRecord>, String>;
    async fn append_log(
        &self,
        model: String,
        user: String,
        quota: i64,
        status: String,
    ) -> Result<AdminLogRecord, String>;
}

#[async_trait]
pub trait AdminTopUpRepository: Send + Sync {
    async fn list_topups(&self) -> Result<Vec<AdminTopUpRecord>, String>;
    async fn list_user_topups(&self, user_id: i64) -> Result<Vec<AdminTopUpRecord>, String>;
    async fn create_topup(
        &self,
        user_id: i64,
        username: String,
        amount: i64,
        money: f64,
        payment_method: String,
    ) -> Result<AdminTopUpRecord, String>;
    async fn complete_topup(&self, trade_no: &str) -> Result<Option<AdminTopUpRecord>, String>;
    async fn fail_topup(&self, trade_no: &str) -> Result<Option<AdminTopUpRecord>, String>;
}

#[async_trait]
pub trait AdminSubscriptionOrderRepository: Send + Sync {
    async fn list_orders(&self) -> Result<Vec<AdminSubscriptionOrderRecord>, String>;
    async fn list_user_orders(
        &self,
        user_id: i64,
    ) -> Result<Vec<AdminSubscriptionOrderRecord>, String>;
    async fn complete_order(
        &self,
        trade_no: &str,
        provider_payload: Option<String>,
    ) -> Result<Option<AdminSubscriptionOrderRecord>, String>;
    async fn fail_order(
        &self,
        trade_no: &str,
        provider_payload: Option<String>,
    ) -> Result<Option<AdminSubscriptionOrderRecord>, String>;
    async fn create_order(
        &self,
        user_id: i64,
        username: String,
        plan_id: i64,
        plan_name: String,
        money: f64,
        payment_method: String,
    ) -> Result<AdminSubscriptionOrderRecord, String>;
}

#[cfg_attr(not(test), allow(dead_code))]
#[derive(Clone, Default)]
pub struct MemoryAdminTokenRepository {
    store: Arc<RwLock<Vec<AdminTokenRecord>>>,
}

impl MemoryAdminTokenRepository {
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn seeded() -> Self {
        Self {
            store: Arc::new(RwLock::new(vec![
                AdminTokenRecord {
                    id: 1,
                    user_id: 1000,
                    name: "default-token".into(),
                    key: "sk-default".into(),
                    group: "default".into(),
                    status: "enabled".into(),
                    created_time: 1_710_000_000,
                    accessed_time: 1_710_000_100,
                    expired_time: -1,
                    remain_quota: 5000,
                    unlimited_quota: false,
                    model_limits_enabled: true,
                    model_limits: vec!["gpt-4.1".into(), "gpt-4o".into()],
                    used_quota: 42,
                    cross_group_retry: false,
                    allowed_ips: vec!["127.0.0.1".into()],
                },
                AdminTokenRecord {
                    id: 2,
                    user_id: 1,
                    name: "fallback-token".into(),
                    key: "sk-fallback".into(),
                    group: "fallback".into(),
                    status: "enabled".into(),
                    created_time: 1_710_000_200,
                    accessed_time: 1_710_000_300,
                    expired_time: -1,
                    remain_quota: 1000,
                    unlimited_quota: false,
                    model_limits_enabled: false,
                    model_limits: Vec::new(),
                    used_quota: 18,
                    cross_group_retry: true,
                    allowed_ips: Vec::new(),
                },
            ])),
        }
    }
}

#[async_trait]
impl AdminTokenRepository for MemoryAdminTokenRepository {
    async fn list_tokens(&self) -> Result<Vec<AdminTokenRecord>, String> {
        Ok(self.store.read().map_err(lock_err)?.clone())
    }

    async fn find_token(&self, id: i64) -> Result<Option<AdminTokenRecord>, String> {
        Ok(self
            .store
            .read()
            .map_err(lock_err)?
            .iter()
            .find(|token| token.id == id)
            .cloned())
    }

    async fn create_token(
        &self,
        name: String,
        group: String,
        allowed_ips: Vec<String>,
    ) -> Result<AdminTokenRecord, String> {
        let mut store = self.store.write().map_err(lock_err)?;
        let id = next_id(store.iter().map(|token| token.id));
        let now = 1_710_000_000 + id;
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
        store.push(record.clone());
        Ok(record)
    }

    async fn update_token(
        &self,
        id: i64,
        name: String,
        group: String,
        allowed_ips: Vec<String>,
    ) -> Result<Option<AdminTokenRecord>, String> {
        let mut store = self.store.write().map_err(lock_err)?;
        if let Some(token) = store.iter_mut().find(|token| token.id == id) {
            token.name = name;
            token.group = group;
            token.allowed_ips = allowed_ips;
            return Ok(Some(token.clone()));
        }
        Ok(None)
    }
}

#[cfg_attr(not(test), allow(dead_code))]
#[derive(Clone, Default)]
pub struct MemoryAdminChannelRepository {
    store: Arc<RwLock<Vec<AdminChannelRecord>>>,
}

impl MemoryAdminChannelRepository {
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn seeded() -> Self {
        Self {
            store: Arc::new(RwLock::new(vec![
                AdminChannelRecord {
                    id: 1,
                    channel_type: 0,
                    name: "openai-primary".into(),
                    key: "sk-channel-openai".into(),
                    openai_organization: "org-openai-main".into(),
                    test_model: "gpt-4.1".into(),
                    group: "default".into(),
                    status: "enabled".into(),
                    models: vec!["gpt-4.1".into(), "gpt-4o".into()],
                    weight: 100,
                    priority: 10,
                    created_time: 1_710_000_000,
                    base_url: "https://api.openai.example".into(),
                    balance: 12.5,
                    balance_updated_time: 1_710_000_400,
                    used_quota: 512,
                    test_time: 1_710_000_450,
                    response_time: 1200,
                    auto_ban: 1,
                    model_mapping: "{\"gpt-4o\":\"gpt-4o-2024-08-06\"}".into(),
                    status_code_mapping: "{\"429\":503}".into(),
                    other_info: "{\"region\":\"us-east-1\"}".into(),
                    setting: "{\"proxy\":\"direct\"}".into(),
                    settings: "{\"allow_service_tier\":true}".into(),
                    channel_info: serde_json::json!({}),
                    param_override: "{\"temperature\":0.2}".into(),
                    header_override: "{\"x-env\":\"prod\"}".into(),
                    remark: "primary production channel".into(),
                    tag: "primary".into(),
                },
                AdminChannelRecord {
                    id: 2,
                    channel_type: 1,
                    name: "anthropic-fallback".into(),
                    key: "sk-channel-anthropic".into(),
                    openai_organization: String::new(),
                    test_model: "claude-3-7-sonnet".into(),
                    group: "fallback".into(),
                    status: "enabled".into(),
                    models: vec!["claude-3-7-sonnet".into()],
                    weight: 80,
                    priority: 5,
                    created_time: 1_710_000_200,
                    base_url: "https://api.anthropic.example".into(),
                    balance: 0.0,
                    balance_updated_time: 1_710_000_500,
                    used_quota: 128,
                    test_time: 1_710_000_550,
                    response_time: 900,
                    auto_ban: 1,
                    model_mapping: "{}".into(),
                    status_code_mapping: "{\"529\":503}".into(),
                    other_info: "{\"region\":\"fallback\"}".into(),
                    setting: "{\"proxy\":\"fallback\"}".into(),
                    settings: "{\"claude_beta_query\":false}".into(),
                    channel_info: serde_json::json!({"is_multi_key": true, "multi_key_mode": "random"}),
                    param_override: "{}".into(),
                    header_override: "{\"x-env\":\"fallback\"}".into(),
                    remark: "fallback channel".into(),
                    tag: "fallback".into(),
                },
            ])),
        }
    }
}

#[async_trait]
impl AdminChannelRepository for MemoryAdminChannelRepository {
    async fn list_channels(&self) -> Result<Vec<AdminChannelRecord>, String> {
        Ok(self.store.read().map_err(lock_err)?.clone())
    }

    async fn find_channel(&self, id: i64) -> Result<Option<AdminChannelRecord>, String> {
        Ok(self
            .store
            .read()
            .map_err(lock_err)?
            .iter()
            .find(|channel| channel.id == id)
            .cloned())
    }

    async fn create_channel(
        &self,
        input: AdminChannelUpsert,
    ) -> Result<AdminChannelRecord, String> {
        let mut store = self.store.write().map_err(lock_err)?;
        let id = next_id(store.iter().map(|channel| channel.id));
        let record = AdminChannelRecord {
            id,
            channel_type: input.channel_type,
            name: input.name,
            key: input.key,
            openai_organization: input.openai_organization,
            test_model: input.test_model,
            group: input.group,
            status: input.status,
            models: input.models,
            weight: input.weight,
            priority: input.priority,
            created_time: 1_710_000_000 + id,
            base_url: input.base_url,
            balance: 0.0,
            balance_updated_time: 0,
            used_quota: 0,
            test_time: 0,
            response_time: 0,
            auto_ban: input.auto_ban,
            model_mapping: input.model_mapping,
            status_code_mapping: input.status_code_mapping,
            other_info: input.other_info,
            setting: input.setting,
            settings: input.settings,
            channel_info: input.channel_info,
            param_override: input.param_override,
            header_override: input.header_override,
            remark: input.remark,
            tag: input.tag,
        };
        store.push(record.clone());
        Ok(record)
    }

    async fn update_channel(
        &self,
        id: i64,
        input: AdminChannelUpsert,
    ) -> Result<Option<AdminChannelRecord>, String> {
        let mut store = self.store.write().map_err(lock_err)?;
        if let Some(channel) = store.iter_mut().find(|channel| channel.id == id) {
            channel.channel_type = input.channel_type;
            channel.name = input.name;
            channel.key = input.key;
            channel.openai_organization = input.openai_organization;
            channel.test_model = input.test_model;
            channel.group = input.group;
            channel.status = input.status;
            channel.models = input.models;
            channel.weight = input.weight;
            channel.priority = input.priority;
            channel.base_url = input.base_url;
            channel.model_mapping = input.model_mapping;
            channel.status_code_mapping = input.status_code_mapping;
            channel.other_info = input.other_info;
            channel.setting = input.setting;
            channel.settings = input.settings;
            channel.channel_info = input.channel_info;
            channel.param_override = input.param_override;
            channel.header_override = input.header_override;
            channel.remark = input.remark;
            channel.tag = input.tag;
            channel.auto_ban = input.auto_ban;
            return Ok(Some(channel.clone()));
        }
        Ok(None)
    }
}

#[cfg_attr(not(test), allow(dead_code))]
#[derive(Clone, Default)]
pub struct MemoryModelRepository {
    store: Arc<RwLock<Vec<ModelMeta>>>,
}

impl MemoryModelRepository {
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn seeded() -> Self {
        Self {
            store: Arc::new(RwLock::new(vec![
                ModelMeta {
                    id: 1,
                    name: "gpt-4.1".into(),
                    vendor_id: Some(1),
                    status: ModelStatus::Enabled,
                },
                ModelMeta {
                    id: 2,
                    name: "claude-3-7-sonnet".into(),
                    vendor_id: Some(2),
                    status: ModelStatus::Enabled,
                },
                ModelMeta {
                    id: 3,
                    name: "gemini-2.5-pro".into(),
                    vendor_id: Some(3),
                    status: ModelStatus::Enabled,
                },
            ])),
        }
    }
}

#[async_trait]
impl ModelRepository for MemoryModelRepository {
    async fn list_models(&self, limit: usize, offset: usize) -> Result<Vec<ModelMeta>, String> {
        let store = self.store.read().map_err(lock_err)?;
        Ok(store.iter().skip(offset).take(limit).cloned().collect())
    }

    async fn find_model(&self, model_id: i64) -> Result<Option<ModelMeta>, String> {
        Ok(self
            .store
            .read()
            .map_err(lock_err)?
            .iter()
            .find(|model| model.id == model_id)
            .cloned())
    }

    async fn find_model_by_name(&self, name: &str) -> Result<Option<ModelMeta>, String> {
        Ok(self
            .store
            .read()
            .map_err(lock_err)?
            .iter()
            .find(|model| model.name == name)
            .cloned())
    }

    async fn save_model(&self, model: &ModelMeta) -> Result<(), String> {
        let mut store = self.store.write().map_err(lock_err)?;
        if let Some(existing) = store.iter_mut().find(|existing| existing.id == model.id) {
            *existing = model.clone();
        } else {
            store.push(model.clone());
        }
        Ok(())
    }
}

#[cfg_attr(not(test), allow(dead_code))]
#[derive(Clone, Default)]
pub struct MemoryVendorRepository {
    store: Arc<RwLock<Vec<VendorMeta>>>,
}

impl MemoryVendorRepository {
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn seeded() -> Self {
        Self {
            store: Arc::new(RwLock::new(vec![
                VendorMeta {
                    id: 1,
                    name: "openai".into(),
                    description: Some("OpenAI".into()),
                },
                VendorMeta {
                    id: 2,
                    name: "anthropic".into(),
                    description: Some("Anthropic".into()),
                },
                VendorMeta {
                    id: 3,
                    name: "google".into(),
                    description: Some("Google".into()),
                },
            ])),
        }
    }
}

#[async_trait]
impl VendorRepository for MemoryVendorRepository {
    async fn list_vendors(&self, limit: usize, offset: usize) -> Result<Vec<VendorMeta>, String> {
        let store = self.store.read().map_err(lock_err)?;
        Ok(store.iter().skip(offset).take(limit).cloned().collect())
    }

    async fn find_vendor(&self, vendor_id: i64) -> Result<Option<VendorMeta>, String> {
        Ok(self
            .store
            .read()
            .map_err(lock_err)?
            .iter()
            .find(|vendor| vendor.id == vendor_id)
            .cloned())
    }

    async fn find_vendor_by_name(&self, name: &str) -> Result<Option<VendorMeta>, String> {
        Ok(self
            .store
            .read()
            .map_err(lock_err)?
            .iter()
            .find(|vendor| vendor.name == name)
            .cloned())
    }

    async fn save_vendor(&self, vendor: &VendorMeta) -> Result<(), String> {
        let mut store = self.store.write().map_err(lock_err)?;
        if let Some(existing) = store.iter_mut().find(|existing| existing.id == vendor.id) {
            *existing = vendor.clone();
        } else {
            store.push(vendor.clone());
        }
        Ok(())
    }
}

#[cfg_attr(not(test), allow(dead_code))]
fn next_id(ids: impl Iterator<Item = i64>) -> i64 {
    ids.max().unwrap_or_default() + 1
}

#[cfg_attr(not(test), allow(dead_code))]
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

fn lock_err<T>(_: std::sync::PoisonError<T>) -> String {
    "repository lock poisoned".into()
}

#[cfg(test)]
mod tests {
    use super::{
        AdminChannelRepository, AdminChannelUpsert, AdminTokenRepository,
        MemoryAdminChannelRepository, MemoryAdminTokenRepository,
    };

    #[tokio::test]
    async fn token_repo_persists_mutations() {
        let repo = MemoryAdminTokenRepository::seeded();
        let created = repo
            .create_token("ops token".into(), "ops".into(), vec!["10.0.0.1".into()])
            .await
            .unwrap();
        assert_eq!(created.id, 3);
        assert_eq!(created.allowed_ips, vec!["10.0.0.1".to_string()]);
        assert_eq!(repo.find_token(3).await.unwrap().unwrap().group, "ops");

        let updated = repo
            .update_token(3, "ops token v2".into(), "ops".into(), vec![])
            .await
            .unwrap();
        assert_eq!(updated.unwrap().name, "ops token v2");
    }

    #[tokio::test]
    async fn channel_repo_persists_mutations() {
        let repo = MemoryAdminChannelRepository::seeded();
        let created = repo
            .create_channel(AdminChannelUpsert {
                name: "gemini-primary".into(),
                group: "default".into(),
                status: "enabled".into(),
                models: vec!["gemini-2.5-pro".into()],
                model_mapping: "{}".into(),
                status_code_mapping: "{}".into(),
                other_info: "{}".into(),
                setting: "{}".into(),
                settings: "{}".into(),
                param_override: "{}".into(),
                header_override: "{}".into(),
                ..Default::default()
            })
            .await
            .unwrap();
        assert_eq!(created.id, 3);

        let updated = repo
            .update_channel(
                3,
                AdminChannelUpsert {
                    name: "gemini-primary-v2".into(),
                    group: "ops".into(),
                    status: "enabled".into(),
                    models: vec!["gemini-2.5-pro".into()],
                    model_mapping: "{}".into(),
                    status_code_mapping: "{}".into(),
                    other_info: "{}".into(),
                    setting: "{}".into(),
                    settings: "{}".into(),
                    param_override: "{}".into(),
                    header_override: "{}".into(),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        assert_eq!(updated.unwrap().group, "ops");
        assert_eq!(repo.list_channels().await.unwrap().len(), 3);
    }
}
