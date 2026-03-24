use async_trait::async_trait;
use domain_model::{ModelMeta, ModelRepository, ModelStatus, VendorMeta, VendorRepository};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, RwLock};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminTokenRecord {
    pub id: i64,
    pub name: String,
    pub key: String,
    pub group: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminChannelRecord {
    pub id: i64,
    pub name: String,
    pub group: String,
    pub status: String,
    pub models: Vec<String>,
    #[serde(default = "default_channel_priority")]
    pub priority: i64,
    #[serde(default = "default_channel_weight")]
    pub weight: u32,
    #[serde(default)]
    pub base_url: Option<String>,
    #[serde(default)]
    pub credential: Option<String>,
    #[serde(default)]
    pub credentials: Vec<String>,
}

const fn default_channel_priority() -> i64 {
    10
}

const fn default_channel_weight() -> u32 {
    100
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminOptionRecord {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminLogRecord {
    pub id: i64,
    pub model: String,
    pub user: String,
    pub quota: i64,
    pub status: String,
}

#[async_trait]
pub trait AdminTokenRepository: Send + Sync {
    async fn list_tokens(&self) -> Result<Vec<AdminTokenRecord>, String>;
    async fn find_token(&self, id: i64) -> Result<Option<AdminTokenRecord>, String>;
    async fn create_token(&self, name: String, group: String) -> Result<AdminTokenRecord, String>;
    async fn update_token(
        &self,
        id: i64,
        name: String,
        group: String,
    ) -> Result<Option<AdminTokenRecord>, String>;
}

#[async_trait]
pub trait AdminChannelRepository: Send + Sync {
    async fn list_channels(&self) -> Result<Vec<AdminChannelRecord>, String>;
    async fn find_channel(&self, id: i64) -> Result<Option<AdminChannelRecord>, String>;
    async fn create_channel(
        &self,
        name: String,
        group: String,
        models: Vec<String>,
        priority: i64,
        weight: u32,
        base_url: Option<String>,
        credential: Option<String>,
    ) -> Result<AdminChannelRecord, String>;
    async fn update_channel(
        &self,
        id: i64,
        name: String,
        group: String,
        models: Vec<String>,
        priority: i64,
        weight: u32,
        base_url: Option<String>,
        credential: Option<String>,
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
                    name: "default-token".into(),
                    key: "sk-default".into(),
                    group: "default".into(),
                    status: "enabled".into(),
                },
                AdminTokenRecord {
                    id: 2,
                    name: "fallback-token".into(),
                    key: "sk-fallback".into(),
                    group: "fallback".into(),
                    status: "enabled".into(),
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

    async fn create_token(&self, name: String, group: String) -> Result<AdminTokenRecord, String> {
        let mut store = self.store.write().map_err(lock_err)?;
        let id = next_id(store.iter().map(|token| token.id));
        let record = AdminTokenRecord {
            id,
            key: format!("sk-{}-{id}", slugify(&name)),
            name,
            group,
            status: "enabled".into(),
        };
        store.push(record.clone());
        Ok(record)
    }

    async fn update_token(
        &self,
        id: i64,
        name: String,
        group: String,
    ) -> Result<Option<AdminTokenRecord>, String> {
        let mut store = self.store.write().map_err(lock_err)?;
        if let Some(token) = store.iter_mut().find(|token| token.id == id) {
            token.name = name;
            token.group = group;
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
                    name: "openai-primary".into(),
                    group: "default".into(),
                    status: "enabled".into(),
                    models: vec!["gpt-4.1".into(), "gpt-4o".into()],
                    priority: 10,
                    weight: 100,
                    base_url: Some("https://channel-1.invalid".into()),
                    credential: Some("openai-primary-key".into()),
                    credentials: vec!["openai-primary-key".into()],
                },
                AdminChannelRecord {
                    id: 2,
                    name: "anthropic-fallback".into(),
                    group: "fallback".into(),
                    status: "enabled".into(),
                    models: vec!["claude-3-7-sonnet".into()],
                    priority: 5,
                    weight: 50,
                    base_url: Some("https://channel-2.invalid".into()),
                    credential: Some("anthropic-fallback-key".into()),
                    credentials: vec!["anthropic-fallback-key".into()],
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
        name: String,
        group: String,
        models: Vec<String>,
        priority: i64,
        weight: u32,
        base_url: Option<String>,
        credential: Option<String>,
    ) -> Result<AdminChannelRecord, String> {
        let mut store = self.store.write().map_err(lock_err)?;
        let id = next_id(store.iter().map(|channel| channel.id));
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
        store.push(record.clone());
        Ok(record)
    }

    async fn update_channel(
        &self,
        id: i64,
        name: String,
        group: String,
        models: Vec<String>,
        priority: i64,
        weight: u32,
        base_url: Option<String>,
        credential: Option<String>,
    ) -> Result<Option<AdminChannelRecord>, String> {
        let mut store = self.store.write().map_err(lock_err)?;
        if let Some(channel) = store.iter_mut().find(|channel| channel.id == id) {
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
        .map(|ch| if ch.is_ascii_alphanumeric() { ch.to_ascii_lowercase() } else { '-' })
        .collect::<String>();
    slug.trim_matches('-').to_string()
}

fn lock_err<T>(_: std::sync::PoisonError<T>) -> String {
    "repository lock poisoned".into()
}

#[cfg(test)]
mod tests {
    use super::{
        AdminChannelRepository, AdminTokenRepository, MemoryAdminChannelRepository,
        MemoryAdminTokenRepository,
    };

    #[tokio::test]
    async fn token_repo_persists_mutations() {
        let repo = MemoryAdminTokenRepository::seeded();
        let created = repo
            .create_token("ops token".into(), "ops".into())
            .await
            .unwrap();
        assert_eq!(created.id, 3);
        assert_eq!(repo.find_token(3).await.unwrap().unwrap().group, "ops");

        let updated = repo
            .update_token(3, "ops token v2".into(), "ops".into())
            .await
            .unwrap();
        assert_eq!(updated.unwrap().name, "ops token v2");
    }

    #[tokio::test]
    async fn channel_repo_persists_mutations() {
        let repo = MemoryAdminChannelRepository::seeded();
        let created = repo
            .create_channel("gemini-primary".into(), "default".into(), vec!["gemini-2.5-pro".into()], 9, 80, Some("https://channel-3.invalid".into()), Some("gemini-key".into()))
            .await
            .unwrap();
        assert_eq!(created.id, 3);
        assert_eq!(created.priority, 9);

        let updated = repo
            .update_channel(3, "gemini-primary-v2".into(), "ops".into(), vec!["gemini-2.5-pro".into()], 4, 20, Some("https://channel-3b.invalid".into()), Some("gemini-key-v2".into()))
            .await
            .unwrap();
        let updated = updated.unwrap();
        assert_eq!(updated.group, "ops");
        assert_eq!(updated.priority, 4);
        assert_eq!(updated.base_url.as_deref(), Some("https://channel-3b.invalid"));
        assert_eq!(updated.credentials.first().map(String::as_str), Some("gemini-key-v2"));
        assert_eq!(repo.list_channels().await.unwrap().len(), 3);
    }
}
