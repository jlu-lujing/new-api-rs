use kernel::{AppError, AppResult};

#[derive(Debug, Clone)]
pub struct RefreshRequest {
    pub channel_id: i64,
    pub credential: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefreshResult {
    pub channel_id: i64,
    pub next_expire_unix: i64,
    pub access_token: String,
}

#[derive(Default)]
pub struct CodexCredentialRefreshService;

impl CodexCredentialRefreshService {
    pub fn refresh(&self, req: RefreshRequest) -> AppResult<RefreshResult> {
        if req.credential.trim().is_empty() {
            return Err(AppError::InvalidInput("credential is required".to_string()));
        }
        Ok(RefreshResult {
            channel_id: req.channel_id,
            next_expire_unix: 86_400,
            access_token: format!("refreshed-{}", req.channel_id),
        })
    }
}

impl RefreshResult {
    pub fn expires_within(&self, seconds: i64) -> bool {
        self.next_expire_unix <= seconds
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refresh_requires_credential() {
        let service = CodexCredentialRefreshService;
        let result = service.refresh(RefreshRequest {
            channel_id: 1,
            credential: "".into(),
        });
        assert!(result.is_err());
    }

    #[test]
    fn refresh_returns_expiry_and_token() {
        let service = CodexCredentialRefreshService;
        let result = service
            .refresh(RefreshRequest {
                channel_id: 2,
                credential: "cred".into(),
            })
            .unwrap();
        assert_eq!(result.channel_id, 2);
        assert!(result.access_token.contains("2"));
        assert!(result.expires_within(100_000));
    }
}
