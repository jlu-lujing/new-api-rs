use crate::db_queries::ADMIN_USERS_LIST_QUERY;
use crate::db_support;
use async_trait::async_trait;
use domain_user::{SessionActor, UserRepository};
use kernel::{ActorId, AppResult};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct AdminUserRecord {
    id: ActorId,
    username: String,
    role: String,
    default_group: Option<String>,
    groups: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct DbBackedUserRepository {
    pools: infra_db::DbPools,
}

impl DbBackedUserRepository {
    pub fn new(pools: infra_db::DbPools) -> Self {
        Self { pools }
    }

    fn list_rows(&self) -> Result<Vec<AdminUserRecord>, String> {
        db_support::load_rows(&self.pools, ADMIN_USERS_LIST_QUERY)
    }

    fn find_row(&self, actor_id: ActorId) -> Result<Option<AdminUserRecord>, String> {
        Ok(self.list_rows()?.into_iter().find(|row| row.id == actor_id))
    }
}

#[async_trait]
impl UserRepository for DbBackedUserRepository {
    async fn find_username(&self, actor_id: ActorId) -> AppResult<Option<String>> {
        Ok(self.find_row(actor_id).map_err(kernel::AppError::Internal)?.map(|row| row.username))
    }

    async fn find_session_actor(&self, actor_id: ActorId) -> AppResult<Option<SessionActor>> {
        Ok(self
            .find_row(actor_id)
            .map_err(kernel::AppError::Internal)?
            .map(|row| SessionActor {
                actor_id: row.id,
                username: row.username,
                role: row.role,
            }))
    }

    async fn find_session_actor_by_username(
        &self,
        username: &str,
    ) -> AppResult<Option<SessionActor>> {
        Ok(self
            .list_rows()
            .map_err(kernel::AppError::Internal)?
            .into_iter()
            .find(|row| row.username == username)
            .map(|row| SessionActor {
                actor_id: row.id,
                username: row.username,
                role: row.role,
            }))
    }

    async fn find_default_group(&self, actor_id: ActorId) -> AppResult<Option<String>> {
        Ok(self
            .find_row(actor_id)
            .map_err(kernel::AppError::Internal)?
            .and_then(|row| row.default_group))
    }

    async fn list_groups(&self, actor_id: ActorId) -> AppResult<Vec<String>> {
        Ok(self
            .find_row(actor_id)
            .map_err(kernel::AppError::Internal)?
            .map(|row| row.groups)
            .unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::DbBackedUserRepository;
    use crate::db_queries::ADMIN_USERS_LIST_QUERY;
    use domain_user::UserRepository;
    use infra_db::{DbPools, InMemoryQueryStore};
    use serde_json::json;

    #[tokio::test]
    async fn db_backed_user_repository_reads_rows_from_query_store() {
        let pools = DbPools::default().with_query_store(
            InMemoryQueryStore::default().with_rows(
                ADMIN_USERS_LIST_QUERY.as_str(),
                vec![json!({
                    "id": 1000,
                    "username": "root",
                    "role": "root",
                    "default_group": "default",
                    "groups": ["default", "fallback"]
                })],
            ),
        );
        let repo = DbBackedUserRepository::new(pools);
        let actor = repo.find_session_actor(1000).await.unwrap().unwrap();
        assert_eq!(actor.username, "root");
        assert_eq!(repo.find_default_group(1000).await.unwrap().as_deref(), Some("default"));
        assert_eq!(repo.list_groups(1000).await.unwrap().len(), 2);
    }
}
