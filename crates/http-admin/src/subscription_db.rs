use crate::db_queries::{
    ADMIN_SUBSCRIPTION_PLANS_LIST_QUERY, ADMIN_SUBSCRIPTION_RESERVATIONS_LIST_QUERY,
    ADMIN_USER_SUBSCRIPTIONS_LIST_QUERY,
};
use crate::db_support;
use async_trait::async_trait;
use domain_subscription::{
    SubscriptionPlan, SubscriptionPlanRepository, SubscriptionRepository, SubscriptionReservation,
    UserSubscription,
};
use infra_db::DbPools;
use kernel::AppResult;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct SubscriptionReservationRecord {
    request_id: String,
    user_id: i64,
    user_subscription_id: i64,
    amount: i64,
    created_time: i64,
    #[serde(default = "default_reservation_status")]
    status: String,
    #[serde(default)]
    settled_amount: Option<i64>,
    #[serde(default)]
    finalized_time: Option<i64>,
}

fn default_reservation_status() -> String {
    "reserved".to_string()
}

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
    const STALE_RESERVATION_TTL_SECONDS: i64 = 60 * 60;

    pub fn new(pools: DbPools) -> Self {
        Self { pools }
    }

    fn list_plan_rows(&self) -> Result<Vec<SubscriptionPlan>, String> {
        db_support::load_rows(&self.pools, ADMIN_SUBSCRIPTION_PLANS_LIST_QUERY)
    }

    fn list_rows(&self) -> Result<Vec<UserSubscription>, String> {
        db_support::load_rows(&self.pools, ADMIN_USER_SUBSCRIPTIONS_LIST_QUERY)
    }

    fn list_reservation_rows(&self) -> Result<Vec<SubscriptionReservationRecord>, String> {
        match db_support::load_rows(&self.pools, ADMIN_SUBSCRIPTION_RESERVATIONS_LIST_QUERY) {
            Ok(rows) => Ok(rows),
            Err(err) if err.contains("query rows not found") => Ok(Vec::new()),
            Err(err) => Err(err),
        }
    }

    fn ensure_reservation_rows_exist(&self) -> Result<(), String> {
        if self
            .list_reservation_rows()
            .is_err_and(|err| !err.contains("query rows not found"))
        {
            return Err("failed to inspect reservation rows".to_string());
        }
        match db_support::load_rows::<SubscriptionReservationRecord>(
            &self.pools,
            ADMIN_SUBSCRIPTION_RESERVATIONS_LIST_QUERY,
        ) {
            Ok(_) => Ok(()),
            Err(err) if err.contains("query rows not found") => db_support::replace_rows(
                &self.pools,
                ADMIN_SUBSCRIPTION_RESERVATIONS_LIST_QUERY,
                Vec::<SubscriptionReservationRecord>::new(),
            ),
            Err(err) => Err(err),
        }
    }

    fn unix_timestamp() -> i64 {
        use std::time::{SystemTime, UNIX_EPOCH};

        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_secs() as i64)
            .unwrap_or_default()
    }

    fn calculate_next_reset_time(
        start_time: i64,
        plan: &SubscriptionPlan,
        cycle: domain_subscription::SubscriptionBillingCycle,
        end_time: Option<i64>,
    ) -> Option<i64> {
        const DAY: i64 = 24 * 60 * 60;
        let next = match plan.quota_reset_period.as_str() {
            "never" => None,
            "daily" => Some(start_time + DAY),
            "weekly" => Some(start_time + 7 * DAY),
            "monthly" => Some(start_time + 30 * DAY),
            "custom" => {
                if plan.quota_reset_custom_seconds > 0 {
                    Some(start_time + plan.quota_reset_custom_seconds)
                } else {
                    None
                }
            }
            _ => match cycle {
                domain_subscription::SubscriptionBillingCycle::Daily => Some(start_time + DAY),
                domain_subscription::SubscriptionBillingCycle::Weekly => Some(start_time + 7 * DAY),
                domain_subscription::SubscriptionBillingCycle::Monthly => {
                    Some(start_time + 30 * DAY)
                }
                domain_subscription::SubscriptionBillingCycle::Custom => None,
            },
        };
        match (next, end_time) {
            (Some(next), Some(end_time)) if next >= end_time => None,
            (value, _) => value,
        }
    }
}

