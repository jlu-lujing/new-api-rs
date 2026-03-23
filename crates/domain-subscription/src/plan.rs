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
    #[serde(default)]
    pub subtitle: String,
    pub quota_amount: i64,
    #[serde(default)]
    pub price_amount: f64,
    #[serde(default = "default_currency")]
    pub currency: String,
    #[serde(default = "default_duration_unit")]
    pub duration_unit: String,
    #[serde(default = "default_duration_value")]
    pub duration_value: i64,
    #[serde(default)]
    pub custom_seconds: i64,
    #[serde(default)]
    pub sort_order: i64,
    #[serde(default)]
    pub stripe_price_id: String,
    #[serde(default)]
    pub creem_product_id: String,
    #[serde(default)]
    pub max_purchase_per_user: i64,
    #[serde(default)]
    pub upgrade_group: String,
    #[serde(default = "default_quota_reset_period")]
    pub quota_reset_period: String,
    #[serde(default)]
    pub quota_reset_custom_seconds: i64,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub updated_at: i64,
    pub status: PlanStatus,
}

impl SubscriptionPlan {
    pub fn is_active(&self) -> bool {
        matches!(self.status, PlanStatus::Active)
    }
}

fn default_currency() -> String {
    "USD".to_string()
}

fn default_duration_unit() -> String {
    "month".to_string()
}

fn default_duration_value() -> i64 {
    1
}

fn default_quota_reset_period() -> String {
    "never".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_status_helper_works() {
        let plan = SubscriptionPlan {
            id: 1,
            name: "basic".into(),
            subtitle: "Starter plan".into(),
            quota_amount: 100,
            price_amount: 9.99,
            currency: "USD".into(),
            duration_unit: "month".into(),
            duration_value: 1,
            custom_seconds: 0,
            sort_order: 100,
            stripe_price_id: String::new(),
            creem_product_id: String::new(),
            max_purchase_per_user: 1,
            upgrade_group: "default".into(),
            quota_reset_period: "monthly".into(),
            quota_reset_custom_seconds: 0,
            created_at: 0,
            updated_at: 0,
            status: PlanStatus::Active,
        };
        assert!(plan.is_active());
    }
}
