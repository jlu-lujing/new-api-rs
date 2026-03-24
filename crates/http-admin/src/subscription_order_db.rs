use crate::db_queries::ADMIN_SUBSCRIPTION_ORDERS_LIST_QUERY;
use crate::db_support;
use crate::repository::{AdminSubscriptionOrderRecord, AdminSubscriptionOrderRepository};
use async_trait::async_trait;
use infra_db::DbPools;

#[derive(Debug, Clone)]
pub struct DbBackedSubscriptionOrderRepository {
    pools: DbPools,
}

impl DbBackedSubscriptionOrderRepository {
    pub fn new(pools: DbPools) -> Self {
        Self { pools }
    }

    fn list_rows(&self) -> Result<Vec<AdminSubscriptionOrderRecord>, String> {
        db_support::load_rows(&self.pools, ADMIN_SUBSCRIPTION_ORDERS_LIST_QUERY)
    }
}

#[async_trait]
impl AdminSubscriptionOrderRepository for DbBackedSubscriptionOrderRepository {
    async fn list_orders(&self) -> Result<Vec<AdminSubscriptionOrderRecord>, String> {
        self.list_rows()
    }

    async fn list_user_orders(
        &self,
        user_id: i64,
    ) -> Result<Vec<AdminSubscriptionOrderRecord>, String> {
        Ok(self
            .list_rows()?
            .into_iter()
            .filter(|record| record.user_id == user_id)
            .collect())
    }

    async fn complete_order(
        &self,
        trade_no: &str,
        provider_payload: Option<String>,
    ) -> Result<Option<AdminSubscriptionOrderRecord>, String> {
        db_support::mutate_rows::<AdminSubscriptionOrderRecord, _, _>(
            &self.pools,
            ADMIN_SUBSCRIPTION_ORDERS_LIST_QUERY,
            |rows| {
                if let Some(record) = rows.iter_mut().find(|row| row.trade_no == trade_no) {
                    if record.status == "pending" {
                        record.status = "success".into();
                    }
                    if provider_payload.is_some() {
                        record.provider_payload = provider_payload.clone();
                    }
                    return Ok(Some(record.clone()));
                }
                Ok(None)
            },
        )
    }

    async fn fail_order(
        &self,
        trade_no: &str,
        provider_payload: Option<String>,
    ) -> Result<Option<AdminSubscriptionOrderRecord>, String> {
        db_support::mutate_rows::<AdminSubscriptionOrderRecord, _, _>(
            &self.pools,
            ADMIN_SUBSCRIPTION_ORDERS_LIST_QUERY,
            |rows| {
                if let Some(record) = rows.iter_mut().find(|row| row.trade_no == trade_no) {
                    if record.status != "success" {
                        record.status = "failed".into();
                    }
                    if provider_payload.is_some() {
                        record.provider_payload = provider_payload.clone();
                    }
                    return Ok(Some(record.clone()));
                }
                Ok(None)
            },
        )
    }

    async fn create_order(
        &self,
        user_id: i64,
        username: String,
        plan_id: i64,
        plan_name: String,
        money: f64,
        payment_method: String,
    ) -> Result<AdminSubscriptionOrderRecord, String> {
        db_support::mutate_rows::<AdminSubscriptionOrderRecord, _, _>(
            &self.pools,
            ADMIN_SUBSCRIPTION_ORDERS_LIST_QUERY,
            |rows| {
                let id = rows.iter().map(|row| row.id).max().unwrap_or_default() + 1;
                let record = AdminSubscriptionOrderRecord {
                    id,
                    user_id,
                    username,
                    plan_id,
                    plan_name,
                    money,
                    trade_no: format!("sub-{id}"),
                    payment_method,
                    status: "pending".into(),
                    create_time: 0,
                    complete_time: None,
                    provider_payload: None,
                };
                rows.push(record.clone());
                Ok(record)
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::DbBackedSubscriptionOrderRepository;
    use crate::db_queries::ADMIN_SUBSCRIPTION_ORDERS_LIST_QUERY;
    use crate::repository::AdminSubscriptionOrderRepository;
    use infra_db::{DbPools, InMemoryQueryStore};
    use serde_json::json;

    #[tokio::test]
    async fn db_backed_subscription_order_repository_reads_rows_from_query_store() {
        let pools = DbPools::default().with_query_store(InMemoryQueryStore::default().with_rows(
            ADMIN_SUBSCRIPTION_ORDERS_LIST_QUERY.as_str(),
            vec![
                json!({
                    "id": 1,
                    "user_id": 1000,
                    "username": "root",
                    "plan_id": 1,
                    "plan_name": "basic",
                    "money": 9.99,
                    "trade_no": "sub-1",
                    "payment_method": "stripe",
                    "status": "success",
                    "create_time": 1710000000,
                    "complete_time": 1710000060,
                    "provider_payload": "{\"provider\":\"stripe\"}"
                }),
                json!({
                    "id": 2,
                    "user_id": 1,
                    "username": "admin",
                    "plan_id": 2,
                    "plan_name": "pro",
                    "money": 19.99,
                    "trade_no": "sub-2",
                    "payment_method": "epay",
                    "status": "pending",
                    "create_time": 1710000100,
                    "complete_time": null,
                    "provider_payload": null
                }),
            ],
        ));

        let repo = DbBackedSubscriptionOrderRepository::new(pools);
        assert_eq!(repo.list_orders().await.unwrap().len(), 2);
        assert_eq!(repo.list_user_orders(1000).await.unwrap().len(), 1);
        assert_eq!(
            repo.complete_order("sub-2", Some("{\"ok\":true}".into()))
                .await
                .unwrap()
                .unwrap()
                .status,
            "success"
        );
    }
}
