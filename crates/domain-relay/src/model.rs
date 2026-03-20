use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResolvedModel {
    pub requested: String,
    pub upstream: String,
}
