use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BillingSource {
    Wallet,
    Subscription,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BillingPreference {
    SubscriptionOnly,
    WalletOnly,
    WalletFirst,
    SubscriptionFirst,
}

impl Default for BillingPreference {
    fn default() -> Self {
        Self::SubscriptionFirst
    }
}

impl BillingPreference {
    pub fn primary_source(self) -> BillingSource {
        match self {
            BillingPreference::WalletOnly | BillingPreference::WalletFirst => BillingSource::Wallet,
            BillingPreference::SubscriptionOnly | BillingPreference::SubscriptionFirst => {
                BillingSource::Subscription
            }
        }
    }

    pub fn fallback_source(self) -> Option<BillingSource> {
        match self {
            BillingPreference::WalletFirst => Some(BillingSource::Subscription),
            BillingPreference::SubscriptionFirst => Some(BillingSource::Wallet),
            BillingPreference::WalletOnly | BillingPreference::SubscriptionOnly => None,
        }
    }
}

impl BillingSource {
    pub fn as_str(self) -> &'static str {
        match self {
            BillingSource::Wallet => "wallet",
            BillingSource::Subscription => "subscription",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn billing_preference_derives_primary_and_fallback_sources() {
        assert_eq!(
            BillingPreference::WalletFirst.primary_source(),
            BillingSource::Wallet
        );
        assert_eq!(
            BillingPreference::WalletFirst.fallback_source(),
            Some(BillingSource::Subscription)
        );
        assert_eq!(BillingPreference::WalletOnly.fallback_source(), None);
    }
}
