mod patches;
mod provider;
mod registry;

pub use patches::{
    DoubaoTaskPatch, GeminiTaskPatch, JimengTaskPatch, KlingTaskPatch, NoopTaskPatch,
    SunoTaskPatch, TaskVendorPatch, ViduTaskPatch,
};
pub use provider::TaskPlatformProvider;
pub use registry::register_task_provider;
