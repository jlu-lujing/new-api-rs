use crate::db_queries::ADMIN_VENDORS_LIST_QUERY;
use crate::db_support;
use async_trait::async_trait;
use domain_model::{VendorMeta, VendorRepository};
use infra_db::DbPools;

#[derive(Debug, Clone)]
pub struct DbBackedVendorRepository {
    pools: DbPools,
}

impl DbBackedVendorRepository {
    pub fn new(pools: DbPools) -> Self {
        Self { pools }
    }

    fn list_rows(&self) -> Result<Vec<VendorMeta>, String> {
        db_support::load_rows(&self.pools, ADMIN_VENDORS_LIST_QUERY)
    }

    fn replace_rows(&self, rows: Vec<VendorMeta>) -> Result<(), String> {
        db_support::replace_rows(&self.pools, ADMIN_VENDORS_LIST_QUERY, rows)
    }
}

#[async_trait]
impl VendorRepository for DbBackedVendorRepository {
    async fn list_vendors(&self, limit: usize, offset: usize) -> Result<Vec<VendorMeta>, String> {
        let rows = self.list_rows()?;
        Ok(rows.into_iter().skip(offset).take(limit).collect())
    }

    async fn find_vendor(&self, vendor_id: i64) -> Result<Option<VendorMeta>, String> {
        Ok(self
            .list_rows()?
            .into_iter()
            .find(|vendor| vendor.id == vendor_id))
    }

    async fn find_vendor_by_name(&self, name: &str) -> Result<Option<VendorMeta>, String> {
        Ok(self
            .list_rows()?
            .into_iter()
            .find(|vendor| vendor.name == name))
    }

    async fn save_vendor(&self, vendor: &VendorMeta) -> Result<(), String> {
        let mut rows = self.list_rows()?;
        if let Some(existing) = rows.iter_mut().find(|existing| existing.id == vendor.id) {
            *existing = vendor.clone();
        } else {
            rows.push(vendor.clone());
        }
        self.replace_rows(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::DbBackedVendorRepository;
    use crate::db_queries::ADMIN_VENDORS_LIST_QUERY;
    use domain_model::{VendorMeta, VendorRepository};
    use infra_db::{DbPools, InMemoryQueryStore};
    use serde_json::json;

    #[tokio::test]
    async fn db_backed_vendor_repository_reads_rows_from_query_store() {
        let pools = DbPools::default().with_query_store(
            InMemoryQueryStore::default().with_rows(
                ADMIN_VENDORS_LIST_QUERY.as_str(),
                vec![json!({
                    "id": 1,
                    "name": "openai",
                    "description": "OpenAI"
                })],
            ),
        );
        let repo = DbBackedVendorRepository::new(pools);
        let vendors = repo.list_vendors(100, 0).await.unwrap();
        assert_eq!(vendors.len(), 1);
        assert_eq!(vendors[0].name, "openai");
    }

    #[tokio::test]
    async fn db_backed_vendor_repository_persists_save() {
        let pools = DbPools::default().with_query_store(
            InMemoryQueryStore::default().with_rows(
                ADMIN_VENDORS_LIST_QUERY.as_str(),
                vec![json!({
                    "id": 1,
                    "name": "openai",
                    "description": "OpenAI"
                })],
            ),
        );
        let repo = DbBackedVendorRepository::new(pools);
        repo.save_vendor(&VendorMeta {
            id: 2,
            name: "anthropic".into(),
            description: Some("Anthropic".into()),
        })
        .await
        .unwrap();
        let vendors = repo.list_vendors(100, 0).await.unwrap();
        assert_eq!(vendors.len(), 2);
        assert_eq!(repo.find_vendor(2).await.unwrap().unwrap().name, "anthropic");
    }
}
