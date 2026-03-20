use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModelStatus {
    Enabled,
    Disabled,
}

impl ModelStatus {
    pub fn is_enabled(self) -> bool {
        matches!(self, ModelStatus::Enabled)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelMeta {
    pub id: i64,
    pub name: String,
    pub vendor_id: Option<i64>,
    pub status: ModelStatus,
}

impl ModelMeta {
    pub fn is_enabled(&self) -> bool {
        self.status.is_enabled()
    }

    pub fn belongs_to_vendor(&self, vendor_id: i64) -> bool {
        self.vendor_id == Some(vendor_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_status_and_vendor_helpers_work() {
        let model = ModelMeta {
            id: 1,
            name: "gpt-4.1".into(),
            vendor_id: Some(2),
            status: ModelStatus::Enabled,
        };
        assert!(model.is_enabled());
        assert!(model.belongs_to_vendor(2));
    }
}
