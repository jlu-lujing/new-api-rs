use kernel::TokenId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TokenPolicy {
    pub cross_group_retry: bool,
    pub model_limits: Vec<String>,
    pub allowed_ips: Vec<String>,
}

impl TokenPolicy {
    pub fn allows_model(&self, model: &str) -> bool {
        self.model_limits.is_empty() || self.model_limits.iter().any(|allowed| allowed == model)
    }

    pub fn allows_client_ip(&self, client_ip: Option<&str>) -> bool {
        if self.allowed_ips.is_empty() {
            return true;
        }
        client_ip
            .is_some_and(|client_ip| self.allowed_ips.iter().any(|allowed| allowed == client_ip))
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
            allowed_ips: Vec::new(),
        };
        assert!(policy.allows_model("gpt-4.1"));
        assert!(!policy.allows_model("claude-3"));
    }

    #[test]
    fn token_policy_allows_any_ip_when_unrestricted() {
        let policy = TokenPolicy::default();
        assert!(policy.allows_client_ip(Some("127.0.0.1")));
        assert!(policy.allows_client_ip(None));
    }

    #[test]
    fn token_policy_checks_allowed_ips() {
        let policy = TokenPolicy {
            cross_group_retry: false,
            model_limits: Vec::new(),
            allowed_ips: vec!["10.0.0.1".into(), "127.0.0.1".into()],
        };
        assert!(policy.allows_client_ip(Some("10.0.0.1")));
        assert!(!policy.allows_client_ip(Some("10.0.0.2")));
        assert!(!policy.allows_client_ip(None));
    }
}
