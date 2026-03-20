use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RequestId(pub String);

pub type ActorId = i64;
pub type TokenId = i64;
pub type ChannelId = i64;
pub type TaskId = i64;
