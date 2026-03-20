use super::auth::session_from_headers;
use axum::Json;
use axum::http::HeaderMap;
use async_trait::async_trait;
use domain_subscription::{
    PlanStatus, SubscriptionBillingCycle, SubscriptionPlan, SubscriptionPlanRepository,
    SubscriptionRepository, SubscriptionService, SubscriptionServiceDeps, SubscriptionState,
    UserSubscription,
};
use kernel::AppResult;
use serde::{Deserialize, Serialize};
use super::common::{ApiEnvelope, SelfUserData, stub_user};

#[derive(Debug, Serialize)]
pub(crate) struct SelfGroupsData {
    groups: Vec<&'static str>,
    default_group: &'static str,
}

#[derive(Debug, Deserialize)]
pub(crate) struct LoginRequest {
    username: String,
    password: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct LoginData {
    user: SelfUserData,
    access_token: &'static str,
}

#[derive(Debug, Serialize)]
pub(crate) struct UserTokenData {
    access_token: &'static str,
}

#[derive(Debug, Serialize)]
pub(crate) struct UserGroupsData {
    groups: Vec<&'static str>,
}

#[derive(Debug, Serialize)]
pub(crate) struct SelfSubscriptionPlanData {
    id: i64,
    name: String,
    quota_amount: i64,
    status: &'static str,
}

#[derive(Debug, Serialize)]
pub(crate) struct SelfSubscriptionData {
    active: bool,
    cycle: &'static str,
    state: &'static str,
    plan: SelfSubscriptionPlanData,
}

#[derive(Clone, Default)]
struct StubSubscriptionPlanRepo;

#[derive(Clone, Default)]
struct StubSubscriptionRepo;

#[async_trait]
impl SubscriptionPlanRepository for StubSubscriptionPlanRepo {
    async fn list_active_plans(&self) -> AppResult<Vec<SubscriptionPlan>> {
        Ok(vec![SelfSubscriptionPlanData::stub_plan()])
    }

    async fn find_plan(&self, plan_id: i64) -> AppResult<Option<SubscriptionPlan>> {
        Ok((plan_id == 1).then(SelfSubscriptionPlanData::stub_plan))
    }

    async fn find_plan_by_name(&self, name: &str) -> AppResult<Option<SubscriptionPlan>> {
        Ok((name == "basic").then(SelfSubscriptionPlanData::stub_plan))
    }
}

#[async_trait]
impl SubscriptionRepository for StubSubscriptionRepo {
    async fn find_active_for_user(&self, user_id: i64) -> AppResult<Option<UserSubscription>> {
        Ok(Some(UserSubscription {
            id: 1,
            user_id,
            plan_id: 1,
            state: SubscriptionState::Active,
            cycle: SubscriptionBillingCycle::Monthly,
        }))
    }

    async fn reserve_for_request(
        &self,
        _user_id: i64,
        _request_id: &str,
        _amount: i64,
    ) -> AppResult<Option<domain_subscription::SubscriptionReservation>> {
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

impl SelfSubscriptionPlanData {
    fn stub_plan() -> SubscriptionPlan {
        SubscriptionPlan {
            id: 1,
            name: "basic".into(),
            quota_amount: 100,
            status: PlanStatus::Active,
        }
    }

    fn from_domain(plan: SubscriptionPlan) -> Self {
        Self {
            id: plan.id,
            name: plan.name,
            quota_amount: plan.quota_amount,
            status: match plan.status {
                PlanStatus::Draft => "draft",
                PlanStatus::Active => "active",
                PlanStatus::Disabled => "disabled",
            },
        }
    }
}

impl SelfSubscriptionData {
    fn from_domain(subscription: UserSubscription, plan: SubscriptionPlan) -> Self {
        Self {
            active: subscription.is_active(),
            cycle: match subscription.cycle {
                SubscriptionBillingCycle::Daily => "daily",
                SubscriptionBillingCycle::Weekly => "weekly",
                SubscriptionBillingCycle::Monthly => "monthly",
                SubscriptionBillingCycle::Custom => "custom",
            },
            state: match subscription.state {
                SubscriptionState::Active => "active",
                SubscriptionState::Expired => "expired",
                SubscriptionState::Cancelled => "cancelled",
            },
            plan: SelfSubscriptionPlanData::from_domain(plan),
        }
    }
}

pub async fn self_profile() -> Json<ApiEnvelope<SelfUserData>> {
    Json(ApiEnvelope::ok(stub_user()))
}

pub async fn self_groups() -> Json<ApiEnvelope<SelfGroupsData>> {
    Json(ApiEnvelope::ok(SelfGroupsData {
        groups: vec!["default", "fallback"],
        default_group: "default",
    }))
}

pub async fn self_subscription(headers: HeaderMap) -> Json<ApiEnvelope<Option<SelfSubscriptionData>>> {
    let user_id = session_from_headers(&headers)
        .map(|session| session.actor_id)
        .unwrap_or(1000);
    let service = SubscriptionService::new(SubscriptionServiceDeps {
        plans: StubSubscriptionPlanRepo,
        subscriptions: StubSubscriptionRepo,
    });
    let subscription = service
        .get_active_subscription(user_id)
        .await
        .ok()
        .flatten();
    let data = match subscription {
        Some(subscription) => {
            let plan = service.get_plan(subscription.plan_id).await.ok();
            plan.map(|plan| SelfSubscriptionData::from_domain(subscription, plan))
        }
        None => None,
    };
    Json(ApiEnvelope::ok(data))
}

pub async fn groups() -> Json<ApiEnvelope<UserGroupsData>> {
    Json(ApiEnvelope::ok(UserGroupsData {
        groups: vec!["default", "fallback"],
    }))
}

pub async fn login(Json(body): Json<LoginRequest>) -> Json<ApiEnvelope<LoginData>> {
    let message = if body.username.is_empty() || body.password.is_empty() {
        "missing credentials"
    } else {
        "ok"
    };

    Json(ApiEnvelope::with_message(
        message,
        LoginData {
            user: stub_user(),
            access_token: "stub-access-token",
        },
    ))
}

pub async fn logout() -> Json<ApiEnvelope<serde_json::Value>> {
    Json(ApiEnvelope::ok(serde_json::json!({})))
}

pub async fn access_token() -> Json<ApiEnvelope<UserTokenData>> {
    Json(ApiEnvelope::ok(UserTokenData {
        access_token: "stub-access-token",
    }))
}
