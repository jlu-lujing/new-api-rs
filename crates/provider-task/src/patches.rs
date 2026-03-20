use provider_core::{ProviderError, ProviderRequest};

pub trait TaskVendorPatch: Send + Sync {
    fn name(&self) -> &'static str;

    fn rewrite_submit_request(&self, _request: &mut ProviderRequest) {}

    fn rewrite_fetch_request(&self, _request: &mut ProviderRequest) {}

    fn rewrite_error(&self, _error: &mut ProviderError) {}
}

#[derive(Default)]
pub struct NoopTaskPatch;

impl TaskVendorPatch for NoopTaskPatch {
    fn name(&self) -> &'static str {
        "noop-task"
    }
}

#[derive(Default)]
pub struct SunoTaskPatch;

impl TaskVendorPatch for SunoTaskPatch {
    fn name(&self) -> &'static str {
        "suno"
    }
}

#[derive(Default)]
pub struct KlingTaskPatch;

impl TaskVendorPatch for KlingTaskPatch {
    fn name(&self) -> &'static str {
        "kling"
    }
}

#[derive(Default)]
pub struct JimengTaskPatch;

impl TaskVendorPatch for JimengTaskPatch {
    fn name(&self) -> &'static str {
        "jimeng"
    }
}

#[derive(Default)]
pub struct ViduTaskPatch;

impl TaskVendorPatch for ViduTaskPatch {
    fn name(&self) -> &'static str {
        "vidu"
    }
}

#[derive(Default)]
pub struct DoubaoTaskPatch;

impl TaskVendorPatch for DoubaoTaskPatch {
    fn name(&self) -> &'static str {
        "doubao"
    }
}

#[derive(Default)]
pub struct GeminiTaskPatch;

impl TaskVendorPatch for GeminiTaskPatch {
    fn name(&self) -> &'static str {
        "gemini-task"
    }
}
