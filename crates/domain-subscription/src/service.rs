use async_trait::async_trait;
use kernel::{AppError, AppResult};

use crate::{
    SubscriptionPlan, SubscriptionPlanRepository, SubscriptionRepository, SubscriptionReservation,
    UserSubscription,
};

/// Boundary with domain-billing:
/// - billing should depend on a small funding port
/// - subscription can implement that port without importing billing types
#[async_trait]
pub trait SubscriptionFundingPort: Send + Sync {
    async fn reserve_subscription(
        &self,
        user_id: i64,
        request_id: &str,
        amount: i64,
    ) -> AppResult<Option<i64>>;
    async fn settle_subscription_delta(
        &self,
        user_id: i64,
        request_id: &str,
        delta: i64,
    ) -> AppResult<()>;
    async fn refund_subscription(&self, user_id: i64, request_id: &str) -> AppResult<()>;
}

#[derive(Clone)]
pub struct SubscriptionServiceDeps<P, R>
where
    P: SubscriptionPlanRepository,
    R: SubscriptionRepository,
{
    pub plans: P,
    pub subscriptions: R,
}

pub struct SubscriptionService<P, R>
where
    P: SubscriptionPlanRepository,
    R: SubscriptionRepository,
{
    deps: SubscriptionServiceDeps<P, R>,
}

impl<P, R> SubscriptionService<P, R>
where
    P: SubscriptionPlanRepository,
    R: SubscriptionRepository,
{
    pub fn new(deps: SubscriptionServiceDeps<P, R>) -> Self {
        Self { deps }
    }

    pub async fn list_active_plans(&self) -> AppResult<Vec<SubscriptionPlan>> {
        self.deps.plans.list_active_plans().await
    }

    pub async fn get_active_subscription(
        &self,
        user_id: i64,
    ) -> AppResult<Option<UserSubscription>> {
        self.deps.subscriptions.find_active_for_user(user_id).await
    }

    pub async fn get_plan(&self, plan_id: i64) -> AppResult<SubscriptionPlan> {
        self.deps
            .plans
            .find_plan(plan_id)
            .await?
            .ok_or_else(|| AppError::NotFound(format!("subscription plan {plan_id}")))
    }

    pub async fn reserve_for_request(
        &self,
        user_id: i64,
        request_id: &str,
        amount: i64,
    ) -> AppResult<Option<SubscriptionReservation>> {
        self.deps
            .subscriptions
            .reserve_for_request(user_id, request_id, amount)
            .await
    }
}

#[derive(Clone)]
pub struct SubscriptionMaintenanceServiceDeps<R>
where
    R: SubscriptionRepository,
{
    pub subscriptions: R,
}

pub struct SubscriptionMaintenanceService<R>
where
    R: SubscriptionRepository,
{
    deps: SubscriptionMaintenanceServiceDeps<R>,
}

impl<R> SubscriptionMaintenanceService<R>
where
    R: SubscriptionRepository,
{
    pub fn new(deps: SubscriptionMaintenanceServiceDeps<R>) -> Self {
        Self { deps }
    }

    pub async fn expire_due(&self) -> AppResult<u64> {
        self.deps.subscriptions.expire_due_subscriptions().await
    }

    pub async fn reset_due(&self) -> AppResult<u64> {
        self.deps.subscriptions.reset_due_subscriptions().await
    }

    pub async fn cleanup_stale_reservations(&self) -> AppResult<u64> {
        self.deps.subscriptions.cleanup_stale_reservations().await
    }
}

pub struct SubscriptionFundingService<R>
where
    R: SubscriptionRepository,
{
    repo: R,
}

impl<R> SubscriptionFundingService<R>
where
    R: SubscriptionRepository,
{
    pub fn new(repo: R) -> Self {
        Self { repo }
    }
}

