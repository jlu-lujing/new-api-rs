use crate::{ProviderKind, TaskProvider};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Default)]
pub struct TaskProviderRegistry {
    inner: HashMap<ProviderKind, Arc<dyn TaskProvider>>,
}

impl TaskProviderRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, provider: Arc<dyn TaskProvider>) {
        self.inner.insert(provider.kind(), provider);
    }

    pub fn get(&self, kind: ProviderKind) -> Option<Arc<dyn TaskProvider>> {
        self.inner.get(&kind).cloned()
    }

    pub fn contains(&self, kind: ProviderKind) -> bool {
        self.inner.contains_key(&kind)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ProviderError, ProviderRequest, ProviderResponse, ProviderResult, TaskProvider};
    use async_trait::async_trait;
    use kernel::RequestContext;
    use std::sync::Arc;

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
    fn registry_registers_and_returns_task_provider() {
        let mut registry = TaskProviderRegistry::new();
        let provider: Arc<dyn TaskProvider> = Arc::new(DummyTaskProvider);
        registry.register(provider.clone());

        let fetched = registry.get(ProviderKind::Task).unwrap();
        assert!(Arc::ptr_eq(&provider, &fetched));
    }

    #[test]
    fn registry_returns_none_for_missing_kind() {
        let registry = TaskProviderRegistry::new();
        assert!(registry.get(ProviderKind::OpenAiCompatible).is_none());
    }

    #[test]
    fn registry_contains_registered_task_kind() {
        let mut registry = TaskProviderRegistry::new();
        let provider: Arc<dyn TaskProvider> = Arc::new(DummyTaskProvider);
        registry.register(provider);
        assert!(registry.contains(ProviderKind::Task));
    }
}
