use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubscriptionReservation {
    pub request_id: String,
    pub amount: i64,
    pub user_subscription_id: i64,
}

impl SubscriptionReservation {
    pub fn as_request_id(&self) -> &str {
        &self.request_id
    }
}
