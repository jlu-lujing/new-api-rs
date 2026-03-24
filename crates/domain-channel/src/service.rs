use crate::policy::{RetryState, SelectionPolicy};
use crate::repository::{AbilityRepository, ChannelRepository};
use crate::types::{
    CandidateChannel, ChannelAffinityDecision, ChannelSnapshot, SelectedChannel, SelectionDecision,
};
use kernel::{AppError, AppResult, ChannelId};

#[derive(Default)]
pub struct ChannelService;

#[derive(Default)]
pub struct ChannelSelectionService;

#[derive(Default)]
pub struct ChannelHealthService;

#[derive(Default)]
pub struct ChannelAffinityService;

impl ChannelService {
    pub async fn load_channel<C>(
        &self,
        repo: &C,
        channel_id: ChannelId,
    ) -> AppResult<ChannelSnapshot>
    where
        C: ChannelRepository,
    {
        repo.find_by_id(channel_id)
            .await?
            .ok_or_else(|| AppError::NotFound(format!("channel {channel_id}")))
    }

    pub async fn list_candidate_channels<C>(
        &self,
        repo: &C,
        policy: &SelectionPolicy,
    ) -> AppResult<Vec<ChannelSnapshot>>
    where
        C: ChannelRepository,
    {
        match &policy.target_model {
            Some(model) => repo.list_by_model(model).await,
            None => repo.list_enabled().await,
        }
    }
}

impl ChannelSelectionService {
    pub fn select_channel(
        &self,
        policy: &SelectionPolicy,
        snapshots: &[ChannelSnapshot],
        retry_state: &RetryState,
    ) -> SelectionDecision {
        let filtered = Self::apply_filters(policy, snapshots);
        let ordered_candidates = Self::order_candidates(policy, &filtered);
        let total = ordered_candidates.len();
        let (next_retry_state, index) = Self::advance_retry_state(retry_state, total);
        let selected_channel = ordered_candidates
            .get(index)
            .map(|snapshot| SelectedChannel {
                selected_group: Self::infer_selected_group(policy, snapshot),
                snapshot: snapshot.clone(),
                concrete_key: snapshot.credentials.first().cloned(),
                key_index: if snapshot.credentials.is_empty() { None } else { Some(0) },
                selected_by_affinity: false,
            });

        SelectionDecision {
            selected_channel,
            ordered_candidates,
            next_retry_state,
        }
    }

    fn apply_filters(
        policy: &SelectionPolicy,
        snapshots: &[ChannelSnapshot],
    ) -> Vec<ChannelSnapshot> {
        let filtered: Vec<ChannelSnapshot> = snapshots
            .iter()
            .filter(|snapshot| {
                if let Some(target) = &policy.target_model {
                    if !snapshot.supports_model(target) {
                        return false;
                    }
                }
                if let Some(id) = policy.specific_channel_id {
                    if snapshot.channel_id != id {
                        return false;
                    }
                }
                true
            })
            .cloned()
            .collect();

        if policy.specific_channel_id.is_some() {
            return filtered;
        }

        let preferred_group_candidates: Vec<ChannelSnapshot> = filtered
            .iter()
            .filter(|snapshot| Self::matches_policy_group(policy, snapshot))
            .cloned()
            .collect();

        if !preferred_group_candidates.is_empty() && !policy.cross_group_retry {
            preferred_group_candidates
        } else {
            filtered
        }
    }

    fn order_candidates(
        policy: &SelectionPolicy,
        snapshots: &[ChannelSnapshot],
    ) -> Vec<ChannelSnapshot> {
        let mut scored: Vec<CandidateChannel> = snapshots
            .iter()
            .cloned()
            .map(|snapshot| CandidateChannel {
                matches_group: Self::matches_policy_group(policy, &snapshot),
                snapshot,
            })
            .collect();
        scored.sort_by(|a, b| match b.matches_group.cmp(&a.matches_group) {
            std::cmp::Ordering::Equal => match b.snapshot.priority.cmp(&a.snapshot.priority) {
                std::cmp::Ordering::Equal => match b.snapshot.weight.cmp(&a.snapshot.weight) {
                    std::cmp::Ordering::Equal => a.snapshot.channel_id.cmp(&b.snapshot.channel_id),
                    other => other,
                },
                other => other,
            },
            other => other,
        });
        scored
            .into_iter()
            .map(|candidate| candidate.snapshot)
            .collect()
    }

