use kernel::RetryClass;
use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderError {
    pub http_status: Option<u16>,
    pub provider_code: Option<String>,
    pub message: String,
    pub retry_class: RetryClass,
    pub should_mark_channel_unhealthy: bool,
}

impl ProviderError {
    pub fn not_implemented(message: impl Into<String>) -> Self {
        Self {
            http_status: Some(501),
            provider_code: Some("skeleton".to_string()),
            message: message.into(),
            retry_class: RetryClass::Never,
            should_mark_channel_unhealthy: false,
        }
    }

    pub fn bad_request(
        provider_code: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            http_status: Some(400),
            provider_code: Some(provider_code.into()),
            message: message.into(),
            retry_class: RetryClass::SameChannel,
            should_mark_channel_unhealthy: false,
        }
    }

    pub fn upstream_failure(
        provider_code: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            http_status: Some(502),
            provider_code: Some(provider_code.into()),
            message: message.into(),
            retry_class: RetryClass::NextChannel,
            should_mark_channel_unhealthy: true,
        }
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
}
