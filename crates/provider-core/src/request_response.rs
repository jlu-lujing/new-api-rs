use crate::{OperationKind, ProviderKind};
use kernel::{RetryClass, StreamMode};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

pub type NormalizedHeaders = HashMap<String, String>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResolvedChannel {
    pub channel_id: i64,
    pub provider_kind: ProviderKind,
    pub base_url: Option<String>,
    pub credential: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResolvedModel {
    pub requested: String,
    pub upstream: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RequestPayload {
    Json(String),
    Multipart,
    Raw(Vec<u8>),
    Empty,
}

impl RequestPayload {
    pub fn kind(&self) -> &'static str {
        match self {
            RequestPayload::Json(_) => "json",
            RequestPayload::Multipart => "multipart",
            RequestPayload::Raw(_) => "raw",
            RequestPayload::Empty => "empty",
        }
    }

    pub fn as_json_str(&self) -> Option<&str> {
        match self {
            RequestPayload::Json(body) => Some(body.as_str()),
            _ => None,
        }
    }

    pub fn as_json_value(&self) -> Result<Option<Value>, serde_json::Error> {
        match self {
            RequestPayload::Json(body) => serde_json::from_str(body).map(Some),
            _ => Ok(None),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderInvokeOptions {
    pub stream_mode: StreamMode,
    pub timeout_ms: Option<u64>,
    pub retry_hint: RetryClass,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderRequest {
    pub operation: OperationKind,
    pub channel: ResolvedChannel,
    pub model: ResolvedModel,
    pub headers: NormalizedHeaders,
    pub body: RequestPayload,
    pub options: ProviderInvokeOptions,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UsageSummary {
    pub prompt_tokens: Option<u64>,
    pub completion_tokens: Option<u64>,
    pub total_tokens: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsonResponse {
    pub status: u16,
    pub payload: String,
    pub usage: Option<UsageSummary>,
    pub provider_request_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamResponse {
    pub content_type: String,
    pub usage: Option<UsageSummary>,
    pub body: Option<String>,
    pub completed: bool,
    pub finish_reason: Option<String>,
    pub provider_request_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BinaryResponse {
    pub content_type: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RealtimeResponse {
    pub protocol: String,
    pub target: String,
    pub session_id: Option<String>,
    pub provider_request_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ProviderResponse {
    Json(JsonResponse),
    Stream(StreamResponse),
    Binary(BinaryResponse),
    Realtime(RealtimeResponse),
}

impl ProviderResponse {
    pub fn kind(&self) -> &'static str {
        match self {
            ProviderResponse::Json(_) => "json",
            ProviderResponse::Stream(_) => "stream",
            ProviderResponse::Binary(_) => "binary",
            ProviderResponse::Realtime(_) => "realtime",
        }
    }

    pub fn usage(&self) -> Option<&UsageSummary> {
        match self {
            ProviderResponse::Json(resp) => resp.usage.as_ref(),
            ProviderResponse::Stream(resp) => resp.usage.as_ref(),
            ProviderResponse::Binary(_) | ProviderResponse::Realtime(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_payload_exposes_kind_and_json() {
        let payload = RequestPayload::Json(r#"{"model":"gpt-4.1"}"#.into());
        assert_eq!(payload.kind(), "json");
        assert_eq!(payload.as_json_str(), Some(r#"{"model":"gpt-4.1"}"#));
        assert_eq!(
            payload.as_json_value().unwrap().unwrap()["model"],
            "gpt-4.1"
        );
    }

    #[test]
    fn provider_response_exposes_kind_and_usage() {
        let response = ProviderResponse::Json(JsonResponse {
            status: 200,
            payload: "{}".into(),
            usage: Some(UsageSummary {
                total_tokens: Some(10),
                ..UsageSummary::default()
            }),
            provider_request_id: Some("req_test".into()),
        });
        assert_eq!(response.kind(), "json");
        assert_eq!(response.usage().unwrap().total_tokens, Some(10));
    }
}