    fn advance_retry_state(state: &RetryState, total: usize) -> (RetryState, usize) {
        let mut next_state = state.clone();
        if next_state.reset_next_attempt {
            next_state.attempt = 0;
            next_state.reset_next_attempt = false;
        }
        if total == 0 {
            return (next_state, 0);
        }
        let index = (next_state.attempt as usize) % total;
        next_state.attempt = next_state.attempt.saturating_add(1);
        (next_state, index)
    }

    pub fn should_continue_retry(
        &self,
        decision: &SelectionDecision,
        policy: &SelectionPolicy,
    ) -> bool {
        !decision.is_empty() && decision.next_retry_state.attempt <= policy.max_retry.max(1)
    }

    fn matches_policy_group(policy: &SelectionPolicy, snapshot: &ChannelSnapshot) -> bool {
        let groups = &snapshot.groups;
        if let Some(using) = &policy.using_group {
            if groups.iter().any(|g| g == using) {
                return true;
            }
        }
        if let Some(user_group) = &policy.user_group {
            if groups.iter().any(|g| g == user_group) {
                return true;
            }
        }
        for auto_group in &policy.auto_groups {
            if groups.iter().any(|g| g == auto_group) {
                return true;
            }
        }
        false
    }

    fn infer_selected_group(
        policy: &SelectionPolicy,
        snapshot: &ChannelSnapshot,
    ) -> Option<String> {
        if let Some(user_group) = &policy.user_group {
            if snapshot.groups.iter().any(|g| g == user_group) {
                return Some(user_group.clone());
            }
        }
        if let Some(using) = &policy.using_group {
            if snapshot.groups.iter().any(|g| g == using) {
                return Some(using.clone());
            }
        }
        for group in &snapshot.groups {
            if policy
                .auto_groups
                .iter()
                .any(|candidate| candidate == group)
            {
                return Some(group.clone());
            }
        }
        snapshot.groups.first().cloned()
    }
}

impl ChannelHealthService {
    pub fn should_mark_unhealthy(&self, attempts: u32, last_error_retryable: bool) -> bool {
        attempts > 0 && !last_error_retryable
    }
}

impl ChannelAffinityService {
    pub fn build_decision(
        &self,
        actor_key: Option<&str>,
        model: Option<&str>,
        selected_channel: Option<&SelectedChannel>,
        ttl_seconds: u64,
    ) -> ChannelAffinityDecision {
        if let (Some(actor_key), Some(model), Some(channel)) = (actor_key, model, selected_channel)
        {
            return ChannelAffinityDecision {
                matched_rule: Some("actor+model".into()),
                cache_key: Some(format!(
                    "{actor_key}:{model}:{}",
                    channel.snapshot.channel_id
                )),
                ttl_seconds: Some(ttl_seconds),
                skip_retry_on_failure: false,
            };
        }
        ChannelAffinityDecision::default()
    }
}

pub struct ChannelResolverService<C, A>
where
    C: ChannelRepository,
    A: AbilityRepository,
{
    pub channel_service: ChannelService,
    pub selection_service: ChannelSelectionService,
    pub ability_repo: A,
    pub channel_repo: C,
}

