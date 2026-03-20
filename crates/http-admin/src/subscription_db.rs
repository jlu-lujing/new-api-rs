use crate::db_queries::{
    ADMIN_SUBSCRIPTION_PLANS_LIST_QUERY, ADMIN_USER_SUBSCRIPTIONS_LIST_QUERY,
};
use crate::db_support;
use async_trait::async_trait;
use domain_subscription::{
    SubscriptionPlan, SubscriptionPlanRepository, SubscriptionRepository, SubscriptionReservation,
    UserSubscription,
};
use infra_db::DbPools;
use kernel::AppResult;

#[derive(Debug, Clone)]
pub struct DbBackedSubscriptionPlanRepository {
    pools: DbPools,
}

#[derive(Debug, Clone)]
pub struct DbBackedSubscriptionRepository {
    pools: DbPools,
}

impl DbBackedSubscriptionPlanRepository {
    pub fn new(pools: DbPools) -> Self {
        Self { pools }
    }

    fn list_rows(&self) -> Result<Vec<SubscriptionPlan>, String> {
        db_support::load_rows(&self.pools, ADMIN_SUBSCRIPTION_PLANS_LIST_QUERY)
    }
}

impl DbBackedSubscriptionRepository {
    pub fn new(pools: DbPools) -> Self {
        Self { pools }
    }

    fn list_rows(&self) -> Result<Vec<UserSubscription>, String> {
        db_support::load_rows(&self.pools, ADMIN_USER_SUBSCRIPTIONS_LIST_QUERY)
    }
}

#[async_trait]
impl SubscriptionPlanRepository for DbBackedSubscriptionPlanRepository {
    async fn list_active_plans(&self) -> AppResult<Vec<SubscriptionPlan>> {
        Ok(self
            .list_rows()
            .map_err(kernel::AppError::Internal)?
            .into_iter()
            .filter(|plan| plan.is_active())
            .collect())
    }

    async fn find_plan(&self, plan_id: i64) -> AppResult<Option<SubscriptionPlan>> {
        Ok(self
            .list_rows()
            .map_err(kernel::AppError::Internal)?
            .into_iter()
            .find(|plan| plan.id == plan_id))
    }

    async fn find_plan_by_name(&self, name: &str) -> AppResult<Option<SubscriptionPlan>> {
        Ok(self
            .list_rows()
            .map_err(kernel::AppError::Internal)?
            .into_iter()
            .find(|plan| plan.name == name))
    }
}

#[async_trait]
impl SubscriptionRepository for DbBackedSubscriptionRepository {
    async fn find_active_for_user(&self, user_id: i64) -> AppResult<Option<UserSubscription>> {
        Ok(self
            .list_rows()
            .map_err(kernel::AppError::Internal)?
            .into_iter()
            .find(|subscription| subscription.user_id == user_id && subscription.is_active()))
    }

    async fn reserve_for_request(
        &self,
        _user_id: i64,
        _request_id: &str,
        _amount: i64,
    ) -> AppResult<Option<SubscriptionReservation>> {
        Ok(None)
    }

    async fn settle_request_delta(
        &self,
        _user_id: i64,
        _request_id: &str,
        _delta: i64,
    ) -> AppResult<()> {
        Ok(())
    }

    async fn refund_request(&self, _user_id: i64, _request_id: &str) -> AppResult<()> {
        Ok(())
    }

    async fn expire_due_subscriptions(&self) -> AppResult<u64> {
        Ok(0)
    }

    async fn reset_due_subscriptions(&self) -> AppResult<u64> {
        Ok(0)
    }

    async fn cleanup_stale_reservations(&self) -> AppResult<u64> {
        Ok(0)
    }
}

#[cfg(test)]
mod tests {
    use super::{DbBackedSubscriptionPlanRepository, DbBackedSubscriptionRepository};
    use crate::db_queries::{
        ADMIN_SUBSCRIPTION_PLANS_LIST_QUERY, ADMIN_USER_SUBSCRIPTIONS_LIST_QUERY,
    };
    use domain_subscription::{SubscriptionPlanRepository, SubscriptionRepository};
    use infra_db::{DbPools, InMemoryQueryStore};
    use serde_json::json;

    #[tokio::test]
    async fn db_backed_subscription_repositories_read_rows_from_query_store() {
        let pools = DbPools::default().with_query_store(
            InMemoryQueryStore::default()
                .with_rows(
                    ADMIN_SUBSCRIPTION_PLANS_LIST_QUERY.as_str(),
                    vec![json!({
                        "id": 1,
                        "name": "basic",
                        "quota_amount": 100,
                        "status": "Active"
                    })],
                )
                .with_rows(
                    ADMIN_USER_SUBSCRIPTIONS_LIST_QUERY.as_str(),
                    vec![json!({
                        "id": 1,
                        "user_id": 1000,
                        "plan_id": 1,
                        "state": "Active",
                        "cycle": "Monthly"
                    })],
                ),
        );

        let plans = DbBackedSubscriptionPlanRepository::new(pools.clone());
        let subscriptions = DbBackedSubscriptionRepository::new(pools);

        assert_eq!(plans.list_active_plans().await.unwrap().len(), 1);
        assert_eq!(
            subscriptions
                .find_active_for_user(1000)
                .await
                .unwrap()
                .unwrap()
                .plan_id,
            1
        );
    }
}
