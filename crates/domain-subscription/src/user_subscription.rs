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
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub amount_total: i64,
    #[serde(default)]
    pub amount_used: i64,
    #[serde(default)]
    pub start_time: i64,
    #[serde(default)]
    pub end_time: Option<i64>,
    #[serde(default)]
    pub last_reset_time: i64,
    #[serde(default)]
    pub next_reset_time: Option<i64>,
}

impl UserSubscription {
    pub fn is_active(&self) -> bool {
        self.is_active_at(current_unix_timestamp())
    }

    pub fn is_active_at(&self, now: i64) -> bool {
        matches!(self.state, SubscriptionState::Active)
            && self.end_time.map(|end_time| end_time > now).unwrap_or(true)
    }

    pub fn effective_state(&self, now: i64) -> SubscriptionState {
        if matches!(self.state, SubscriptionState::Active)
            && self
                .end_time
                .map(|end_time| end_time <= now)
                .unwrap_or(false)
        {
            SubscriptionState::Expired
        } else {
            self.state
        }
    }
}

fn current_unix_timestamp() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};

    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or_default()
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
            source: "admin_bind".into(),
            amount_total: 100,
            amount_used: 0,
            start_time: 0,
            end_time: None,
            last_reset_time: 0,
            next_reset_time: None,
        };
        assert!(subscription.is_active());
    }

    #[test]
    fn expired_end_time_is_not_active() {
        let subscription = UserSubscription {
            id: 1,
            user_id: 1,
            plan_id: 10,
            state: SubscriptionState::Active,
            cycle: SubscriptionBillingCycle::Monthly,
            source: "purchase".into(),
            amount_total: 100,
            amount_used: 50,
            start_time: 10,
            end_time: Some(20),
            last_reset_time: 10,
            next_reset_time: Some(15),
        };
        assert!(!subscription.is_active_at(20));
        assert_eq!(subscription.effective_state(20), SubscriptionState::Expired);
    }
}
