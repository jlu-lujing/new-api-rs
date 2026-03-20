use provider_core::{ProviderError, ProviderRequest};

pub trait PlatformVendorPatch: Send + Sync {
    fn name(&self) -> &'static str;

    fn rewrite_request(&self, _request: &mut ProviderRequest) {}

    fn rewrite_error(&self, _error: &mut ProviderError) {}
}

#[derive(Default)]
pub struct NoopPlatformPatch;

impl PlatformVendorPatch for NoopPlatformPatch {
    fn name(&self) -> &'static str {
        "noop-platform"
    }
}

#[derive(Default)]
pub struct AwsPlatformPatch;

impl PlatformVendorPatch for AwsPlatformPatch {
    fn name(&self) -> &'static str {
        "aws"
    }
}

#[derive(Default)]
pub struct VertexPlatformPatch;

impl PlatformVendorPatch for VertexPlatformPatch {
    fn name(&self) -> &'static str {
        "vertex"
    }
}

#[derive(Default)]
pub struct AliPlatformPatch;

impl PlatformVendorPatch for AliPlatformPatch {
    fn name(&self) -> &'static str {
        "ali"
    }
}

#[derive(Default)]
pub struct VolcenginePlatformPatch;

impl PlatformVendorPatch for VolcenginePlatformPatch {
    fn name(&self) -> &'static str {
        "volcengine"
    }
}

#[derive(Default)]
pub struct CloudflarePlatformPatch;

impl PlatformVendorPatch for CloudflarePlatformPatch {
    fn name(&self) -> &'static str {
        "cloudflare"
    }
}
