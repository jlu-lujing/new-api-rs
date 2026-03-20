use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SubscriptionState {
    Active,
    Expired,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SubscriptionBillingCycle {
    Daily,
    Weekly,
    Monthly,
    Custom,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserSubscription {
    pub id: i64,
    pub user_id: i64,
    pub plan_id: i64,
    pub state: SubscriptionState,
    pub cycle: SubscriptionBillingCycle,
}

impl UserSubscription {
    pub fn is_active(&self) -> bool {
        matches!(self.state, SubscriptionState::Active)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_subscription_helper_works() {
        let subscription = UserSubscription {
            id: 1,
            user_id: 1,
            plan_id: 10,
            state: SubscriptionState::Active,
            cycle: SubscriptionBillingCycle::Monthly,
        };
        assert!(subscription.is_active());
    }
}
