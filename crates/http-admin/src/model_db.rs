use crate::db_queries::ADMIN_MODELS_LIST_QUERY;
use crate::db_support;
use async_trait::async_trait;
use domain_model::{ModelMeta, ModelRepository};
use infra_db::DbPools;

#[derive(Debug, Clone)]
pub struct DbBackedModelRepository {
    pools: DbPools,
}

impl DbBackedModelRepository {
    pub fn new(pools: DbPools) -> Self {
        Self { pools }
    }

    fn list_rows(&self) -> Result<Vec<ModelMeta>, String> {
        db_support::load_rows(&self.pools, ADMIN_MODELS_LIST_QUERY)
    }

    fn replace_rows(&self, rows: Vec<ModelMeta>) -> Result<(), String> {
        db_support::replace_rows(&self.pools, ADMIN_MODELS_LIST_QUERY, rows)
    }
}

#[async_trait]
impl ModelRepository for DbBackedModelRepository {
    async fn list_models(&self, limit: usize, offset: usize) -> Result<Vec<ModelMeta>, String> {
        let rows = self.list_rows()?;
        Ok(rows.into_iter().skip(offset).take(limit).collect())
    }

    async fn find_model(&self, model_id: i64) -> Result<Option<ModelMeta>, String> {
        Ok(self
            .list_rows()?
            .into_iter()
            .find(|model| model.id == model_id))
    }

    async fn find_model_by_name(&self, name: &str) -> Result<Option<ModelMeta>, String> {
        Ok(self
            .list_rows()?
            .into_iter()
            .find(|model| model.name == name))
    }

    async fn save_model(&self, _model: &ModelMeta) -> Result<(), String> {
        let mut rows = self.list_rows()?;
        if let Some(existing) = rows.iter_mut().find(|existing| existing.id == _model.id) {
            *existing = _model.clone();
        } else {
            rows.push(_model.clone());
        }
        self.replace_rows(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::DbBackedModelRepository;
    use crate::db_queries::ADMIN_MODELS_LIST_QUERY;
    use domain_model::{ModelMeta, ModelRepository};
    use infra_db::{DbPools, InMemoryQueryStore};
    use serde_json::json;

    #[tokio::test]
    async fn db_backed_model_repository_reads_rows_from_query_store() {
        let pools = DbPools::default().with_query_store(
            InMemoryQueryStore::default().with_rows(
                ADMIN_MODELS_LIST_QUERY.as_str(),
                vec![json!({
                    "id": 1,
                    "name": "gpt-4.1",
                    "vendor_id": 1,
                    "status": "Enabled"
                })],
            ),
        );
        let repo = DbBackedModelRepository::new(pools);
        let models = repo.list_models(100, 0).await.unwrap();
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].name, "gpt-4.1");
    }

    #[tokio::test]
    async fn db_backed_model_repository_persists_save() {
        let pools = DbPools::default().with_query_store(
            InMemoryQueryStore::default().with_rows(
                ADMIN_MODELS_LIST_QUERY.as_str(),
                vec![json!({
                    "id": 1,
                    "name": "gpt-4.1",
                    "vendor_id": 1,
                    "status": "Enabled"
                })],
            ),
        );
        let repo = DbBackedModelRepository::new(pools);
        repo.save_model(&ModelMeta {
            id: 2,
            name: "gpt-4o".into(),
            vendor_id: Some(1),
            status: domain_model::ModelStatus::Enabled,
        })
        .await
        .unwrap();
        let models = repo.list_models(100, 0).await.unwrap();
        assert_eq!(models.len(), 2);
        assert_eq!(repo.find_model(2).await.unwrap().unwrap().name, "gpt-4o");
    }
}
