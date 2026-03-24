use crate::app::{
    Application, RuntimeSnapshotRefreshResult, RuntimeSnapshotRefreshService, WorkerRuntimeSettings,
};
use axum::Router;
use http_admin::AdminState;
use infra_config::RuntimeConfig;
use infra_observability::{RequestEvent, RequestLogFields};
use integration_codex::{
    CodexCredentialRefreshService, CodexUsageRecord, CodexUsageService, RefreshRequest,
    RefreshResult, UsageQuery,
};
use kernel::{RequestId, RouteTag};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

type WorkerExecuteFuture<'a> =
    Pin<Box<dyn Future<Output = anyhow::Result<WorkerRunResult>> + Send + 'a>>;
type WorkerExecuteFn = for<'a> fn(&'a WorkerExecutionContext) -> WorkerExecuteFuture<'a>;
type WorkerIntervalFn = fn(&WorkerRuntimeSettings) -> Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkerDescriptor {
    pub name: &'static str,
    pub interval: Duration,
    pub run_on_startup: bool,
    pub run_in_background: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct WorkerSpec {
    pub kind: WorkerKind,
    pub name: &'static str,
    pub variant_name: &'static str,
    pub action: &'static str,
    pub interval: WorkerIntervalFn,
    pub schedule_policy: WorkerSchedulePolicy,
    pub run_on_startup: bool,
    pub run_in_background: bool,
    pub execute: WorkerExecuteFn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkerSchedulePolicy {
    AfterCompletionDelay,
}

impl WorkerSpec {
    fn for_kind(kind: WorkerKind) -> &'static WorkerSpec {
        WORKER_KIND_REGISTRY
            .iter()
            .find(|spec| spec.kind == kind)
            .expect("worker kind must exist in registry")
    }

    fn interval(self, ctx: &WorkerPlanningContext) -> Duration {
        (self.interval)(&ctx.worker_runtime)
    }

    async fn current_interval(self, ctx: &WorkerExecutionContext) -> Duration {
        let runtime = ctx.config_store.snapshot_runtime().await;
        let worker_runtime = WorkerRuntimeSettings::from(&runtime);
        (self.interval)(&worker_runtime)
    }

    fn descriptor(self, interval: Duration) -> WorkerDescriptor {
        WorkerDescriptor {
            name: self.name,
            interval,
            run_on_startup: self.run_on_startup,
            run_in_background: self.run_in_background,
        }
    }

    fn plan(self, ctx: &WorkerPlanningContext) -> WorkerPlan {
        let spec = self;
        WorkerPlan {
            descriptor: spec.descriptor(spec.interval(ctx)),
            spec,
        }
    }

    async fn execute(self, ctx: &WorkerExecutionContext) -> anyhow::Result<WorkerRunResult> {
        (self.execute)(ctx).await
    }

    fn event_path(self) -> String {
        format!("/internal/workers/{}", self.name)
    }

    fn request_id(self) -> RequestId {
        RequestId(format!("worker-{}", self.name))
    }

    fn message(self, result: &anyhow::Result<WorkerRunResult>) -> (u16, String) {
        match result {
            Ok(result) => result.format_with(&self),
            Err(err) => (500, format!("{} failed: {err}", self.name)),
        }
    }

    fn event(self, result: &anyhow::Result<WorkerRunResult>) -> RequestEvent {
        let (status, message) = self.message(result);
        RequestEvent::new(
            RequestLogFields {
                request_id: self.request_id(),
                route_tag: RouteTag::Worker,
                method: "WORKER".into(),
                path: self.event_path(),
                status,
            },
            Some(message),
        )
    }
}

#[derive(Clone)]
pub struct WorkerPlanningContext {
    pub worker_runtime: WorkerRuntimeSettings,
}

#[derive(Clone)]
pub struct WorkerExecutionContext {
    pub admin_state: AdminState,
    pub codex_refresh_service: Arc<CodexCredentialRefreshService>,
    pub codex_usage_service: Arc<CodexUsageService>,
    pub config_store: Arc<infra_config::ConfigStore>,
    pub observability: Arc<infra_observability::ObservabilityComponents>,
    pub runtime_snapshot_refresh_service: Arc<RuntimeSnapshotRefreshService>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkerKind {
    RuntimeSnapshotRefresh,
    RuntimeConfigReload,
    CodexCredentialRefresh,
    CodexUsageSync,
    SubscriptionExpireMaintenance,
    SubscriptionResetMaintenance,
    SubscriptionReservationCleanup,
}

const WORKER_KIND_REGISTRY: &[WorkerSpec] = &[
    WorkerSpec {
        kind: WorkerKind::RuntimeSnapshotRefresh,
        name: "runtime-snapshot-refresh",
        variant_name: "runtime_snapshot_refresh",
        action: "refreshed",
        interval: interval_runtime_snapshot_refresh,
        schedule_policy: WorkerSchedulePolicy::AfterCompletionDelay,
        run_on_startup: true,
        run_in_background: true,
        execute: execute_runtime_snapshot_refresh,
    },
    WorkerSpec {
        kind: WorkerKind::RuntimeConfigReload,
        name: "runtime-config-reload",
        variant_name: "runtime_config_reload",
        action: "reloaded",
        interval: interval_runtime_config_reload,
        schedule_policy: WorkerSchedulePolicy::AfterCompletionDelay,
        run_on_startup: true,
        run_in_background: true,
        execute: execute_runtime_config_reload,
    },
    WorkerSpec {
        kind: WorkerKind::CodexCredentialRefresh,
        name: "codex-credential-refresh",
        variant_name: "codex_credential_refresh",
        action: "refreshed",
        interval: interval_codex_credential_refresh,
        schedule_policy: WorkerSchedulePolicy::AfterCompletionDelay,
        run_on_startup: true,
        run_in_background: true,
        execute: execute_codex_credential_refresh,
    },
    WorkerSpec {
        kind: WorkerKind::CodexUsageSync,
        name: "codex-usage-sync",
        variant_name: "codex_usage_sync",
        action: "synced",
        interval: interval_codex_usage_sync,
        schedule_policy: WorkerSchedulePolicy::AfterCompletionDelay,
        run_on_startup: true,
        run_in_background: true,
        execute: execute_codex_usage_sync,
    },
    WorkerSpec {
        kind: WorkerKind::SubscriptionExpireMaintenance,
        name: "subscription-expire-maintenance",
        variant_name: "subscription_expire_maintenance",
        action: "expired",
        interval: interval_runtime_config_reload,
        schedule_policy: WorkerSchedulePolicy::AfterCompletionDelay,
        run_on_startup: true,
        run_in_background: true,
        execute: execute_subscription_expire_maintenance,
    },
    WorkerSpec {
        kind: WorkerKind::SubscriptionResetMaintenance,
        name: "subscription-reset-maintenance",
        variant_name: "subscription_reset_maintenance",
        action: "reset",
        interval: interval_runtime_config_reload,
        schedule_policy: WorkerSchedulePolicy::AfterCompletionDelay,
        run_on_startup: true,
        run_in_background: true,
        execute: execute_subscription_reset_maintenance,
    },
    WorkerSpec {
        kind: WorkerKind::SubscriptionReservationCleanup,
        name: "subscription-reservation-cleanup",
        variant_name: "subscription_reservation_cleanup",
        action: "cleaned",
        interval: interval_runtime_config_reload,
        schedule_policy: WorkerSchedulePolicy::AfterCompletionDelay,
        run_on_startup: true,
        run_in_background: true,
        execute: execute_subscription_reservation_cleanup,
    },
];

fn interval_runtime_snapshot_refresh(settings: &WorkerRuntimeSettings) -> Duration {
    Duration::from_secs(settings.runtime_snapshot_refresh_interval_seconds)
}

fn interval_runtime_config_reload(settings: &WorkerRuntimeSettings) -> Duration {
    Duration::from_secs(settings.runtime_config_reload_interval_seconds)
}

fn interval_codex_credential_refresh(settings: &WorkerRuntimeSettings) -> Duration {
    Duration::from_secs(settings.codex_credential_refresh_interval_seconds)
}

fn interval_codex_usage_sync(settings: &WorkerRuntimeSettings) -> Duration {
    Duration::from_secs(settings.codex_usage_sync_interval_seconds)
}

fn execute_runtime_snapshot_refresh<'a>(
    ctx: &'a WorkerExecutionContext,
) -> WorkerExecuteFuture<'a> {
    Box::pin(async move {
        ctx.runtime_snapshot_refresh_service
            .refresh_all()
            .await
            .map(Into::into)
    })
}

