use crate::RelayRouteState;
use axum::{
    extract::{Query, State},
    response::Response,
};
use kernel::BillingContext;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Debug, Deserialize)]
pub struct BillingDebugQuery {
    actor_id: Option<i64>,
    token_id: Option<i64>,
    request_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct BillingDebugEvent {
    action: String,
    actor_id: i64,
    request_key: String,
    source: String,
    amount: i64,
    raw: String,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct BillingDebugRequestSummary {
    request_key: String,
    event_count: usize,
    actors: Vec<i64>,
    sources: Vec<String>,
    action_counts: BTreeMap<String, usize>,
    consume_amount: i64,
    refund_amount: i64,
    net_amount: i64,
    terminal_state: &'static str,
}

#[derive(Debug, Serialize)]
pub struct BillingDebugData {
    request_key: Option<String>,
    billing_events: Vec<String>,
    filtered_events: Vec<BillingDebugEvent>,
    request_summary: Option<BillingDebugRequestSummary>,
    request_snapshot: Option<Value>,
    inferred_request_snapshot: Option<Value>,
    recent_request_keys: Vec<String>,
    actor_id: Option<i64>,
    actor_quota: Option<i64>,
    token_id: Option<i64>,
    token_quota: Option<i64>,
}

fn parse_billing_event(raw: &str) -> Option<BillingDebugEvent> {
    let mut parts = raw.splitn(5, ':');
    let action = parts.next()?.to_string();
    let actor_id = parts.next()?.parse::<i64>().ok()?;
    let request_key = parts.next()?.to_string();
    let source = parts.next()?.to_string();
    let amount = parts.next()?.parse::<i64>().ok()?;
    Some(BillingDebugEvent {
        action,
        actor_id,
        request_key,
        source,
        amount,
        raw: raw.to_string(),
    })
}

fn summarize_request(events: &[BillingDebugEvent]) -> Option<BillingDebugRequestSummary> {
    let first = events.first()?;
    let mut actors = Vec::new();
    let mut sources = Vec::new();
    let mut action_counts = BTreeMap::new();
    let mut consume_amount = 0_i64;
    let mut refund_amount = 0_i64;

    for event in events {
        if !actors.contains(&event.actor_id) {
            actors.push(event.actor_id);
        }
        if !sources.iter().any(|source| source == &event.source) {
            sources.push(event.source.clone());
        }
        *action_counts.entry(event.action.clone()).or_insert(0) += 1;
        match event.action.as_str() {
            "consume" => consume_amount += event.amount,
            "refund" => refund_amount += event.amount,
            _ => {}
        }
    }

    let terminal_state = if action_counts.contains_key("refund") {
        "refunded"
    } else if action_counts.contains_key("consume") {
        "consumed"
    } else {
        "unknown"
    };

    Some(BillingDebugRequestSummary {
        request_key: first.request_key.clone(),
        event_count: events.len(),
        actors,
        sources,
        action_counts,
        consume_amount,
        refund_amount,
        net_amount: consume_amount - refund_amount,
        terminal_state,
    })
}

fn infer_request_snapshot(events: &[BillingDebugEvent]) -> Option<Value> {
    let summary = summarize_request(events)?;
    let first = events.first()?;
    let billing = BillingContext {
        funding_source: Some(first.source.clone()),
        request_key: Some(summary.request_key),
        reserved_amount: Some(events.first()?.amount),
        settled_amount: match summary.terminal_state {
            "consumed" => Some(summary.consume_amount),
            "refunded" => Some((summary.consume_amount - summary.refund_amount).max(0)),
            _ => None,
        },
        state: Some(summary.terminal_state.to_string()),
        terminal: Some(summary.terminal_state != "unknown"),
        ..BillingContext::default()
    };
    Some(super::support::billing_snapshot_value(&billing))
}

fn formal_request_snapshot_value(snapshot: &crate::RelayRequestBillingSnapshot) -> Value {
    serde_json::json!({
        "actor_id": snapshot.actor_id,
        "actor_quota": snapshot.actor_quota,
        "token_id": snapshot.token_id,
        "token_quota": snapshot.token_quota,
        "channel_id": snapshot.channel_id,
        "channel_name": snapshot.channel_name,
        "attempt_count": snapshot.attempt_count,
        "status_code": snapshot.status_code,
        "last_error": snapshot.last_error,
        "billing": super::support::billing_snapshot_value(&snapshot.billing),
    })
}

pub async fn billing_debug(
    State(state): State<RelayRouteState>,
    Query(query): Query<BillingDebugQuery>,
) -> Response {
    let actor_quota = match query.actor_id {
        Some(actor_id) => Some(state.billing_store.current_user_quota_value(actor_id).await),
        None => None,
    };
    let token_quota = match query.token_id {
        Some(token_id) => Some(
            state
                .billing_store
                .current_token_quota_value(token_id)
                .await,
        ),
        None => None,
    };
    let billing_events = state.billing_store.snapshot_billing_events().await;
    let mut parsed_events = billing_events
        .iter()
        .filter_map(|event| parse_billing_event(event))
        .collect::<Vec<_>>();
    if let Some(request_key) = query.request_key.as_deref() {
        parsed_events.retain(|event| event.request_key == request_key);
    }
    let request_summary = summarize_request(&parsed_events);
    let request_snapshot = match query.request_key.as_deref() {
        Some(request_key) => state
            .billing_store
            .request_snapshot(request_key)
            .await
            .map(|snapshot| formal_request_snapshot_value(&snapshot)),
        None => None,
    };
    let inferred_request_snapshot = infer_request_snapshot(&parsed_events);
    let mut recent_request_keys = billing_events
        .iter()
        .rev()
        .filter_map(|event| parse_billing_event(event).map(|event| event.request_key))
        .fold(Vec::<String>::new(), |mut acc, key| {
            if !acc.iter().any(|existing| existing == &key) {
                acc.push(key);
            }
            acc
        });
    recent_request_keys.reverse();
    super::support::json_response(
        200,
        &kernel::RequestId("relay-debug-billing".into()),
        serde_json::json!({
            "data": BillingDebugData {
                request_key: query.request_key,
                billing_events,
                filtered_events: parsed_events,
                request_summary,
                request_snapshot,
                inferred_request_snapshot,
                recent_request_keys,
                actor_id: query.actor_id,
                actor_quota,
                token_id: query.token_id,
                token_quota,
            }
        })
        .to_string(),
    )
}

#[cfg(test)]
mod tests {
    use crate::routes::support;
    use axum::http::{Request, StatusCode};
    use kernel::BillingContext;
    use tower::ServiceExt;

    #[tokio::test]
    async fn billing_debug_returns_events_and_optional_quota_snapshot() {
        let state = support::test_state();
        state
            .billing_store
            .record_consume(1, "req-1", "wallet", 5)
            .await
            .unwrap();

        let app = crate::router_with_state(state);
        let request = Request::builder()
            .uri("/internal/debug/billing?actor_id=1&token_id=1")
            .body(axum::body::Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"]["actor_id"], 1);
        assert_eq!(payload["data"]["actor_quota"], 10000);
        assert_eq!(payload["data"]["token_id"], 1);
        assert_eq!(payload["data"]["token_quota"], 1000);
        assert_eq!(
            payload["data"]["billing_events"][0],
            "consume:1:req-1:wallet:5"
        );
        assert_eq!(
            payload["data"]["filtered_events"][0]["request_key"],
            "req-1"
        );
        assert_eq!(
            payload["data"]["inferred_request_snapshot"]["source"],
            "wallet"
        );
        assert!(payload["data"]["request_snapshot"].is_null());
        assert_eq!(payload["data"]["recent_request_keys"][0], "req-1");
    }

    #[tokio::test]
    async fn billing_debug_can_filter_and_summarize_by_request_key() {
        let state = support::test_state();
        state
            .billing_store
            .record_consume(1, "req-a", "subscription", 3)
            .await
            .unwrap();
        state
            .billing_store
            .record_refund(1, "req-a", "subscription", 1)
            .await
            .unwrap();
        state
            .billing_store
            .record_consume(2, "req-b", "wallet", 7)
            .await
            .unwrap();

        let app = crate::router_with_state(state);
        let request = Request::builder()
            .uri("/internal/debug/billing?request_key=req-a")
            .body(axum::body::Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"]["request_key"], "req-a");
        assert_eq!(
            payload["data"]["filtered_events"].as_array().unwrap().len(),
            2
        );
        assert_eq!(payload["data"]["request_summary"]["event_count"], 2);
        assert_eq!(payload["data"]["request_summary"]["consume_amount"], 3);
        assert_eq!(payload["data"]["request_summary"]["refund_amount"], 1);
        assert_eq!(payload["data"]["request_summary"]["net_amount"], 2);
        assert_eq!(
            payload["data"]["request_summary"]["terminal_state"],
            "refunded"
        );
        assert_eq!(
            payload["data"]["inferred_request_snapshot"]["state"],
            "refunded"
        );
        assert!(payload["data"]["request_snapshot"].is_null());
        assert_eq!(
            payload["data"]["inferred_request_snapshot"]["request_key"],
            "req-a"
        );
        assert_eq!(
            payload["data"]["request_summary"]["action_counts"]["consume"],
            1
        );
        assert_eq!(payload["data"]["request_summary"]["actors"][0], 1);
        assert_eq!(payload["data"]["recent_request_keys"][0], "req-a");
        assert_eq!(payload["data"]["recent_request_keys"][1], "req-b");
    }

    #[tokio::test]
    async fn billing_debug_prefers_formal_request_snapshot_when_present() {
        let state = support::test_state();
        state
            .billing_store
            .store_request_snapshot(crate::RelayRequestBillingSnapshot {
                actor_id: Some(1),
                actor_quota: Some(999),
                token_id: Some(7),
                token_quota: Some(77),
                channel_id: Some(9),
                channel_name: Some("formal-channel".into()),
                attempt_count: Some(2),
                status_code: Some(200),
                last_error: None,
                billing: BillingContext {
                    funding_source: Some("subscription".into()),
                    request_key: Some("req-formal".into()),
                    reserved_amount: Some(1),
                    settled_amount: Some(3),
                    state: Some("settled".into()),
                    terminal: Some(true),
                    ..BillingContext::default()
                },
            })
            .await;
        state
            .billing_store
            .record_consume(1, "req-formal", "subscription", 3)
            .await
            .unwrap();

        let app = crate::router_with_state(state);
        let request = Request::builder()
            .uri("/internal/debug/billing?request_key=req-formal")
            .body(axum::body::Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let payload: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"]["request_snapshot"]["actor_id"], 1);
        assert_eq!(payload["data"]["request_snapshot"]["actor_quota"], 999);
        assert_eq!(payload["data"]["request_snapshot"]["token_id"], 7);
        assert_eq!(payload["data"]["request_snapshot"]["token_quota"], 77);
        assert_eq!(payload["data"]["request_snapshot"]["channel_id"], 9);
        assert_eq!(
            payload["data"]["request_snapshot"]["channel_name"],
            "formal-channel"
        );
        assert_eq!(payload["data"]["request_snapshot"]["attempt_count"], 2);
        assert_eq!(payload["data"]["request_snapshot"]["status_code"], 200);
        assert_eq!(
            payload["data"]["request_snapshot"]["billing"]["source"],
            "subscription"
        );
        assert_eq!(
            payload["data"]["request_snapshot"]["billing"]["request_key"],
            "req-formal"
        );
        assert_eq!(payload["data"]["request_snapshot"]["billing"]["settled"], 3);
        assert_eq!(
            payload["data"]["request_snapshot"]["billing"]["state"],
            "settled"
        );
    }
}
