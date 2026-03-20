use domain_billing::BillingSource;
use provider_core::UsageSummary;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RelayOutcome {
    pub succeeded: bool,
    pub consumed_quota: Option<i64>,
    pub billing_source: Option<BillingSource>,
    pub usage: Option<UsageSummary>,
    pub failure_message: Option<String>,
}

impl RelayOutcome {
    pub fn success(
        consumed_quota: Option<i64>,
        billing_source: Option<BillingSource>,
        usage: Option<UsageSummary>,
    ) -> Self {
        Self {
            succeeded: true,
            consumed_quota,
            billing_source,
            usage,
            failure_message: None,
        }
    }

    pub fn failure(message: impl Into<String>) -> Self {
        Self {
            succeeded: false,
            consumed_quota: None,
            billing_source: None,
            usage: None,
            failure_message: Some(message.into()),
        }
    }
}
