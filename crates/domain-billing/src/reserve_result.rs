use crate::BillingSource;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReserveResult {
    pub source: BillingSource,
    pub amount: i64,
    pub reservation_id: Option<String>,
}
