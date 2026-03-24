use crate::db_queries::ADMIN_CHANNELS_LIST_QUERY;
use crate::db_support;
use crate::repository::{AdminChannelRecord, AdminChannelRepository, AdminChannelUpsert};
use async_trait::async_trait;
use infra_db::DbPools;
use std::time::{SystemTime, UNIX_EPOCH};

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
        Ok(self
            .list_rows()?
            .into_iter()
            .find(|channel| channel.id == id))
    }

    async fn create_channel(
        &self,
        input: AdminChannelUpsert,
    ) -> Result<AdminChannelRecord, String> {
        db_support::mutate_rows(
            &self.pools,
            ADMIN_CHANNELS_LIST_QUERY,
            |rows: &mut Vec<AdminChannelRecord>| {
                let id = rows
                    .iter()
                    .map(|channel| channel.id)
                    .max()
                    .unwrap_or_default()
                    + 1;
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
                    created_time: current_unix_timestamp(),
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
        )
    }

    async fn update_channel(
        &self,
        id: i64,
        input: AdminChannelUpsert,
    ) -> Result<Option<AdminChannelRecord>, String> {
        db_support::mutate_rows(
            &self.pools,
            ADMIN_CHANNELS_LIST_QUERY,
            |rows: &mut Vec<AdminChannelRecord>| {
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
        )
    }
}

fn current_unix_timestamp() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::DbBackedChannelRepository;
    use crate::db_queries::ADMIN_CHANNELS_LIST_QUERY;
    use crate::repository::{AdminChannelRepository, AdminChannelUpsert};
    use infra_db::{DbPools, InMemoryQueryStore};
    use serde_json::json;

    #[tokio::test]
    async fn db_backed_channel_repository_reads_rows_from_query_store() {
        let pools = DbPools::default().with_query_store(InMemoryQueryStore::default().with_rows(
            ADMIN_CHANNELS_LIST_QUERY.as_str(),
            vec![json!({
                "id": 1,
                "name": "openai-primary",
                "group": "default",
                "status": "enabled",
                "models": ["gpt-4.1"]
            })],
        ));
        let repo = DbBackedChannelRepository::new(pools);
        let channels = repo.list_channels().await.unwrap();
        assert_eq!(channels.len(), 1);
        assert_eq!(channels[0].name, "openai-primary");
    }

    #[tokio::test]
    async fn db_backed_channel_repository_persists_create_and_update() {
        let pools = DbPools::default().with_query_store(InMemoryQueryStore::default().with_rows(
            ADMIN_CHANNELS_LIST_QUERY.as_str(),
            vec![json!({
                "id": 1,
                "name": "openai-primary",
                "group": "default",
                "status": "enabled",
                "models": ["gpt-4.1"]
            })],
        ));
        let repo = DbBackedChannelRepository::new(pools);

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
                channel_info: serde_json::json!({}),
                param_override: "{}".into(),
                header_override: "{}".into(),
                ..Default::default()
            })
            .await
            .unwrap();
        assert_eq!(created.id, 2);
        assert_eq!(repo.list_channels().await.unwrap().len(), 2);

        let updated = repo
            .update_channel(
                2,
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
                    channel_info: serde_json::json!({}),
                    param_override: "{}".into(),
                    header_override: "{}".into(),
                    ..Default::default()
                },
            )
            .await
            .unwrap()
            .unwrap();
        assert_eq!(updated.group, "ops");
        assert_eq!(
            repo.list_channels().await.unwrap()[1].name,
            "gemini-primary-v2"
        );
    }
}
