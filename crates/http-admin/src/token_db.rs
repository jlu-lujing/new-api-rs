use crate::db_queries::ADMIN_TOKENS_LIST_QUERY;
use crate::db_support;
use crate::repository::{AdminTokenRecord, AdminTokenRepository};
use async_trait::async_trait;
use infra_db::DbPools;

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
    ) -> Result<AdminTokenRecord, String> {
        db_support::mutate_rows(&self.pools, ADMIN_TOKENS_LIST_QUERY, |rows: &mut Vec<AdminTokenRecord>| {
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
        })
    }

    async fn update_token(
        &self,
        id: i64,
        name: String,
        group: String,
    ) -> Result<Option<AdminTokenRecord>, String> {
        db_support::mutate_rows(&self.pools, ADMIN_TOKENS_LIST_QUERY, |rows: &mut Vec<AdminTokenRecord>| {
            if let Some(token) = rows.iter_mut().find(|token| token.id == id) {
                token.name = name;
                token.group = group;
                return Ok(Some(token.clone()));
            }
            Ok(None)
        })
    }
}

fn slugify(value: &str) -> String {
    let slug = value
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() { ch.to_ascii_lowercase() } else { '-' })
        .collect::<String>();
    slug.trim_matches('-').to_string()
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
        let pools = DbPools::default().with_query_store(
            InMemoryQueryStore::default().with_rows(
                ADMIN_TOKENS_LIST_QUERY.as_str(),
                vec![json!({
                    "id": 1,
                    "name": "default-token",
                    "key": "sk-default",
                    "group": "default",
                    "status": "enabled"
                })],
            ),
        );
        let repo = DbBackedTokenRepository::new(pools);
        let tokens = repo.list_tokens().await.unwrap();
        assert_eq!(tokens.len(), 1);
        assert_eq!(tokens[0].key, "sk-default");
    }

    #[tokio::test]
    async fn db_backed_token_repository_persists_create_and_update() {
        let pools = DbPools::default().with_query_store(
            InMemoryQueryStore::default().with_rows(
                ADMIN_TOKENS_LIST_QUERY.as_str(),
                vec![json!({
                    "id": 1,
                    "name": "default-token",
                    "key": "sk-default",
                    "group": "default",
                    "status": "enabled"
                })],
            ),
        );
        let repo = DbBackedTokenRepository::new(pools);

        let created = repo
            .create_token("ops token".into(), "ops".into())
            .await
            .unwrap();
        assert_eq!(created.id, 2);
        assert_eq!(repo.list_tokens().await.unwrap().len(), 2);

        let updated = repo
            .update_token(2, "ops token v2".into(), "ops".into())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(updated.name, "ops token v2");
        assert_eq!(repo.find_token(2).await.unwrap().unwrap().name, "ops token v2");
    }
}
