use crate::{ProviderKind, ProviderRequest, ProviderResponse, ProviderResult};
use async_trait::async_trait;
use kernel::RequestContext;

#[async_trait]
pub trait Provider: Send + Sync {
    fn kind(&self) -> ProviderKind;
    async fn invoke(
        &self,
        ctx: &RequestContext,
        req: ProviderRequest,
    ) -> ProviderResult<ProviderResponse>;
}

#[async_trait]
pub trait TaskProvider: Send + Sync {
    fn kind(&self) -> ProviderKind {
        ProviderKind::Task
    }

    async fn submit_task(
        &self,
        ctx: &RequestContext,
        req: ProviderRequest,
    ) -> ProviderResult<ProviderResponse>;

    async fn fetch_task(
        &self,
        ctx: &RequestContext,
        req: ProviderRequest,
    ) -> ProviderResult<ProviderResponse>;
}
