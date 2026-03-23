use crate::db_queries::ADMIN_LOGS_LIST_QUERY;
use crate::db_support;
use crate::repository::{AdminLogRecord, AdminLogRepository};
use async_trait::async_trait;
use infra_db::DbPools;

#[derive(Debug, Clone)]
pub struct DbBackedLogRepository {
    pools: DbPools,
}

impl DbBackedLogRepository {
    pub fn new(pools: DbPools) -> Self {
        Self { pools }
    }

    fn load_rows_or_default(&self) -> Result<Vec<AdminLogRecord>, String> {
        match db_support::load_rows(&self.pools, ADMIN_LOGS_LIST_QUERY) {
            Ok(rows) => Ok(rows),
            Err(err) if err.contains("query rows not found") => Ok(Vec::new()),
            Err(err) => Err(err),
        }
    }
}

#[async_trait]
impl AdminLogRepository for DbBackedLogRepository {
    async fn list_logs(&self) -> Result<Vec<AdminLogRecord>, String> {
        self.load_rows_or_default()
    }

    async fn append_log(
        &self,
        model: String,
        user: String,
        quota: i64,
        status: String,
    ) -> Result<AdminLogRecord, String> {
        let mut rows = self.load_rows_or_default()?;
        let id = rows.iter().map(|row| row.id).max().unwrap_or_default() + 1;
        let record = AdminLogRecord {
            id,
            user_id: 0,
            created_at: 0,
            log_type: 3,
            content: String::new(),
            model,
            user,
            token_name: String::new(),
            model_name: String::new(),
            quota,
            prompt_tokens: 0,
            completion_tokens: 0,
            use_time: 0,
            is_stream: false,
            channel_id: 0,
            channel_name: String::new(),
            token_id: 0,
            group: String::new(),
            request_id: String::new(),
            ip: String::new(),
            other: String::new(),
            status,
        };
        rows.push(record.clone());
        db_support::replace_rows(&self.pools, ADMIN_LOGS_LIST_QUERY, rows)?;
        Ok(record)
    }
}
