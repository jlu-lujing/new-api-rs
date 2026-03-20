use provider_core::{ProviderError, ProviderRequest};

pub trait GeminiVendorPatch: Send + Sync {
    fn name(&self) -> &'static str;

    fn rewrite_request(&self, _request: &mut ProviderRequest) {}

    fn rewrite_error(&self, _error: &mut ProviderError) {}
}

#[derive(Default)]
pub struct NoopPatch;

impl GeminiVendorPatch for NoopPatch {
    fn name(&self) -> &'static str {
        "noop"
    }
}

#[derive(Default)]
pub struct GoogleAiStudioPatch;

impl GeminiVendorPatch for GoogleAiStudioPatch {
    fn name(&self) -> &'static str {
        "google-ai-studio"
    }
}

#[derive(Default)]
pub struct VertexPatch;

impl GeminiVendorPatch for VertexPatch {
    fn name(&self) -> &'static str {
        "vertex"
    }
}