#[async_trait]
impl SubscriptionPlanRepository for DbBackedSubscriptionPlanRepository {
    async fn list_active_plans(&self) -> AppResult<Vec<SubscriptionPlan>> {
        let mut plans = self
            .list_rows()
            .map_err(kernel::AppError::Internal)?
            .into_iter()
            .filter(|plan| plan.is_active())
            .collect::<Vec<_>>();
        plans.sort_by(|left, right| {
            right
                .sort_order
                .cmp(&left.sort_order)
                .then_with(|| right.id.cmp(&left.id))
        });
        Ok(plans)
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
        let now = Self::unix_timestamp();
        Ok(self
            .list_rows()
            .map_err(kernel::AppError::Internal)?
            .into_iter()
            .find(|subscription| subscription.user_id == user_id && subscription.is_active_at(now)))
    }

    async fn reserve_for_request(
        &self,
        user_id: i64,
        request_id: &str,
        amount: i64,
    ) -> AppResult<Option<SubscriptionReservation>> {
        if amount <= 0 {
            return Ok(None);
        }
        let current = self
            .find_active_for_user(user_id)
            .await?
            .filter(|subscription| subscription.amount_total - subscription.amount_used >= amount);
        let Some(current) = current else {
            return Ok(None);
        };

        db_support::mutate_rows::<UserSubscription, _, _>(
            &self.pools,
            ADMIN_USER_SUBSCRIPTIONS_LIST_QUERY,
            |rows| {
                let Some(subscription) = rows.iter_mut().find(|row| row.id == current.id) else {
                    return Ok(());
                };
                subscription.amount_used += amount;
                Ok(())
            },
        )
        .map_err(kernel::AppError::Internal)?;

        self.ensure_reservation_rows_exist()
            .map_err(kernel::AppError::Internal)?;
        db_support::mutate_rows::<SubscriptionReservationRecord, _, _>(
            &self.pools,
            ADMIN_SUBSCRIPTION_RESERVATIONS_LIST_QUERY,
            |rows| {
                if let Some(existing) = rows.iter_mut().find(|row| row.request_id == request_id) {
                    existing.amount = amount;
                    existing.user_id = user_id;
                    existing.user_subscription_id = current.id;
                    existing.status = "reserved".to_string();
                    existing.settled_amount = None;
                    existing.finalized_time = None;
                } else {
                    rows.push(SubscriptionReservationRecord {
                        request_id: request_id.to_string(),
                        user_id,
                        user_subscription_id: current.id,
                        amount,
                        created_time: Self::unix_timestamp(),
                        status: "reserved".to_string(),
                        settled_amount: None,
                        finalized_time: None,
                    });
                }
                Ok(())
            },
        )
        .map_err(kernel::AppError::Internal)?;

        Ok(Some(SubscriptionReservation {
            request_id: request_id.to_string(),
            amount,
            user_subscription_id: current.id,
        }))
    }

    async fn settle_request_delta(
        &self,
        user_id: i64,
        request_id: &str,
        delta: i64,
    ) -> AppResult<()> {
        let reservations = self
            .list_reservation_rows()
            .map_err(kernel::AppError::Internal)?;
        let Some(reservation) = reservations
            .iter()
            .find(|row| row.user_id == user_id && row.request_id == request_id)
            .cloned()
        else {
            return Ok(());
        };

        db_support::mutate_rows::<UserSubscription, _, _>(
            &self.pools,
            ADMIN_USER_SUBSCRIPTIONS_LIST_QUERY,
            |rows| {
                let Some(subscription) = rows
                    .iter_mut()
                    .find(|row| row.id == reservation.user_subscription_id)
                else {
                    return Ok(());
                };
                let new_used = subscription.amount_used + delta;
                if new_used < 0 || new_used > subscription.amount_total {
                    return Err("subscription usage delta out of bounds".to_string());
                }
                subscription.amount_used = new_used;
                Ok(())
            },
        )
        .map_err(kernel::AppError::Internal)?;

        db_support::mutate_rows::<SubscriptionReservationRecord, _, _>(
            &self.pools,
            ADMIN_SUBSCRIPTION_RESERVATIONS_LIST_QUERY,
            |rows| {
                if let Some(existing) = rows.iter_mut().find(|row| row.request_id == request_id) {
                    existing.amount += delta;
                    existing.settled_amount = Some(existing.amount);
                    existing.status = "settled".to_string();
                    existing.finalized_time = Some(Self::unix_timestamp());
                }
                Ok(())
            },
        )
        .map_err(kernel::AppError::Internal)
    }

