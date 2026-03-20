use kernel::{RequestId, RouteTag};
use std::time::SystemTime;

#[derive(Debug, Clone)]
pub struct RequestLogFields {
    pub request_id: RequestId,
    pub route_tag: RouteTag,
    pub method: String,
    pub path: String,
    pub status: u16,
}

#[derive(Debug, Clone)]
pub struct RequestEvent {
    pub fields: RequestLogFields,
    pub timestamp: SystemTime,
    pub message: Option<String>,
}

impl RequestEvent {
    pub fn new(fields: RequestLogFields, message: Option<String>) -> Self {
        Self {
            fields,
            timestamp: SystemTime::now(),
            message,
        }
    }

    pub fn status(&self) -> u16 {
        self.fields.status
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kernel::{RequestId, RouteTag};

    fn sample_fields() -> RequestLogFields {
        RequestLogFields {
            request_id: RequestId("test".into()),
            route_tag: RouteTag::Relay,
            method: "POST".into(),
            path: "/v1/test".into(),
            status: 200,
        }
    }

    #[test]
    fn request_event_records_timestamp() {
        let fields = sample_fields();
        let event = RequestEvent::new(fields.clone(), Some("ok".into()));
        assert_eq!(event.fields.path, fields.path);
        assert!(event.timestamp <= SystemTime::now());
    }
}