fn execute_runtime_config_reload<'a>(ctx: &'a WorkerExecutionContext) -> WorkerExecuteFuture<'a> {
    Box::pin(async move {
        ctx.config_store.reload_runtime_from_env().await;
        let snapshot = ctx.config_store.snapshot_runtime().await;
        Ok(RuntimeConfigReloadResult::from(&snapshot).into())
    })
}

fn execute_codex_credential_refresh<'a>(
    ctx: &'a WorkerExecutionContext,
) -> WorkerExecuteFuture<'a> {
    Box::pin(async move {
        let result = ctx.codex_refresh_service.refresh(RefreshRequest {
            channel_id: 1,
            credential: "codex-default".into(),
        })?;
        Ok(result.into())
    })
}

fn execute_codex_usage_sync<'a>(ctx: &'a WorkerExecutionContext) -> WorkerExecuteFuture<'a> {
    Box::pin(async move {
        let records = ctx.codex_usage_service.query(UsageQuery {
            channel_id: 1,
            from_unix: 0,
            to_unix: 60,
        })?;
        Ok(CodexUsageSyncResult { records }.into())
    })
}

fn execute_subscription_expire_maintenance<'a>(
    ctx: &'a WorkerExecutionContext,
) -> WorkerExecuteFuture<'a> {
    Box::pin(async move {
        let expired_count = ctx
            .admin_state
            .expire_due_subscriptions()
            .await
            .map_err(anyhow::Error::msg)?;
        Ok(SubscriptionExpireMaintenanceResult { expired_count }.into())
    })
}

fn execute_subscription_reset_maintenance<'a>(
    ctx: &'a WorkerExecutionContext,
) -> WorkerExecuteFuture<'a> {
    Box::pin(async move {
        let reset_count = ctx
            .admin_state
            .reset_due_subscriptions()
            .await
            .map_err(anyhow::Error::msg)?;
        Ok(SubscriptionResetMaintenanceResult { reset_count }.into())
    })
}

fn execute_subscription_reservation_cleanup<'a>(
    ctx: &'a WorkerExecutionContext,
) -> WorkerExecuteFuture<'a> {
    Box::pin(async move {
        let cleaned_count = ctx
            .admin_state
            .cleanup_stale_subscription_reservations()
            .await
            .map_err(anyhow::Error::msg)?;
        Ok(SubscriptionReservationCleanupResult { cleaned_count }.into())
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeConfigReloadResult {
    pub retry_times: u32,
    pub channel_affinity_enabled: bool,
    pub model_request_rate_limit_enabled: bool,
    pub runtime_snapshot_refresh_interval_seconds: u64,
    pub runtime_config_reload_interval_seconds: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodexUsageSyncResult {
    pub records: Vec<CodexUsageRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubscriptionExpireMaintenanceResult {
    pub expired_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubscriptionResetMaintenanceResult {
    pub reset_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubscriptionReservationCleanupResult {
    pub cleaned_count: u64,
}

impl From<&RuntimeConfig> for RuntimeConfigReloadResult {
    fn from(value: &RuntimeConfig) -> Self {
        Self {
            retry_times: value.retry_times,
            channel_affinity_enabled: value.channel_affinity_enabled,
            model_request_rate_limit_enabled: value.model_request_rate_limit_enabled,
            runtime_snapshot_refresh_interval_seconds: value
                .runtime_snapshot_refresh_interval_seconds,
            runtime_config_reload_interval_seconds: value.runtime_config_reload_interval_seconds,
        }
    }
}

trait WorkerSummary {
    fn worker_spec(&self) -> &'static WorkerSpec;
    fn summary_fields(&self) -> Vec<(&'static str, String)>;
}

impl WorkerSummary for RuntimeSnapshotRefreshResult {
    fn worker_spec(&self) -> &'static WorkerSpec {
        WorkerSpec::for_kind(WorkerKind::RuntimeSnapshotRefresh)
    }

    fn summary_fields(&self) -> Vec<(&'static str, String)> {
        vec![
            ("token_identities", self.token_identity_count.to_string()),
            ("token_policies", self.token_policy_count.to_string()),
            ("channel_snapshots", self.channel_snapshot_count.to_string()),
        ]
    }
}

impl WorkerSummary for RuntimeConfigReloadResult {
    fn worker_spec(&self) -> &'static WorkerSpec {
        WorkerSpec::for_kind(WorkerKind::RuntimeConfigReload)
    }

    fn summary_fields(&self) -> Vec<(&'static str, String)> {
        vec![
            ("retry_times", self.retry_times.to_string()),
            (
                "channel_affinity_enabled",
                self.channel_affinity_enabled.to_string(),
            ),
            (
                "model_request_rate_limit_enabled",
                self.model_request_rate_limit_enabled.to_string(),
            ),
            (
                "runtime_snapshot_refresh_interval_seconds",
                self.runtime_snapshot_refresh_interval_seconds.to_string(),
            ),
            (
                "runtime_config_reload_interval_seconds",
                self.runtime_config_reload_interval_seconds.to_string(),
            ),
        ]
    }
}

impl WorkerSummary for RefreshResult {
    fn worker_spec(&self) -> &'static WorkerSpec {
        WorkerSpec::for_kind(WorkerKind::CodexCredentialRefresh)
    }

    fn summary_fields(&self) -> Vec<(&'static str, String)> {
        vec![
            ("channel_id", self.channel_id.to_string()),
            ("next_expire_unix", self.next_expire_unix.to_string()),
            ("access_token", self.access_token.clone()),
        ]
    }
}

impl WorkerSummary for CodexUsageSyncResult {
    fn worker_spec(&self) -> &'static WorkerSpec {
        WorkerSpec::for_kind(WorkerKind::CodexUsageSync)
    }

    fn summary_fields(&self) -> Vec<(&'static str, String)> {
        let total_tokens: i64 = self.records.iter().map(|record| record.tokens).sum();
        let total_requests: i64 = self.records.iter().map(|record| record.requests).sum();
        vec![
            ("records", self.records.len().to_string()),
            ("total_tokens", total_tokens.to_string()),
            ("total_requests", total_requests.to_string()),
        ]
    }
}

impl WorkerSummary for SubscriptionExpireMaintenanceResult {
    fn worker_spec(&self) -> &'static WorkerSpec {
        WorkerSpec::for_kind(WorkerKind::SubscriptionExpireMaintenance)
    }

    fn summary_fields(&self) -> Vec<(&'static str, String)> {
        vec![("expired_count", self.expired_count.to_string())]
    }
}

impl WorkerSummary for SubscriptionResetMaintenanceResult {
    fn worker_spec(&self) -> &'static WorkerSpec {
        WorkerSpec::for_kind(WorkerKind::SubscriptionResetMaintenance)
    }

    fn summary_fields(&self) -> Vec<(&'static str, String)> {
        vec![("reset_count", self.reset_count.to_string())]
    }
}

impl WorkerSummary for SubscriptionReservationCleanupResult {
    fn worker_spec(&self) -> &'static WorkerSpec {
        WorkerSpec::for_kind(WorkerKind::SubscriptionReservationCleanup)
    }

    fn summary_fields(&self) -> Vec<(&'static str, String)> {
        vec![("cleaned_count", self.cleaned_count.to_string())]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkerRunResult {
    RuntimeSnapshotRefresh(RuntimeSnapshotRefreshResult),
    RuntimeConfigReload(RuntimeConfigReloadResult),
    CodexCredentialRefresh(RefreshResult),
    CodexUsageSync(CodexUsageSyncResult),
    SubscriptionExpireMaintenance(SubscriptionExpireMaintenanceResult),
    SubscriptionResetMaintenance(SubscriptionResetMaintenanceResult),
    SubscriptionReservationCleanup(SubscriptionReservationCleanupResult),
}

impl From<RuntimeSnapshotRefreshResult> for WorkerRunResult {
    fn from(value: RuntimeSnapshotRefreshResult) -> Self {
        Self::RuntimeSnapshotRefresh(value)
    }
}

impl From<RuntimeConfigReloadResult> for WorkerRunResult {
    fn from(value: RuntimeConfigReloadResult) -> Self {
        Self::RuntimeConfigReload(value)
    }
}

impl From<RefreshResult> for WorkerRunResult {
    fn from(value: RefreshResult) -> Self {
        Self::CodexCredentialRefresh(value)
    }
}

impl From<CodexUsageSyncResult> for WorkerRunResult {
    fn from(value: CodexUsageSyncResult) -> Self {
        Self::CodexUsageSync(value)
    }
}

impl From<SubscriptionExpireMaintenanceResult> for WorkerRunResult {
    fn from(value: SubscriptionExpireMaintenanceResult) -> Self {
        Self::SubscriptionExpireMaintenance(value)
    }
}

impl From<SubscriptionResetMaintenanceResult> for WorkerRunResult {
    fn from(value: SubscriptionResetMaintenanceResult) -> Self {
        Self::SubscriptionResetMaintenance(value)
    }
}

impl From<SubscriptionReservationCleanupResult> for WorkerRunResult {
    fn from(value: SubscriptionReservationCleanupResult) -> Self {
        Self::SubscriptionReservationCleanup(value)
    }
}

impl WorkerRunResult {
    fn as_summary(&self) -> &dyn WorkerSummary {
        match self {
            WorkerRunResult::RuntimeSnapshotRefresh(result) => result,
            WorkerRunResult::RuntimeConfigReload(result) => result,
            WorkerRunResult::CodexCredentialRefresh(result) => result,
            WorkerRunResult::CodexUsageSync(result) => result,
            WorkerRunResult::SubscriptionExpireMaintenance(result) => result,
            WorkerRunResult::SubscriptionResetMaintenance(result) => result,
            WorkerRunResult::SubscriptionReservationCleanup(result) => result,
        }
    }

    fn spec(&self) -> &'static WorkerSpec {
        self.as_summary().worker_spec()
    }

    fn variant_name(&self) -> &'static str {
        self.spec().variant_name
    }

    fn summary_fields(&self) -> Vec<(&'static str, String)> {
        self.as_summary().summary_fields()
    }

    fn summary_message(&self) -> String {
        self.summary_fields()
            .into_iter()
            .map(|(key, value)| format!("{key}={value}"))
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn format_with(&self, spec: &WorkerSpec) -> (u16, String) {
        if self.spec().kind != spec.kind {
            return (
                500,
                format!("{} failed: mismatched worker result", spec.name),
            );
        }
        (
            200,
            format!("{} {} {}", spec.name, spec.action, self.summary_message()),
        )
    }
}

#[derive(Clone)]
pub struct WorkerPlan {
    spec: WorkerSpec,
    descriptor: WorkerDescriptor,
}

impl WorkerPlan {
    pub fn descriptor(&self) -> &WorkerDescriptor {
        &self.descriptor
    }

    fn build_event(&self, result: &anyhow::Result<WorkerRunResult>) -> RequestEvent {
        self.spec.event(result)
    }

    pub async fn run_once(&self, ctx: &WorkerExecutionContext) -> anyhow::Result<WorkerRunResult> {
        let result = self.spec.execute(ctx).await;

        ctx.observability
            .record_request_event(self.build_event(&result))
            .await;

        result
    }

    pub fn spawn(self, ctx: Arc<WorkerExecutionContext>) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            loop {
                match self.spec.schedule_policy {
                    WorkerSchedulePolicy::AfterCompletionDelay => {
                        let interval = self.spec.current_interval(&ctx).await;
                        tokio::time::sleep(interval).await;
                    }
                }
                if let Err(err) = self.run_once(&ctx).await {
                    eprintln!("{} failed: {err}", self.descriptor.name);
                }
            }
        })
    }
}

