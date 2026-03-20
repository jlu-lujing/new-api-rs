use provider_core::{ProviderError, ProviderRequest};

pub trait AnthropicVendorPatch: Send + Sync {
    fn name(&self) -> &'static str;

    fn rewrite_request(&self, _request: &mut ProviderRequest) {}

    fn rewrite_error(&self, _error: &mut ProviderError) {}
}

#[derive(Default)]
pub struct NoopPatch;

impl AnthropicVendorPatch for NoopPatch {
    fn name(&self) -> &'static str {
        "noop"
    }
}

#[derive(Default)]
pub struct ClaudePatch;

impl AnthropicVendorPatch for ClaudePatch {
    fn name(&self) -> &'static str {
        "claude"
    }
}

#[derive(Default)]
pub struct MoonshotPatch;

impl AnthropicVendorPatch for MoonshotPatch {
    fn name(&self) -> &'static str {
        "moonshot"
    }
}