    async fn refund_request(&self, user_id: i64, request_id: &str) -> AppResult<()> {
        let reservations = self
            .list_reservation_rows()
            .map_err(kernel::AppError::Internal)?;
        let Some(reservation) = reservations
            .iter()
            .find(|row| row.user_id == user_id && row.request_id == request_id)
            .cloned()
        else {
            return Ok(());
        };

        db_support::mutate_rows::<UserSubscription, _, _>(
            &self.pools,
            ADMIN_USER_SUBSCRIPTIONS_LIST_QUERY,
            |rows| {
                let Some(subscription) = rows
                    .iter_mut()
                    .find(|row| row.id == reservation.user_subscription_id)
                else {
                    return Ok(());
                };
                subscription.amount_used = (subscription.amount_used - reservation.amount).max(0);
                Ok(())
            },
        )
        .map_err(kernel::AppError::Internal)?;

        db_support::mutate_rows::<SubscriptionReservationRecord, _, _>(
            &self.pools,
            ADMIN_SUBSCRIPTION_RESERVATIONS_LIST_QUERY,
            |rows| {
                if let Some(existing) = rows.iter_mut().find(|row| row.request_id == request_id) {
                    existing.status = "refunded".to_string();
                    existing.finalized_time = Some(Self::unix_timestamp());
                }
                Ok(())
            },
        )
        .map_err(kernel::AppError::Internal)
    }

    async fn expire_due_subscriptions(&self) -> AppResult<u64> {
        let now = Self::unix_timestamp();
        db_support::mutate_rows::<UserSubscription, _, _>(
            &self.pools,
            ADMIN_USER_SUBSCRIPTIONS_LIST_QUERY,
            |rows| {
                let mut expired = 0_u64;
                for row in rows.iter_mut() {
                    if row.is_active_at(now) {
                        continue;
                    }
                    if matches!(row.state, domain_subscription::SubscriptionState::Active)
                        && row
                            .end_time
                            .map(|end_time| end_time <= now)
                            .unwrap_or(false)
                    {
                        row.state = domain_subscription::SubscriptionState::Expired;
                        expired += 1;
                    }
                }
                Ok(expired)
            },
        )
        .map_err(kernel::AppError::Internal)
    }

    async fn reset_due_subscriptions(&self) -> AppResult<u64> {
        let now = Self::unix_timestamp();
        let plans = self.list_plan_rows().map_err(kernel::AppError::Internal)?;
        db_support::mutate_rows::<UserSubscription, _, _>(
            &self.pools,
            ADMIN_USER_SUBSCRIPTIONS_LIST_QUERY,
            |rows| {
                let mut reset = 0_u64;
                for row in rows.iter_mut() {
                    if !row.is_active_at(now) {
                        continue;
                    }
                    if row
                        .next_reset_time
                        .map(|next_reset_time| next_reset_time <= now)
                        .unwrap_or(false)
                    {
                        let Some(plan) = plans.iter().find(|plan| plan.id == row.plan_id) else {
                            continue;
                        };
                        row.amount_used = 0;
                        row.last_reset_time = now;
                        row.next_reset_time =
                            Self::calculate_next_reset_time(now, plan, row.cycle, row.end_time);
                        reset += 1;
                    }
                }
                Ok(reset)
            },
        )
        .map_err(kernel::AppError::Internal)
    }

