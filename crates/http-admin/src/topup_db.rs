use crate::db_queries::ADMIN_TOPUPS_LIST_QUERY;
use crate::db_support;
use crate::repository::{AdminTopUpRecord, AdminTopUpRepository};
use async_trait::async_trait;
use infra_db::DbPools;

#[derive(Debug, Clone)]
pub struct DbBackedTopUpRepository {
    pools: DbPools,
}

impl DbBackedTopUpRepository {
    pub fn new(pools: DbPools) -> Self {
        Self { pools }
    }

    fn list_rows(&self) -> Result<Vec<AdminTopUpRecord>, String> {
        db_support::load_rows(&self.pools, ADMIN_TOPUPS_LIST_QUERY)
    }

    fn unix_timestamp() -> i64 {
        use std::time::{SystemTime, UNIX_EPOCH};

        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_secs() as i64)
            .unwrap_or_default()
    }
}

#[async_trait]
impl AdminTopUpRepository for DbBackedTopUpRepository {
    async fn list_topups(&self) -> Result<Vec<AdminTopUpRecord>, String> {
        self.list_rows()
    }

    async fn list_user_topups(&self, user_id: i64) -> Result<Vec<AdminTopUpRecord>, String> {
        Ok(self
            .list_rows()?
            .into_iter()
            .filter(|record| record.user_id == user_id)
            .collect())
    }

    async fn create_topup(
        &self,
        user_id: i64,
        username: String,
        amount: i64,
        money: f64,
        payment_method: String,
    ) -> Result<AdminTopUpRecord, String> {
        db_support::mutate_rows::<AdminTopUpRecord, _, _>(
            &self.pools,
            ADMIN_TOPUPS_LIST_QUERY,
            |rows| {
                let id = rows.iter().map(|row| row.id).max().unwrap_or_default() + 1;
                let record = AdminTopUpRecord {
                    id,
                    user_id,
                    username,
                    amount,
                    money,
                    status: "pending".into(),
                    payment_method,
                    trade_no: format!("topup-{id}"),
                    create_time: Self::unix_timestamp(),
                    complete_time: None,
                };
                rows.push(record.clone());
                Ok(record)
            },
        )
    }

    async fn complete_topup(&self, trade_no: &str) -> Result<Option<AdminTopUpRecord>, String> {
        db_support::mutate_rows::<AdminTopUpRecord, _, _>(
            &self.pools,
            ADMIN_TOPUPS_LIST_QUERY,
            |rows| {
                if let Some(record) = rows.iter_mut().find(|row| row.trade_no == trade_no) {
                    if record.status == "success" {
                        return Ok(Some(record.clone()));
                    }
                    if record.status != "pending" {
                        return Err("topup is not pending".to_string());
                    }
                    record.status = "success".into();
                    record.complete_time = Some(Self::unix_timestamp());
                    return Ok(Some(record.clone()));
                }
                Ok(None)
            },
        )
    }

    async fn fail_topup(&self, trade_no: &str) -> Result<Option<AdminTopUpRecord>, String> {
        db_support::mutate_rows::<AdminTopUpRecord, _, _>(
            &self.pools,
            ADMIN_TOPUPS_LIST_QUERY,
            |rows| {
                if let Some(record) = rows.iter_mut().find(|row| row.trade_no == trade_no) {
                    if record.status == "failed" {
                        return Ok(Some(record.clone()));
                    }
                    if record.status != "pending" {
                        return Err("topup is not pending".to_string());
                    }
                    record.status = "failed".into();
                    record.complete_time = Some(Self::unix_timestamp());
                    return Ok(Some(record.clone()));
                }
                Ok(None)
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::DbBackedTopUpRepository;
    use crate::db_queries::ADMIN_TOPUPS_LIST_QUERY;
    use crate::repository::AdminTopUpRepository;
    use infra_db::{DbPools, InMemoryQueryStore};
    use serde_json::json;

    #[tokio::test]
    async fn db_backed_topup_repository_reads_rows_from_query_store() {
        let pools = DbPools::default().with_query_store(
            InMemoryQueryStore::default().with_rows(
                ADMIN_TOPUPS_LIST_QUERY.as_str(),
                vec![
                    json!({"id": 1, "user_id": 1000, "username": "root", "amount": 100, "money": 9.99, "status": "success", "payment_method": "stripe", "trade_no": "topup-1", "create_time": 1, "complete_time": 2}),
                    json!({"id": 2, "user_id": 1, "username": "admin", "amount": 200, "money": 19.99, "status": "pending", "payment_method": "epay", "trade_no": "topup-2", "create_time": 3, "complete_time": null}),
                ],
            ),
        );

        let repo = DbBackedTopUpRepository::new(pools);
        assert_eq!(repo.list_topups().await.unwrap().len(), 2);
        assert_eq!(repo.list_user_topups(1000).await.unwrap().len(), 1);
        let created = repo
            .create_topup(2, "alice".into(), 300, 29.99, "stripe".into())
            .await
            .unwrap();
        assert_eq!(created.trade_no, "topup-3");
        assert!(created.create_time > 0);
        assert_eq!(created.complete_time, None);
        let completed = repo.complete_topup("topup-3").await.unwrap().unwrap();
        assert_eq!(completed.status, "success");
        assert!(completed.complete_time.is_some());
        let failed = repo.fail_topup("topup-2").await.unwrap().unwrap();
        assert_eq!(failed.status, "failed");
        assert!(failed.complete_time.is_some());
    }
}
