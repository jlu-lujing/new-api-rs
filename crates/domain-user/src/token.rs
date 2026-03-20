use kernel::TokenId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TokenPolicy {
    pub cross_group_retry: bool,
    pub model_limits: Vec<String>,
}

impl TokenPolicy {
    pub fn allows_model(&self, model: &str) -> bool {
        self.model_limits.is_empty() || self.model_limits.iter().any(|allowed| allowed == model)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenIdentity {
    pub token_id: TokenId,
    pub token_name: Option<String>,
    pub token_group: Option<String>,
    pub specific_channel_id: Option<i64>,
}

impl TokenIdentity {
    pub fn using_group(&self) -> Option<&str> {
        self.token_group.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_policy_allows_any_model_when_unrestricted() {
        let policy = TokenPolicy::default();
        assert!(policy.allows_model("gpt-4.1"));
    }

    #[test]
    fn token_policy_checks_allowed_models() {
        let policy = TokenPolicy {
            cross_group_retry: false,
            model_limits: vec!["gpt-4.1".into(), "gpt-4o".into()],
        };
        assert!(policy.allows_model("gpt-4.1"));
        assert!(!policy.allows_model("claude-3"));
    }
}
