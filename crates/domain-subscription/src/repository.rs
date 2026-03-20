use async_trait::async_trait;
use kernel::AppResult;

use crate::{SubscriptionPlan, SubscriptionReservation, UserSubscription};

#[async_trait]
pub trait SubscriptionPlanRepository: Send + Sync {
    async fn list_active_plans(&self) -> AppResult<Vec<SubscriptionPlan>>;
    async fn find_plan(&self, plan_id: i64) -> AppResult<Option<SubscriptionPlan>>;
    async fn find_plan_by_name(&self, name: &str) -> AppResult<Option<SubscriptionPlan>>;
}

#[async_trait]
pub trait SubscriptionRepository: Send + Sync {
    async fn find_active_for_user(&self, user_id: i64) -> AppResult<Option<UserSubscription>>;
    async fn reserve_for_request(
        &self,
        user_id: i64,
        request_id: &str,
        amount: i64,
    ) -> AppResult<Option<SubscriptionReservation>>;
    async fn settle_request_delta(
        &self,
        user_id: i64,
        request_id: &str,
        delta: i64,
    ) -> AppResult<()>;
    async fn refund_request(&self, user_id: i64, request_id: &str) -> AppResult<()>;
    async fn expire_due_subscriptions(&self) -> AppResult<u64>;
    async fn reset_due_subscriptions(&self) -> AppResult<u64>;
    async fn cleanup_stale_reservations(&self) -> AppResult<u64>;
}
