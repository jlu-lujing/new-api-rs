use crate::{
    auth::AuthResolutionContext,
    authz::{AuthzContext, AuthzService, Role},
    identity::{AuthenticatedActor, SessionActor},
    repository::{
        OAuthRepository, PasskeyRepository, TokenRepository, TwoFaRepository, UserRepository,
    },
    token::{TokenIdentity, TokenPolicy},
};
use kernel::{ActorId, AppError, AppResult};

pub struct UserService<U>
where
    U: UserRepository,
{
    user_repo: U,
}

pub struct TokenService<T>
where
    T: TokenRepository,
{
    token_repo: T,
}

pub struct AuthService<U, T, O, P, F>
where
    U: UserRepository,
    T: TokenRepository,
    O: OAuthRepository,
    P: PasskeyRepository,
    F: TwoFaRepository,
{
    pub user_service: UserService<U>,
    pub token_service: TokenService<T>,
    pub authz_service: AuthzService,
    oauth_repo: O,
    passkey_repo: P,
    two_fa_repo: F,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserBootstrapInfo {
    pub actor: AuthenticatedActor,
    pub groups: Vec<String>,
    pub default_group: Option<String>,
    pub permissions: Vec<String>,
    pub has_passkey: bool,
    pub has_two_fa: bool,
    pub oauth_bindings: Vec<String>,
}

impl<U> UserService<U>
where
    U: UserRepository,
{
    pub fn new(user_repo: U) -> Self {
        Self { user_repo }
    }

    pub async fn load_session_actor(&self, actor_id: ActorId) -> AppResult<SessionActor> {
        self.user_repo
            .find_session_actor(actor_id)
            .await?
            .ok_or_else(|| AppError::NotFound(format!("user actor {actor_id}")))
    }

    pub async fn load_bootstrap_actor(&self, actor_id: ActorId) -> AppResult<AuthenticatedActor> {
        let session = self.load_session_actor(actor_id).await?;
        let group = self.user_repo.find_default_group(actor_id).await?;
        Ok(AuthenticatedActor::from_session(&session, group))
    }

    pub async fn load_groups(&self, actor_id: ActorId) -> AppResult<Vec<String>> {
        self.user_repo.list_groups(actor_id).await
    }
}

impl<T> TokenService<T>
where
    T: TokenRepository,
{
    pub fn new(token_repo: T) -> Self {
        Self { token_repo }
    }

    pub async fn resolve_token_identity(
        &self,
        token_value: &str,
    ) -> AppResult<Option<TokenIdentity>> {
        self.token_repo
            .find_token_identity_by_value(token_value)
            .await
    }

    pub async fn resolve_token_policy(&self, token_value: &str) -> AppResult<Option<TokenPolicy>> {
        self.token_repo
            .find_token_policy_by_value(token_value)
            .await
    }
}

impl<U, T, O, P, F> AuthService<U, T, O, P, F>
where
    U: UserRepository,
    T: TokenRepository,
    O: OAuthRepository,
    P: PasskeyRepository,
    F: TwoFaRepository,
{
    pub fn new(
        user_repo: U,
        token_repo: T,
        oauth_repo: O,
        passkey_repo: P,
        two_fa_repo: F,
    ) -> Self {
        Self {
            user_service: UserService::new(user_repo),
            token_service: TokenService::new(token_repo),
            authz_service: AuthzService,
            oauth_repo,
            passkey_repo,
            two_fa_repo,
        }
    }

    pub async fn build_user_bootstrap(&self, actor_id: ActorId) -> AppResult<UserBootstrapInfo> {
        let actor = self.user_service.load_bootstrap_actor(actor_id).await?;
        let groups = self.user_service.load_groups(actor_id).await?;
        let default_group = actor.group.clone();
        let permissions = self.permissions_for_role(actor_id).await?;
        let has_passkey = self.passkey_repo.has_passkey(actor_id).await?;
        let has_two_fa = self.two_fa_repo.is_enabled(actor_id).await?;
        let oauth_bindings = self.oauth_repo.list_bound_providers(actor_id).await?;

        Ok(UserBootstrapInfo {
            actor,
            groups,
            default_group,
            permissions,
            has_passkey,
            has_two_fa,
            oauth_bindings,
        })
    }

    pub async fn permissions_for_role(&self, actor_id: ActorId) -> AppResult<Vec<String>> {
        let session = self.user_service.load_session_actor(actor_id).await?;
        let ctx = AuthzContext::from_session(&session);
        let mut permissions = vec!["dashboard.view".to_string()];
        if self
            .authz_service
            .authorize_min_role(ctx, Role::Admin)
            .allowed
        {
            permissions.extend([
                "token.manage".to_string(),
                "channel.manage".to_string(),
                "pricing.view".to_string(),
            ]);
        }
        if self
            .authz_service
            .authorize_min_role(ctx, Role::Root)
            .allowed
        {
            permissions.push("root.manage".to_string());
        }
        Ok(permissions)
    }

    pub async fn resolve_request_context(
        &self,
        ctx: AuthResolutionContext,
    ) -> AppResult<(
        Option<AuthenticatedActor>,
        Option<TokenIdentity>,
        Option<TokenPolicy>,
    )> {
        let actor = match ctx.session_actor {
            Some(session) => {
                let group = self
                    .user_service
                    .user_repo
                    .find_default_group(session.actor_id)
                    .await?;
                Some(AuthenticatedActor::from_session(&session, group))
            }
            None => None,
        };

        let token_identity = match ctx.token.as_ref() {
            Some(token) => {
                self.token_service
                    .resolve_token_identity(&token.value)
                    .await?
            }
            None => None,
        };
        let token_policy = match ctx.token.as_ref() {
            Some(token) => {
                self.token_service
                    .resolve_token_policy(&token.value)
                    .await?
            }
            None => None,
        };

        Ok((actor, token_identity, token_policy))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;

    #[derive(Clone, Default)]
    struct TestUserRepo;

    #[async_trait]
    impl UserRepository for TestUserRepo {
        async fn find_username(&self, actor_id: ActorId) -> AppResult<Option<String>> {
            Ok(Some(format!("user-{actor_id}")))
        }

        async fn find_session_actor(&self, actor_id: ActorId) -> AppResult<Option<SessionActor>> {
            Ok(Some(SessionActor {
                actor_id,
                username: format!("user-{actor_id}"),
                role: if actor_id == 1 {
                    "root".into()
                } else {
                    "admin".into()
                },
            }))
        }

        async fn find_session_actor_by_username(
            &self,
            username: &str,
        ) -> AppResult<Option<SessionActor>> {
            let actor_id = if username == "user-1" { 1 } else { 2 };
            Ok(Some(SessionActor {
                actor_id,
                username: username.to_string(),
                role: if actor_id == 1 {
                    "root".into()
                } else {
                    "admin".into()
                },
            }))
        }

        async fn find_default_group(&self, actor_id: ActorId) -> AppResult<Option<String>> {
            Ok(Some(if actor_id == 1 {
                "default".into()
            } else {
                "ops".into()
            }))
        }

        async fn list_groups(&self, actor_id: ActorId) -> AppResult<Vec<String>> {
            Ok(vec!["default".into(), format!("group-{actor_id}")])
        }
    }

    #[derive(Clone, Default)]
    struct TestTokenRepo;

    #[async_trait]
    impl TokenRepository for TestTokenRepo {
        async fn find_token_policy(
            &self,
            _token_id: kernel::TokenId,
        ) -> AppResult<Option<TokenPolicy>> {
            Ok(Some(TokenPolicy {
                cross_group_retry: true,
                model_limits: vec!["gpt-4.1".into()],
                allowed_ips: Vec::new(),
            }))
        }

        async fn find_token_identity_by_value(
            &self,
            token_value: &str,
        ) -> AppResult<Option<TokenIdentity>> {
            Ok(Some(TokenIdentity {
                token_id: 99,
                token_name: Some(token_value.into()),
                token_group: Some("default".into()),
                specific_channel_id: None,
            }))
        }

        async fn find_token_policy_by_value(
            &self,
            _token_value: &str,
        ) -> AppResult<Option<TokenPolicy>> {
            self.find_token_policy(99).await
        }
    }

    #[derive(Clone, Default)]
    struct TestOAuthRepo;

    #[async_trait]
    impl OAuthRepository for TestOAuthRepo {
        async fn list_bound_providers(&self, _actor_id: ActorId) -> AppResult<Vec<String>> {
            Ok(vec!["github".into(), "discord".into()])
        }
    }

    #[derive(Clone, Default)]
    struct TestPasskeyRepo;

    #[async_trait]
    impl PasskeyRepository for TestPasskeyRepo {
        async fn has_passkey(&self, _actor_id: ActorId) -> AppResult<bool> {
            Ok(true)
        }
    }

    #[derive(Clone, Default)]
    struct TestTwoFaRepo;

    #[async_trait]
    impl TwoFaRepository for TestTwoFaRepo {
        async fn is_enabled(&self, _actor_id: ActorId) -> AppResult<bool> {
            Ok(true)
        }
    }

    #[tokio::test]
    async fn user_service_loads_bootstrap_actor() {
        let service = UserService::new(TestUserRepo);
        let actor = service.load_bootstrap_actor(1).await.unwrap();
        assert_eq!(actor.actor_id, 1);
        assert_eq!(actor.group.as_deref(), Some("default"));
    }

    #[tokio::test]
    async fn token_service_resolves_identity_and_policy() {
        let service = TokenService::new(TestTokenRepo);
        let identity = service
            .resolve_token_identity("sk-test")
            .await
            .unwrap()
            .unwrap();
        let policy = service
            .resolve_token_policy("sk-test")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(identity.token_name.as_deref(), Some("sk-test"));
        assert!(policy.allows_model("gpt-4.1"));
    }

    #[tokio::test]
    async fn auth_service_builds_user_bootstrap_info() {
        let service = AuthService::new(
            TestUserRepo,
            TestTokenRepo,
            TestOAuthRepo,
            TestPasskeyRepo,
            TestTwoFaRepo,
        );
        let bootstrap = service.build_user_bootstrap(1).await.unwrap();
        assert_eq!(bootstrap.actor.actor_id, 1);
        assert!(bootstrap.has_passkey);
        assert!(bootstrap.has_two_fa);
        assert!(
            bootstrap
                .permissions
                .iter()
                .any(|item| item == "root.manage")
        );
    }
}
