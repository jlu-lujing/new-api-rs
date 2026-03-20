use crate::db_queries::ADMIN_OPTIONS_LIST_QUERY;
use crate::db_support;
use crate::repository::{AdminOptionRecord, AdminOptionRepository};
use async_trait::async_trait;
use infra_db::DbPools;

#[derive(Debug, Clone)]
pub struct DbBackedOptionRepository {
    pools: DbPools,
}

impl DbBackedOptionRepository {
    pub fn new(pools: DbPools) -> Self {
        Self { pools }
    }
}

#[async_trait]
impl AdminOptionRepository for DbBackedOptionRepository {
    async fn list_options(&self) -> Result<Vec<AdminOptionRecord>, String> {
        db_support::load_rows(&self.pools, ADMIN_OPTIONS_LIST_QUERY)
    }

    async fn replace_options(
        &self,
        options: Vec<AdminOptionRecord>,
    ) -> Result<Vec<AdminOptionRecord>, String> {
        db_support::replace_rows(&self.pools, ADMIN_OPTIONS_LIST_QUERY, options.clone())?;
        Ok(options)
    }
}