    async fn cleanup_stale_reservations(&self) -> AppResult<u64> {
        let now = Self::unix_timestamp();
        let reservations = self
            .list_reservation_rows()
            .map_err(kernel::AppError::Internal)?;

        let stale = reservations
            .into_iter()
            .filter(|reservation| {
                now - reservation.created_time > Self::STALE_RESERVATION_TTL_SECONDS
            })
            .collect::<Vec<_>>();
        if stale.is_empty() {
            return Ok(0);
        }

        db_support::mutate_rows::<UserSubscription, _, _>(
            &self.pools,
            ADMIN_USER_SUBSCRIPTIONS_LIST_QUERY,
            |rows| {
                for reservation in &stale {
                    if let Some(subscription) = rows
                        .iter_mut()
                        .find(|row| row.id == reservation.user_subscription_id)
                    {
                        subscription.amount_used =
                            (subscription.amount_used - reservation.amount).max(0);
                    }
                }
                Ok(())
            },
        )
        .map_err(kernel::AppError::Internal)?;

        db_support::mutate_rows::<SubscriptionReservationRecord, _, _>(
            &self.pools,
            ADMIN_SUBSCRIPTION_RESERVATIONS_LIST_QUERY,
            |rows| {
                for row in rows.iter_mut() {
                    if row.status == "reserved"
                        && now - row.created_time > Self::STALE_RESERVATION_TTL_SECONDS
                    {
                        row.status = "expired".to_string();
                        row.finalized_time = Some(now);
                    }
                }
                Ok(())
            },
        )
        .map_err(kernel::AppError::Internal)?;

        Ok(stale.len() as u64)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        DbBackedSubscriptionPlanRepository, DbBackedSubscriptionRepository,
        SubscriptionReservationRecord,
    };
    use crate::db_queries::{
        ADMIN_SUBSCRIPTION_PLANS_LIST_QUERY, ADMIN_SUBSCRIPTION_RESERVATIONS_LIST_QUERY,
        ADMIN_USER_SUBSCRIPTIONS_LIST_QUERY,
    };
    use crate::db_support;
    use domain_subscription::{SubscriptionPlanRepository, SubscriptionRepository};
    use infra_db::{DbPools, InMemoryQueryStore};
    use serde_json::json;

