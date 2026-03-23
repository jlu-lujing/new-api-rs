use crate::AdminState;
use crate::admin_service::AdminWriteService;
use axum::{
    Json,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::Value;

pub async fn stripe_webhook(State(state): State<AdminState>, Json(body): Json<Value>) -> Response {
    process_webhook(state, "stripe-webhook", body).await
}

pub async fn creem_webhook(State(state): State<AdminState>, Json(body): Json<Value>) -> Response {
    process_webhook(state, "creem-webhook", body).await
}

pub async fn waffo_webhook(State(state): State<AdminState>, Json(body): Json<Value>) -> Response {
    process_webhook(state, "waffo-webhook", body).await
}

async fn process_webhook(state: AdminState, actor: &str, body: Value) -> Response {
    let Some(trade_no) = extract_trade_no(&body) else {
        return StatusCode::OK.into_response();
    };
    let status = extract_status(&body);
    let provider_payload = serde_json::to_string(&body).ok();
    let actor = actor.to_string();
    match status {
        WebhookStatus::Success => {
            if let Ok(Some(_)) = AdminWriteService
                .complete_topup(&state, actor.clone(), trade_no.as_str())
                .await
            {
                return StatusCode::OK.into_response();
            }
            if let Ok(Some(_)) = AdminWriteService
                .complete_subscription_order(&state, actor, trade_no.as_str(), provider_payload)
                .await
            {
                return StatusCode::OK.into_response();
            }
            StatusCode::OK.into_response()
        }
        WebhookStatus::Failure => {
            if let Ok(Some(_)) = AdminWriteService
                .fail_topup(&state, actor.clone(), trade_no.as_str())
                .await
            {
                return StatusCode::OK.into_response();
            }
            if let Ok(Some(_)) = AdminWriteService
                .fail_subscription_order(&state, actor, trade_no.as_str(), provider_payload)
                .await
            {
                return StatusCode::OK.into_response();
            }
            StatusCode::OK.into_response()
        }
        WebhookStatus::Ignored => StatusCode::OK.into_response(),
    }
}

#[derive(Debug, Clone, Copy)]
enum WebhookStatus {
    Success,
    Failure,
    Ignored,
}

fn extract_trade_no(body: &Value) -> Option<String> {
    for pointer in [
        "/data/object/client_reference_id",
        "/data/object/metadata/request_id",
        "/object/request_id",
        "/object/metadata/request_id",
        "/object/order/id",
        "/object/order/merchant_order_id",
        "/merchant_order_id",
        "/trade_no",
        "/out_trade_no",
        "/request_id",
        "/order_id",
    ] {
        if let Some(value) = body.pointer(pointer).and_then(Value::as_str) {
            let value = value.trim();
            if !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }
    None
}

fn extract_status(body: &Value) -> WebhookStatus {
    let event_type = string_at(body, &["/type", "/eventType", "/event_type"]);
    let status = string_at(
        body,
        &[
            "/data/object/status",
            "/object/status",
            "/object/order/status",
            "/status",
            "/trade_status",
        ],
    );

    let event_type = event_type.unwrap_or_default().to_ascii_lowercase();
    let status = status.unwrap_or_default().to_ascii_lowercase();

    if matches!(
        event_type.as_str(),
        "checkout.session.completed"
            | "payment.succeeded"
            | "checkout.completed"
            | "order.paid"
            | "transaction.paid"
    ) || matches!(
        status.as_str(),
        "complete" | "completed" | "success" | "succeeded" | "paid" | "trade_success"
    ) {
        return WebhookStatus::Success;
    }

    if matches!(
        event_type.as_str(),
        "checkout.session.expired"
            | "checkout.failed"
            | "payment.failed"
            | "order.failed"
            | "order.expired"
            | "transaction.failed"
    ) || matches!(
        status.as_str(),
        "expired" | "failed" | "fail" | "closed" | "cancelled" | "canceled" | "trade_closed"
    ) {
        return WebhookStatus::Failure;
    }

    WebhookStatus::Ignored
}

fn string_at<'a>(body: &'a Value, pointers: &[&str]) -> Option<&'a str> {
    for pointer in pointers {
        if let Some(value) = body.pointer(pointer).and_then(Value::as_str) {
            return Some(value);
        }
    }
    None
}
