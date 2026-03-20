use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlanStatus {
    Draft,
    Active,
    Disabled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubscriptionPlan {
    pub id: i64,
    pub name: String,
    pub quota_amount: i64,
    pub status: PlanStatus,
}

impl SubscriptionPlan {
    pub fn is_active(&self) -> bool {
        matches!(self.status, PlanStatus::Active)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_status_helper_works() {
        let plan = SubscriptionPlan {
            id: 1,
            name: "basic".into(),
            quota_amount: 100,
            status: PlanStatus::Active,
        };
        assert!(plan.is_active());
    }
}
