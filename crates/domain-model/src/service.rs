use crate::{ModelMeta, ModelRepository, VendorMeta, VendorRepository};

#[derive(Default)]
pub struct ModelService;

impl ModelService {
    pub async fn upsert_model<R: ModelRepository + ?Sized>(
        &self,
        repo: &R,
        model: &ModelMeta,
    ) -> Result<(), String> {
        repo.save_model(model).await
    }

    pub async fn get_model<R: ModelRepository + ?Sized>(
        &self,
        repo: &R,
        model_id: i64,
    ) -> Result<Option<ModelMeta>, String> {
        repo.find_model(model_id).await
    }

    pub async fn list_enabled_models<R: ModelRepository + ?Sized>(
        &self,
        repo: &R,
        limit: usize,
        offset: usize,
    ) -> Result<Vec<ModelMeta>, String> {
        Ok(repo
            .list_models(limit, offset)
            .await?
            .into_iter()
            .filter(|model| model.is_enabled())
            .collect())
    }
}

#[derive(Default)]
pub struct VendorService;

impl VendorService {
    pub async fn upsert_vendor<R: VendorRepository + ?Sized>(
        &self,
        repo: &R,
        vendor: &VendorMeta,
    ) -> Result<(), String> {
        repo.save_vendor(vendor).await
    }

    pub async fn get_vendor<R: VendorRepository + ?Sized>(
        &self,
        repo: &R,
        vendor_id: i64,
    ) -> Result<Option<VendorMeta>, String> {
        repo.find_vendor(vendor_id).await
    }
}

#[derive(Default)]
pub struct UpstreamModelSyncService;

impl UpstreamModelSyncService {
    pub async fn sync_snapshot<MR: ModelRepository + ?Sized, VR: VendorRepository + ?Sized>(
        &self,
        model_repo: &MR,
        vendor_repo: &VR,
    ) -> Result<(usize, usize), String> {
        let models = model_repo.list_models(100, 0).await?;
        let vendors = vendor_repo.list_vendors(100, 0).await?;
        Ok((models.len(), vendors.len()))
    }

    pub async fn sync_vendor_models<MR: ModelRepository + ?Sized, VR: VendorRepository + ?Sized>(
        &self,
        model_repo: &MR,
        vendor_repo: &VR,
        vendor_name: &str,
    ) -> Result<(VendorMeta, Vec<ModelMeta>), String> {
        let vendor = vendor_repo
            .find_vendor_by_name(vendor_name)
            .await?
            .ok_or_else(|| format!("vendor {vendor_name} not found"))?;
        let models = model_repo.list_models(1000, 0).await?;
        let models = models
            .into_iter()
            .filter(|model| model.belongs_to_vendor(vendor.id))
            .collect();
        Ok((vendor, models))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ModelStatus;
    use async_trait::async_trait;

    #[derive(Clone, Default)]
    struct MemoryModelRepo;

    #[async_trait]
    impl ModelRepository for MemoryModelRepo {
        async fn list_models(
            &self,
            _limit: usize,
            _offset: usize,
        ) -> Result<Vec<ModelMeta>, String> {
            Ok(vec![
                ModelMeta {
                    id: 1,
                    name: "gpt-4.1".into(),
                    vendor_id: Some(1),
                    status: ModelStatus::Enabled,
                },
                ModelMeta {
                    id: 2,
                    name: "old-model".into(),
                    vendor_id: Some(1),
                    status: ModelStatus::Disabled,
                },
            ])
        }

        async fn find_model(&self, model_id: i64) -> Result<Option<ModelMeta>, String> {
            Ok(self
                .list_models(100, 0)
                .await?
                .into_iter()
                .find(|model| model.id == model_id))
        }

        async fn find_model_by_name(&self, name: &str) -> Result<Option<ModelMeta>, String> {
            Ok(self
                .list_models(100, 0)
                .await?
                .into_iter()
                .find(|model| model.name == name))
        }

        async fn save_model(&self, _model: &ModelMeta) -> Result<(), String> {
            Ok(())
        }
    }

    #[derive(Clone, Default)]
    struct MemoryVendorRepo;

    #[async_trait]
    impl VendorRepository for MemoryVendorRepo {
        async fn list_vendors(
            &self,
            _limit: usize,
            _offset: usize,
        ) -> Result<Vec<VendorMeta>, String> {
            Ok(vec![VendorMeta {
                id: 1,
                name: "openai".into(),
                description: Some("OpenAI".into()),
            }])
        }

        async fn find_vendor(&self, vendor_id: i64) -> Result<Option<VendorMeta>, String> {
            Ok(self
                .list_vendors(100, 0)
                .await?
                .into_iter()
                .find(|vendor| vendor.id == vendor_id))
        }

        async fn find_vendor_by_name(&self, name: &str) -> Result<Option<VendorMeta>, String> {
            Ok(self
                .list_vendors(100, 0)
                .await?
                .into_iter()
                .find(|vendor| vendor.name == name))
        }

        async fn save_vendor(&self, _vendor: &VendorMeta) -> Result<(), String> {
            Ok(())
        }
    }

    #[tokio::test]
    async fn model_service_filters_enabled_models() {
        let service = ModelService;
        let models = service
            .list_enabled_models(&MemoryModelRepo, 100, 0)
            .await
            .unwrap();
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].name, "gpt-4.1");
    }

    #[tokio::test]
    async fn vendor_service_loads_vendor() {
        let service = VendorService;
        let vendor = service
            .get_vendor(&MemoryVendorRepo, 1)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(vendor.display_name(), "openai");
    }

    #[tokio::test]
    async fn upstream_sync_can_filter_models_by_vendor() {
        let service = UpstreamModelSyncService;
        let (vendor, models) = service
            .sync_vendor_models(&MemoryModelRepo, &MemoryVendorRepo, "openai")
            .await
            .unwrap();
        assert_eq!(vendor.name, "openai");
        assert_eq!(models.len(), 2);
    }
}