pub struct WorkerPlanFactory;

impl WorkerPlanFactory {
    fn configured_specs() -> &'static [WorkerSpec] {
        WORKER_KIND_REGISTRY
    }

    pub fn collect(ctx: &WorkerPlanningContext) -> Vec<WorkerPlan> {
        Self::configured_specs()
            .iter()
            .map(|spec| spec.plan(ctx))
            .collect()
    }

    pub fn startup_plans(ctx: &WorkerPlanningContext) -> Vec<WorkerPlan> {
        Self::collect(ctx)
            .into_iter()
            .filter(|worker| worker.descriptor().run_on_startup)
            .collect()
    }

    pub fn background_plans(ctx: &WorkerPlanningContext) -> Vec<WorkerPlan> {
        Self::collect(ctx)
            .into_iter()
            .filter(|worker| worker.descriptor().run_in_background)
            .collect()
    }
}

pub fn worker_planning_context(app: &Application) -> WorkerPlanningContext {
    WorkerPlanningContext {
        worker_runtime: app.worker_runtime.clone(),
    }
}

pub fn worker_execution_context(app: &Application) -> WorkerExecutionContext {
    WorkerExecutionContext {
        admin_state: app.admin_state.clone(),
        codex_refresh_service: app.codex_refresh_service.clone(),
        codex_usage_service: app.codex_usage_service.clone(),
        config_store: app.config_store.clone(),
        observability: app.observability.clone(),
        runtime_snapshot_refresh_service: app.runtime_snapshot_refresh_service.clone(),
    }
}

pub fn collect_background_workers(app: &Application) -> Vec<WorkerPlan> {
    WorkerPlanFactory::background_plans(&worker_planning_context(app))
}

pub async fn initialize_application(app: &Application) -> anyhow::Result<()> {
    let planning = worker_planning_context(app);
    let execution = worker_execution_context(app);
    for worker in WorkerPlanFactory::startup_plans(&planning) {
        worker.run_once(&execution).await?;
    }
    Ok(())
}

pub fn spawn_background_workers(app: &Application) -> Vec<tokio::task::JoinHandle<()>> {
    let planning = worker_planning_context(app);
    let execution = Arc::new(worker_execution_context(app));
    WorkerPlanFactory::background_plans(&planning)
        .into_iter()
        .map(|worker| worker.spawn(execution.clone()))
        .collect()
}

