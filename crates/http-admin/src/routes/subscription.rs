use super::auth::session_from_headers;
use crate::AdminState;
use crate::admin_service::{
    AdminManagedSubscriptionView, AdminReadService, AdminSubscriptionOrderView,
    AdminSubscriptionPlanView, AdminSubscriptionReservationView, AdminSubscriptionView,
    AdminWriteService,
};
use crate::repository::AdminSubscriptionOrderRecord;
use axum::{
    Json,
    extract::{Path, Query, State},
    http::HeaderMap,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use domain_subscription::PlanStatus;
use domain_subscription::{SubscriptionBillingCycle, SubscriptionPlan};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

use super::common::{
    ApiEnvelope, actor_name, bad_request, created, ok, or_internal, or_not_found, text_error,
};

#[derive(Debug, Clone, Serialize)]
pub(crate) struct SubscriptionPlanItem {
    id: i64,
    name: String,
    subtitle: String,
    quota_amount: i64,
    price_amount: f64,
    currency: String,
    duration_unit: String,
    duration_value: i64,
    custom_seconds: i64,
    sort_order: i64,
    stripe_price_id: String,
    creem_product_id: String,
    max_purchase_per_user: i64,
    upgrade_group: String,
    quota_reset_period: String,
    quota_reset_custom_seconds: i64,
    created_at: i64,
    updated_at: i64,
    status: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct UserSubscriptionItem {
    active: bool,
    cycle: &'static str,
    state: &'static str,
    amount_total: i64,
    amount_used: i64,
    start_time: i64,
    end_time: Option<i64>,
    plan: SubscriptionPlanItem,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct GoSubscriptionPlanItem {
    id: i64,
    title: String,
    subtitle: String,
    price_amount: f64,
    currency: String,
    duration_unit: String,
    duration_value: i64,
    custom_seconds: i64,
    enabled: bool,
    sort_order: i64,
    stripe_price_id: String,
    creem_product_id: String,
    max_purchase_per_user: i64,
    total_amount: i64,
    upgrade_group: String,
    quota_reset_period: String,
    quota_reset_custom_seconds: i64,
    created_at: i64,
    updated_at: i64,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct GoSubscriptionPlanDto {
    plan: GoSubscriptionPlanItem,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct GoSubscriptionRecord {
    id: i64,
    user_id: i64,
    plan_id: i64,
    cycle: &'static str,
    status: &'static str,
    amount_total: i64,
    amount_used: i64,
    start_time: i64,
    end_time: Option<i64>,
    source: String,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct GoSubscriptionSummary {
    subscription: GoSubscriptionRecord,
}

#[derive(Debug, Serialize)]
pub(crate) struct GoSubscriptionSelfData {
    billing_preference: String,
    subscriptions: Vec<GoSubscriptionSummary>,
    all_subscriptions: Vec<GoSubscriptionSummary>,
    subscription: Option<UserSubscriptionItem>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct AdminUserSubscriptionItem {
    id: i64,
    user_id: i64,
    username: String,
    active: bool,
    cycle: &'static str,
    state: &'static str,
    amount_total: i64,
    amount_used: i64,
    start_time: i64,
    end_time: Option<i64>,
    plan: SubscriptionPlanItem,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct SubscriptionOrderItem {
    id: i64,
    user_id: i64,
    username: String,
    plan_id: i64,
    plan_name: String,
    money: f64,
    status: String,
    payment_method: String,
    trade_no: String,
    create_time: i64,
    complete_time: Option<i64>,
    provider_payload: Option<String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct SubscriptionOrderListData {
    items: Vec<SubscriptionOrderItem>,
    total: usize,
    page: usize,
    page_size: usize,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct SubscriptionReservationItem {
    request_id: String,
    user_id: i64,
    username: String,
    user_subscription_id: i64,
    plan_id: i64,
    plan_name: String,
    amount: i64,
    amount_total: i64,
    amount_used: i64,
    created_time: i64,
    status: String,
    settled_amount: Option<i64>,
    finalized_time: Option<i64>,
    anomaly_flags: Vec<String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct SubscriptionReservationListData {
    items: Vec<SubscriptionReservationItem>,
    total: usize,
    page: usize,
    page_size: usize,
    counts_by_status: BTreeMap<String, usize>,
    amounts_by_status: BTreeMap<String, i64>,
    counts_by_user: BTreeMap<String, usize>,
    counts_by_plan: BTreeMap<String, usize>,
    amounts_by_user: BTreeMap<String, i64>,
    amounts_by_plan: BTreeMap<String, i64>,
    counts_by_created_day: BTreeMap<String, usize>,
    amounts_by_created_day: BTreeMap<String, i64>,
    status_counts_by_created_day: BTreeMap<String, BTreeMap<String, usize>>,
    status_amounts_by_created_day: BTreeMap<String, BTreeMap<String, i64>>,
    counts_by_finalized_day: BTreeMap<String, usize>,
    amounts_by_finalized_day: BTreeMap<String, i64>,
    status_counts_by_finalized_day: BTreeMap<String, BTreeMap<String, usize>>,
    status_amounts_by_finalized_day: BTreeMap<String, BTreeMap<String, i64>>,
    counts_by_anomaly: BTreeMap<String, usize>,
    amounts_by_anomaly: BTreeMap<String, i64>,
    anomalous_total: usize,
    total_amount: i64,
    settled_amount_total: i64,
    oldest_created_time: Option<i64>,
    newest_created_time: Option<i64>,
    oldest_finalized_time: Option<i64>,
    newest_finalized_time: Option<i64>,
}

#[derive(Debug, Serialize)]
pub(crate) struct SubscriptionReservationSummaryData {
    total: usize,
    counts_by_status: BTreeMap<String, usize>,
    amounts_by_status: BTreeMap<String, i64>,
    counts_by_user: BTreeMap<String, usize>,
    counts_by_plan: BTreeMap<String, usize>,
    amounts_by_user: BTreeMap<String, i64>,
    amounts_by_plan: BTreeMap<String, i64>,
    counts_by_created_day: BTreeMap<String, usize>,
    amounts_by_created_day: BTreeMap<String, i64>,
    status_counts_by_created_day: BTreeMap<String, BTreeMap<String, usize>>,
    status_amounts_by_created_day: BTreeMap<String, BTreeMap<String, i64>>,
    counts_by_finalized_day: BTreeMap<String, usize>,
    amounts_by_finalized_day: BTreeMap<String, i64>,
    status_counts_by_finalized_day: BTreeMap<String, BTreeMap<String, usize>>,
    status_amounts_by_finalized_day: BTreeMap<String, BTreeMap<String, i64>>,
    counts_by_anomaly: BTreeMap<String, usize>,
    amounts_by_anomaly: BTreeMap<String, i64>,
    anomalous_total: usize,
    top_users: Vec<ReservationSummaryRankItem>,
    top_plans: Vec<ReservationSummaryRankItem>,
    timeline: Vec<SubscriptionReservationTimelineItem>,
    total_amount: i64,
    settled_amount_total: i64,
    oldest_created_time: Option<i64>,
    newest_created_time: Option<i64>,
    oldest_finalized_time: Option<i64>,
    newest_finalized_time: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct ReservationSummaryRankItem {
    key: String,
    count: usize,
    amount: i64,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct SubscriptionReservationTimelineItem {
    bucket: String,
    created_count: usize,
    created_amount: i64,
    finalized_count: usize,
    finalized_amount: i64,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct SubscriptionPlanMutation {
    id: Option<i64>,
    name: String,
    subtitle: Option<String>,
    quota_amount: i64,
    price_amount: Option<f64>,
    currency: Option<String>,
    duration_unit: Option<String>,
    duration_value: Option<i64>,
    custom_seconds: Option<i64>,
    sort_order: Option<i64>,
    stripe_price_id: Option<String>,
    creem_product_id: Option<String>,
    max_purchase_per_user: Option<i64>,
    upgrade_group: Option<String>,
    quota_reset_period: Option<String>,
    quota_reset_custom_seconds: Option<i64>,
    status: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct GoSubscriptionPlanMutation {
    id: Option<i64>,
    title: Option<String>,
    subtitle: Option<String>,
    price_amount: Option<f64>,
    currency: Option<String>,
    duration_unit: Option<String>,
    duration_value: Option<i64>,
    custom_seconds: Option<i64>,
    enabled: Option<bool>,
    sort_order: Option<i64>,
    stripe_price_id: Option<String>,
    creem_product_id: Option<String>,
    max_purchase_per_user: Option<i64>,
    total_amount: Option<i64>,
    upgrade_group: Option<String>,
    quota_reset_period: Option<String>,
    quota_reset_custom_seconds: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct SubscriptionPlanMutationEnvelope {
    #[serde(default)]
    plan: Option<GoSubscriptionPlanMutation>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct UserSubscriptionBindRequest {
    user_id: i64,
    plan_id: i64,
    #[serde(default)]
    cycle: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct AdminUserSubscriptionCreateRequest {
    plan_id: i64,
    #[serde(default)]
    cycle: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct SubscriptionOrderCreateRequest {
    plan_id: i64,
    payment_method: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct SubscriptionOrderCallbackRequest {
    trade_no: String,
    status: String,
    provider_payload: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct SubscriptionOrderQuery {
    keyword: Option<String>,
    page: Option<usize>,
    page_size: Option<usize>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct SubscriptionReservationQuery {
    keyword: Option<String>,
    status: Option<String>,
    anomalies_only: Option<bool>,
    user_id: Option<i64>,
    plan_id: Option<i64>,
    created_from: Option<i64>,
    created_to: Option<i64>,
    finalized_from: Option<i64>,
    finalized_to: Option<i64>,
    page: Option<usize>,
    page_size: Option<usize>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct SubscriptionEpayPayRequest {
    plan_id: i64,
}

#[derive(Debug, Deserialize)]
pub(crate) struct SubscriptionPlanStatusPatch {
    enabled: bool,
}

#[derive(Debug, Deserialize)]
pub(crate) struct BillingPreferenceMutation {
    billing_preference: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct AdminUserSubscriptionQuery {
    keyword: Option<String>,
    page: Option<usize>,
    page_size: Option<usize>,
}

fn subscription_order_write_error(err: String) -> Response {
    if err.contains("not active")
        || err.contains("purchase limit")
        || err.contains("unsupported payment method")
        || err.contains("is required")
    {
        return text_error(StatusCode::BAD_REQUEST, err);
    }
    if err.contains("already success") || err.contains("not pending") {
        return text_error(StatusCode::CONFLICT, err);
    }
    text_error(StatusCode::INTERNAL_SERVER_ERROR, err)
}

pub async fn list_subscription_plans(State(state): State<AdminState>) -> Response {
    let plans = match or_internal(
        AdminReadService.subscription_plan_views(&state).await,
        "subscription plan repository failure",
    ) {
        Ok(plans) => plans,
        Err(response) => return response,
    };
    ok(plans
        .into_iter()
        .map(GoSubscriptionPlanDto::from)
        .collect::<Vec<_>>())
    .into_response()
}

pub async fn get_subscription_plan(
    State(state): State<AdminState>,
    Path(id): Path<i64>,
) -> Response {
    let plan = match or_internal(
        AdminReadService
            .get_subscription_plan_view(&state, id)
            .await,
        "subscription plan repository failure",
    ) {
        Ok(plan) => plan.map(SubscriptionPlanItem::from),
        Err(response) => return response,
    };
    let plan = match or_not_found(plan, "subscription plan not found") {
        Ok(plan) => plan,
        Err(response) => return response,
    };
    ok(plan).into_response()
}

pub async fn create_subscription_plan(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    let body = match parse_subscription_plan_mutation(body, None) {
        Ok(body) => body,
        Err(response) => return response,
    };
    if body.price_amount.unwrap_or(9.99) < 0.0 {
        return bad_request("subscription plan price_amount must be >= 0").into_response();
    }
    if body.max_purchase_per_user.unwrap_or_default() < 0 {
        return bad_request("subscription plan max_purchase_per_user must be >= 0").into_response();
    }
    let quota_reset_period = body
        .quota_reset_period
        .clone()
        .unwrap_or_else(|| "monthly".to_string());
    if quota_reset_period.eq_ignore_ascii_case("custom")
        && body.quota_reset_custom_seconds.unwrap_or_default() <= 0
    {
        return bad_request("subscription plan quota_reset_custom_seconds must be > 0")
            .into_response();
    }
    let upgrade_group = body
        .upgrade_group
        .clone()
        .unwrap_or_else(|| "default".to_string());
    let known_groups = match or_internal(
        AdminReadService.known_groups(&state).await,
        "subscription group repository failure",
    ) {
        Ok(groups) => groups,
        Err(response) => return response,
    };
    if !upgrade_group.is_empty() && !known_groups.iter().any(|group| group == &upgrade_group) {
        return bad_request("invalid subscription plan upgrade_group").into_response();
    }
    let status = match parse_status(&body.status) {
        Some(status) => status,
        None => return bad_request("invalid subscription plan status").into_response(),
    };
    let actor = actor_name(&headers);
    let plan = match or_internal(
        AdminWriteService
            .create_subscription_plan(
                &state,
                actor,
                body.name,
                body.subtitle.unwrap_or_default(),
                body.quota_amount,
                body.price_amount.unwrap_or(9.99),
                body.currency.unwrap_or_else(|| "USD".to_string()),
                body.duration_unit.unwrap_or_else(|| "month".to_string()),
                body.duration_value.unwrap_or(1),
                body.custom_seconds.unwrap_or_default(),
                body.sort_order.unwrap_or_default(),
                body.stripe_price_id.unwrap_or_default(),
                body.creem_product_id.unwrap_or_default(),
                body.max_purchase_per_user.unwrap_or_default(),
                upgrade_group,
                quota_reset_period,
                body.quota_reset_custom_seconds.unwrap_or_default(),
                status,
            )
            .await,
        "subscription plan repository failure",
    ) {
        Ok(plan) => plan,
        Err(response) => return response,
    };
    created("created", SubscriptionPlanItem::from_domain(plan)).into_response()
}

pub async fn update_subscription_plan(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    let body = match parse_subscription_plan_mutation(body, None) {
        Ok(body) => body,
        Err(response) => return response,
    };
    let Some(id) = body.id else {
        return bad_request("subscription plan id is required").into_response();
    };
    if body.price_amount.unwrap_or(9.99) < 0.0 {
        return bad_request("subscription plan price_amount must be >= 0").into_response();
    }
    if body.max_purchase_per_user.unwrap_or_default() < 0 {
        return bad_request("subscription plan max_purchase_per_user must be >= 0").into_response();
    }
    let quota_reset_period = body
        .quota_reset_period
        .clone()
        .unwrap_or_else(|| "monthly".to_string());
    if quota_reset_period.eq_ignore_ascii_case("custom")
        && body.quota_reset_custom_seconds.unwrap_or_default() <= 0
    {
        return bad_request("subscription plan quota_reset_custom_seconds must be > 0")
            .into_response();
    }
    let upgrade_group = body
        .upgrade_group
        .clone()
        .unwrap_or_else(|| "default".to_string());
    let known_groups = match or_internal(
        AdminReadService.known_groups(&state).await,
        "subscription group repository failure",
    ) {
        Ok(groups) => groups,
        Err(response) => return response,
    };
    if !upgrade_group.is_empty() && !known_groups.iter().any(|group| group == &upgrade_group) {
        return bad_request("invalid subscription plan upgrade_group").into_response();
    }
    let status = match parse_status(&body.status) {
        Some(status) => status,
        None => return bad_request("invalid subscription plan status").into_response(),
    };
    let actor = actor_name(&headers);
    let plan = match or_internal(
        AdminWriteService
            .update_subscription_plan(
                &state,
                actor,
                id,
                body.name,
                body.subtitle.unwrap_or_default(),
                body.quota_amount,
                body.price_amount.unwrap_or(9.99),
                body.currency.unwrap_or_else(|| "USD".to_string()),
                body.duration_unit.unwrap_or_else(|| "month".to_string()),
                body.duration_value.unwrap_or(1),
                body.custom_seconds.unwrap_or_default(),
                body.sort_order.unwrap_or_default(),
                body.stripe_price_id.unwrap_or_default(),
                body.creem_product_id.unwrap_or_default(),
                body.max_purchase_per_user.unwrap_or_default(),
                upgrade_group,
                quota_reset_period,
                body.quota_reset_custom_seconds.unwrap_or_default(),
                status,
            )
            .await,
        "subscription plan repository failure",
    ) {
        Ok(plan) => plan,
        Err(response) => return response,
    };
    let plan = match or_not_found(plan, "subscription plan not found") {
        Ok(plan) => plan,
        Err(response) => return response,
    };
    (
        StatusCode::OK,
        Json(ApiEnvelope::with_message(
            "updated",
            SubscriptionPlanItem::from_domain(plan),
        )),
    )
        .into_response()
}

pub async fn admin_user_subscriptions(
    State(state): State<AdminState>,
    Path(user_id): Path<i64>,
) -> Response {
    let items = match or_internal(
        AdminReadService
            .admin_user_subscription_views(&state, user_id)
            .await,
        "subscription repository failure",
    ) {
        Ok(items) => items
            .into_iter()
            .map(GoSubscriptionSummary::from)
            .collect::<Vec<_>>(),
        Err(response) => return response,
    };
    ok(items).into_response()
}

pub async fn admin_all_user_subscriptions(
    State(state): State<AdminState>,
    Query(query): Query<AdminUserSubscriptionQuery>,
) -> Response {
    let page = query.page.unwrap_or(0);
    let page_size = query.page_size.unwrap_or(20).max(1);
    let items = match or_internal(
        AdminReadService
            .all_user_subscription_views_filtered(&state, query.keyword.as_deref())
            .await,
        "subscription repository failure",
    ) {
        Ok(items) => items
            .into_iter()
            .map(GoSubscriptionSummary::from)
            .collect::<Vec<_>>(),
        Err(response) => return response,
    };
    let total = items.len();
    let items = paginate(items, page, page_size);
    ok(serde_json::json!({
        "items": items,
        "total": total,
        "page": page,
        "page_size": page_size
    }))
    .into_response()
}

pub async fn admin_user_subscription_detail(
    State(state): State<AdminState>,
    Path(subscription_id): Path<i64>,
) -> Response {
    let item = match or_internal(
        AdminReadService
            .get_managed_subscription_view(&state, subscription_id)
            .await,
        "subscription repository failure",
    ) {
        Ok(item) => item.map(GoSubscriptionSummary::from),
        Err(response) => return response,
    };
    let item = match or_not_found(item, "subscription not found") {
        Ok(item) => item,
        Err(response) => return response,
    };
    ok(item).into_response()
}

fn paginate<T>(items: Vec<T>, page: usize, page_size: usize) -> Vec<T> {
    let start = page.saturating_mul(page_size);
    items.into_iter().skip(start).take(page_size).collect()
}

pub async fn bind_user_subscription(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<UserSubscriptionBindRequest>,
) -> Response {
    let cycle_value = body.cycle.unwrap_or_else(|| "monthly".to_string());
    let cycle = match parse_cycle(&cycle_value) {
        Some(cycle) => cycle,
        None => return bad_request("invalid subscription billing cycle").into_response(),
    };
    let actor = actor_name(&headers);
    let subscription = match or_internal(
        AdminWriteService
            .bind_user_subscription(&state, actor, body.user_id, body.plan_id, cycle)
            .await,
        "subscription repository failure",
    ) {
        Ok(subscription) => subscription,
        Err(response) => return response,
    };
    let plan = match or_internal(
        AdminReadService
            .get_subscription_plan_view(&state, subscription.plan_id)
            .await,
        "subscription plan repository failure",
    ) {
        Ok(plan) => plan,
        Err(response) => return response,
    };
    let plan = match or_not_found(plan, "subscription plan not found") {
        Ok(plan) => plan,
        Err(response) => return response,
    };
    created(
        "bound",
        UserSubscriptionItem::from(AdminSubscriptionView {
            active: true,
            cycle: match cycle {
                SubscriptionBillingCycle::Daily => "daily",
                SubscriptionBillingCycle::Weekly => "weekly",
                SubscriptionBillingCycle::Monthly => "monthly",
                SubscriptionBillingCycle::Custom => "custom",
            },
            state: "active",
            source: "admin_bind".to_string(),
            amount_total: plan.quota_amount,
            amount_used: 0,
            start_time: 0,
            end_time: None,
            plan,
        }),
    )
    .into_response()
}

pub async fn user_subscription_orders(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Query(query): Query<SubscriptionOrderQuery>,
) -> Response {
    let page = query.page.unwrap_or(0);
    let page_size = query.page_size.unwrap_or(20).max(1);
    let user_id = session_from_headers(&headers)
        .map(|session| session.actor_id)
        .unwrap_or(1000);
    let items = match or_internal(
        AdminReadService
            .list_subscription_order_views(&state, user_id)
            .await,
        "subscription order repository failure",
    ) {
        Ok(items) => items
            .into_iter()
            .map(SubscriptionOrderItem::from)
            .collect::<Vec<_>>(),
        Err(response) => return response,
    };
    let items = if let Some(keyword) = query.keyword.as_deref() {
        items
            .into_iter()
            .filter(|item| {
                item.trade_no.contains(keyword)
                    || item.username.contains(keyword)
                    || item.plan_name.contains(keyword)
            })
            .collect::<Vec<_>>()
    } else {
        items
    };
    let total = items.len();
    let items = paginate_orders(items, page, page_size);
    ok(SubscriptionOrderListData {
        total,
        page,
        page_size,
        items,
    })
    .into_response()
}

pub async fn subscription_orders_self(
    State(state): State<AdminState>,
    headers: HeaderMap,
    query: Query<SubscriptionOrderQuery>,
) -> Response {
    user_subscription_orders(State(state), headers, query).await
}

pub async fn admin_subscription_orders(
    State(state): State<AdminState>,
    Query(query): Query<SubscriptionOrderQuery>,
) -> Response {
    let page = query.page.unwrap_or(0);
    let page_size = query.page_size.unwrap_or(20).max(1);
    let items = match or_internal(
        AdminReadService
            .all_subscription_order_views_filtered(&state, query.keyword.as_deref())
            .await,
        "subscription order repository failure",
    ) {
        Ok(items) => items
            .into_iter()
            .map(SubscriptionOrderItem::from)
            .collect::<Vec<_>>(),
        Err(response) => return response,
    };
    let total = items.len();
    let items = paginate_orders(items, page, page_size);
    ok(SubscriptionOrderListData {
        total,
        page,
        page_size,
        items,
    })
    .into_response()
}

pub async fn admin_subscription_order_detail(
    State(state): State<AdminState>,
    Path(trade_no): Path<String>,
) -> Response {
    let order = match or_internal(
        AdminReadService
            .get_subscription_order_view(&state, &trade_no)
            .await,
        "subscription order repository failure",
    ) {
        Ok(order) => order.map(SubscriptionOrderItem::from),
        Err(response) => return response,
    };
    let order = match or_not_found(order, "subscription order not found") {
        Ok(order) => order,
        Err(response) => return response,
    };
    ok(order).into_response()
}

pub async fn admin_subscription_reservations(
    State(state): State<AdminState>,
    Query(query): Query<SubscriptionReservationQuery>,
) -> Response {
    let page = query.page.unwrap_or(0);
    let page_size = query.page_size.unwrap_or(20).max(1);
    let items = match or_internal(
        AdminReadService
            .all_subscription_reservation_views_filtered(
                &state,
                query.keyword.as_deref(),
                query.status.as_deref(),
                query.anomalies_only.unwrap_or(false),
                query.user_id,
                query.plan_id,
                query.created_from,
                query.created_to,
                query.finalized_from,
                query.finalized_to,
            )
            .await,
        "subscription reservation repository failure",
    ) {
        Ok(items) => items
            .into_iter()
            .map(SubscriptionReservationItem::from)
            .collect::<Vec<_>>(),
        Err(response) => return response,
    };
    let summary = summarize_reservations(&items);
    let items = paginate_reservations(items, page, page_size);
    ok(SubscriptionReservationListData {
        total: summary.total,
        page,
        page_size,
        counts_by_status: summary.counts_by_status,
        amounts_by_status: summary.amounts_by_status,
        counts_by_user: summary.counts_by_user,
        counts_by_plan: summary.counts_by_plan,
        amounts_by_user: summary.amounts_by_user,
        amounts_by_plan: summary.amounts_by_plan,
        counts_by_created_day: summary.counts_by_created_day,
        amounts_by_created_day: summary.amounts_by_created_day,
        status_counts_by_created_day: summary.status_counts_by_created_day,
        status_amounts_by_created_day: summary.status_amounts_by_created_day,
        counts_by_finalized_day: summary.counts_by_finalized_day,
        amounts_by_finalized_day: summary.amounts_by_finalized_day,
        status_counts_by_finalized_day: summary.status_counts_by_finalized_day,
        status_amounts_by_finalized_day: summary.status_amounts_by_finalized_day,
        counts_by_anomaly: summary.counts_by_anomaly,
        amounts_by_anomaly: summary.amounts_by_anomaly,
        anomalous_total: summary.anomalous_total,
        total_amount: summary.total_amount,
        settled_amount_total: summary.settled_amount_total,
        oldest_created_time: summary.oldest_created_time,
        newest_created_time: summary.newest_created_time,
        oldest_finalized_time: summary.oldest_finalized_time,
        newest_finalized_time: summary.newest_finalized_time,
        items,
    })
    .into_response()
}

pub async fn admin_subscription_reservations_summary(
    State(state): State<AdminState>,
    Query(query): Query<SubscriptionReservationQuery>,
) -> Response {
    let items = match or_internal(
        AdminReadService
            .all_subscription_reservation_views_filtered(
                &state,
                query.keyword.as_deref(),
                query.status.as_deref(),
                query.anomalies_only.unwrap_or(false),
                query.user_id,
                query.plan_id,
                query.created_from,
                query.created_to,
                query.finalized_from,
                query.finalized_to,
            )
            .await,
        "subscription reservation repository failure",
    ) {
        Ok(items) => items
            .into_iter()
            .map(SubscriptionReservationItem::from)
            .collect::<Vec<_>>(),
        Err(response) => return response,
    };
    ok(summarize_reservations(&items)).into_response()
}

pub async fn admin_subscription_reservation_detail(
    State(state): State<AdminState>,
    Path(request_id): Path<String>,
) -> Response {
    let reservation = match or_internal(
        AdminReadService
            .get_subscription_reservation_view(&state, &request_id)
            .await,
        "subscription reservation repository failure",
    ) {
        Ok(item) => item.map(SubscriptionReservationItem::from),
        Err(response) => return response,
    };
    let reservation = match or_not_found(reservation, "subscription reservation not found") {
        Ok(item) => item,
        Err(response) => return response,
    };
    ok(reservation).into_response()
}

pub async fn create_subscription_order(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<SubscriptionOrderCreateRequest>,
) -> Response {
    if body.plan_id <= 0 {
        return bad_request("subscription plan id is required").into_response();
    }
    if body.payment_method.trim().is_empty() {
        return bad_request("payment_method is required").into_response();
    }
    let session = session_from_headers(&headers);
    let user_id = session.as_ref().map(|s| s.actor_id).unwrap_or(1000);
    let username = session
        .as_ref()
        .map(|s| s.username.clone())
        .unwrap_or_else(|| "root".to_string());
    let actor = actor_name(&headers);
    let order = match AdminWriteService
        .create_subscription_order(
            &state,
            actor,
            user_id,
            username,
            body.plan_id,
            body.payment_method,
        )
        .await
    {
        Ok(order) => order,
        Err(err) => return subscription_order_write_error(err),
    };
    created("created", SubscriptionOrderItem::from(order)).into_response()
}

pub async fn create_subscription_epay_order(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<SubscriptionEpayPayRequest>,
) -> Response {
    create_subscription_order(
        State(state),
        headers,
        Json(SubscriptionOrderCreateRequest {
            plan_id: body.plan_id,
            payment_method: "epay".into(),
        }),
    )
    .await
}

pub async fn create_subscription_stripe_order(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<SubscriptionEpayPayRequest>,
) -> Response {
    let order =
        match create_payment_subscription_order(&state, &headers, body.plan_id, "stripe").await {
            Ok(order) => order,
            Err(response) => return response,
        };
    Json(serde_json::json!({
        "success": true,
        "message": "success",
        "data": {
            "pay_link": format!("https://pay.local/subscription/stripe/{}", order.trade_no),
            "trade_no": order.trade_no,
        }
    }))
    .into_response()
}

pub async fn create_subscription_creem_order(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<SubscriptionEpayPayRequest>,
) -> Response {
    let order =
        match create_payment_subscription_order(&state, &headers, body.plan_id, "creem").await {
            Ok(order) => order,
            Err(response) => return response,
        };
    Json(serde_json::json!({
        "success": true,
        "message": "success",
        "data": {
            "checkout_url": format!("https://pay.local/subscription/creem/{}", order.trade_no),
            "order_id": order.trade_no,
        }
    }))
    .into_response()
}

pub async fn subscription_order_callback(
    State(state): State<AdminState>,
    Json(body): Json<SubscriptionOrderCallbackRequest>,
) -> Response {
    if body.trade_no.trim().is_empty() {
        return bad_request("trade_no is required").into_response();
    }
    match body.status.to_ascii_lowercase().as_str() {
        "success" => {
            let order = match AdminWriteService
                .complete_subscription_order(
                    &state,
                    "payment-callback".into(),
                    &body.trade_no,
                    body.provider_payload,
                )
                .await
            {
                Ok(order) => order,
                Err(err) => return subscription_order_write_error(err),
            };
            let order = match or_not_found(order, "subscription order not found") {
                Ok(order) => order,
                Err(response) => return response,
            };
            ok(SubscriptionOrderItem::from(order)).into_response()
        }
        "failed" | "expired" => {
            let order = match AdminWriteService
                .fail_subscription_order(
                    &state,
                    "payment-callback".into(),
                    &body.trade_no,
                    body.provider_payload,
                )
                .await
            {
                Ok(order) => order,
                Err(err) => return subscription_order_write_error(err),
            };
            let order = match or_not_found(order, "subscription order not found") {
                Ok(order) => order,
                Err(response) => return response,
            };
            ok(SubscriptionOrderItem::from(order)).into_response()
        }
        "pending" => ok(serde_json::json!({
            "trade_no": body.trade_no,
            "status": "pending"
        }))
        .into_response(),
        _ => bad_request("invalid callback status").into_response(),
    }
}

pub async fn subscription_epay_notify(
    State(state): State<AdminState>,
    Query(query): Query<BTreeMap<String, String>>,
) -> Response {
    let trade_no = query
        .get("trade_no")
        .or_else(|| query.get("out_trade_no"))
        .cloned()
        .unwrap_or_default();
    if trade_no.is_empty() {
        return ok("success").into_response();
    }
    let payload = serde_json::to_string(&query).unwrap_or_else(|_| "{}".to_string());
    match AdminWriteService
        .complete_subscription_order(&state, "epay-notify".into(), &trade_no, Some(payload))
        .await
    {
        Ok(_) => ok("success").into_response(),
        Err(_) => bad_request("fail").into_response(),
    }
}

pub async fn subscription_epay_return(
    State(state): State<AdminState>,
    Query(query): Query<BTreeMap<String, String>>,
) -> Response {
    let trade_no = query
        .get("trade_no")
        .or_else(|| query.get("out_trade_no"))
        .cloned()
        .unwrap_or_default();
    if trade_no.is_empty() {
        return ok(serde_json::json!({"status": "pending"})).into_response();
    }
    let payload = serde_json::to_string(&query).unwrap_or_else(|_| "{}".to_string());
    let order = match or_internal(
        AdminWriteService
            .complete_subscription_order(&state, "epay-return".into(), &trade_no, Some(payload))
            .await,
        "subscription order repository failure",
    ) {
        Ok(order) => order,
        Err(response) => return response,
    };
    let order = match or_not_found(order, "subscription order not found") {
        Ok(order) => order,
        Err(response) => return response,
    };
    ok(SubscriptionOrderItem::from(order)).into_response()
}

pub async fn subscription_self(State(state): State<AdminState>, headers: HeaderMap) -> Response {
    let user_id = session_from_headers(&headers)
        .map(|session| session.actor_id)
        .unwrap_or(1000);
    let billing_preference = match or_internal(
        AdminReadService
            .billing_preference_view(&state, user_id)
            .await,
        "subscription repository failure",
    ) {
        Ok(preference) => preference,
        Err(response) => return response,
    };
    let subscriptions = match or_internal(
        AdminReadService
            .subscription_self_view(&state, user_id)
            .await,
        "subscription repository failure",
    ) {
        Ok(subscription) => subscription,
        Err(response) => return response,
    };
    let summaries = subscriptions
        .clone()
        .into_iter()
        .map(GoSubscriptionSummary::from)
        .collect::<Vec<_>>();
    ok(GoSubscriptionSelfData {
        billing_preference,
        subscriptions: summaries.clone(),
        all_subscriptions: summaries,
        subscription: subscriptions
            .into_iter()
            .next()
            .map(UserSubscriptionItem::from),
    })
    .into_response()
}

pub async fn update_subscription_preference(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<BillingPreferenceMutation>,
) -> Response {
    let user_id = session_from_headers(&headers)
        .map(|session| session.actor_id)
        .unwrap_or(1000);
    let pref = body.billing_preference.trim().to_ascii_lowercase();
    let normalized = match pref.as_str() {
        "subscription_only" | "subscription_first" | "wallet_only" | "wallet_first" => pref,
        _ => return bad_request("invalid billing_preference").into_response(),
    };
    let updated = match or_internal(
        state
            .update_user_billing_preference(user_id, normalized.clone())
            .await,
        "subscription repository failure",
    ) {
        Ok(value) => value,
        Err(response) => return response,
    };
    ok(serde_json::json!({
        "billing_preference": updated
    }))
    .into_response()
}

pub async fn update_subscription_preference_alias(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<BillingPreferenceMutation>,
) -> Response {
    update_subscription_preference(State(state), headers, Json(body)).await
}

pub async fn update_subscription_plan_by_id(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(body): Json<Value>,
) -> Response {
    let mut body = match parse_subscription_plan_mutation(body, Some(id)) {
        Ok(body) => body,
        Err(response) => return response,
    };
    body.id = Some(id);
    let value = serde_json::to_value(body).unwrap_or(Value::Null);
    update_subscription_plan(State(state), headers, Json(value)).await
}

pub async fn patch_subscription_plan_status_by_id(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(body): Json<SubscriptionPlanStatusPatch>,
) -> Response {
    let current_plan = match or_internal(
        AdminReadService
            .get_subscription_plan_view(&state, id)
            .await,
        "subscription plan repository failure",
    ) {
        Ok(plan) => plan,
        Err(response) => return response,
    };
    let Some(current_plan) = current_plan else {
        return super::common::not_found("subscription plan not found").into_response();
    };
    let status = if body.enabled { "active" } else { "disabled" }.to_string();
    let payload = serde_json::to_value(SubscriptionPlanMutation {
        id: Some(id),
        name: current_plan.name,
        subtitle: Some(current_plan.subtitle),
        quota_amount: current_plan.quota_amount,
        price_amount: Some(current_plan.price_amount),
        currency: Some(current_plan.currency),
        duration_unit: Some(current_plan.duration_unit),
        duration_value: Some(current_plan.duration_value),
        custom_seconds: Some(current_plan.custom_seconds),
        sort_order: Some(current_plan.sort_order),
        stripe_price_id: Some(current_plan.stripe_price_id),
        creem_product_id: Some(current_plan.creem_product_id),
        max_purchase_per_user: Some(current_plan.max_purchase_per_user),
        upgrade_group: Some(current_plan.upgrade_group),
        quota_reset_period: Some(current_plan.quota_reset_period),
        quota_reset_custom_seconds: Some(current_plan.quota_reset_custom_seconds),
        status,
    })
    .unwrap_or(Value::Null);
    update_subscription_plan(State(state), headers, Json(payload)).await
}

pub async fn create_user_subscription(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Path(user_id): Path<i64>,
    Json(body): Json<AdminUserSubscriptionCreateRequest>,
) -> Response {
    bind_user_subscription(
        State(state),
        headers,
        Json(UserSubscriptionBindRequest {
            user_id,
            plan_id: body.plan_id,
            cycle: body.cycle,
        }),
    )
    .await
}

pub async fn invalidate_user_subscription(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Path(subscription_id): Path<i64>,
) -> Response {
    let actor = actor_name(&headers);
    let subscription = match or_internal(
        AdminWriteService
            .invalidate_user_subscription(&state, actor, subscription_id)
            .await,
        "subscription repository failure",
    ) {
        Ok(subscription) => subscription,
        Err(response) => return response,
    };
    let subscription = match or_not_found(subscription, "subscription not found") {
        Ok(subscription) => subscription,
        Err(response) => return response,
    };
    ok(serde_json::json!({
        "id": subscription.id,
        "state": "cancelled"
    }))
    .into_response()
}

pub async fn delete_user_subscription(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Path(subscription_id): Path<i64>,
) -> Response {
    let actor = actor_name(&headers);
    let subscription = match or_internal(
        AdminWriteService
            .delete_user_subscription(&state, actor, subscription_id)
            .await,
        "subscription repository failure",
    ) {
        Ok(subscription) => subscription,
        Err(response) => return response,
    };
    let subscription = match or_not_found(subscription, "subscription not found") {
        Ok(subscription) => subscription,
        Err(response) => return response,
    };
    ok(serde_json::json!({
        "id": subscription.id,
        "deleted": true
    }))
    .into_response()
}

fn parse_status(status: &str) -> Option<PlanStatus> {
    match status.to_ascii_lowercase().as_str() {
        "draft" => Some(PlanStatus::Draft),
        "active" => Some(PlanStatus::Active),
        "disabled" => Some(PlanStatus::Disabled),
        _ => None,
    }
}

fn parse_cycle(cycle: &str) -> Option<SubscriptionBillingCycle> {
    match cycle.to_ascii_lowercase().as_str() {
        "daily" => Some(SubscriptionBillingCycle::Daily),
        "weekly" => Some(SubscriptionBillingCycle::Weekly),
        "monthly" => Some(SubscriptionBillingCycle::Monthly),
        "custom" => Some(SubscriptionBillingCycle::Custom),
        _ => None,
    }
}

fn parse_subscription_plan_mutation(
    value: Value,
    id_override: Option<i64>,
) -> Result<SubscriptionPlanMutation, Response> {
    if let Ok(mut body) = serde_json::from_value::<SubscriptionPlanMutation>(value.clone()) {
        if id_override.is_some() {
            body.id = id_override;
        }
        return Ok(body);
    }

    let envelope = serde_json::from_value::<SubscriptionPlanMutationEnvelope>(value)
        .map_err(|_| bad_request("invalid subscription plan payload").into_response())?;
    let Some(plan) = envelope.plan else {
        return Err(bad_request("invalid subscription plan payload").into_response());
    };
    let _ = (&plan.stripe_price_id, &plan.creem_product_id);
    let duration_unit = plan.duration_unit.unwrap_or_else(|| "month".to_string());
    let duration_value = if duration_unit.eq_ignore_ascii_case("custom") {
        Some(
            plan.custom_seconds
                .unwrap_or_else(|| plan.duration_value.unwrap_or(0)),
        )
    } else {
        plan.duration_value
    };
    let status = match plan.enabled {
        Some(true) => "active".to_string(),
        Some(false) => "disabled".to_string(),
        None => "active".to_string(),
    };
    Ok(SubscriptionPlanMutation {
        id: id_override.or(plan.id),
        name: plan.title.unwrap_or_default(),
        subtitle: plan.subtitle,
        quota_amount: plan.total_amount.unwrap_or_default(),
        price_amount: plan.price_amount,
        currency: plan.currency,
        duration_unit: Some(duration_unit),
        duration_value,
        custom_seconds: plan.custom_seconds,
        sort_order: plan.sort_order,
        stripe_price_id: plan.stripe_price_id,
        creem_product_id: plan.creem_product_id,
        max_purchase_per_user: plan.max_purchase_per_user,
        upgrade_group: plan.upgrade_group,
        quota_reset_period: plan.quota_reset_period,
        quota_reset_custom_seconds: plan.quota_reset_custom_seconds,
        status,
    })
}

async fn create_payment_subscription_order(
    state: &AdminState,
    headers: &HeaderMap,
    plan_id: i64,
    payment_method: &str,
) -> Result<AdminSubscriptionOrderRecord, Response> {
    if plan_id <= 0 {
        return Err(bad_request("subscription plan id is required").into_response());
    }
    let session = session_from_headers(headers);
    let user_id = session.as_ref().map(|s| s.actor_id).unwrap_or(1000);
    let username = session
        .as_ref()
        .map(|s| s.username.clone())
        .unwrap_or_else(|| "root".to_string());
    let actor = actor_name(headers);
    AdminWriteService
        .create_subscription_order(
            state,
            actor,
            user_id,
            username,
            plan_id,
            payment_method.to_string(),
        )
        .await
        .map_err(subscription_order_write_error)
}

impl From<AdminSubscriptionPlanView> for SubscriptionPlanItem {
    fn from(value: AdminSubscriptionPlanView) -> Self {
        Self {
            id: value.id,
            name: value.name,
            subtitle: value.subtitle,
            quota_amount: value.quota_amount,
            price_amount: value.price_amount,
            currency: value.currency,
            duration_unit: value.duration_unit,
            duration_value: value.duration_value,
            custom_seconds: value.custom_seconds,
            sort_order: value.sort_order,
            stripe_price_id: value.stripe_price_id,
            creem_product_id: value.creem_product_id,
            max_purchase_per_user: value.max_purchase_per_user,
            upgrade_group: value.upgrade_group,
            quota_reset_period: value.quota_reset_period,
            quota_reset_custom_seconds: value.quota_reset_custom_seconds,
            created_at: value.created_at,
            updated_at: value.updated_at,
            status: value.status,
        }
    }
}

impl From<AdminSubscriptionPlanView> for GoSubscriptionPlanDto {
    fn from(value: AdminSubscriptionPlanView) -> Self {
        let is_custom = value.duration_unit == "custom";
        let custom_seconds = if is_custom { value.custom_seconds } else { 0 };
        Self {
            plan: GoSubscriptionPlanItem {
                id: value.id,
                title: value.name,
                subtitle: value.subtitle,
                price_amount: value.price_amount,
                currency: value.currency,
                duration_unit: value.duration_unit,
                duration_value: value.duration_value,
                custom_seconds,
                enabled: value.status == "active",
                sort_order: value.sort_order,
                stripe_price_id: value.stripe_price_id,
                creem_product_id: value.creem_product_id,
                max_purchase_per_user: value.max_purchase_per_user,
                total_amount: value.quota_amount,
                upgrade_group: value.upgrade_group,
                quota_reset_period: value.quota_reset_period,
                quota_reset_custom_seconds: value.quota_reset_custom_seconds,
                created_at: value.created_at,
                updated_at: value.updated_at,
            },
        }
    }
}

impl SubscriptionPlanItem {
    fn from_domain(value: SubscriptionPlan) -> Self {
        Self {
            id: value.id,
            name: value.name,
            subtitle: value.subtitle,
            quota_amount: value.quota_amount,
            price_amount: value.price_amount,
            currency: value.currency,
            duration_unit: value.duration_unit,
            duration_value: value.duration_value,
            custom_seconds: value.custom_seconds,
            sort_order: value.sort_order,
            stripe_price_id: value.stripe_price_id,
            creem_product_id: value.creem_product_id,
            max_purchase_per_user: value.max_purchase_per_user,
            upgrade_group: value.upgrade_group,
            quota_reset_period: value.quota_reset_period,
            quota_reset_custom_seconds: value.quota_reset_custom_seconds,
            created_at: value.created_at,
            updated_at: value.updated_at,
            status: match value.status {
                PlanStatus::Draft => "draft",
                PlanStatus::Active => "active",
                PlanStatus::Disabled => "disabled",
            },
        }
    }
}

impl From<AdminSubscriptionView> for UserSubscriptionItem {
    fn from(value: AdminSubscriptionView) -> Self {
        Self {
            active: value.active,
            cycle: value.cycle,
            state: value.state,
            amount_total: value.amount_total,
            amount_used: value.amount_used,
            start_time: value.start_time,
            end_time: value.end_time,
            plan: value.plan.into(),
        }
    }
}

impl From<AdminManagedSubscriptionView> for AdminUserSubscriptionItem {
    fn from(value: AdminManagedSubscriptionView) -> Self {
        Self {
            id: value.id,
            user_id: value.user_id,
            username: value.username,
            active: value.active,
            cycle: value.cycle,
            state: value.state,
            amount_total: value.amount_total,
            amount_used: value.amount_used,
            start_time: value.start_time,
            end_time: value.end_time,
            plan: value.plan.into(),
        }
    }
}

impl From<AdminSubscriptionView> for GoSubscriptionSummary {
    fn from(value: AdminSubscriptionView) -> Self {
        Self {
            subscription: GoSubscriptionRecord {
                id: 0,
                user_id: 0,
                plan_id: value.plan.id,
                cycle: value.cycle,
                status: value.state,
                amount_total: value.amount_total,
                amount_used: value.amount_used,
                start_time: value.start_time,
                end_time: value.end_time,
                source: value.source,
            },
        }
    }
}

impl From<AdminManagedSubscriptionView> for GoSubscriptionSummary {
    fn from(value: AdminManagedSubscriptionView) -> Self {
        Self {
            subscription: GoSubscriptionRecord {
                id: value.id,
                user_id: value.user_id,
                plan_id: value.plan.id,
                cycle: value.cycle,
                status: value.state,
                amount_total: value.amount_total,
                amount_used: value.amount_used,
                start_time: value.start_time,
                end_time: value.end_time,
                source: value.source,
            },
        }
    }
}

impl From<AdminSubscriptionOrderView> for SubscriptionOrderItem {
    fn from(value: AdminSubscriptionOrderView) -> Self {
        Self {
            id: value.id,
            user_id: value.user_id,
            username: value.username,
            plan_id: value.plan_id,
            plan_name: value.plan_name,
            money: value.money,
            status: value.status,
            payment_method: value.payment_method,
            trade_no: value.trade_no,
            create_time: value.create_time,
            complete_time: value.complete_time,
            provider_payload: value.provider_payload,
        }
    }
}

impl From<AdminSubscriptionOrderRecord> for SubscriptionOrderItem {
    fn from(value: AdminSubscriptionOrderRecord) -> Self {
        Self {
            id: value.id,
            user_id: value.user_id,
            username: value.username,
            plan_id: value.plan_id,
            plan_name: value.plan_name,
            money: value.money,
            status: value.status,
            payment_method: value.payment_method,
            trade_no: value.trade_no,
            create_time: value.create_time,
            complete_time: value.complete_time,
            provider_payload: value.provider_payload,
        }
    }
}

impl From<AdminSubscriptionReservationView> for SubscriptionReservationItem {
    fn from(value: AdminSubscriptionReservationView) -> Self {
        Self {
            request_id: value.request_id,
            user_id: value.user_id,
            username: value.username,
            user_subscription_id: value.user_subscription_id,
            plan_id: value.plan_id,
            plan_name: value.plan_name,
            amount: value.amount,
            amount_total: value.amount_total,
            amount_used: value.amount_used,
            created_time: value.created_time,
            status: value.status,
            settled_amount: value.settled_amount,
            finalized_time: value.finalized_time,
            anomaly_flags: value.anomaly_flags,
        }
    }
}

fn paginate_orders(
    items: Vec<SubscriptionOrderItem>,
    page: usize,
    page_size: usize,
) -> Vec<SubscriptionOrderItem> {
    let start = page.saturating_mul(page_size);
    items.into_iter().skip(start).take(page_size).collect()
}

fn paginate_reservations(
    items: Vec<SubscriptionReservationItem>,
    page: usize,
    page_size: usize,
) -> Vec<SubscriptionReservationItem> {
    let start = page.saturating_mul(page_size);
    items.into_iter().skip(start).take(page_size).collect()
}

fn summarize_reservations(
    items: &[SubscriptionReservationItem],
) -> SubscriptionReservationSummaryData {
    let counts_by_user = count_reservations_by_user(items);
    let counts_by_plan = count_reservations_by_plan(items);
    let amounts_by_user = sum_reservation_amounts_by_user(items);
    let amounts_by_plan = sum_reservation_amounts_by_plan(items);
    SubscriptionReservationSummaryData {
        total: items.len(),
        counts_by_status: count_reservation_statuses(items),
        amounts_by_status: sum_reservation_amounts(items),
        counts_by_user: counts_by_user.clone(),
        counts_by_plan: counts_by_plan.clone(),
        amounts_by_user: amounts_by_user.clone(),
        amounts_by_plan: amounts_by_plan.clone(),
        counts_by_created_day: count_reservations_by_created_day(items),
        amounts_by_created_day: sum_reservation_amounts_by_created_day(items),
        status_counts_by_created_day: count_statuses_by_created_day(items),
        status_amounts_by_created_day: sum_status_amounts_by_created_day(items),
        counts_by_finalized_day: count_reservations_by_finalized_day(items),
        amounts_by_finalized_day: sum_reservation_amounts_by_finalized_day(items),
        status_counts_by_finalized_day: count_statuses_by_finalized_day(items),
        status_amounts_by_finalized_day: sum_status_amounts_by_finalized_day(items),
        counts_by_anomaly: count_reservation_anomalies(items),
        amounts_by_anomaly: sum_reservation_amounts_by_anomaly(items),
        anomalous_total: count_anomalous_reservations(items),
        top_users: build_rank_items(&counts_by_user, &amounts_by_user),
        top_plans: build_rank_items(&counts_by_plan, &amounts_by_plan),
        timeline: build_reservation_timeline(items),
        total_amount: items.iter().map(|item| item.amount).sum(),
        settled_amount_total: items
            .iter()
            .map(|item| item.settled_amount.unwrap_or(0))
            .sum(),
        oldest_created_time: items.iter().map(|item| item.created_time).min(),
        newest_created_time: items.iter().map(|item| item.created_time).max(),
        oldest_finalized_time: items.iter().filter_map(|item| item.finalized_time).min(),
        newest_finalized_time: items.iter().filter_map(|item| item.finalized_time).max(),
    }
}

fn build_rank_items(
    counts: &BTreeMap<String, usize>,
    amounts: &BTreeMap<String, i64>,
) -> Vec<ReservationSummaryRankItem> {
    let mut items = counts
        .iter()
        .map(|(key, count)| ReservationSummaryRankItem {
            key: key.clone(),
            count: *count,
            amount: *amounts.get(key).unwrap_or(&0),
        })
        .collect::<Vec<_>>();
    items.sort_by(|left, right| {
        right
            .amount
            .cmp(&left.amount)
            .then_with(|| right.count.cmp(&left.count))
            .then_with(|| left.key.cmp(&right.key))
    });
    items
}

fn build_reservation_timeline(
    items: &[SubscriptionReservationItem],
) -> Vec<SubscriptionReservationTimelineItem> {
    let mut created_counts = BTreeMap::<String, usize>::new();
    let mut created_amounts = BTreeMap::<String, i64>::new();
    let mut finalized_counts = BTreeMap::<String, usize>::new();
    let mut finalized_amounts = BTreeMap::<String, i64>::new();

    for item in items {
        let created_bucket = reservation_day_bucket(item.created_time);
        *created_counts.entry(created_bucket.clone()).or_insert(0) += 1;
        *created_amounts.entry(created_bucket).or_insert(0) += item.amount;
        if let Some(finalized_time) = item.finalized_time {
            let finalized_bucket = reservation_day_bucket(finalized_time);
            *finalized_counts
                .entry(finalized_bucket.clone())
                .or_insert(0) += 1;
            *finalized_amounts.entry(finalized_bucket).or_insert(0) += item.amount;
        }
    }

    let mut timeline = BTreeMap::<String, SubscriptionReservationTimelineItem>::new();
    for (bucket, count) in created_counts {
        let entry =
            timeline
                .entry(bucket.clone())
                .or_insert_with(|| SubscriptionReservationTimelineItem {
                    bucket: bucket.clone(),
                    created_count: 0,
                    created_amount: 0,
                    finalized_count: 0,
                    finalized_amount: 0,
                });
        entry.created_count = count;
        entry.created_amount = *created_amounts.get(&bucket).unwrap_or(&0);
    }
    for (bucket, count) in finalized_counts {
        let entry =
            timeline
                .entry(bucket.clone())
                .or_insert_with(|| SubscriptionReservationTimelineItem {
                    bucket: bucket.clone(),
                    created_count: 0,
                    created_amount: 0,
                    finalized_count: 0,
                    finalized_amount: 0,
                });
        entry.finalized_count = count;
        entry.finalized_amount = *finalized_amounts.get(&bucket).unwrap_or(&0);
    }

    timeline.into_values().collect()
}

fn count_reservation_statuses(items: &[SubscriptionReservationItem]) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for item in items {
        *counts.entry(item.status.clone()).or_insert(0) += 1;
    }
    counts
}

fn count_reservation_anomalies(items: &[SubscriptionReservationItem]) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for item in items {
        for anomaly in &item.anomaly_flags {
            *counts.entry(anomaly.clone()).or_insert(0) += 1;
        }
    }
    counts
}

fn sum_reservation_amounts_by_anomaly(
    items: &[SubscriptionReservationItem],
) -> BTreeMap<String, i64> {
    let mut amounts = BTreeMap::new();
    for item in items {
        for anomaly in &item.anomaly_flags {
            *amounts.entry(anomaly.clone()).or_insert(0) += item.amount;
        }
    }
    amounts
}

fn count_anomalous_reservations(items: &[SubscriptionReservationItem]) -> usize {
    items
        .iter()
        .filter(|item| !item.anomaly_flags.is_empty())
        .count()
}

fn sum_reservation_amounts(items: &[SubscriptionReservationItem]) -> BTreeMap<String, i64> {
    let mut amounts = BTreeMap::new();
    for item in items {
        *amounts.entry(item.status.clone()).or_insert(0) += item.amount;
    }
    amounts
}

fn count_reservations_by_user(items: &[SubscriptionReservationItem]) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for item in items {
        *counts.entry(item.username.clone()).or_insert(0) += 1;
    }
    counts
}

fn count_reservations_by_plan(items: &[SubscriptionReservationItem]) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for item in items {
        *counts.entry(item.plan_name.clone()).or_insert(0) += 1;
    }
    counts
}

fn sum_reservation_amounts_by_user(items: &[SubscriptionReservationItem]) -> BTreeMap<String, i64> {
    let mut amounts = BTreeMap::new();
    for item in items {
        *amounts.entry(item.username.clone()).or_insert(0) += item.amount;
    }
    amounts
}

fn sum_reservation_amounts_by_plan(items: &[SubscriptionReservationItem]) -> BTreeMap<String, i64> {
    let mut amounts = BTreeMap::new();
    for item in items {
        *amounts.entry(item.plan_name.clone()).or_insert(0) += item.amount;
    }
    amounts
}

fn count_reservations_by_created_day(
    items: &[SubscriptionReservationItem],
) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for item in items {
        let bucket = reservation_day_bucket(item.created_time);
        *counts.entry(bucket).or_insert(0) += 1;
    }
    counts
}

fn sum_reservation_amounts_by_created_day(
    items: &[SubscriptionReservationItem],
) -> BTreeMap<String, i64> {
    let mut amounts = BTreeMap::new();
    for item in items {
        let bucket = reservation_day_bucket(item.created_time);
        *amounts.entry(bucket).or_insert(0) += item.amount;
    }
    amounts
}

fn count_statuses_by_created_day(
    items: &[SubscriptionReservationItem],
) -> BTreeMap<String, BTreeMap<String, usize>> {
    let mut counts = BTreeMap::new();
    for item in items {
        let bucket = reservation_day_bucket(item.created_time);
        let status_counts = counts.entry(bucket).or_insert_with(BTreeMap::new);
        *status_counts.entry(item.status.clone()).or_insert(0) += 1;
    }
    counts
}

fn sum_status_amounts_by_created_day(
    items: &[SubscriptionReservationItem],
) -> BTreeMap<String, BTreeMap<String, i64>> {
    let mut amounts = BTreeMap::new();
    for item in items {
        let bucket = reservation_day_bucket(item.created_time);
        let status_amounts = amounts.entry(bucket).or_insert_with(BTreeMap::new);
        *status_amounts.entry(item.status.clone()).or_insert(0) += item.amount;
    }
    amounts
}

fn reservation_day_bucket(timestamp: i64) -> String {
    const DAY_SECONDS: i64 = 24 * 60 * 60;
    ((timestamp / DAY_SECONDS) * DAY_SECONDS).to_string()
}

fn count_reservations_by_finalized_day(
    items: &[SubscriptionReservationItem],
) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for item in items {
        if let Some(finalized_time) = item.finalized_time {
            let bucket = reservation_day_bucket(finalized_time);
            *counts.entry(bucket).or_insert(0) += 1;
        }
    }
    counts
}

fn sum_reservation_amounts_by_finalized_day(
    items: &[SubscriptionReservationItem],
) -> BTreeMap<String, i64> {
    let mut amounts = BTreeMap::new();
    for item in items {
        if let Some(finalized_time) = item.finalized_time {
            let bucket = reservation_day_bucket(finalized_time);
            *amounts.entry(bucket).or_insert(0) += item.amount;
        }
    }
    amounts
}

fn count_statuses_by_finalized_day(
    items: &[SubscriptionReservationItem],
) -> BTreeMap<String, BTreeMap<String, usize>> {
    let mut counts = BTreeMap::new();
    for item in items {
        if let Some(finalized_time) = item.finalized_time {
            let bucket = reservation_day_bucket(finalized_time);
            let status_counts = counts.entry(bucket).or_insert_with(BTreeMap::new);
            *status_counts.entry(item.status.clone()).or_insert(0) += 1;
        }
    }
    counts
}

fn sum_status_amounts_by_finalized_day(
    items: &[SubscriptionReservationItem],
) -> BTreeMap<String, BTreeMap<String, i64>> {
    let mut amounts = BTreeMap::new();
    for item in items {
        if let Some(finalized_time) = item.finalized_time {
            let bucket = reservation_day_bucket(finalized_time);
            let status_amounts = amounts.entry(bucket).or_insert_with(BTreeMap::new);
            *status_amounts.entry(item.status.clone()).or_insert(0) += item.amount;
        }
    }
    amounts
}