impl<C, A> ChannelResolverService<C, A>
where
    C: ChannelRepository,
    A: AbilityRepository,
{
    pub fn new(channel_repo: C, ability_repo: A) -> Self {
        Self {
            channel_service: ChannelService,
            selection_service: ChannelSelectionService,
            ability_repo,
            channel_repo,
        }
    }

    pub async fn resolve(
        &self,
        policy: &SelectionPolicy,
        retry_state: &RetryState,
    ) -> AppResult<SelectionDecision> {
        let candidates = self
            .channel_service
            .list_candidate_channels(&self.channel_repo, policy)
            .await?;
        Ok(self
            .selection_service
            .select_channel(policy, &candidates, retry_state))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;

    fn make_snapshot(
        id: i64,
        groups: &[&str],
        priority: i64,
        weight: u32,
        models: &[&str],
    ) -> ChannelSnapshot {
        ChannelSnapshot {
            channel_id: id,
            name: format!("channel-{}", id),
            groups: groups.iter().map(|g| g.to_string()).collect(),
            models: models.iter().map(|m| m.to_string()).collect(),
            priority,
            weight,
            base_url: None,
            credential: None,
        }
    }

    #[test]
    fn selection_prefers_matching_group_and_priority() {
        let service = ChannelSelectionService::default();
        let policy = SelectionPolicy {
            using_group: Some("preferred".into()),
            ..Default::default()
        };
        let snapshots = vec![
            make_snapshot(1, &["other"], 1, 10, &[]),
            make_snapshot(2, &["preferred"], 0, 5, &[]),
            make_snapshot(3, &["preferred"], 2, 1, &[]),
        ];
        let decision = service.select_channel(&policy, &snapshots, &RetryState::default());
        let chosen = decision.selected_channel.unwrap();
        assert_eq!(chosen.snapshot.channel_id, 3);
        assert_eq!(decision.ordered_candidates.len(), 2);
    }

    #[test]
    fn retry_state_advances_with_wraparound() {
        let service = ChannelSelectionService::default();
        let snapshots = vec![
            make_snapshot(1, &["a"], 0, 10, &[]),
            make_snapshot(2, &["b"], 0, 10, &[]),
        ];
        let policy = SelectionPolicy::default();
        let mut state = RetryState::default();
        let first = service.select_channel(&policy, &snapshots, &state);
        assert_eq!(first.selected_channel.unwrap().snapshot.channel_id, 1);
        state = first.next_retry_state;
        let second = service.select_channel(&policy, &snapshots, &state);
        assert_eq!(second.selected_channel.unwrap().snapshot.channel_id, 2);
        let third = service.select_channel(&policy, &snapshots, &second.next_retry_state);
        assert_eq!(third.selected_channel.unwrap().snapshot.channel_id, 1);
    }

    #[test]
    fn infer_selected_group_falls_back_to_snapshot_group() {
        let policy = SelectionPolicy::default();
        let snapshot = make_snapshot(5, &["fallback"], 0, 1, &[]);
        assert_eq!(
            ChannelSelectionService::infer_selected_group(&policy, &snapshot),
            Some("fallback".into())
        );
    }

    #[test]
    fn filters_by_target_model_and_specific_channel() {
        let service = ChannelSelectionService::default();
        let policy = SelectionPolicy {
            target_model: Some("gpt-4.1".into()),
            specific_channel_id: Some(2),
            ..Default::default()
        };
        let snapshots = vec![
            make_snapshot(1, &["default"], 0, 1, &["gpt-4.1"]),
            make_snapshot(2, &["default"], 0, 1, &["gpt-4.1"]),
            make_snapshot(3, &["default"], 0, 1, &["claude-3"]),
        ];
        let decision = service.select_channel(&policy, &snapshots, &RetryState::default());
        assert_eq!(decision.selected_channel.unwrap().snapshot.channel_id, 2);
    }

    #[test]
    fn cross_group_retry_false_keeps_only_matching_groups() {
        let service = ChannelSelectionService::default();
        let policy = SelectionPolicy {
            using_group: Some("vip".into()),
            cross_group_retry: false,
            ..Default::default()
        };
        let snapshots = vec![
            make_snapshot(1, &["default"], 20, 100, &["gpt-4.1"]),
            make_snapshot(2, &["vip"], 1, 1, &["gpt-4.1"]),
            make_snapshot(3, &["fallback"], 30, 100, &["gpt-4.1"]),
        ];

        let decision = service.select_channel(&policy, &snapshots, &RetryState::default());

        assert_eq!(decision.ordered_candidates.len(), 1);
        assert_eq!(decision.selected_channel.unwrap().snapshot.channel_id, 2);
    }

    #[test]
    fn cross_group_retry_true_keeps_non_matching_groups_as_fallback() {
        let service = ChannelSelectionService::default();
        let policy = SelectionPolicy {
            using_group: Some("vip".into()),
            cross_group_retry: true,
            ..Default::default()
        };
        let snapshots = vec![
            make_snapshot(1, &["default"], 20, 100, &["gpt-4.1"]),
            make_snapshot(2, &["vip"], 1, 1, &["gpt-4.1"]),
            make_snapshot(3, &["fallback"], 30, 100, &["gpt-4.1"]),
        ];

        let decision = service.select_channel(&policy, &snapshots, &RetryState::default());

        let ordered: Vec<_> = decision
            .ordered_candidates
            .iter()
            .map(|snapshot| snapshot.channel_id)
            .collect();
        assert_eq!(ordered, vec![2, 3, 1]);
    }

    #[test]
    fn user_group_is_used_for_selected_group_when_present() {
        let snapshot = make_snapshot(7, &["vip", "fallback"], 0, 1, &["gpt-4.1"]);
        let policy = SelectionPolicy {
            user_group: Some("vip".into()),
            using_group: Some("default".into()),
            ..Default::default()
        };

        assert_eq!(
            ChannelSelectionService::infer_selected_group(&policy, &snapshot),
            Some("vip".into())
        );
    }

    #[test]
    fn retry_guard_uses_max_retry() {
        let service = ChannelSelectionService::default();
        let policy = SelectionPolicy {
            max_retry: 1,
            ..Default::default()
        };
        let decision = SelectionDecision {
            selected_channel: Some(SelectedChannel::default()),
            ordered_candidates: vec![],
            next_retry_state: RetryState {
                attempt: 2,
                ..RetryState::default()
            },
        };
        assert!(!service.should_continue_retry(&decision, &policy));
    }

    #[test]
    fn affinity_service_builds_cache_key() {
        let service = ChannelAffinityService;
        let decision = service.build_decision(
            Some("actor-1"),
            Some("gpt-4.1"),
            Some(&SelectedChannel {
                snapshot: make_snapshot(7, &["default"], 0, 1, &["gpt-4.1"]),
                ..SelectedChannel::default()
            }),
            60,
        );
        assert!(decision.should_stick());
        assert!(decision.cache_key.unwrap().contains("actor-1:gpt-4.1:7"));
    }

    #[derive(Clone, Default)]
    struct TestChannelRepo;

    #[async_trait]
    impl ChannelRepository for TestChannelRepo {
        async fn find_by_id(&self, channel_id: ChannelId) -> AppResult<Option<ChannelSnapshot>> {
            Ok(Some(make_snapshot(
                channel_id,
                &["default"],
                10,
                100,
                &["gpt-4.1"],
            )))
        }

        async fn list_enabled(&self) -> AppResult<Vec<ChannelSnapshot>> {
            Ok(vec![
                make_snapshot(1, &["default"], 10, 100, &["gpt-4.1"]),
                make_snapshot(2, &["fallback"], 5, 50, &["gpt-4.1"]),
            ])
        }

        async fn list_by_model(&self, model: &str) -> AppResult<Vec<ChannelSnapshot>> {
            Ok(self
                .list_enabled()
                .await?
                .into_iter()
                .filter(|snapshot| snapshot.supports_model(model))
                .collect())
        }
    }

    #[derive(Clone, Default)]
    struct TestAbilityRepo;

    #[async_trait]
    impl AbilityRepository for TestAbilityRepo {
        async fn list_available_groups(&self, _model: &str) -> AppResult<Vec<String>> {
            Ok(vec!["default".into(), "fallback".into()])
        }
    }

    #[tokio::test]
    async fn channel_service_loads_channel() {
        let service = ChannelService;
        let channel = service.load_channel(&TestChannelRepo, 1).await.unwrap();
        assert_eq!(channel.channel_id, 1);
    }

    #[tokio::test]
    async fn resolver_service_selects_best_candidate() {
        let resolver = ChannelResolverService::new(TestChannelRepo, TestAbilityRepo);
        let decision = resolver
            .resolve(
                &SelectionPolicy {
                    using_group: Some("default".into()),
                    target_model: Some("gpt-4.1".into()),
                    ..Default::default()
                },
                &RetryState::default(),
            )
            .await
            .unwrap();
        assert_eq!(decision.selected_channel.unwrap().snapshot.channel_id, 1);
    }
}
