use kernel::RetryClass;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderError {
    pub http_status: Option<u16>,
    pub provider_code: Option<String>,
    pub provider_type: Option<String>,
    pub provider_param: Option<String>,
    pub provider_request_id: Option<String>,
    pub upstream_error: Option<Value>,
    pub message: String,
    pub retry_class: RetryClass,
    pub should_mark_channel_unhealthy: bool,
}

impl ProviderError {
    pub fn new(
        http_status: u16,
        provider_code: impl Into<String>,
        message: impl Into<String>,
        retry_class: RetryClass,
        should_mark_channel_unhealthy: bool,
    ) -> Self {
        Self {
            http_status: Some(http_status),
            provider_code: Some(provider_code.into()),
            provider_type: None,
            provider_param: None,
            provider_request_id: None,
            upstream_error: None,
            message: message.into(),
            retry_class,
            should_mark_channel_unhealthy,
        }
    }

    pub fn with_provider_type(mut self, provider_type: impl Into<String>) -> Self {
        self.provider_type = Some(provider_type.into());
        self
    }

    pub fn with_provider_param(mut self, provider_param: impl Into<String>) -> Self {
        self.provider_param = Some(provider_param.into());
        self
    }

    pub fn with_provider_request_id(mut self, provider_request_id: impl Into<String>) -> Self {
        self.provider_request_id = Some(provider_request_id.into());
        self
    }

    pub fn with_upstream_error(mut self, upstream_error: Value) -> Self {
        self.upstream_error = Some(upstream_error);
        self
    }

    pub fn not_implemented(message: impl Into<String>) -> Self {
        Self::new(501, "skeleton", message, RetryClass::Never, false)
    }

    pub fn bad_request(provider_code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(400, provider_code, message, RetryClass::SameChannel, false)
    }

    pub fn authentication_error(
        provider_code: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self::new(401, provider_code, message, RetryClass::Never, false)
    }

    pub fn permission_error(provider_code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(403, provider_code, message, RetryClass::Never, false)
    }

    pub fn not_found(provider_code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(404, provider_code, message, RetryClass::Never, false)
    }

    pub fn rate_limited(provider_code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(429, provider_code, message, RetryClass::NextChannel, true)
    }

    pub fn upstream_failure(provider_code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(502, provider_code, message, RetryClass::NextChannel, true)
    }

    pub fn upstream_status(
        http_status: u16,
        provider_code: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        let retry_class = match http_status {
            400..=404 => RetryClass::Never,
            429 => RetryClass::NextChannel,
            _ => RetryClass::NextChannel,
        };
        let unhealthy = matches!(http_status, 429 | 500..=599);
        Self::new(http_status, provider_code, message, retry_class, unhealthy)
    }

    pub fn status_code(&self) -> u16 {
        self.http_status.unwrap_or(500)
    }
}

pub type ProviderResult<T> = Result<T, ProviderError>;

impl fmt::Display for ProviderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.provider_code {
            Some(code) => write!(f, "[{code}] {}", self.message),
            None => f.write_str(&self.message),
        }
    }
}

impl std::error::Error for ProviderError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bad_request_sets_expected_defaults() {
        let err = ProviderError::bad_request("invalid_payload", "bad body");
        assert_eq!(err.status_code(), 400);
        assert_eq!(err.retry_class, RetryClass::SameChannel);
        assert!(!err.should_mark_channel_unhealthy);
    }

    #[test]
    fn upstream_failure_marks_channel_unhealthy() {
        let err = ProviderError::upstream_failure("upstream_5xx", "gateway error");
        assert_eq!(err.status_code(), 502);
        assert_eq!(err.retry_class, RetryClass::NextChannel);
        assert!(err.should_mark_channel_unhealthy);
    }

    #[test]
    fn upstream_status_keeps_auth_and_rate_limit_semantics() {
        let unauthorized = ProviderError::upstream_status(401, "auth", "bad key");
        assert_eq!(unauthorized.status_code(), 401);
        assert_eq!(unauthorized.retry_class, RetryClass::Never);
        assert!(!unauthorized.should_mark_channel_unhealthy);

        let throttled = ProviderError::upstream_status(429, "rate_limit", "slow down");
        assert_eq!(throttled.status_code(), 429);
        assert_eq!(throttled.retry_class, RetryClass::NextChannel);
        assert!(throttled.should_mark_channel_unhealthy);
    }

    #[test]
    fn upstream_error_payload_can_be_attached() {
        let err = ProviderError::bad_request("invalid", "bad body")
            .with_upstream_error(serde_json::json!({"error": {"message": "bad body"}}));
        assert_eq!(
            err.upstream_error,
            Some(serde_json::json!({"error": {"message": "bad body"}}))
        );
    }
}
