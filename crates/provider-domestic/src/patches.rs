use provider_core::{ProviderError, ProviderRequest};

pub trait DomesticVendorPatch: Send + Sync {
    fn name(&self) -> &'static str;

    fn rewrite_request(&self, _request: &mut ProviderRequest) {}

    fn rewrite_error(&self, _error: &mut ProviderError) {}
}

#[derive(Default)]
pub struct NoopDomesticPatch;

impl DomesticVendorPatch for NoopDomesticPatch {
    fn name(&self) -> &'static str {
        "noop-domestic"
    }
}

#[derive(Default)]
pub struct BaiduPatch;

impl DomesticVendorPatch for BaiduPatch {
    fn name(&self) -> &'static str {
        "baidu"
    }
}

#[derive(Default)]
pub struct TencentPatch;

impl DomesticVendorPatch for TencentPatch {
    fn name(&self) -> &'static str {
        "tencent"
    }
}

#[derive(Default)]
pub struct XunfeiPatch;

impl DomesticVendorPatch for XunfeiPatch {
    fn name(&self) -> &'static str {
        "xunfei"
    }
}

#[derive(Default)]
pub struct ZhipuPatch;

impl DomesticVendorPatch for ZhipuPatch {
    fn name(&self) -> &'static str {
        "zhipu"
    }
}

#[derive(Default)]
pub struct CozePatch;

impl DomesticVendorPatch for CozePatch {
    fn name(&self) -> &'static str {
        "coze"
    }
}

#[derive(Default)]
pub struct MinimaxPatch;

impl DomesticVendorPatch for MinimaxPatch {
    fn name(&self) -> &'static str {
        "minimax"
    }
}

#[derive(Default)]
pub struct MokaaiPatch;

impl DomesticVendorPatch for MokaaiPatch {
    fn name(&self) -> &'static str {
        "mokaai"
    }
}
