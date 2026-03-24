use async_trait::async_trait;
use kernel::{ActorId, AppResult, TokenId};

use crate::{
    identity::SessionActor,
    token::{TokenIdentity, TokenPolicy},
};

#[async_trait]
pub trait UserRepository: Send + Sync {
    async fn find_username(&self, actor_id: ActorId) -> AppResult<Option<String>>;
    async fn find_session_actor(&self, actor_id: ActorId) -> AppResult<Option<SessionActor>>;
    async fn find_session_actor_by_username(
        &self,
        username: &str,
    ) -> AppResult<Option<SessionActor>>;
    async fn find_default_group(&self, actor_id: ActorId) -> AppResult<Option<String>>;
    async fn list_groups(&self, actor_id: ActorId) -> AppResult<Vec<String>>;
}

#[async_trait]
pub trait TokenRepository: Send + Sync {
    async fn find_token_policy(&self, token_id: TokenId) -> AppResult<Option<TokenPolicy>>;
    async fn find_token_identity_by_value(
        &self,
        token_value: &str,
    ) -> AppResult<Option<TokenIdentity>>;
    async fn find_token_policy_by_value(&self, token_value: &str)
    -> AppResult<Option<TokenPolicy>>;
}

#[async_trait]
pub trait OAuthRepository: Send + Sync {
    async fn list_bound_providers(&self, actor_id: ActorId) -> AppResult<Vec<String>>;
}

#[async_trait]
pub trait PasskeyRepository: Send + Sync {
    async fn has_passkey(&self, actor_id: ActorId) -> AppResult<bool>;
}

#[async_trait]
pub trait TwoFaRepository: Send + Sync {
    async fn is_enabled(&self, actor_id: ActorId) -> AppResult<bool>;
}
