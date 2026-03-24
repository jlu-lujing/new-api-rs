use super::auth::session_from_headers;
use crate::AdminState;
use crate::admin_service::{
    AdminReadService, AdminTopUpInfoView, AdminTopUpPayMethodView, AdminTopUpView,
    AdminWriteService,
};
use crate::repository::AdminTopUpRecord;
use axum::{
    Json,
    body::Bytes,
    extract::{Path, Query, State},
    http::HeaderMap,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::common::{ApiEnvelope, actor_name, bad_request, created, ok, or_internal, or_not_found};

#[derive(Debug, Clone, Serialize)]
pub(crate) struct TopUpItem {
    id: i64,
    user_id: i64,
    username: String,
    amount: i64,
    money: f64,
    status: String,
    payment_method: String,
    trade_no: String,
    create_time: i64,
    complete_time: Option<i64>,
}

#[derive(Debug, Serialize)]
pub(crate) struct TopUpListData {
    items: Vec<TopUpItem>,
    total: usize,
    page: usize,
    page_size: usize,
}

#[derive(Debug, Serialize)]
pub(crate) struct TopUpInfoData {
    enable_online_topup: bool,
    enable_stripe_topup: bool,
    enable_creem_topup: bool,
    enable_waffo_topup: bool,
    min_topup: i64,
    stripe_min_topup: i64,
    waffo_min_topup: i64,
    supported_methods: Vec<String>,
    amount_options: Vec<i64>,
    discount: std::collections::BTreeMap<i64, f64>,
    pay_methods: Vec<TopUpPayMethodItem>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct TopUpPayMethodItem {
    name: String,
    #[serde(rename = "type")]
    method_type: String,
    color: String,
    min_topup: i64,
}

#[derive(Debug, Deserialize)]
pub(crate) struct TopUpCreateRequest {
    amount: i64,
    payment_method: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct TopUpAmountRequest {
    amount: f64,
}

#[derive(Debug, Deserialize)]
pub(crate) struct TopUpCreemRequest {
    product_id: String,
    payment_method: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct TopUpHistoryQuery {
    status: Option<String>,
    keyword: Option<String>,
    page: Option<usize>,
    page_size: Option<usize>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct TopUpCompleteRequest {
    trade_no: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct TopUpCallbackRequest {
    trade_no: String,
    status: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct WaffoPayRequest {
    amount: i64,
    #[serde(default)]
    pay_method_index: Option<i64>,
    #[serde(default)]
    pay_method_type: Option<String>,
    #[serde(default)]
    pay_method_name: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct EpayNotifyParams {
    #[serde(default)]
    trade_no: String,
    #[serde(default)]
    out_trade_no: String,
    #[serde(default)]
    status: String,
    #[serde(default)]
    trade_status: String,
}

pub async fn user_topup_info(State(state): State<AdminState>) -> Response {
    let info = match or_internal(
        AdminReadService.topup_info_view(&state).await,
        "topup option repository failure",
    ) {
        Ok(info) => info,
        Err(response) => return response,
    };
    ok(TopUpInfoData::from(info)).into_response()
}

pub async fn user_topup_history(
    State(state): State<AdminState>,
    headers: HeaderMap,
    axum::extract::Query(query): axum::extract::Query<TopUpHistoryQuery>,
) -> Response {
    let page = query.page.unwrap_or(0);
    let page_size = query.page_size.unwrap_or(20).max(1);
    let user_id = session_from_headers(&headers)
        .map(|session| session.actor_id)
        .unwrap_or(1000);
    let items = match or_internal(
        AdminReadService
            .user_topup_views_filtered(
                &state,
                user_id,
                query.status.as_deref(),
                query.keyword.as_deref(),
            )
            .await,
        "topup repository failure",
    ) {
        Ok(items) => items.into_iter().map(TopUpItem::from).collect::<Vec<_>>(),
        Err(response) => return response,
    };
    let total = items.len();
    let items = paginate(items, page, page_size);
    ok(TopUpListData {
        total,
        page,
        page_size,
        items,
    })
    .into_response()
}

pub async fn admin_topup_history(
    State(state): State<AdminState>,
    axum::extract::Query(query): axum::extract::Query<TopUpHistoryQuery>,
) -> Response {
    let page = query.page.unwrap_or(0);
    let page_size = query.page_size.unwrap_or(20).max(1);
    let items = match or_internal(
        AdminReadService
            .all_topup_views_filtered(&state, query.keyword.as_deref())
            .await,
        "topup repository failure",
    ) {
        Ok(items) => items.into_iter().map(TopUpItem::from).collect::<Vec<_>>(),
        Err(response) => return response,
    };
    let total = items.len();
    let items = paginate(items, page, page_size);
    ok(TopUpListData {
        total,
        page,
        page_size,
        items,
    })
    .into_response()
}

pub async fn admin_topup_detail(
    State(state): State<AdminState>,
    Path(trade_no): Path<String>,
) -> Response {
    let item = match or_internal(
        AdminReadService.get_topup_view(&state, &trade_no).await,
        "topup repository failure",
    ) {
        Ok(item) => item.map(TopUpItem::from),
        Err(response) => return response,
    };
    let item = match or_not_found(item, "topup not found") {
        Ok(item) => item,
        Err(response) => return response,
    };
    ok(item).into_response()
}

pub async fn create_topup(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<TopUpCreateRequest>,
) -> Response {
    if body.amount <= 0 {
        return bad_request("topup amount must be > 0").into_response();
    }
    let session = session_from_headers(&headers);
    let user_id = session.as_ref().map(|s| s.actor_id).unwrap_or(1000);
    let username = session
        .as_ref()
        .map(|s| s.username.clone())
        .unwrap_or_else(|| "root".to_string());
    let record = match or_internal(
        AdminWriteService
            .create_topup(&state, user_id, username, body.amount, body.payment_method)
            .await,
        "topup repository failure",
    ) {
        Ok(record) => record,
        Err(response) => return response,
    };
    created("created", TopUpItem::from(record)).into_response()
}

pub async fn request_topup_amount(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<TopUpAmountRequest>,
) -> Response {
    topup_amount_response(&state, &headers, body.amount, "epay").await
}

pub async fn request_topup_stripe_amount(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<TopUpAmountRequest>,
) -> Response {
    topup_amount_response(&state, &headers, body.amount, "stripe").await
}

pub async fn request_topup_pay(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<TopUpCreateRequest>,
) -> Response {
    let method = if body.payment_method.trim().is_empty() {
        "epay".to_string()
    } else {
        body.payment_method
    };
    let payment = match create_payment_topup(&state, &headers, body.amount, method).await {
        Ok(payment) => payment,
        Err(response) => return response,
    };
    Json(json!({
        "success": true,
        "message": "success",
        "data": {
            "trade_no": payment.trade_no,
            "payment_method": payment.payment_method,
            "amount": payment.amount,
            "money": format!("{:.2}", payment.money),
        },
        "url": format!("https://pay.local/{}/checkout", payment.payment_method)
    }))
    .into_response()
}

pub async fn request_topup_stripe_pay(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<TopUpCreateRequest>,
) -> Response {
    let payment =
        match create_payment_topup(&state, &headers, body.amount, "stripe".to_string()).await {
            Ok(payment) => payment,
            Err(response) => return response,
        };
    Json(json!({
        "success": true,
        "message": "success",
        "data": {
            "pay_link": format!("https://pay.local/stripe/{}", payment.trade_no),
            "trade_no": payment.trade_no,
        }
    }))
    .into_response()
}

pub async fn request_topup_creem_pay(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<TopUpCreemRequest>,
) -> Response {
    if body.product_id.trim().is_empty() {
        return bad_request("product_id is required").into_response();
    }
    let amount = match body.product_id.as_str() {
        "starter" => 100,
        "growth" => 500,
        _ => 200,
    };
    let payment_method = body
        .payment_method
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "creem".to_string());
    let payment = match create_payment_topup(&state, &headers, amount, payment_method).await {
        Ok(payment) => payment,
        Err(response) => return response,
    };
    Json(json!({
        "success": true,
        "message": "success",
        "data": {
            "checkout_url": format!("https://pay.local/creem/{}", payment.trade_no),
            "order_id": payment.trade_no,
            "product_id": body.product_id,
        }
    }))
    .into_response()
}

pub async fn request_topup_waffo_pay(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<WaffoPayRequest>,
) -> Response {
    if body.amount <= 0 {
        return Json(json!({
            "success": false,
            "message": "error",
            "data": "参数错误"
        }))
        .into_response();
    }
    let info = match or_internal(
        AdminReadService.topup_info_view(&state).await,
        "topup option repository failure",
    ) {
        Ok(info) => info,
        Err(response) => return response,
    };
    if !info.enable_waffo_topup {
        return Json(json!({
            "success": false,
            "message": "error",
            "data": "Waffo 支付未启用"
        }))
        .into_response();
    }
    if body.amount < info.waffo_min_topup {
        return Json(json!({
            "success": false,
            "message": "error",
            "data": format!("充值数量不能小于 {}", info.waffo_min_topup)
        }))
        .into_response();
    }
    let payment =
        match create_payment_topup(&state, &headers, body.amount, "waffo".to_string()).await {
            Ok(payment) => payment,
            Err(response) => return response,
        };
    let payment_method_label = body
        .pay_method_name
        .or(body.pay_method_type)
        .unwrap_or_else(|| {
            body.pay_method_index
                .map(|index| format!("method-{index}"))
                .unwrap_or_else(|| "auto".to_string())
        });
    Json(json!({
        "success": true,
        "message": "success",
        "data": {
            "payment_url": format!("https://pay.local/waffo/{}", payment.trade_no),
            "trade_no": payment.trade_no,
            "payment_method": payment_method_label,
        }
    }))
    .into_response()
}

pub async fn admin_complete_topup(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<TopUpCompleteRequest>,
) -> Response {
    if body.trade_no.trim().is_empty() {
        return bad_request("trade_no is required").into_response();
    }
    let record = match or_internal(
        AdminWriteService
            .complete_topup(&state, actor_name(&headers), &body.trade_no)
            .await,
        "topup repository failure",
    ) {
        Ok(record) => record,
        Err(response) => return response,
    };
    let record = match or_not_found(record, "topup not found") {
        Ok(record) => record,
        Err(response) => return response,
    };
    (
        StatusCode::OK,
        Json(ApiEnvelope::with_message(
            "completed",
            TopUpItem::from(record),
        )),
    )
        .into_response()
}

pub async fn topup_callback(
    State(state): State<AdminState>,
    Json(body): Json<TopUpCallbackRequest>,
) -> Response {
    if body.trade_no.trim().is_empty() {
        return bad_request("trade_no is required").into_response();
    }
    match body.status.to_ascii_lowercase().as_str() {
        "success" => {
            let record = match or_internal(
                AdminWriteService
                    .complete_topup(&state, "payment-callback".into(), &body.trade_no)
                    .await,
                "topup repository failure",
            ) {
                Ok(record) => record,
                Err(response) => return response,
            };
            let record = match or_not_found(record, "topup not found") {
                Ok(record) => record,
                Err(response) => return response,
            };
            ok(TopUpItem::from(record)).into_response()
        }
        "pending" => ok(serde_json::json!({
            "trade_no": body.trade_no,
            "status": "pending"
        }))
        .into_response(),
        "failed" => {
            let record = match or_internal(
                AdminWriteService
                    .fail_topup(&state, "payment-callback".into(), &body.trade_no)
                    .await,
                "topup repository failure",
            ) {
                Ok(record) => record,
                Err(response) => return response,
            };
            let record = match or_not_found(record, "topup not found") {
                Ok(record) => record,
                Err(response) => return response,
            };
            ok(TopUpItem::from(record)).into_response()
        }
        _ => bad_request("invalid callback status").into_response(),
    }
}

pub async fn epay_notify_get(
    State(state): State<AdminState>,
    Query(query): Query<EpayNotifyParams>,
) -> Response {
    epay_notify_response(state, query).await
}

pub async fn epay_notify_post(State(state): State<AdminState>, body: Bytes) -> Response {
    let parsed = parse_epay_notify_form(&body);
    epay_notify_response(state, parsed).await
}

async fn topup_amount_response(
    state: &AdminState,
    headers: &HeaderMap,
    amount: f64,
    payment_method: &str,
) -> Response {
    if amount <= 0.0 {
        return bad_request("amount is required").into_response();
    }
    let info = match or_internal(
        AdminReadService.topup_info_view(state).await,
        "topup option repository failure",
    ) {
        Ok(info) => info,
        Err(response) => return response,
    };
    let min_topup = match payment_method {
        "stripe" => info.stripe_min_topup as f64,
        "waffo" => info.waffo_min_topup as f64,
        _ => info.min_topup as f64,
    };
    if amount < min_topup {
        return Json(json!({
            "success": false,
            "message": "error",
            "data": format!("充值数量不能小于 {}", min_topup as i64)
        }))
        .into_response();
    }
    let user_id = session_from_headers(headers)
        .map(|session| session.actor_id)
        .unwrap_or(1000);
    let group = state
        .user_repo
        .find_default_group(user_id)
        .await
        .unwrap_or(None)
        .unwrap_or_else(|| "default".to_string());
    let money = compute_preview_money(amount, &group, payment_method, &info.discount);
    if money <= 0.01 {
        return Json(json!({
            "success": false,
            "message": "error",
            "data": "充值金额过低"
        }))
        .into_response();
    }
    Json(json!({
        "success": true,
        "message": "success",
        "data": format!("{money:.2}")
    }))
    .into_response()
}

async fn create_payment_topup(
    state: &AdminState,
    headers: &HeaderMap,
    amount: i64,
    payment_method: String,
) -> Result<AdminTopUpRecord, Response> {
    if amount <= 0 {
        return Err(bad_request("topup amount must be > 0").into_response());
    }
    let session = session_from_headers(headers);
    let user_id = session.as_ref().map(|s| s.actor_id).unwrap_or(1000);
    let username = session
        .as_ref()
        .map(|s| s.username.clone())
        .unwrap_or_else(|| "root".to_string());
    or_internal(
        AdminWriteService
            .create_topup(state, user_id, username, amount, payment_method)
            .await,
        "topup repository failure",
    )
}

async fn epay_notify_response(state: AdminState, params: EpayNotifyParams) -> Response {
    let trade_no = if params.trade_no.trim().is_empty() {
        params.out_trade_no.trim().to_string()
    } else {
        params.trade_no.trim().to_string()
    };
    if trade_no.is_empty() {
        return (StatusCode::OK, "fail").into_response();
    }
    let status = if params.status.trim().is_empty() {
        params.trade_status.trim().to_string()
    } else {
        params.status.trim().to_string()
    };
    let normalized = status.to_ascii_lowercase();
    let result = match normalized.as_str() {
        "" | "success" | "trade_success" => AdminWriteService
            .complete_topup(&state, "epay-notify".into(), &trade_no)
            .await
            .ok()
            .flatten()
            .is_some(),
        "failed" | "fail" | "closed" | "trade_closed" => AdminWriteService
            .fail_topup(&state, "epay-notify".into(), &trade_no)
            .await
            .ok()
            .flatten()
            .is_some(),
        _ => false,
    };
    if result {
        (StatusCode::OK, "success").into_response()
    } else {
        (StatusCode::OK, "fail").into_response()
    }
}

fn parse_epay_notify_form(body: &Bytes) -> EpayNotifyParams {
    let body = String::from_utf8_lossy(body);
    let mut params = EpayNotifyParams {
        trade_no: String::new(),
        out_trade_no: String::new(),
        status: String::new(),
        trade_status: String::new(),
    };
    for pair in body.split('&') {
        let mut parts = pair.splitn(2, '=');
        let key = parts.next().unwrap_or_default().trim();
        let value = parts.next().unwrap_or_default().replace('+', " ");
        let value = percent_decode(&value);
        match key {
            "trade_no" => params.trade_no = value,
            "out_trade_no" => params.out_trade_no = value,
            "status" => params.status = value,
            "trade_status" => params.trade_status = value,
            _ => {}
        }
    }
    params
}

fn percent_decode(value: &str) -> String {
    let mut bytes = Vec::with_capacity(value.len());
    let input = value.as_bytes();
    let mut index = 0;
    while index < input.len() {
        if input[index] == b'%' && index + 2 < input.len() {
            let hex = &value[index + 1..index + 3];
            if let Ok(decoded) = u8::from_str_radix(hex, 16) {
                bytes.push(decoded);
                index += 3;
                continue;
            }
        }
        bytes.push(input[index]);
        index += 1;
    }
    String::from_utf8(bytes).unwrap_or_default()
}

fn compute_preview_money(
    amount: f64,
    group: &str,
    payment_method: &str,
    discount_map: &std::collections::BTreeMap<i64, f64>,
) -> f64 {
    let base_price = match payment_method {
        "stripe" => 8.0,
        "codex" => 6.5,
        _ => 7.3,
    };
    let group_ratio = match group {
        "fallback" => 1.15,
        "vip" => 0.9,
        _ => 1.0,
    };
    let discount_key = amount.round() as i64;
    let discount = discount_map.get(&discount_key).copied().unwrap_or(1.0);
    (amount * base_price / 100.0) * group_ratio * discount
}

impl From<AdminTopUpView> for TopUpItem {
    fn from(value: AdminTopUpView) -> Self {
        Self {
            id: value.id,
            user_id: value.user_id,
            username: value.username,
            amount: value.amount,
            money: value.money,
            status: value.status,
            payment_method: value.payment_method,
            trade_no: value.trade_no,
            create_time: value.create_time,
            complete_time: value.complete_time,
        }
    }
}

impl From<AdminTopUpRecord> for TopUpItem {
    fn from(value: AdminTopUpRecord) -> Self {
        Self {
            id: value.id,
            user_id: value.user_id,
            username: value.username,
            amount: value.amount,
            money: value.money,
            status: value.status,
            payment_method: value.payment_method,
            trade_no: value.trade_no,
            create_time: value.create_time,
            complete_time: value.complete_time,
        }
    }
}

impl From<AdminTopUpInfoView> for TopUpInfoData {
    fn from(value: AdminTopUpInfoView) -> Self {
        Self {
            enable_online_topup: value.enable_online_topup,
            enable_stripe_topup: value.enable_stripe_topup,
            enable_creem_topup: value.enable_creem_topup,
            enable_waffo_topup: value.enable_waffo_topup,
            min_topup: value.min_topup,
            stripe_min_topup: value.stripe_min_topup,
            waffo_min_topup: value.waffo_min_topup,
            supported_methods: value.supported_methods,
            amount_options: value.amount_options,
            discount: value.discount,
            pay_methods: value
                .pay_methods
                .into_iter()
                .map(TopUpPayMethodItem::from)
                .collect(),
        }
    }
}

impl From<AdminTopUpPayMethodView> for TopUpPayMethodItem {
    fn from(value: AdminTopUpPayMethodView) -> Self {
        Self {
            name: value.name,
            method_type: value.method_type,
            color: value.color,
            min_topup: value.min_topup,
        }
    }
}

fn paginate(items: Vec<TopUpItem>, page: usize, page_size: usize) -> Vec<TopUpItem> {
    let start = page.saturating_mul(page_size);
    items.into_iter().skip(start).take(page_size).collect()
}