#[async_trait]
impl<R> SubscriptionFundingPort for SubscriptionFundingService<R>
where
    R: SubscriptionRepository + Send + Sync,
{
    async fn reserve_subscription(
        &self,
        user_id: i64,
        request_id: &str,
        amount: i64,
    ) -> AppResult<Option<i64>> {
        Ok(self
            .repo
            .reserve_for_request(user_id, request_id, amount)
            .await?
            .map(|reservation| reservation.amount))
    }

    async fn settle_subscription_delta(
        &self,
        user_id: i64,
        request_id: &str,
        delta: i64,
    ) -> AppResult<()> {
        self.repo
            .settle_request_delta(user_id, request_id, delta)
            .await
    }

    async fn refund_subscription(&self, user_id: i64, request_id: &str) -> AppResult<()> {
        self.repo.refund_request(user_id, request_id).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;

    #[derive(Clone, Default)]
    struct TestPlanRepo;

    #[async_trait]
    impl SubscriptionPlanRepository for TestPlanRepo {
        async fn list_active_plans(&self) -> AppResult<Vec<SubscriptionPlan>> {
            Ok(vec![SubscriptionPlan {
                id: 1,
                name: "basic".into(),
                subtitle: "Starter plan".into(),
                quota_amount: 100,
                price_amount: 9.99,
                currency: "USD".into(),
                duration_unit: "month".into(),
                duration_value: 1,
                custom_seconds: 0,
                sort_order: 100,
                stripe_price_id: String::new(),
                creem_product_id: String::new(),
                max_purchase_per_user: 1,
                upgrade_group: "default".into(),
                quota_reset_period: "monthly".into(),
                quota_reset_custom_seconds: 0,
                created_at: 0,
                updated_at: 0,
                status: crate::PlanStatus::Active,
            }])
        }

        async fn find_plan(&self, plan_id: i64) -> AppResult<Option<SubscriptionPlan>> {
            Ok(Some(SubscriptionPlan {
                id: plan_id,
                name: "basic".into(),
                subtitle: "Starter plan".into(),
                quota_amount: 100,
                price_amount: 9.99,
                currency: "USD".into(),
                duration_unit: "month".into(),
                duration_value: 1,
                custom_seconds: 0,
                sort_order: 100,
                stripe_price_id: String::new(),
                creem_product_id: String::new(),
                max_purchase_per_user: 1,
                upgrade_group: "default".into(),
                quota_reset_period: "monthly".into(),
                quota_reset_custom_seconds: 0,
                created_at: 0,
                updated_at: 0,
                status: crate::PlanStatus::Active,
            }))
        }

        async fn find_plan_by_name(&self, name: &str) -> AppResult<Option<SubscriptionPlan>> {
            Ok(Some(SubscriptionPlan {
                id: 1,
                name: name.into(),
                subtitle: "Starter plan".into(),
                quota_amount: 100,
                price_amount: 9.99,
                currency: "USD".into(),
                duration_unit: "month".into(),
                duration_value: 1,
                custom_seconds: 0,
                sort_order: 100,
                stripe_price_id: String::new(),
                creem_product_id: String::new(),
                max_purchase_per_user: 1,
                upgrade_group: "default".into(),
                quota_reset_period: "monthly".into(),
                quota_reset_custom_seconds: 0,
                created_at: 0,
                updated_at: 0,
                status: crate::PlanStatus::Active,
            }))
        }
    }

    #[derive(Clone, Default)]
    struct TestSubscriptionRepo;

    #[async_trait]
    impl SubscriptionRepository for TestSubscriptionRepo {
        async fn find_active_for_user(&self, user_id: i64) -> AppResult<Option<UserSubscription>> {
            Ok(Some(UserSubscription {
                id: 1,
                user_id,
                plan_id: 1,
                state: crate::SubscriptionState::Active,
                cycle: crate::SubscriptionBillingCycle::Monthly,
                source: "admin_bind".into(),
                amount_total: 100,
                amount_used: 0,
                start_time: 0,
                end_time: None,
                last_reset_time: 0,
                next_reset_time: None,
            }))
        }

        async fn reserve_for_request(
            &self,
            _user_id: i64,
            request_id: &str,
            amount: i64,
        ) -> AppResult<Option<SubscriptionReservation>> {
            Ok(Some(SubscriptionReservation {
                request_id: request_id.into(),
                amount,
                user_subscription_id: 1,
            }))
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
            Ok(1)
        }

        async fn reset_due_subscriptions(&self) -> AppResult<u64> {
            Ok(2)
        }

        async fn cleanup_stale_reservations(&self) -> AppResult<u64> {
            Ok(3)
        }
    }

    #[tokio::test]
    async fn subscription_service_loads_plan_and_reservation() {
        let service = SubscriptionService::new(SubscriptionServiceDeps {
            plans: TestPlanRepo,
            subscriptions: TestSubscriptionRepo,
        });
        let plan = service.get_plan(1).await.unwrap();
        assert!(plan.is_active());
        let reservation = service
            .reserve_for_request(1, "req-1", 50)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(reservation.amount, 50);
    }

    #[tokio::test]
    async fn maintenance_service_forwards_counts() {
        let service = SubscriptionMaintenanceService::new(SubscriptionMaintenanceServiceDeps {
            subscriptions: TestSubscriptionRepo,
        });
        assert_eq!(service.expire_due().await.unwrap(), 1);
        assert_eq!(service.reset_due().await.unwrap(), 2);
        assert_eq!(service.cleanup_stale_reservations().await.unwrap(), 3);
    }

    #[tokio::test]
    async fn funding_port_reserves_and_refunds() {
        let funding = SubscriptionFundingService::new(TestSubscriptionRepo);
        let reserved = funding.reserve_subscription(1, "req-2", 80).await.unwrap();
        assert_eq!(reserved, Some(80));
        funding
            .settle_subscription_delta(1, "req-2", -10)
            .await
            .unwrap();
        funding.refund_subscription(1, "req-2").await.unwrap();
    }
}
