use crate::{Provider, ProviderKind};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Default)]
pub struct ProviderRegistry {
    inner: HashMap<ProviderKind, Arc<dyn Provider>>,
}

impl ProviderRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, provider: Arc<dyn Provider>) {
        self.inner.insert(provider.kind(), provider);
    }

    pub fn get(&self, kind: ProviderKind) -> Option<Arc<dyn Provider>> {
        self.inner.get(&kind).cloned()
    }

    pub fn contains(&self, kind: ProviderKind) -> bool {
        self.inner.contains_key(&kind)
    }

    pub fn registered_kinds(&self) -> Vec<ProviderKind> {
        let mut kinds = self.inner.keys().copied().collect::<Vec<_>>();
        kinds.sort_by_key(|kind| *kind as u8);
        kinds
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ProviderError, ProviderRequest, ProviderResponse, ProviderResult};
    use async_trait::async_trait;
    use kernel::RequestContext;

    struct DummyProvider;

    #[async_trait]
    impl Provider for DummyProvider {
        fn kind(&self) -> ProviderKind {
            ProviderKind::OpenAiCompatible
        }

        async fn invoke(
            &self,
            _ctx: &RequestContext,
            _req: ProviderRequest,
        ) -> ProviderResult<ProviderResponse> {
            Err(ProviderError::not_implemented("dummy"))
        }
    }

    #[test]
    fn registry_contains_registered_kind() {
        let mut registry = ProviderRegistry::new();
        registry.register(Arc::new(DummyProvider));
        assert!(registry.contains(ProviderKind::OpenAiCompatible));
        assert_eq!(
            registry.registered_kinds(),
            vec![ProviderKind::OpenAiCompatible]
        );
    }
}
