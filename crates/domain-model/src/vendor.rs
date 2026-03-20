use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VendorMeta {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
}

impl VendorMeta {
    pub fn display_name(&self) -> &str {
        &self.name
    }
}
