use crate::BillingSource;
use kernel::{ActorId, TokenId};
use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BillingSessionState {
    Reserved,
    Settled,
    Refunded,
    Failed,
}

impl Default for BillingSessionState {
    fn default() -> Self {
        BillingSessionState::Reserved
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequestKey(String);

impl RequestKey {
    pub fn new(key: impl Into<String>) -> Self {
        Self(key.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for RequestKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillingSession {
    pub actor_id: ActorId,
    pub token_id: Option<TokenId>,
    pub source: BillingSource,
    pub request_key: RequestKey,
    pub reserved_amount: i64,
    pub settled_amount: Option<i64>,
    pub state: BillingSessionState,
}

impl BillingSession {
    pub fn new(
        actor_id: ActorId,
        token_id: Option<TokenId>,
        source: BillingSource,
        request_key: RequestKey,
        reserved_amount: i64,
    ) -> Self {
        Self {
            actor_id,
            token_id,
            source,
            request_key,
            reserved_amount,
            settled_amount: None,
            state: BillingSessionState::Reserved,
        }
    }

    pub fn mark_settled(&mut self, amount: i64) {
        self.settled_amount = Some(amount);
        self.state = BillingSessionState::Settled;
    }

    pub fn mark_refunded(&mut self) {
        self.state = BillingSessionState::Refunded;
    }

    pub fn mark_failed(&mut self) {
        if self.state != BillingSessionState::Settled {
            self.state = BillingSessionState::Failed;
        }
    }

    pub fn is_idempotent_match(&self, key: &RequestKey) -> bool {
        self.request_key == *key
    }

    pub fn is_terminal(&self) -> bool {
        matches!(
            self.state,
            BillingSessionState::Settled
                | BillingSessionState::Refunded
                | BillingSessionState::Failed
        )
    }

    pub fn remaining_delta(&self) -> Option<i64> {
        self.settled_amount
            .map(|settled| settled - self.reserved_amount)
    }
}

#[cfg(test)]
mod tests {
    use super::{BillingSession, BillingSessionState, RequestKey};
    use crate::BillingSource;

    fn default_session() -> BillingSession {
        BillingSession::new(
            1,
            Some(10),
            BillingSource::Wallet,
            RequestKey::new("match"),
            1000,
        )
    }

    #[test]
    fn transitions_reflect_states() {
        let mut session = default_session();
        assert_eq!(session.state, BillingSessionState::Reserved);

        session.mark_settled(900);
        assert_eq!(session.state, BillingSessionState::Settled);
        assert_eq!(session.settled_amount, Some(900));

        session.mark_refunded();
        assert_eq!(session.state, BillingSessionState::Refunded);
    }

    #[test]
    fn mark_failed_only_before_settled() {
        let mut session = default_session();
        session.mark_failed();
        assert_eq!(session.state, BillingSessionState::Failed);

        let mut session = default_session();
        session.mark_settled(500);
        session.mark_failed();
        assert_eq!(session.state, BillingSessionState::Settled);
    }

    #[test]
    fn request_key_matching() {
        let session =
            BillingSession::new(1, None, BillingSource::Wallet, RequestKey::new("abc"), 200);
        let matching = RequestKey::new("abc");
        let other = RequestKey::new("xyz");
        assert!(session.is_idempotent_match(&matching));
        assert!(!session.is_idempotent_match(&other));
    }

    #[test]
    fn remaining_delta_tracks_settlement_difference() {
        let mut session = default_session();
        session.mark_settled(800);
        assert_eq!(session.remaining_delta(), Some(-200));
        assert!(session.is_terminal());
    }
}
