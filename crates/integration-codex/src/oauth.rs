use kernel::{AppError, AppResult};

#[derive(Debug, Clone)]
pub struct OAuthStartInput {
    pub channel_id: i64,
    pub callback_url: String,
}

#[derive(Debug, Clone)]
pub struct OAuthStartOutput {
    pub state: String,
    pub authorize_url: String,
}

#[derive(Debug, Clone)]
pub struct OAuthCompleteInput {
    pub channel_id: i64,
    pub code: String,
    pub state: String,
}

#[derive(Debug, Clone)]
pub struct OAuthCompleteOutput {
    pub channel_id: i64,
    pub access_token: String,
    pub refresh_token: Option<String>,
}

#[derive(Default)]
pub struct CodexOAuthService;

impl CodexOAuthService {
    pub fn start(&self, input: OAuthStartInput) -> AppResult<OAuthStartOutput> {
        if input.callback_url.trim().is_empty() {
            return Err(AppError::InvalidInput(
                "callback_url is required".to_string(),
            ));
        }
        Ok(OAuthStartOutput {
            state: format!("codex-state-{}", input.channel_id),
            authorize_url: format!("https://example.codex/oauth?channel={}", input.channel_id),
        })
    }

    pub fn complete(&self, input: OAuthCompleteInput) -> AppResult<OAuthCompleteOutput> {
        if input.code.trim().is_empty() || input.state.trim().is_empty() {
            return Err(AppError::InvalidInput("code/state is required".to_string()));
        }
        if input.state != format!("codex-state-{}", input.channel_id) {
            return Err(AppError::Conflict("state mismatch".to_string()));
        }
        Ok(OAuthCompleteOutput {
            channel_id: input.channel_id,
            access_token: format!("codex-access-{}", input.code),
            refresh_token: Some(format!("codex-refresh-{}", input.channel_id)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_requires_callback_url() {
        let service = CodexOAuthService;
        let result = service.start(OAuthStartInput {
            channel_id: 1,
            callback_url: "".into(),
        });
        assert!(result.is_err());
    }

    #[test]
    fn complete_validates_state_and_returns_tokens() {
        let service = CodexOAuthService;
        let result = service
            .complete(OAuthCompleteInput {
                channel_id: 7,
                code: "abc".into(),
                state: "codex-state-7".into(),
            })
            .unwrap();
        assert_eq!(result.channel_id, 7);
        assert!(result.access_token.contains("abc"));
    }
}
