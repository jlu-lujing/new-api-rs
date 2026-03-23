use crate::db_queries::ADMIN_TOKENS_LIST_QUERY;
use crate::db_support;
use crate::repository::{AdminTokenRecord, AdminTokenRepository};
use async_trait::async_trait;
use infra_db::DbPools;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone)]
pub struct DbBackedTokenRepository {
    pools: DbPools,
}

impl DbBackedTokenRepository {
    pub fn new(pools: DbPools) -> Self {
        Self { pools }
    }

    fn list_rows(&self) -> Result<Vec<AdminTokenRecord>, String> {
        db_support::load_rows(&self.pools, ADMIN_TOKENS_LIST_QUERY)
    }
}

#[async_trait]
impl AdminTokenRepository for DbBackedTokenRepository {
    async fn list_tokens(&self) -> Result<Vec<AdminTokenRecord>, String> {
        self.list_rows()
    }

    async fn find_token(&self, id: i64) -> Result<Option<AdminTokenRecord>, String> {
        Ok(self.list_rows()?.into_iter().find(|token| token.id == id))
    }

    async fn create_token(
        &self,
        name: String,
        group: String,
        allowed_ips: Vec<String>,
    ) -> Result<AdminTokenRecord, String> {
        db_support::mutate_rows(
            &self.pools,
            ADMIN_TOKENS_LIST_QUERY,
            |rows: &mut Vec<AdminTokenRecord>| {
                let id = rows.iter().map(|token| token.id).max().unwrap_or_default() + 1;
                let now = current_unix_timestamp();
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
        )
    }

    async fn update_token(
        &self,
        id: i64,
        name: String,
        group: String,
        allowed_ips: Vec<String>,
    ) -> Result<Option<AdminTokenRecord>, String> {
        db_support::mutate_rows(
            &self.pools,
            ADMIN_TOKENS_LIST_QUERY,
            |rows: &mut Vec<AdminTokenRecord>| {
                if let Some(token) = rows.iter_mut().find(|token| token.id == id) {
                    token.name = name;
                    token.group = group;
                    token.allowed_ips = allowed_ips;
                    return Ok(Some(token.clone()));
                }
                Ok(None)
            },
        )
    }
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

fn current_unix_timestamp() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::DbBackedTokenRepository;
    use crate::db_queries::ADMIN_TOKENS_LIST_QUERY;
    use crate::repository::AdminTokenRepository;
    use infra_db::{DbPools, InMemoryQueryStore};
    use serde_json::json;

    #[tokio::test]
    async fn db_backed_token_repository_reads_rows_from_query_store() {
        let pools = DbPools::default().with_query_store(InMemoryQueryStore::default().with_rows(
            ADMIN_TOKENS_LIST_QUERY.as_str(),
            vec![json!({
                "id": 1,
                "user_id": 1000,
                "name": "default-token",
                "key": "sk-default",
                "group": "default",
                "status": "enabled",
                "created_time": 1,
                "accessed_time": 2,
                "expired_time": -1,
                "remain_quota": 5000,
                "unlimited_quota": false,
                "model_limits_enabled": true,
                "model_limits": ["gpt-4.1"],
                "used_quota": 42,
                "cross_group_retry": false
            })],
        ));
        let repo = DbBackedTokenRepository::new(pools);
        let tokens = repo.list_tokens().await.unwrap();
        assert_eq!(tokens.len(), 1);
        assert_eq!(tokens[0].key, "sk-default");
        assert_eq!(tokens[0].user_id, 1000);
        assert_eq!(tokens[0].remain_quota, 5000);
        assert!(tokens[0].model_limits_enabled);
    }

    #[tokio::test]
    async fn db_backed_token_repository_persists_create_and_update() {
        let pools = DbPools::default().with_query_store(InMemoryQueryStore::default().with_rows(
            ADMIN_TOKENS_LIST_QUERY.as_str(),
            vec![json!({
                "id": 1,
                "user_id": 1000,
                "name": "default-token",
                "key": "sk-default",
                "group": "default",
                "status": "enabled",
                "created_time": 1,
                "accessed_time": 2,
                "expired_time": -1,
                "remain_quota": 5000,
                "unlimited_quota": false,
                "model_limits_enabled": false,
                "model_limits": [],
                "used_quota": 42,
                "cross_group_retry": false
            })],
        ));
        let repo = DbBackedTokenRepository::new(pools);

        let created = repo
            .create_token("ops token".into(), "ops".into(), vec!["10.0.0.1".into()])
            .await
            .unwrap();
        assert_eq!(created.id, 2);
        assert_eq!(created.user_id, 0);
        assert_eq!(created.expired_time, -1);
        assert_eq!(created.allowed_ips, vec!["10.0.0.1".to_string()]);
        assert_eq!(repo.list_tokens().await.unwrap().len(), 2);

        let updated = repo
            .update_token(2, "ops token v2".into(), "ops".into(), vec![])
            .await
            .unwrap()
            .unwrap();
        assert_eq!(updated.name, "ops token v2");
        assert!(updated.allowed_ips.is_empty());
        assert_eq!(
            repo.find_token(2).await.unwrap().unwrap().name,
            "ops token v2"
        );
    }
}
