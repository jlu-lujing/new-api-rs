use crate::{ModelMeta, VendorMeta};
use async_trait::async_trait;

#[async_trait]
pub trait ModelRepository: Send + Sync {
    async fn list_models(&self, limit: usize, offset: usize) -> Result<Vec<ModelMeta>, String>;
    async fn find_model(&self, model_id: i64) -> Result<Option<ModelMeta>, String>;
    async fn find_model_by_name(&self, name: &str) -> Result<Option<ModelMeta>, String>;
    async fn save_model(&self, model: &ModelMeta) -> Result<(), String>;
}

#[async_trait]
pub trait VendorRepository: Send + Sync {
    async fn list_vendors(&self, limit: usize, offset: usize) -> Result<Vec<VendorMeta>, String>;
    async fn find_vendor(&self, vendor_id: i64) -> Result<Option<VendorMeta>, String>;
    async fn find_vendor_by_name(&self, name: &str) -> Result<Option<VendorMeta>, String>;
    async fn save_vendor(&self, vendor: &VendorMeta) -> Result<(), String>;
}
