use provider_core::{ProviderError, ProviderRequest};

pub trait OpenAiVendorPatch: Send + Sync {
    fn name(&self) -> &'static str;

    fn rewrite_request(&self, _request: &mut ProviderRequest) {}

    fn rewrite_error(&self, _error: &mut ProviderError) {}
}

#[derive(Default)]
pub struct NoopPatch;

impl OpenAiVendorPatch for NoopPatch {
    fn name(&self) -> &'static str {
        "noop"
    }
}

#[derive(Default)]
pub struct OpenRouterPatch;

impl OpenAiVendorPatch for OpenRouterPatch {
    fn name(&self) -> &'static str {
        "openrouter"
    }
}

#[derive(Default)]
pub struct XinferencePatch;

impl OpenAiVendorPatch for XinferencePatch {
    fn name(&self) -> &'static str {
        "xinference"
    }
}

#[derive(Default)]
pub struct SiliconFlowPatch;

impl OpenAiVendorPatch for SiliconFlowPatch {
    fn name(&self) -> &'static str {
        "siliconflow"
    }
}

#[derive(Default)]
pub struct PerplexityPatch;

impl OpenAiVendorPatch for PerplexityPatch {
    fn name(&self) -> &'static str {
        "perplexity"
    }
}

#[derive(Default)]
pub struct XaiPatch;

impl OpenAiVendorPatch for XaiPatch {
    fn name(&self) -> &'static str {
        "xai"
    }
}
