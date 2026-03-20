use async_trait::async_trait;
use kernel::{ActorId, AppResult, TokenId};

/// Wallet quota operations. This is billing-facing only.
#[async_trait]
pub trait UserQuotaRepository: Send + Sync {
    async fn current_quota(&self, actor_id: ActorId) -> AppResult<i64>;
    async fn decrease_quota(&self, actor_id: ActorId, amount: i64) -> AppResult<()>;
    async fn increase_quota(&self, actor_id: ActorId, amount: i64) -> AppResult<()>;
}

/// API token quota operations.
#[async_trait]
pub trait TokenQuotaRepository: Send + Sync {
    async fn decrease_token_quota(&self, token_id: TokenId, amount: i64) -> AppResult<()>;
    async fn increase_token_quota(&self, token_id: TokenId, amount: i64) -> AppResult<()>;
}

/// Business-level billing logs, kept in billing boundary.
#[async_trait]
pub trait BillingLogRepository: Send + Sync {
    async fn record_consume(
        &self,
        actor_id: ActorId,
        request_id: &str,
        source: &str,
        amount: i64,
    ) -> AppResult<()>;

    async fn record_refund(
        &self,
        actor_id: ActorId,
        request_id: &str,
        source: &str,
        amount: i64,
    ) -> AppResult<()>;
}

/// Subscription funding port used by billing.
///
/// Boundary rule:
/// - `domain-billing` depends on this trait only.
/// - `domain-subscription` can provide a service that satisfies this port.
/// - No direct type import from `domain-subscription` is required here.
#[async_trait]
pub trait SubscriptionFundingRepository: Send + Sync {
    async fn reserve_subscription(
        &self,
        actor_id: ActorId,
        request_id: &str,
        amount: i64,
    ) -> AppResult<Option<i64>>;

    async fn settle_subscription_delta(
        &self,
        actor_id: ActorId,
        request_id: &str,
        delta: i64,
    ) -> AppResult<()>;

    async fn refund_subscription(&self, actor_id: ActorId, request_id: &str) -> AppResult<()>;
}
