use crate::RequestEvent;
use std::sync::Arc;
use tokio::sync::RwLock;

#[derive(Debug, Clone, Default)]
pub struct ObservabilityComponents {
    pub service_name: &'static str,
    request_events: Arc<RwLock<Vec<RequestEvent>>>,
}

impl ObservabilityComponents {
    pub fn named(service_name: &'static str) -> Self {
        Self {
            service_name,
            request_events: Arc::new(RwLock::new(Vec::new())),
        }
    }

    pub async fn record_request_event(&self, event: RequestEvent) {
        let mut guard = self.request_events.write().await;
        guard.push(event);
        if guard.len() > 256 {
            let overflow = guard.len() - 256;
            guard.drain(0..overflow);
        }
    }

    pub async fn snapshot_request_events(&self) -> Vec<RequestEvent> {
        self.request_events.read().await.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::request_log::RequestLogFields;
    use kernel::{RequestId, RouteTag};

    #[tokio::test]
    async fn components_store_recent_request_events() {
        let components = ObservabilityComponents::named("svc");
        components
            .record_request_event(crate::RequestEvent::new(
                RequestLogFields {
                    request_id: RequestId("r1".into()),
                    route_tag: RouteTag::Relay,
                    method: "GET".into(),
                    path: "/v1/test".into(),
                    status: 200,
                },
                Some("ok".into()),
            ))
            .await;
        let snapshot = components.snapshot_request_events().await;
        assert_eq!(snapshot.len(), 1);
        assert_eq!(snapshot[0].fields.path, "/v1/test");
    }
}
