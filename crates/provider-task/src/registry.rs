use provider_core::{TaskProvider, TaskProviderRegistry};
use std::sync::Arc;

pub fn register_task_provider(
    registry: &mut TaskProviderRegistry,
    provider: Arc<dyn TaskProvider>,
) {
    registry.register(provider);
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use kernel::RequestContext;
    use provider_core::{
        ProviderError, ProviderKind, ProviderRequest, ProviderResponse, ProviderResult,
    };

    struct DummyTaskProvider;

    #[async_trait]
    impl TaskProvider for DummyTaskProvider {
        async fn submit_task(
            &self,
            _ctx: &RequestContext,
            _req: ProviderRequest,
        ) -> ProviderResult<ProviderResponse> {
            Err(ProviderError::not_implemented("dummy"))
        }

        async fn fetch_task(
            &self,
            _ctx: &RequestContext,
            _req: ProviderRequest,
        ) -> ProviderResult<ProviderResponse> {
            Err(ProviderError::not_implemented("dummy"))
        }
    }

    #[test]
    fn helper_registers_provider() {
        let mut registry = TaskProviderRegistry::new();
        let provider: Arc<dyn TaskProvider> = Arc::new(DummyTaskProvider);
        register_task_provider(&mut registry, provider.clone());

        let fetched = registry.get(ProviderKind::Task).unwrap();
        assert!(Arc::ptr_eq(&provider, &fetched));
    }
}
