use crate::db_queries::ADMIN_CHANNELS_LIST_QUERY;
use crate::db_support;
use crate::repository::{AdminChannelRecord, AdminChannelRepository};
use async_trait::async_trait;
use infra_db::DbPools;

#[derive(Debug, Clone)]
pub struct DbBackedChannelRepository {
    pools: DbPools,
}

impl DbBackedChannelRepository {
    pub fn new(pools: DbPools) -> Self {
        Self { pools }
    }

    fn list_rows(&self) -> Result<Vec<AdminChannelRecord>, String> {
        db_support::load_rows(&self.pools, ADMIN_CHANNELS_LIST_QUERY)
    }
}

#[async_trait]
impl AdminChannelRepository for DbBackedChannelRepository {
    async fn list_channels(&self) -> Result<Vec<AdminChannelRecord>, String> {
        self.list_rows()
    }

    async fn find_channel(&self, id: i64) -> Result<Option<AdminChannelRecord>, String> {
        Ok(self.list_rows()?.into_iter().find(|channel| channel.id == id))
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
        db_support::mutate_rows(&self.pools, ADMIN_CHANNELS_LIST_QUERY, |rows: &mut Vec<AdminChannelRecord>| {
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
        })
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
        db_support::mutate_rows(&self.pools, ADMIN_CHANNELS_LIST_QUERY, |rows: &mut Vec<AdminChannelRecord>| {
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
        })
    }
}

#[cfg(test)]
mod tests {
    use super::DbBackedChannelRepository;
    use crate::db_queries::ADMIN_CHANNELS_LIST_QUERY;
    use crate::repository::AdminChannelRepository;
    use infra_db::{DbPools, InMemoryQueryStore};
    use serde_json::json;

    #[tokio::test]
    async fn db_backed_channel_repository_reads_rows_from_query_store() {
        let pools = DbPools::default().with_query_store(
            InMemoryQueryStore::default().with_rows(
                ADMIN_CHANNELS_LIST_QUERY.as_str(),
                vec![json!({
                    "id": 1,
                    "name": "openai-primary",
                    "group": "default",
                    "status": "enabled",
                    "models": ["gpt-4.1"],
                    "priority": 10,
                    "weight": 100,
                    "base_url": "https://channel-1.invalid"
                })],
            ),
        );
        let repo = DbBackedChannelRepository::new(pools);
        let channels = repo.list_channels().await.unwrap();
        assert_eq!(channels.len(), 1);
        assert_eq!(channels[0].name, "openai-primary");
    }

    #[tokio::test]
    async fn db_backed_channel_repository_persists_create_and_update() {
        let pools = DbPools::default().with_query_store(
            InMemoryQueryStore::default().with_rows(
                ADMIN_CHANNELS_LIST_QUERY.as_str(),
                vec![json!({
                    "id": 1,
                    "name": "openai-primary",
                    "group": "default",
                    "status": "enabled",
                    "models": ["gpt-4.1"],
                    "priority": 10,
                    "weight": 100,
                    "base_url": "https://channel-1.invalid"
                })],
            ),
        );
        let repo = DbBackedChannelRepository::new(pools);

        let created = repo
            .create_channel("gemini-primary".into(), "default".into(), vec!["gemini-2.5-pro".into()], 9, 80, Some("https://channel-2.invalid".into()), Some("gemini-key".into()))
            .await
            .unwrap();
        assert_eq!(created.id, 2);
        assert_eq!(repo.list_channels().await.unwrap().len(), 2);
        assert_eq!(created.priority, 9);

        let updated = repo
            .update_channel(2, "gemini-primary-v2".into(), "ops".into(), vec!["gemini-2.5-pro".into()], 3, 25, Some("https://channel-2b.invalid".into()), Some("gemini-key-v2".into()))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(updated.group, "ops");
        assert_eq!(updated.weight, 25);
        assert_eq!(updated.credentials.first().map(String::as_str), Some("gemini-key-v2"));
        assert_eq!(repo.list_channels().await.unwrap()[1].name, "gemini-primary-v2");
    }
}