pub fn build_router(app: &Application) -> Router {
    Router::new()
        .merge(http_admin::router_with_state(app.admin_state.clone()))
        .merge(http_relay::router_with_state(app.relay_routes.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app;
    use axum::body::{Body, to_bytes};
    use serde_json::Value;

    #[tokio::test]
    async fn initialize_application_refreshes_runtime_snapshots() {
        let application = app::build_application().unwrap();
        initialize_application(&application).await.unwrap();
    }

    #[tokio::test]
    async fn worker_run_once_returns_structured_refresh_result() {
        let application = app::build_application().unwrap();
        let planning = worker_planning_context(&application);
        let execution = worker_execution_context(&application);
        let worker = WorkerPlanFactory::startup_plans(&planning)
            .into_iter()
            .next()
            .unwrap();

        let result = worker.run_once(&execution).await.unwrap();
        let WorkerRunResult::RuntimeSnapshotRefresh(result) = result else {
            panic!("expected runtime snapshot refresh result");
        };

        assert!(result.token_identity_count >= 2);
        assert!(result.token_policy_count >= 2);
        assert!(result.channel_snapshot_count >= 2);

        let events = application.observability.snapshot_request_events().await;
        assert!(events.iter().any(|event| {
            event.fields.route_tag == RouteTag::Worker
                && event.fields.path == "/internal/workers/runtime-snapshot-refresh"
                && event
                    .message
                    .as_deref()
                    .unwrap_or("")
                    .contains("channel_snapshots=2")
        }));
    }

    #[tokio::test]
    async fn worker_run_once_returns_codex_credential_refresh_result() {
        let application = app::build_application().unwrap();
        let planning = worker_planning_context(&application);
        let execution = worker_execution_context(&application);
        let worker = WorkerPlanFactory::startup_plans(&planning)
            .into_iter()
            .find(|worker| worker.descriptor().name == "codex-credential-refresh")
            .unwrap();

        let result = worker.run_once(&execution).await.unwrap();
        let WorkerRunResult::CodexCredentialRefresh(result) = result else {
            panic!("expected codex credential refresh result");
        };

        assert_eq!(result.channel_id, 1);
        assert_eq!(result.next_expire_unix, 86_400);
        assert!(result.access_token.contains("1"));
    }

    #[tokio::test]
    async fn worker_run_once_returns_subscription_expire_maintenance_result() {
        let application = app::build_application().unwrap();
        application
            .admin_state
            .run_transaction(|executor| {
                executor.mutate_rows_as_for::<serde_json::Value, _, _>(
                    infra_db::QueryKey::new("admin.user_subscriptions.list"),
                    |rows| {
                        if let Some(row) = rows.first_mut() {
                            row["state"] = serde_json::Value::from("Active");
                            row["start_time"] = serde_json::Value::from(10);
                            row["end_time"] = serde_json::Value::from(20);
                        }
                        Ok(())
                    },
                )?;
                Ok(())
            })
            .await
            .unwrap();
        let planning = worker_planning_context(&application);
        let execution = worker_execution_context(&application);
        let worker = WorkerPlanFactory::startup_plans(&planning)
            .into_iter()
            .find(|worker| worker.descriptor().name == "subscription-expire-maintenance")
            .unwrap();

        let result = worker.run_once(&execution).await.unwrap();
        let WorkerRunResult::SubscriptionExpireMaintenance(result) = result else {
            panic!("expected subscription expire maintenance result");
        };

        assert_eq!(result.expired_count, 1);
    }

    #[tokio::test]
    async fn worker_run_once_returns_subscription_reset_maintenance_result() {
        let application = app::build_application().unwrap();
        application
            .admin_state
            .run_transaction(|executor| {
                executor.mutate_rows_as_for::<serde_json::Value, _, _>(
                    infra_db::QueryKey::new("admin.user_subscriptions.list"),
                    |rows| {
                        if let Some(row) = rows.first_mut() {
                            row["state"] = serde_json::Value::from("Active");
                            row["start_time"] = serde_json::Value::from(10);
                            row["end_time"] = serde_json::Value::from(4_102_444_800i64);
                            row["last_reset_time"] = serde_json::Value::from(10);
                            row["next_reset_time"] = serde_json::Value::from(20);
                        }
                        Ok(())
                    },
                )?;
                Ok(())
            })
            .await
            .unwrap();
        let planning = worker_planning_context(&application);
        let execution = worker_execution_context(&application);
        let worker = WorkerPlanFactory::startup_plans(&planning)
            .into_iter()
            .find(|worker| worker.descriptor().name == "subscription-reset-maintenance")
            .unwrap();

        let result = worker.run_once(&execution).await.unwrap();
        let WorkerRunResult::SubscriptionResetMaintenance(result) = result else {
            panic!("expected subscription reset maintenance result");
        };

        assert_eq!(result.reset_count, 1);
    }

    #[tokio::test]
    async fn worker_run_once_returns_subscription_reservation_cleanup_result() {
        let application = app::build_application().unwrap();
        application
            .admin_state
            .run_transaction(|executor| {
                executor.replace_rows_as_for(
                    infra_db::QueryKey::new("admin.subscription_reservations.list"),
                    vec![serde_json::json!({
                        "request_id": "req-cleanup-worker",
                        "user_id": 1000,
                        "user_subscription_id": 1,
                        "amount": 5,
                        "created_time": 0
                    })],
                )?;
                Ok(())
            })
            .await
            .unwrap();
        let planning = worker_planning_context(&application);
        let execution = worker_execution_context(&application);
        let worker = WorkerPlanFactory::startup_plans(&planning)
            .into_iter()
            .find(|worker| worker.descriptor().name == "subscription-reservation-cleanup")
            .unwrap();

        let result = worker.run_once(&execution).await.unwrap();
        let WorkerRunResult::SubscriptionReservationCleanup(result) = result else {
            panic!("expected subscription reservation cleanup result");
        };

        assert_eq!(result.cleaned_count, 1);
    }

    #[tokio::test]
    async fn worker_kind_executes_runtime_snapshot_refresh() {
        let application = app::build_application().unwrap();
        let execution = worker_execution_context(&application);

        let result = WorkerSpec::for_kind(WorkerKind::RuntimeSnapshotRefresh)
            .execute(&execution)
            .await
            .unwrap();
        let WorkerRunResult::RuntimeSnapshotRefresh(result) = result else {
            panic!("expected runtime snapshot refresh result");
        };

        assert!(result.token_identity_count >= 2);
        assert!(result.token_policy_count >= 2);
        assert!(result.channel_snapshot_count >= 2);
    }

    #[tokio::test]
    async fn build_router_serves_admin_models_route_from_application_state() {
        let application = app::build_application().unwrap();
        let router = build_router(&application);
        let status_request = axum::http::Request::builder()
            .uri("/api/status")
            .body(Body::empty())
            .unwrap();
        let status_response = tower::util::ServiceExt::oneshot(router.clone(), status_request)
            .await
            .unwrap();
        assert_eq!(status_response.status(), axum::http::StatusCode::OK);
        let status_body = to_bytes(status_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let status_payload: Value = serde_json::from_slice(&status_body).unwrap();
        assert_eq!(status_payload["data"]["admin_backend"], "file");
        assert_eq!(status_payload["data"]["admin_persistent"], true);
        assert!(
            status_payload["data"]["admin_backend_path"]
                .as_str()
                .unwrap_or_default()
                .contains("admin-query-store")
        );

        let request = axum::http::Request::builder()
            .uri("/api/models")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();

        let response = tower::util::ServiceExt::oneshot(router.clone(), request)
            .await
            .unwrap();
        assert_eq!(response.status(), axum::http::StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["data"]["items"][0]["name"], "gpt-4.1");
        assert!(
            payload["data"]["vendor_counts"]["openai"]
                .as_u64()
                .unwrap_or_default()
                >= 1
        );

        let vendor_request = axum::http::Request::builder()
            .uri("/api/vendors")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let vendor_response = tower::util::ServiceExt::oneshot(router.clone(), vendor_request)
            .await
            .unwrap();
        assert_eq!(vendor_response.status(), axum::http::StatusCode::OK);
        let vendor_body = to_bytes(vendor_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let vendor_payload: Value = serde_json::from_slice(&vendor_body).unwrap();
        assert!(vendor_payload["data"]["total"].as_u64().unwrap_or_default() >= 3);

        let vendor_detail_request = axum::http::Request::builder()
            .uri("/api/vendors/1")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let vendor_detail_response =
            tower::util::ServiceExt::oneshot(router, vendor_detail_request)
                .await
                .unwrap();
        assert_eq!(vendor_detail_response.status(), axum::http::StatusCode::OK);
        let vendor_detail_body = to_bytes(vendor_detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let vendor_detail_payload: Value = serde_json::from_slice(&vendor_detail_body).unwrap();
        assert_eq!(vendor_detail_payload["data"]["name"], "openai");
    }

    #[tokio::test]
    async fn build_router_persists_admin_token_write_routes_from_application_state() {
        let application = app::build_application().unwrap();
        let router = build_router(&application);

        let create_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/token")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "name": "server token",
                    "group": "ops"
                })
                .to_string(),
            ))
            .unwrap();
        let create_response = tower::util::ServiceExt::oneshot(router.clone(), create_request)
            .await
            .unwrap();
        assert_eq!(create_response.status(), axum::http::StatusCode::CREATED);
        let create_body = to_bytes(create_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let create_payload: Value = serde_json::from_slice(&create_body).unwrap();
        assert_eq!(create_payload["data"]["name"], "server token");

        let update_request = axum::http::Request::builder()
            .method("PUT")
            .uri("/api/token")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "id": 3,
                    "name": "server token v2",
                    "group": "ops"
                })
                .to_string(),
            ))
            .unwrap();
        let update_response = tower::util::ServiceExt::oneshot(router.clone(), update_request)
            .await
            .unwrap();
        assert_eq!(update_response.status(), axum::http::StatusCode::OK);

        let detail_request = axum::http::Request::builder()
            .uri("/api/token/3")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let detail_response = tower::util::ServiceExt::oneshot(router, detail_request)
            .await
            .unwrap();
        assert_eq!(detail_response.status(), axum::http::StatusCode::OK);
        let detail_body = to_bytes(detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let detail_payload: Value = serde_json::from_slice(&detail_body).unwrap();
        assert_eq!(detail_payload["data"]["name"], "server token v2");
        assert_eq!(detail_payload["data"]["group"], "ops");
    }

    #[tokio::test]
    async fn build_router_persists_admin_channel_write_routes_from_application_state() {
        let application = app::build_application().unwrap();
        let router = build_router(&application);

        let create_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/channel")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "name": "server-channel",
                    "group": "default",
                    "models": ["gpt-4.1"],
                    "priority": 12,
                    "weight": 70,
                    "base_url": "https://server-channel.invalid"
                })
                .to_string(),
            ))
            .unwrap();
        let create_response = tower::util::ServiceExt::oneshot(router.clone(), create_request)
            .await
            .unwrap();
        assert_eq!(create_response.status(), axum::http::StatusCode::CREATED);
        let create_body = to_bytes(create_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let create_payload: Value = serde_json::from_slice(&create_body).unwrap();
        assert_eq!(create_payload["data"]["name"], "server-channel");
        assert_eq!(create_payload["data"]["priority"], 12);
        assert_eq!(
            create_payload["data"]["base_url"],
            "https://server-channel.invalid"
        );

        let update_request = axum::http::Request::builder()
            .method("PUT")
            .uri("/api/channel")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "id": 3,
                    "name": "server-channel-v2",
                    "group": "ops",
                    "models": ["gpt-4.1"],
                    "priority": 2,
                    "weight": 10,
                    "base_url": "https://server-channel-v2.invalid"
                })
                .to_string(),
            ))
            .unwrap();
        let update_response = tower::util::ServiceExt::oneshot(router.clone(), update_request)
            .await
            .unwrap();
        assert_eq!(update_response.status(), axum::http::StatusCode::OK);
        let update_body = to_bytes(update_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let update_payload: Value = serde_json::from_slice(&update_body).unwrap();
        assert_eq!(update_payload["data"]["name"], "server-channel-v2");
        assert_eq!(update_payload["data"]["group"], "ops");
        assert_eq!(update_payload["data"]["priority"], 2);

        let detail_request = axum::http::Request::builder()
            .uri("/api/channel/3")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let detail_response = tower::util::ServiceExt::oneshot(router, detail_request)
            .await
            .unwrap();
        assert_eq!(detail_response.status(), axum::http::StatusCode::OK);
        let detail_body = to_bytes(detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let detail_payload: Value = serde_json::from_slice(&detail_body).unwrap();
        assert_eq!(detail_payload["data"]["name"], "server-channel-v2");
        assert_eq!(detail_payload["data"]["group"], "ops");
    }

    #[tokio::test]
    async fn build_router_persists_admin_model_write_routes_from_application_state() {
        let application = app::build_application().unwrap();
        let router = build_router(&application);
        let unique_suffix = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let create_name = format!("server-model-{unique_suffix}");
        let update_name = format!("server-model-v2-{unique_suffix}");

        let create_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/models")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "name": create_name,
                    "vendor_id": 1,
                    "enabled": true
                })
                .to_string(),
            ))
            .unwrap();
        let create_response = tower::util::ServiceExt::oneshot(router.clone(), create_request)
            .await
            .unwrap();
        assert_eq!(create_response.status(), axum::http::StatusCode::CREATED);
        let create_body = to_bytes(create_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let create_payload: Value = serde_json::from_slice(&create_body).unwrap();
        assert_eq!(create_payload["data"]["name"], create_name);

        let update_request = axum::http::Request::builder()
            .method("PUT")
            .uri("/api/models")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "id": 4,
                    "name": update_name,
                    "vendor_id": 1,
                    "enabled": false
                })
                .to_string(),
            ))
            .unwrap();
        let update_response = tower::util::ServiceExt::oneshot(router.clone(), update_request)
            .await
            .unwrap();
        assert_eq!(update_response.status(), axum::http::StatusCode::OK);
        let update_body = to_bytes(update_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let update_payload: Value = serde_json::from_slice(&update_body).unwrap();
        assert_eq!(update_payload["data"]["name"], update_name);
        assert_eq!(update_payload["data"]["status"], "disabled");

        let detail_request = axum::http::Request::builder()
            .uri("/api/models/4")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let detail_response = tower::util::ServiceExt::oneshot(router, detail_request)
            .await
            .unwrap();
        assert_eq!(detail_response.status(), axum::http::StatusCode::OK);
        let detail_body = to_bytes(detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let detail_payload: Value = serde_json::from_slice(&detail_body).unwrap();
        assert_eq!(detail_payload["data"]["name"], update_name);
        assert_eq!(detail_payload["data"]["status"], "disabled");
    }

    #[tokio::test]
    async fn build_router_persists_admin_vendor_write_routes_from_application_state() {
        let application = app::build_application().unwrap();
        let router = build_router(&application);
        let unique_suffix = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let create_name = format!("server-vendor-{unique_suffix}");
        let update_name = format!("server-vendor-v2-{unique_suffix}");

        let create_request = axum::http::Request::builder()
            .method("POST")
            .uri("/api/vendors")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "name": create_name,
                    "description": "Server Vendor"
                })
                .to_string(),
            ))
            .unwrap();
        let create_response = tower::util::ServiceExt::oneshot(router.clone(), create_request)
            .await
            .unwrap();
        assert_eq!(create_response.status(), axum::http::StatusCode::CREATED);
        let create_body = to_bytes(create_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let create_payload: Value = serde_json::from_slice(&create_body).unwrap();
        assert_eq!(create_payload["data"]["name"], create_name);
        let vendor_id = create_payload["data"]["id"].as_i64().unwrap();

        let update_request = axum::http::Request::builder()
            .method("PUT")
            .uri("/api/vendors")
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "id": vendor_id,
                    "name": update_name,
                    "description": "Server Vendor V2"
                })
                .to_string(),
            ))
            .unwrap();
        let update_response = tower::util::ServiceExt::oneshot(router.clone(), update_request)
            .await
            .unwrap();
        assert_eq!(update_response.status(), axum::http::StatusCode::OK);
        let update_body = to_bytes(update_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let update_payload: Value = serde_json::from_slice(&update_body).unwrap();
        assert_eq!(update_payload["data"]["name"], update_name);

        let detail_request = axum::http::Request::builder()
            .uri(format!("/api/vendors/{vendor_id}"))
            .header("x-user-id", "1")
            .header("x-user-name", "root")
            .header("x-user-role", "root")
            .body(Body::empty())
            .unwrap();
        let detail_response = tower::util::ServiceExt::oneshot(router, detail_request)
            .await
            .unwrap();
        assert_eq!(detail_response.status(), axum::http::StatusCode::OK);
        let detail_body = to_bytes(detail_response.into_body(), usize::MAX)
            .await
            .unwrap();
        let detail_payload: Value = serde_json::from_slice(&detail_body).unwrap();
        assert_eq!(detail_payload["data"]["name"], update_name);
    }

    #[tokio::test]
    async fn build_router_serves_relay_chat_route_from_application_state() {
        let application = app::build_application().unwrap();
        let router = build_router(&application);
        let request = axum::http::Request::builder()
            .method("POST")
            .uri("/v1/chat/completions")
            .header("authorization", "Bearer sk-default")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "model": "gpt-4.1",
                    "messages": [{"role": "user", "content": "server route chat"}]
                })
                .to_string(),
            ))
            .unwrap();

        let response = tower::util::ServiceExt::oneshot(router, request)
            .await
            .unwrap();
        assert_eq!(response.status(), axum::http::StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert!(payload.to_string().contains("server route chat"));
    }

    #[tokio::test]
    async fn worker_spec_executes_runtime_snapshot_refresh() {
        let application = app::build_application().unwrap();
        let execution = worker_execution_context(&application);

        let result = WorkerSpec::for_kind(WorkerKind::RuntimeSnapshotRefresh)
            .execute(&execution)
            .await
            .unwrap();
        let WorkerRunResult::RuntimeSnapshotRefresh(result) = result else {
            panic!("expected runtime snapshot refresh result");
        };

        assert!(result.token_identity_count >= 2);
        assert!(result.token_policy_count >= 2);
        assert!(result.channel_snapshot_count >= 2);
    }

    #[tokio::test]
    async fn worker_spec_registry_execute_pointer_runs_runtime_config_reload() {
        let application = app::build_application().unwrap();
        let execution = worker_execution_context(&application);
        let spec = WorkerSpec::for_kind(WorkerKind::RuntimeConfigReload);

        let result = spec.execute(&execution).await.unwrap();
        let WorkerRunResult::RuntimeConfigReload(result) = result else {
            panic!("expected runtime config reload result");
        };

        assert_eq!(result.retry_times, 3);
        assert_eq!(result.runtime_config_reload_interval_seconds, 300);
    }

    #[tokio::test]
    async fn worker_kind_executes_runtime_config_reload() {
        let application = app::build_application().unwrap();
        let execution = worker_execution_context(&application);

        let result = WorkerSpec::for_kind(WorkerKind::RuntimeConfigReload)
            .execute(&execution)
            .await
            .unwrap();
        let WorkerRunResult::RuntimeConfigReload(result) = result else {
            panic!("expected runtime config reload result");
        };

        assert_eq!(result.retry_times, 3);
        assert_eq!(result.runtime_snapshot_refresh_interval_seconds, 300);
        assert_eq!(result.runtime_config_reload_interval_seconds, 300);
    }

    #[tokio::test]
    async fn worker_spec_executes_codex_credential_refresh() {
        let application = app::build_application().unwrap();
        let execution = worker_execution_context(&application);

        let result = WorkerSpec::for_kind(WorkerKind::CodexCredentialRefresh)
            .execute(&execution)
            .await
            .unwrap();
        let WorkerRunResult::CodexCredentialRefresh(result) = result else {
            panic!("expected codex credential refresh result");
        };

        assert_eq!(result.channel_id, 1);
        assert_eq!(result.next_expire_unix, 86_400);
    }

    #[test]
    fn worker_run_result_exposes_variant_name_and_summary_fields() {
        let result = WorkerRunResult::RuntimeSnapshotRefresh(RuntimeSnapshotRefreshResult {
            token_identity_count: 2,
            token_policy_count: 2,
            channel_snapshot_count: 2,
        });

        assert_eq!(result.variant_name(), "runtime_snapshot_refresh");
        let fields = result.summary_fields();
        assert!(fields.contains(&("token_identities", "2".to_string())));
        assert!(fields.contains(&("channel_snapshots", "2".to_string())));
    }

    #[test]
    fn codex_refresh_result_implements_worker_summary() {
        let result = RefreshResult {
            channel_id: 1,
            next_expire_unix: 86_400,
            access_token: "refreshed-1".into(),
        };
        assert_eq!(
            result.worker_spec().kind,
            WorkerKind::CodexCredentialRefresh
        );
        let fields = result.summary_fields();
        assert!(fields.contains(&("channel_id", "1".to_string())));
        assert!(fields.contains(&("next_expire_unix", "86400".to_string())));
    }

    #[test]
    fn worker_run_result_exposes_kind_and_summary_message() {
        let result = WorkerRunResult::RuntimeConfigReload(RuntimeConfigReloadResult {
            retry_times: 3,
            channel_affinity_enabled: true,
            model_request_rate_limit_enabled: false,
            runtime_snapshot_refresh_interval_seconds: 300,
            runtime_config_reload_interval_seconds: 300,
        });

        assert_eq!(result.spec().kind, WorkerKind::RuntimeConfigReload);
        let summary = result.summary_message();
        assert!(summary.contains("retry_times=3"));
        assert!(summary.contains("runtime_config_reload_interval_seconds=300"));
    }

    #[test]
    fn worker_run_result_exposes_codex_refresh_spec() {
        let result = WorkerRunResult::CodexCredentialRefresh(RefreshResult {
            channel_id: 1,
            next_expire_unix: 86_400,
            access_token: "refreshed-1".into(),
        });
        assert_eq!(result.spec().name, "codex-credential-refresh");
        assert_eq!(result.variant_name(), "codex_credential_refresh");
    }

    #[test]
    fn worker_run_result_exposes_spec() {
        let result = WorkerRunResult::RuntimeSnapshotRefresh(RuntimeSnapshotRefreshResult {
            token_identity_count: 2,
            token_policy_count: 2,
            channel_snapshot_count: 2,
        });
        assert_eq!(result.spec().name, "runtime-snapshot-refresh");
    }

    #[test]
    fn worker_run_result_formats_with_spec() {
        let result = WorkerRunResult::RuntimeSnapshotRefresh(RuntimeSnapshotRefreshResult {
            token_identity_count: 2,
            token_policy_count: 2,
            channel_snapshot_count: 2,
        });
        let spec = WorkerSpec::for_kind(WorkerKind::RuntimeSnapshotRefresh);
        let (status, message) = result.format_with(spec);
        assert_eq!(status, 200);
        assert!(message.contains("runtime-snapshot-refresh refreshed"));
    }

    #[test]
    fn worker_run_result_from_runtime_snapshot_refresh_result() {
        let result: WorkerRunResult = RuntimeSnapshotRefreshResult {
            token_identity_count: 2,
            token_policy_count: 2,
            channel_snapshot_count: 2,
        }
        .into();
        assert_eq!(result.spec().kind, WorkerKind::RuntimeSnapshotRefresh);
    }

    #[test]
    fn worker_run_result_from_runtime_config_reload_result() {
        let result: WorkerRunResult = RuntimeConfigReloadResult {
            retry_times: 3,
            channel_affinity_enabled: true,
            model_request_rate_limit_enabled: false,
            runtime_snapshot_refresh_interval_seconds: 300,
            runtime_config_reload_interval_seconds: 300,
        }
        .into();
        assert_eq!(result.spec().kind, WorkerKind::RuntimeConfigReload);
    }

    #[test]
    fn runtime_config_reload_result_implements_worker_summary() {
        let result = RuntimeConfigReloadResult {
            retry_times: 3,
            channel_affinity_enabled: true,
            model_request_rate_limit_enabled: false,
            runtime_snapshot_refresh_interval_seconds: 300,
            runtime_config_reload_interval_seconds: 300,
        };
        assert_eq!(result.worker_spec().kind, WorkerKind::RuntimeConfigReload);
        let fields = result.summary_fields();
        assert!(fields.contains(&("retry_times", "3".to_string())));
        assert!(fields.contains(&("runtime_config_reload_interval_seconds", "300".to_string())));
    }

    #[test]
    fn worker_build_event_formats_success_message() {
        let application = app::build_application().unwrap();
        let worker = WorkerPlanFactory::collect(&worker_planning_context(&application))
            .into_iter()
            .next()
            .unwrap();
        let result = Ok(WorkerRunResult::RuntimeSnapshotRefresh(
            RuntimeSnapshotRefreshResult {
                token_identity_count: 2,
                token_policy_count: 2,
                channel_snapshot_count: 2,
            },
        ));

        let event = worker.build_event(&result);

        assert_eq!(event.fields.route_tag, RouteTag::Worker);
        assert_eq!(
            event.fields.path,
            "/internal/workers/runtime-snapshot-refresh"
        );
        assert_eq!(event.fields.status, 200);
        assert!(
            event
                .message
                .as_deref()
                .unwrap_or("")
                .contains("token_identities=2")
        );
    }

    #[test]
    fn worker_spec_formats_failure_message() {
        let spec = *WorkerSpec::for_kind(WorkerKind::RuntimeSnapshotRefresh);
        let result: anyhow::Result<WorkerRunResult> = Err(anyhow::anyhow!("boom"));

        let event = spec.event(&result);

        assert_eq!(
            event.fields.path,
            "/internal/workers/runtime-snapshot-refresh"
        );
        assert_eq!(event.fields.status, 500);
        assert!(event.message.as_deref().unwrap_or("").contains("boom"));
    }

    #[test]
    fn worker_spec_formats_runtime_refresh_success_message() {
        let spec = *WorkerSpec::for_kind(WorkerKind::RuntimeSnapshotRefresh);
        let result = Ok(WorkerRunResult::RuntimeSnapshotRefresh(
            RuntimeSnapshotRefreshResult {
                token_identity_count: 2,
                token_policy_count: 2,
                channel_snapshot_count: 2,
            },
        ));

        let (status, message) = spec.message(&result);

        assert_eq!(status, 200);
        assert!(message.contains("token_policies=2"));
    }

    #[test]
    fn worker_spec_formats_runtime_config_reload_success_message() {
        let spec = *WorkerSpec::for_kind(WorkerKind::RuntimeConfigReload);
        let result = Ok(WorkerRunResult::RuntimeConfigReload(
            RuntimeConfigReloadResult {
                retry_times: 3,
                channel_affinity_enabled: true,
                model_request_rate_limit_enabled: false,
                runtime_snapshot_refresh_interval_seconds: 300,
                runtime_config_reload_interval_seconds: 300,
            },
        ));

        let (status, message) = spec.message(&result);

        assert_eq!(status, 200);
        assert!(message.contains("runtime_config_reload_interval_seconds=300"));
    }

    #[test]
    fn worker_spec_formats_codex_refresh_success_message() {
        let spec = *WorkerSpec::for_kind(WorkerKind::CodexCredentialRefresh);
        let result = Ok(WorkerRunResult::CodexCredentialRefresh(RefreshResult {
            channel_id: 1,
            next_expire_unix: 86_400,
            access_token: "refreshed-1".into(),
        }));

        let (status, message) = spec.message(&result);

        assert_eq!(status, 200);
        assert!(message.contains("channel_id=1"));
        assert!(message.contains("access_token=refreshed-1"));
    }

    #[test]
    fn worker_kind_builds_runtime_refresh_descriptor() {
        let descriptor = WorkerSpec::for_kind(WorkerKind::RuntimeSnapshotRefresh)
            .descriptor(Duration::from_secs(300));
        assert_eq!(descriptor.name, "runtime-snapshot-refresh");
        assert_eq!(descriptor.interval, Duration::from_secs(300));
        assert!(descriptor.run_on_startup);
        assert!(descriptor.run_in_background);
    }

    #[test]
    fn worker_kind_builds_runtime_config_reload_descriptor() {
        let descriptor = WorkerSpec::for_kind(WorkerKind::RuntimeConfigReload)
            .descriptor(Duration::from_secs(300));
        assert_eq!(descriptor.name, "runtime-config-reload");
        assert_eq!(descriptor.interval, Duration::from_secs(300));
        assert!(descriptor.run_on_startup);
        assert!(descriptor.run_in_background);
    }

    #[test]
    fn worker_kind_builds_codex_refresh_descriptor() {
        let descriptor = WorkerSpec::for_kind(WorkerKind::CodexCredentialRefresh)
            .descriptor(Duration::from_secs(300));
        assert_eq!(descriptor.name, "codex-credential-refresh");
        assert_eq!(descriptor.interval, Duration::from_secs(300));
        assert!(descriptor.run_on_startup);
        assert!(descriptor.run_in_background);
    }

    #[test]
    fn worker_kind_resolves_spec_from_registry() {
        let spec = WorkerSpec::for_kind(WorkerKind::RuntimeSnapshotRefresh);
        assert_eq!(spec.name, "runtime-snapshot-refresh");
        assert_eq!(spec.variant_name, "runtime_snapshot_refresh");
        assert_eq!(spec.action, "refreshed");
        assert_eq!(
            spec.schedule_policy,
            WorkerSchedulePolicy::AfterCompletionDelay
        );
        let application = app::build_application().unwrap();
        let ctx = worker_planning_context(&application);
        assert_eq!(spec.interval(&ctx), Duration::from_secs(300));
    }

    #[test]
    fn worker_spec_resolves_from_kind() {
        let spec = WorkerSpec::for_kind(WorkerKind::RuntimeConfigReload);
        assert_eq!(spec.name, "runtime-config-reload");
        assert_eq!(spec.action, "reloaded");
    }

    #[test]
    fn worker_spec_resolves_codex_refresh_from_kind() {
        let spec = WorkerSpec::for_kind(WorkerKind::CodexCredentialRefresh);
        assert_eq!(spec.name, "codex-credential-refresh");
        assert_eq!(spec.action, "refreshed");
    }

    #[test]
    fn worker_kind_maps_interval_from_planning_context() {
        let application = app::build_application().unwrap();
        let ctx = worker_planning_context(&application);
        assert_eq!(
            WorkerSpec::for_kind(WorkerKind::RuntimeSnapshotRefresh).interval(&ctx),
            Duration::from_secs(300)
        );
    }

    #[test]
    fn worker_kind_maps_runtime_config_reload_interval_from_planning_context() {
        let application = app::build_application().unwrap();
        let ctx = worker_planning_context(&application);
        assert_eq!(
            WorkerSpec::for_kind(WorkerKind::RuntimeConfigReload).interval(&ctx),
            Duration::from_secs(300)
        );
    }

    #[test]
    fn worker_kind_maps_codex_refresh_interval_from_planning_context() {
        let application = app::build_application().unwrap();
        let ctx = worker_planning_context(&application);
        assert_eq!(
            WorkerSpec::for_kind(WorkerKind::CodexCredentialRefresh).interval(&ctx),
            Duration::from_secs(300)
        );
    }

    #[tokio::test]
    async fn worker_spec_reads_current_interval_from_runtime_config() {
        let application = app::build_application().unwrap();
        application
            .config_store
            .replace_runtime(RuntimeConfig {
                retry_times: 3,
                channel_affinity_enabled: true,
                model_request_rate_limit_enabled: false,
                runtime_snapshot_refresh_interval_seconds: 42,
                runtime_config_reload_interval_seconds: 84,
                codex_credential_refresh_interval_seconds: 126,
                codex_usage_sync_interval_seconds: 168,
            })
            .await;
        let execution = worker_execution_context(&application);

        let refresh_interval = WorkerSpec::for_kind(WorkerKind::RuntimeSnapshotRefresh)
            .current_interval(&execution)
            .await;
        let reload_interval = WorkerSpec::for_kind(WorkerKind::RuntimeConfigReload)
            .current_interval(&execution)
            .await;
        let codex_interval = WorkerSpec::for_kind(WorkerKind::CodexCredentialRefresh)
            .current_interval(&execution)
            .await;
        let usage_interval = WorkerSpec::for_kind(WorkerKind::CodexUsageSync)
            .current_interval(&execution)
            .await;

        assert_eq!(refresh_interval, Duration::from_secs(42));
        assert_eq!(reload_interval, Duration::from_secs(84));
        assert_eq!(codex_interval, Duration::from_secs(126));
        assert_eq!(usage_interval, Duration::from_secs(168));
    }

    #[test]
    fn worker_descriptor_uses_runtime_snapshot_name() {
        let application = app::build_application().unwrap();
        let worker = WorkerPlanFactory::collect(&worker_planning_context(&application))
            .into_iter()
            .next()
            .unwrap();
        assert_eq!(worker.descriptor().name, "runtime-snapshot-refresh");
        assert_eq!(worker.descriptor().interval, Duration::from_secs(300));
        assert!(worker.descriptor().run_on_startup);
        assert!(worker.descriptor().run_in_background);
    }

    #[test]
    fn collect_background_workers_exposes_runtime_refresh_worker() {
        let application = app::build_application().unwrap();
        let workers = collect_background_workers(&application);
        assert_eq!(workers.len(), 7);
        assert!(
            workers
                .iter()
                .any(|worker| worker.descriptor().name == "runtime-snapshot-refresh")
        );
        assert!(
            workers
                .iter()
                .any(|worker| worker.descriptor().name == "runtime-config-reload")
        );
        assert!(
            workers
                .iter()
                .any(|worker| worker.descriptor().name == "codex-credential-refresh")
        );
        assert!(
            workers
                .iter()
                .any(|worker| worker.descriptor().name == "codex-usage-sync")
        );
        assert!(
            workers
                .iter()
                .any(|worker| worker.descriptor().name == "subscription-expire-maintenance")
        );
        assert!(
            workers
                .iter()
                .any(|worker| worker.descriptor().name == "subscription-reset-maintenance")
        );
        assert!(
            workers
                .iter()
                .any(|worker| worker.descriptor().name == "subscription-reservation-cleanup")
        );
    }

    #[test]
    fn worker_plan_factory_uses_application_interval() {
        let application = app::build_application().unwrap();
        let workers = WorkerPlanFactory::collect(&worker_planning_context(&application));
        assert!(
            workers
                .iter()
                .all(|worker| worker.descriptor().interval == Duration::from_secs(300))
        );
    }

    #[test]
    fn worker_plan_factory_declares_runtime_refresh_kind() {
        assert_eq!(
            WorkerPlanFactory::configured_specs()
                .iter()
                .map(|spec| spec.kind)
                .collect::<Vec<_>>(),
            WORKER_KIND_REGISTRY
                .iter()
                .map(|spec| spec.kind)
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn worker_kind_registry_lists_runtime_refresh() {
        let specs = WORKER_KIND_REGISTRY;
        assert_eq!(specs.len(), 7);
        assert_eq!(specs[0].kind, WorkerKind::RuntimeSnapshotRefresh);
        assert_eq!(specs[0].name, "runtime-snapshot-refresh");
        assert_eq!(specs[0].variant_name, "runtime_snapshot_refresh");
        assert_eq!(specs[0].action, "refreshed");
        assert_eq!(
            specs[0].schedule_policy,
            WorkerSchedulePolicy::AfterCompletionDelay
        );
        assert!(specs[0].run_on_startup);
        assert!(specs[0].run_in_background);

        assert_eq!(specs[1].kind, WorkerKind::RuntimeConfigReload);
        assert_eq!(specs[1].name, "runtime-config-reload");
        assert_eq!(specs[1].variant_name, "runtime_config_reload");
        assert_eq!(specs[1].action, "reloaded");
        assert_eq!(
            specs[1].schedule_policy,
            WorkerSchedulePolicy::AfterCompletionDelay
        );
        assert!(specs[1].run_on_startup);
        assert!(specs[1].run_in_background);

        assert_eq!(specs[2].kind, WorkerKind::CodexCredentialRefresh);
        assert_eq!(specs[2].name, "codex-credential-refresh");
        assert_eq!(specs[2].variant_name, "codex_credential_refresh");
        assert_eq!(specs[2].action, "refreshed");
        assert_eq!(
            specs[2].schedule_policy,
            WorkerSchedulePolicy::AfterCompletionDelay
        );
        assert!(specs[2].run_on_startup);
        assert!(specs[2].run_in_background);

        assert_eq!(specs[3].kind, WorkerKind::CodexUsageSync);
        assert_eq!(specs[3].name, "codex-usage-sync");
        assert_eq!(specs[3].variant_name, "codex_usage_sync");
        assert_eq!(specs[3].action, "synced");
        assert_eq!(
            specs[3].schedule_policy,
            WorkerSchedulePolicy::AfterCompletionDelay
        );
        assert!(specs[3].run_on_startup);
        assert!(specs[3].run_in_background);

        assert_eq!(specs[4].kind, WorkerKind::SubscriptionExpireMaintenance);
        assert_eq!(specs[4].name, "subscription-expire-maintenance");
        assert_eq!(specs[4].variant_name, "subscription_expire_maintenance");
        assert_eq!(specs[4].action, "expired");
        assert_eq!(
            specs[4].schedule_policy,
            WorkerSchedulePolicy::AfterCompletionDelay
        );
        assert!(specs[4].run_on_startup);
        assert!(specs[4].run_in_background);

        assert_eq!(specs[5].kind, WorkerKind::SubscriptionResetMaintenance);
        assert_eq!(specs[5].name, "subscription-reset-maintenance");
        assert_eq!(specs[5].variant_name, "subscription_reset_maintenance");
        assert_eq!(specs[5].action, "reset");
        assert_eq!(
            specs[5].schedule_policy,
            WorkerSchedulePolicy::AfterCompletionDelay
        );
        assert!(specs[5].run_on_startup);
        assert!(specs[5].run_in_background);

        assert_eq!(specs[6].kind, WorkerKind::SubscriptionReservationCleanup);
        assert_eq!(specs[6].name, "subscription-reservation-cleanup");
        assert_eq!(specs[6].variant_name, "subscription_reservation_cleanup");
        assert_eq!(specs[6].action, "cleaned");
        assert_eq!(
            specs[6].schedule_policy,
            WorkerSchedulePolicy::AfterCompletionDelay
        );
        assert!(specs[6].run_on_startup);
        assert!(specs[6].run_in_background);
    }

    #[test]
    fn worker_plan_factory_splits_startup_and_background_plans() {
        let application = app::build_application().unwrap();
        let ctx = worker_planning_context(&application);
        let startup = WorkerPlanFactory::startup_plans(&ctx);
        let background = WorkerPlanFactory::background_plans(&ctx);
        assert_eq!(startup.len(), 7);
        assert_eq!(background.len(), 7);
        assert!(
            startup
                .iter()
                .any(|worker| worker.descriptor().name == "runtime-snapshot-refresh")
        );
        assert!(
            startup
                .iter()
                .any(|worker| worker.descriptor().name == "runtime-config-reload")
        );
        assert!(
            startup
                .iter()
                .any(|worker| worker.descriptor().name == "codex-credential-refresh")
        );
        assert!(
            startup
                .iter()
                .any(|worker| worker.descriptor().name == "codex-usage-sync")
        );
        assert!(
            startup
                .iter()
                .any(|worker| worker.descriptor().name == "subscription-expire-maintenance")
        );
        assert!(
            startup
                .iter()
                .any(|worker| worker.descriptor().name == "subscription-reset-maintenance")
        );
        assert!(
            startup
                .iter()
                .any(|worker| worker.descriptor().name == "subscription-reservation-cleanup")
        );
        assert!(
            background
                .iter()
                .any(|worker| worker.descriptor().name == "runtime-snapshot-refresh")
        );
        assert!(
            background
                .iter()
                .any(|worker| worker.descriptor().name == "runtime-config-reload")
        );
        assert!(
            background
                .iter()
                .any(|worker| worker.descriptor().name == "codex-credential-refresh")
        );
        assert!(
            background
                .iter()
                .any(|worker| worker.descriptor().name == "codex-usage-sync")
        );
        assert!(
            background
                .iter()
                .any(|worker| worker.descriptor().name == "subscription-expire-maintenance")
        );
        assert!(
            background
                .iter()
                .any(|worker| worker.descriptor().name == "subscription-reset-maintenance")
        );
        assert!(
            background
                .iter()
                .any(|worker| worker.descriptor().name == "subscription-reservation-cleanup")
        );
    }

    #[test]
    fn worker_planning_context_clones_worker_runtime() {
        let application = app::build_application().unwrap();
        let ctx = worker_planning_context(&application);
        assert_eq!(ctx.worker_runtime, application.worker_runtime);
    }

    #[test]
    fn worker_execution_context_clones_runtime_refresh_service() {
        let application = app::build_application().unwrap();
        let ctx = worker_execution_context(&application);
        assert_eq!(
            ctx.admin_state.backend_label(),
            application.admin_state.backend_label()
        );
        assert!(Arc::ptr_eq(
            &ctx.runtime_snapshot_refresh_service,
            &application.runtime_snapshot_refresh_service
        ));
    }
}
