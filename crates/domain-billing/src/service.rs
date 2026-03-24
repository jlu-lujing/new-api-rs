use async_trait::async_trait;
use kernel::{ActorId, AppError, AppResult, TokenId};

use crate::{
    BillingLogRepository, BillingPreference, BillingSession, BillingSource, RequestKey,
    ReserveResult, SubscriptionFundingRepository, TokenQuotaRepository, UserQuotaRepository,
};

#[derive(Debug, Clone)]
pub struct BillingStartInput {
    pub actor_id: ActorId,
    pub token_id: Option<TokenId>,
    pub request_key: RequestKey,
    pub preference: BillingPreference,
    pub reserve_amount: i64,
}

#[derive(Clone)]
pub struct BillingServiceDeps<U, T, L>
where
    U: UserQuotaRepository,
    T: TokenQuotaRepository,
    L: BillingLogRepository,
{
    pub user_quota_repo: U,
    pub token_quota_repo: T,
    pub billing_log_repo: L,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BillingSnapshot {
    pub source: BillingSource,
    pub reserved_amount: i64,
    pub settled_amount: Option<i64>,
    pub terminal: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BillingFinalizeDecision {
    Settle(i64),
    Refund(i64),
    Noop,
}

#[async_trait]
pub trait BillingService: Send + Sync {
    async fn start_session(&self, input: BillingStartInput) -> AppResult<BillingSession>;
    async fn settle(&self, session: &mut BillingSession, actual_amount: i64) -> AppResult<()>;
    async fn refund(&self, session: &mut BillingSession) -> AppResult<()>;
    async fn snapshot(&self, session: &BillingSession) -> AppResult<BillingSnapshot>;
}

pub struct SimpleBillingService<U, T, L>
where
    U: UserQuotaRepository,
    T: TokenQuotaRepository,
    L: BillingLogRepository,
{
    deps: BillingServiceDeps<U, T, L>,
}

impl<U, T, L> SimpleBillingService<U, T, L>
where
    U: UserQuotaRepository,
    T: TokenQuotaRepository,
    L: BillingLogRepository,
{
    pub fn new(deps: BillingServiceDeps<U, T, L>) -> Self {
        Self { deps }
    }

    pub fn select_source(&self, preference: BillingPreference) -> BillingSource {
        preference.primary_source()
    }

    pub fn finalize_decision(
        &self,
        session: &BillingSession,
        actual_amount: Option<i64>,
        request_succeeded: bool,
    ) -> BillingFinalizeDecision {
        if session.is_terminal() {
            return BillingFinalizeDecision::Noop;
        }
        if request_succeeded {
            BillingFinalizeDecision::Settle(actual_amount.unwrap_or(session.reserved_amount))
        } else {
            BillingFinalizeDecision::Refund(
                session.settled_amount.unwrap_or(session.reserved_amount),
            )
        }
    }
}

#[async_trait]
impl<U, T, L> BillingService for SimpleBillingService<U, T, L>
where
    U: UserQuotaRepository + Send + Sync,
    T: TokenQuotaRepository + Send + Sync,
    L: BillingLogRepository + Send + Sync,
{
    async fn start_session(&self, input: BillingStartInput) -> AppResult<BillingSession> {
        if input.reserve_amount < 0 {
            return Err(AppError::InvalidInput(
                "reserve_amount must be >= 0".to_string(),
            ));
        }

        let source = self.select_source(input.preference);

        if input.reserve_amount > 0 {
            self.deps
                .user_quota_repo
                .decrease_quota(input.actor_id, input.reserve_amount)
                .await?;
            if let Some(token_id) = input.token_id {
                self.deps
                    .token_quota_repo
                    .decrease_token_quota(token_id, input.reserve_amount)
                    .await?;
            }
        }

        Ok(BillingSession::new(
            input.actor_id,
            input.token_id,
            source,
            input.request_key,
            input.reserve_amount,
        ))
    }

    async fn settle(&self, session: &mut BillingSession, actual_amount: i64) -> AppResult<()> {
        let delta = actual_amount - session.reserved_amount;
        session.mark_settled(actual_amount);
        if delta > 0 {
            self.deps
                .user_quota_repo
                .decrease_quota(session.actor_id, delta)
                .await?;
            if let Some(token_id) = session.token_id {
                self.deps
                    .token_quota_repo
                    .decrease_token_quota(token_id, delta)
                    .await?;
            }
        } else if delta < 0 {
            let refund_amount = -delta;
            self.deps
                .user_quota_repo
                .increase_quota(session.actor_id, refund_amount)
                .await?;
            if let Some(token_id) = session.token_id {
                self.deps
                    .token_quota_repo
                    .increase_token_quota(token_id, refund_amount)
                    .await?;
            }
        }
        self.deps
            .billing_log_repo
            .record_consume(
                session.actor_id,
                session.request_key.as_str(),
                session.source.as_str(),
                actual_amount,
            )
            .await
    }

    async fn refund(&self, session: &mut BillingSession) -> AppResult<()> {
        let amount = session.settled_amount.unwrap_or(session.reserved_amount);
        session.mark_refunded();
        if amount > 0 {
            self.deps
                .user_quota_repo
                .increase_quota(session.actor_id, amount)
                .await?;
            if let Some(token_id) = session.token_id {
                self.deps
                    .token_quota_repo
                    .increase_token_quota(token_id, amount)
                    .await?;
            }
        }
        self.deps
            .billing_log_repo
            .record_refund(
                session.actor_id,
                session.request_key.as_str(),
                session.source.as_str(),
                amount,
            )
            .await
    }

    async fn snapshot(&self, session: &BillingSession) -> AppResult<BillingSnapshot> {
        Ok(BillingSnapshot {
            source: session.source,
            reserved_amount: session.reserved_amount,
            settled_amount: session.settled_amount,
            terminal: session.is_terminal(),
        })
    }
}

#[allow(dead_code)]
pub struct BillingFundingService<S>
where
    S: SubscriptionFundingRepository,
{
    pub subscription_repo: S,
}

impl<S> BillingFundingService<S>
where
    S: SubscriptionFundingRepository,
{
    #[allow(dead_code)]
    pub fn new(subscription_repo: S) -> Self {
        Self { subscription_repo }
    }

    #[allow(dead_code)]
    pub async fn reserve_from_subscription(
        &self,
        actor_id: ActorId,
        request_key: &RequestKey,
        amount: i64,
    ) -> AppResult<Option<ReserveResult>> {
        let reserved = self
            .subscription_repo
            .reserve_subscription(actor_id, request_key.as_str(), amount)
            .await?;
        Ok(reserved.map(|reserved_amount| ReserveResult {
            source: BillingSource::Subscription,
            amount: reserved_amount,
            reservation_id: Some(request_key.to_string()),
        }))
    }
}

#[cfg(test)]
mod tests {
    use crate::service::BillingFinalizeDecision;
    use crate::{
        BillingLogRepository, BillingPreference, BillingService, BillingServiceDeps,
        BillingSessionState, BillingSource, BillingStartInput, RequestKey, SimpleBillingService,
        TokenQuotaRepository, UserQuotaRepository,
    };
    use async_trait::async_trait;
    use kernel::{AppError, AppResult, TokenId};

    struct DummyRepo {}

    #[async_trait]
    impl BillingLogRepository for DummyRepo {
        async fn record_consume(
            &self,
            _actor_id: kernel::ActorId,
            _request_id: &str,
            _source: &str,
            _amount: i64,
        ) -> AppResult<()> {
            Ok(())
        }

        async fn record_refund(
            &self,
            _actor_id: kernel::ActorId,
            _request_id: &str,
            _source: &str,
            _amount: i64,
        ) -> AppResult<()> {
            Ok(())
        }
    }

    #[async_trait]
    impl TokenQuotaRepository for DummyRepo {
        async fn decrease_token_quota(&self, _token_id: TokenId, _amount: i64) -> AppResult<()> {
            Ok(())
        }

        async fn increase_token_quota(&self, _token_id: TokenId, _amount: i64) -> AppResult<()> {
            Ok(())
        }
    }

    #[async_trait]
    impl UserQuotaRepository for DummyRepo {
        async fn current_quota(&self, _actor_id: kernel::ActorId) -> AppResult<i64> {
            Ok(0)
        }

        async fn decrease_quota(&self, _actor_id: kernel::ActorId, _amount: i64) -> AppResult<()> {
            Ok(())
        }

        async fn increase_quota(&self, _actor_id: kernel::ActorId, _amount: i64) -> AppResult<()> {
            Ok(())
        }
    }

    #[tokio::test]
    async fn start_session_requires_nonnegative() {
        let deps = BillingServiceDeps {
            user_quota_repo: DummyRepo {},
            token_quota_repo: DummyRepo {},
            billing_log_repo: DummyRepo {},
        };
        let svc = SimpleBillingService::new(deps);
        let input = BillingStartInput {
            actor_id: 1,
            token_id: None,
            request_key: RequestKey::new("k"),
            preference: BillingPreference::WalletOnly,
            reserve_amount: -1,
        };
        let res = svc.start_session(input).await;
        assert!(matches!(res, Err(AppError::InvalidInput(_))));
    }

    #[tokio::test]
    async fn start_session_produces_reserved_state() {
        let deps = BillingServiceDeps {
            user_quota_repo: DummyRepo {},
            token_quota_repo: DummyRepo {},
            billing_log_repo: DummyRepo {},
        };
        let svc = SimpleBillingService::new(deps);
        let input = BillingStartInput {
            actor_id: 2,
            token_id: Some(3),
            request_key: RequestKey::new("abc"),
            preference: BillingPreference::WalletFirst,
            reserve_amount: 150,
        };
        let session = svc.start_session(input).await.unwrap();
        assert_eq!(session.state, BillingSessionState::Reserved);
        assert_eq!(session.request_key.as_str(), "abc");
    }

    #[tokio::test]
    async fn settle_and_snapshot_reflect_terminal_state() {
        let deps = BillingServiceDeps {
            user_quota_repo: DummyRepo {},
            token_quota_repo: DummyRepo {},
            billing_log_repo: DummyRepo {},
        };
        let svc = SimpleBillingService::new(deps);
        let mut session = svc
            .start_session(BillingStartInput {
                actor_id: 2,
                token_id: None,
                request_key: RequestKey::new("settle"),
                preference: BillingPreference::SubscriptionFirst,
                reserve_amount: 100,
            })
            .await
            .unwrap();
        svc.settle(&mut session, 90).await.unwrap();
        let snapshot = svc.snapshot(&session).await.unwrap();
        assert_eq!(snapshot.source, BillingSource::Subscription);
        assert_eq!(snapshot.settled_amount, Some(90));
        assert!(snapshot.terminal);
    }

    #[tokio::test]
    async fn refund_marks_session_refunded() {
        let deps = BillingServiceDeps {
            user_quota_repo: DummyRepo {},
            token_quota_repo: DummyRepo {},
            billing_log_repo: DummyRepo {},
        };
        let svc = SimpleBillingService::new(deps);
        let mut session = svc
            .start_session(BillingStartInput {
                actor_id: 3,
                token_id: None,
                request_key: RequestKey::new("refund"),
                preference: BillingPreference::WalletOnly,
                reserve_amount: 88,
            })
            .await
            .unwrap();
        svc.refund(&mut session).await.unwrap();
        assert_eq!(session.state, BillingSessionState::Refunded);
    }

    #[tokio::test]
    async fn finalize_decision_reflects_request_outcome() {
        let deps = BillingServiceDeps {
            user_quota_repo: DummyRepo {},
            token_quota_repo: DummyRepo {},
            billing_log_repo: DummyRepo {},
        };
        let svc = SimpleBillingService::new(deps);
        let session = svc
            .start_session(BillingStartInput {
                actor_id: 4,
                token_id: None,
                request_key: RequestKey::new("decision"),
                preference: BillingPreference::WalletOnly,
                reserve_amount: 77,
            })
            .await
            .unwrap();
        assert_eq!(
            svc.finalize_decision(&session, Some(50), true),
            BillingFinalizeDecision::Settle(50)
        );
        assert_eq!(
            svc.finalize_decision(&session, None, false),
            BillingFinalizeDecision::Refund(77)
        );
    }
}
