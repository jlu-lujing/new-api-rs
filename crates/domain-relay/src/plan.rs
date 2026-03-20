use domain_channel::SelectionPolicy;
use kernel::StreamMode;
use provider_core::OperationKind;
use serde::{Deserialize, Serialize};

use crate::ResolvedModel;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RelayExecutionPlan {
    pub operation: OperationKind,
    pub model: ResolvedModel,
    pub selection_policy: SelectionPolicy,
    pub stream_mode: StreamMode,
}

impl RelayExecutionPlan {
    pub fn is_streaming(&self) -> bool {
        !matches!(self.stream_mode, StreamMode::None)
    }
}