    #[tokio::test]
    async fn db_backed_subscription_repositories_read_rows_from_query_store() {
        let pools = DbPools::default().with_query_store(
            InMemoryQueryStore::default()
                .with_rows(
                    ADMIN_SUBSCRIPTION_PLANS_LIST_QUERY.as_str(),
                    vec![
                        json!({
                            "id": 1,
                            "name": "basic",
                            "subtitle": "Starter plan",
                            "quota_amount": 100,
                            "price_amount": 9.99,
                            "currency": "USD",
                            "duration_unit": "month",
                            "duration_value": 1,
                            "sort_order": 100,
                            "max_purchase_per_user": 1,
                            "upgrade_group": "default",
                            "quota_reset_period": "monthly",
                            "quota_reset_custom_seconds": 0,
                            "status": "Active"
                        }),
                        json!({
                            "id": 2,
                            "name": "plus",
                            "subtitle": "Plus plan",
                            "quota_amount": 200,
                            "price_amount": 19.99,
                            "currency": "USD",
                            "duration_unit": "month",
                            "duration_value": 1,
                            "sort_order": 200,
                            "max_purchase_per_user": 2,
                            "upgrade_group": "fallback",
                            "quota_reset_period": "daily",
                            "quota_reset_custom_seconds": 0,
                            "status": "Active"
                        }),
                    ],
                )
                .with_rows(
                    ADMIN_USER_SUBSCRIPTIONS_LIST_QUERY.as_str(),
                    vec![
                        json!({
                            "id": 1,
                            "user_id": 1000,
                            "plan_id": 1,
                            "state": "Active",
                            "cycle": "Monthly",
                            "amount_total": 100,
                            "amount_used": 50,
                            "start_time": 10,
                            "end_time": 20,
                            "last_reset_time": 10,
                            "next_reset_time": 20
                        }),
                        json!({
                            "id": 2,
                            "user_id": 1000,
                            "plan_id": 2,
                            "state": "Active",
                            "cycle": "Monthly",
                            "amount_total": 200,
                            "amount_used": 80,
                            "start_time": 30,
                            "end_time": 4_102_444_800i64,
                            "last_reset_time": 30,
                            "next_reset_time": 20
                        }),
                    ],
                )
                .with_rows(ADMIN_SUBSCRIPTION_RESERVATIONS_LIST_QUERY.as_str(), vec![]),
        );

        let plans = DbBackedSubscriptionPlanRepository::new(pools.clone());
        let subscriptions = DbBackedSubscriptionRepository::new(pools);

        let active_plans = plans.list_active_plans().await.unwrap();
        assert_eq!(active_plans.len(), 2);
        assert_eq!(active_plans[0].name, "plus");
        assert_eq!(
            subscriptions
                .find_active_for_user(1000)
                .await
                .unwrap()
                .unwrap()
                .plan_id,
            2
        );
        assert_eq!(subscriptions.expire_due_subscriptions().await.unwrap(), 1);

        let rows: Vec<domain_subscription::UserSubscription> = subscriptions.list_rows().unwrap();
        let expired = rows.into_iter().find(|row| row.id == 1).unwrap();
        assert!(matches!(
            expired.state,
            domain_subscription::SubscriptionState::Expired
        ));

        assert_eq!(subscriptions.reset_due_subscriptions().await.unwrap(), 1);
        let rows: Vec<domain_subscription::UserSubscription> = subscriptions.list_rows().unwrap();
        let reset = rows.into_iter().find(|row| row.id == 2).unwrap();
        assert_eq!(reset.amount_used, 0);
        assert!(reset.last_reset_time > 30);
        assert!(reset.next_reset_time.unwrap() > reset.last_reset_time);

        let reservation = subscriptions
            .reserve_for_request(1000, "req-1", 50)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(reservation.amount, 50);
        let rows: Vec<domain_subscription::UserSubscription> = subscriptions.list_rows().unwrap();
        let reserved = rows.into_iter().find(|row| row.id == 2).unwrap();
        assert_eq!(reserved.amount_used, 50);

        subscriptions
            .settle_request_delta(1000, "req-1", 10)
            .await
            .unwrap();
        let rows: Vec<domain_subscription::UserSubscription> = subscriptions.list_rows().unwrap();
        let settled = rows.into_iter().find(|row| row.id == 2).unwrap();
        assert_eq!(settled.amount_used, 60);
        let reservations: Vec<SubscriptionReservationRecord> = db_support::load_rows(
            &subscriptions.pools,
            ADMIN_SUBSCRIPTION_RESERVATIONS_LIST_QUERY,
        )
        .unwrap();
        let settled_reservation = reservations
            .iter()
            .find(|reservation| reservation.request_id == "req-1")
            .unwrap();
        assert_eq!(settled_reservation.status, "settled");
        assert_eq!(settled_reservation.settled_amount, Some(60));
        assert!(settled_reservation.finalized_time.is_some());

        subscriptions
            .reserve_for_request(1000, "req-stale", 25)
            .await
            .unwrap();
        db_support::mutate_rows::<SubscriptionReservationRecord, _, _>(
            &subscriptions.pools,
            ADMIN_SUBSCRIPTION_RESERVATIONS_LIST_QUERY,
            |rows| {
                if let Some(row) = rows.iter_mut().find(|row| row.request_id == "req-stale") {
                    row.created_time = 0;
                }
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(subscriptions.cleanup_stale_reservations().await.unwrap(), 1);
        let rows: Vec<domain_subscription::UserSubscription> = subscriptions.list_rows().unwrap();
        let cleaned = rows.into_iter().find(|row| row.id == 2).unwrap();
        assert_eq!(cleaned.amount_used, 60);
        let reservations: Vec<SubscriptionReservationRecord> = db_support::load_rows(
            &subscriptions.pools,
            ADMIN_SUBSCRIPTION_RESERVATIONS_LIST_QUERY,
        )
        .unwrap();
        let expired = reservations
            .into_iter()
            .find(|reservation| reservation.request_id == "req-stale")
            .unwrap();
        assert_eq!(expired.status, "expired");
        assert!(expired.finalized_time.is_some());
    }
}
