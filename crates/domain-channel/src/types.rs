use crate::policy::RetryState;
use kernel::ChannelId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ChannelSnapshot {
    pub channel_id: ChannelId,
    pub name: String,
    pub groups: Vec<String>,
    pub models: Vec<String>,
    pub priority: i64,
    pub weight: u32,
    pub base_url: Option<String>,
    #[serde(default)]
    pub credentials: Vec<String>,
    #[serde(default)]
    pub credential: Option<String>,
}

impl ChannelSnapshot {
    pub fn supports_model(&self, model: &str) -> bool {
        self.models.is_empty() || self.models.iter().any(|candidate| candidate == model)
    }

    pub fn belongs_to_group(&self, group: &str) -> bool {
        self.groups.iter().any(|candidate| candidate == group)
    }

    pub fn primary_credential(&self) -> Option<String> {
        self.credentials
            .first()
            .cloned()
            .or_else(|| self.credential.clone())
    }

    pub fn primary_key_index(&self) -> Option<usize> {
        if self.credentials.is_empty() {
            None
        } else {
            Some(0)
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SelectedChannel {
    pub selected_group: Option<String>,
    pub snapshot: ChannelSnapshot,
    pub concrete_key: Option<String>,
    pub key_index: Option<usize>,
    pub selected_by_affinity: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ChannelAffinityDecision {
    pub matched_rule: Option<String>,
    pub cache_key: Option<String>,
    pub ttl_seconds: Option<u64>,
    pub skip_retry_on_failure: bool,
}

impl ChannelAffinityDecision {
    pub fn should_stick(&self) -> bool {
        self.cache_key.is_some() && self.ttl_seconds.unwrap_or_default() > 0
    }
}

#[derive(Debug, Clone)]
pub struct CandidateChannel {
    pub snapshot: ChannelSnapshot,
    pub matches_group: bool,
}

#[derive(Debug, Clone)]
pub struct SelectionDecision {
    pub selected_channel: Option<SelectedChannel>,
    pub ordered_candidates: Vec<ChannelSnapshot>,
    pub next_retry_state: RetryState,
}

impl SelectionDecision {
    pub fn is_empty(&self) -> bool {
        self.selected_channel.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_channel() -> ChannelSnapshot {
        ChannelSnapshot {
            channel_id: 1,
            name: "primary".into(),
            groups: vec!["default".into()],
            models: vec!["gpt-4.1".into()],
            priority: 10,
            weight: 100,
            base_url: Some("https://example.invalid".into()),
            credentials: vec!["cred-example".into()],
            credential: Some("cred-example".into()),
        }
    }

    #[test]
    fn channel_snapshot_checks_group_and_model() {
        let snapshot = sample_channel();
        assert!(snapshot.supports_model("gpt-4.1"));
        assert!(!snapshot.supports_model("claude-3"));
        assert!(snapshot.belongs_to_group("default"));
    }

    #[test]
    fn affinity_decision_detects_sticky_cache() {
        let decision = ChannelAffinityDecision {
            cache_key: Some("user:model".into()),
            ttl_seconds: Some(60),
            ..ChannelAffinityDecision::default()
        };
        assert!(decision.should_stick());
    }
}
