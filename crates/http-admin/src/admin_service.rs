use crate::AdminState;
use crate::repository::{
    AdminChannelRecord, AdminLogRecord, AdminOptionRecord, AdminTokenRecord,
};
use domain_model::{ModelMeta, ModelStatus, VendorMeta};
use domain_subscription::{
    PlanStatus, SubscriptionBillingCycle, SubscriptionPlan, SubscriptionState, UserSubscription,
};
use domain_user::{AuthzContext, AuthzService, Role, SessionActor};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, Default)]
pub struct AdminWriteService;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminModelView {
    pub id: i64,
    pub name: String,
    pub vendor: String,
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminTokenView {
    pub id: i64,
    pub name: String,
    pub key: String,
    pub group: String,
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminChannelView {
    pub id: i64,
    pub name: String,
    pub group: String,
    pub status: String,
    pub models: Vec<String>,
    pub priority: i64,
    pub weight: u32,
    pub base_url: Option<String>,
    pub credential: Option<String>,
    pub credentials: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminVendorView {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminLogView {
    pub id: i64,
    pub model: String,
    pub user: String,
    pub quota: i64,
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminUserProfileView {
    pub id: i64,
    pub username: String,
    pub role: i32,
    pub group: String,
    pub permissions: Vec<String>,
    pub sidebar_modules: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminUserGroupsView {
    pub groups: Vec<String>,
    pub default_group: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminSubscriptionPlanView {
    pub id: i64,
    pub name: String,
    pub quota_amount: i64,
    pub status: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminSubscriptionView {
    pub active: bool,
    pub cycle: &'static str,
    pub state: &'static str,
    pub plan: AdminSubscriptionPlanView,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminLoginView {
    pub user: AdminUserProfileView,
    pub access_token: String,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct AdminReadService;

impl AdminWriteService {
    pub async fn create_token(
        &self,
        state: &AdminState,
        actor_name: String,
        name: String,
        group: String,
    ) -> Result<AdminTokenRecord, String> {
        if state.db_pools.is_some() {
            state.create_token_with_audit(actor_name, name, group).await
        } else {
            state.token_repo.create_token(name, group).await
        }
    }

    pub async fn update_token(
        &self,
        state: &AdminState,
        actor_name: String,
        id: i64,
        name: String,
        group: String,
    ) -> Result<Option<AdminTokenRecord>, String> {
        if state.db_pools.is_some() {
            state
                .update_token_with_audit(actor_name, id, name, group)
                .await
        } else {
            state.token_repo.update_token(id, name, group).await
        }
    }

    pub async fn create_channel(
        &self,
        state: &AdminState,
        actor_name: String,
        name: String,
        group: String,
        models: Vec<String>,
        priority: i64,
        weight: u32,
        base_url: Option<String>,
        credential: Option<String>,
    ) -> Result<AdminChannelRecord, String> {
        if state.db_pools.is_some() {
            state
                .create_channel_with_audit(actor_name, name, group, models, priority, weight, base_url, credential)
                .await
        } else {
            state.channel_repo.create_channel(name, group, models, priority, weight, base_url, credential).await
        }
    }

    pub async fn update_channel(
        &self,
        state: &AdminState,
        actor_name: String,
        id: i64,
        name: String,
        group: String,
        models: Vec<String>,
        priority: i64,
        weight: u32,
        base_url: Option<String>,
        credential: Option<String>,
    ) -> Result<Option<AdminChannelRecord>, String> {
        if state.db_pools.is_some() {
            state
                .update_channel_with_audit(actor_name, id, name, group, models, priority, weight, base_url, credential)
                .await
        } else {
            state.channel_repo.update_channel(id, name, group, models, priority, weight, base_url, credential).await
        }
    }

    pub async fn upsert_model(
        &self,
        state: &AdminState,
        actor_name: String,
        id: i64,
        name: String,
        vendor_id: Option<i64>,
        enabled: bool,
        action: &'static str,
    ) -> Result<ModelMeta, String> {
        let model = ModelMeta {
            id,
            name,
            vendor_id,
            status: if enabled {
                ModelStatus::Enabled
            } else {
                ModelStatus::Disabled
            },
        };
        if state.db_pools.is_some() {
            state.upsert_model_with_audit(actor_name, model, action).await
        } else {
            let service = domain_model::ModelService;
            service.upsert_model(&*state.model_repo, &model).await?;
            Ok(model)
        }
    }

    pub async fn create_model(
        &self,
        state: &AdminState,
        actor_name: String,
        name: String,
        vendor_id: Option<i64>,
        enabled: bool,
    ) -> Result<ModelMeta, String> {
        let existing = state.model_repo.list_models(10_000, 0).await?;
        let next_id = existing
            .iter()
            .map(|model| model.id)
            .max()
            .unwrap_or_default()
            + 1;
        self.upsert_model(state, actor_name, next_id, name, vendor_id, enabled, "create")
            .await
    }

    pub async fn update_model(
        &self,
        state: &AdminState,
        actor_name: String,
        id: i64,
        name: String,
        vendor_id: Option<i64>,
        enabled: bool,
    ) -> Result<Option<ModelMeta>, String> {
        let service = domain_model::ModelService;
        let existing = service.get_model(&*state.model_repo, id).await?;
        if existing.is_none() {
            return Ok(None);
        }
        self.upsert_model(state, actor_name, id, name, vendor_id, enabled, "update")
            .await
            .map(Some)
    }

    pub async fn upsert_vendor(
        &self,
        state: &AdminState,
        actor_name: String,
        id: i64,
        name: String,
        description: Option<String>,
        action: &'static str,
    ) -> Result<VendorMeta, String> {
        let vendor = VendorMeta {
            id,
            name,
            description,
        };
        if state.db_pools.is_some() {
            state
                .upsert_vendor_with_audit(actor_name, vendor, action)
                .await
        } else {
            let service = domain_model::VendorService;
            service.upsert_vendor(&*state.vendor_repo, &vendor).await?;
            Ok(vendor)
        }
    }

    pub async fn create_vendor(
        &self,
        state: &AdminState,
        actor_name: String,
        name: String,
        description: Option<String>,
    ) -> Result<VendorMeta, String> {
        let existing = state.vendor_repo.list_vendors(10_000, 0).await?;
        let next_id = existing
            .iter()
            .map(|vendor| vendor.id)
            .max()
            .unwrap_or_default()
            + 1;
        self.upsert_vendor(state, actor_name, next_id, name, description, "create")
            .await
    }

    pub async fn update_vendor(
        &self,
        state: &AdminState,
        actor_name: String,
        id: i64,
        name: String,
        description: Option<String>,
    ) -> Result<Option<VendorMeta>, String> {
        let service = domain_model::VendorService;
        let existing = service.get_vendor(&*state.vendor_repo, id).await?;
        if existing.is_none() {
            return Ok(None);
        }
        self.upsert_vendor(state, actor_name, id, name, description, "update")
            .await
            .map(Some)
    }

    pub async fn replace_options(
        &self,
        state: &AdminState,
        actor_name: String,
        options: Vec<AdminOptionRecord>,
        audit_model: String,
    ) -> Result<Vec<AdminOptionRecord>, String> {
        if state.db_pools.is_some() {
            state
                .replace_options_with_audit(actor_name, options, audit_model)
                .await
        } else {
            state.option_repo.replace_options(options).await
        }
    }
}

impl AdminReadService {
    pub async fn list_token_views(
        &self,
        state: &AdminState,
    ) -> Result<Vec<AdminTokenView>, String> {
        Ok(state
            .token_repo
            .list_tokens()
            .await?
            .into_iter()
            .map(Self::token_view)
            .collect())
    }

    pub async fn get_token_view(
        &self,
        state: &AdminState,
        token_id: i64,
    ) -> Result<Option<AdminTokenView>, String> {
        Ok(state
            .token_repo
            .find_token(token_id)
            .await?
            .map(Self::token_view))
    }

    pub async fn list_channel_views(
        &self,
        state: &AdminState,
    ) -> Result<Vec<AdminChannelView>, String> {
        Ok(state
            .channel_repo
            .list_channels()
            .await?
            .into_iter()
            .map(Self::channel_view)
            .collect())
    }

    pub async fn get_channel_view(
        &self,
        state: &AdminState,
        channel_id: i64,
    ) -> Result<Option<AdminChannelView>, String> {
        Ok(state
            .channel_repo
            .find_channel(channel_id)
            .await?
            .map(Self::channel_view))
    }

    pub async fn list_model_views(
        &self,
        state: &AdminState,
    ) -> Result<(Vec<AdminModelView>, BTreeMap<String, usize>), String> {
        let service = domain_model::ModelService;
        let models = service.list_enabled_models(&*state.model_repo, 100, 0).await?;
        let mut items = Vec::with_capacity(models.len());
        for model in models {
            items.push(self.model_view(state, model).await?);
        }
        let mut vendor_counts = BTreeMap::new();
        for item in &items {
            *vendor_counts.entry(item.vendor.clone()).or_insert(0) += 1;
        }
        Ok((items, vendor_counts))
    }

    pub async fn get_model_view(
        &self,
        state: &AdminState,
        model_id: i64,
    ) -> Result<Option<AdminModelView>, String> {
        let service = domain_model::ModelService;
        let model = service.get_model(&*state.model_repo, model_id).await?;
        match model {
            Some(model) => Ok(Some(self.model_view(state, model).await?)),
            None => Ok(None),
        }
    }

    pub async fn list_vendor_views(
        &self,
        state: &AdminState,
    ) -> Result<Vec<AdminVendorView>, String> {
        Ok(state
            .vendor_repo
            .list_vendors(100, 0)
            .await?
            .into_iter()
            .map(Self::vendor_view)
            .collect())
    }

    pub async fn get_vendor_view(
        &self,
        state: &AdminState,
        vendor_id: i64,
    ) -> Result<Option<AdminVendorView>, String> {
        let service = domain_model::VendorService;
        Ok(service
            .get_vendor(&*state.vendor_repo, vendor_id)
            .await?
            .map(Self::vendor_view))
    }

    pub async fn list_log_views(&self, state: &AdminState) -> Result<Vec<AdminLogView>, String> {
        Ok(state
            .log_repo
            .list_logs()
            .await?
            .into_iter()
            .map(Self::log_view)
            .collect())
    }

    pub async fn options_map(
        &self,
        state: &AdminState,
    ) -> Result<BTreeMap<String, String>, String> {
        Ok(state
            .option_repo
            .list_options()
            .await?
            .into_iter()
            .map(|record| (record.key, record.value))
            .collect())
    }

    pub async fn user_profile_view(
        &self,
        state: &AdminState,
        session: SessionActor,
    ) -> Result<AdminUserProfileView, String> {
        let actor = state
            .user_repo
            .find_session_actor(session.actor_id)
            .await
            .map_err(|err| err.to_string())?
            .unwrap_or(session);
        let group = state
            .user_repo
            .find_default_group(actor.actor_id)
            .await
            .map_err(|err| err.to_string())?
            .unwrap_or_else(|| "default".to_string());
        let allowed =
            AuthzService.authorize_min_role(AuthzContext::from_session(&actor), Role::User).allowed;
        if !allowed {
            return Ok(Self::stub_user_profile());
        }
        Ok(AdminUserProfileView {
            id: actor.actor_id,
            username: actor.username.clone(),
            role: role_code(&actor.role),
            group,
            permissions: permission_list_for_role(&actor.role),
            sidebar_modules: sidebar_modules(&actor.role),
        })
    }

    pub async fn user_groups_view(
        &self,
        state: &AdminState,
        actor_id: i64,
    ) -> Result<AdminUserGroupsView, String> {
        let groups = state
            .user_repo
            .list_groups(actor_id)
            .await
            .map_err(|err| err.to_string())?;
        let default_group = state
            .user_repo
            .find_default_group(actor_id)
            .await
            .map_err(|err| err.to_string())?
            .unwrap_or_else(|| "default".to_string());
        Ok(AdminUserGroupsView {
            groups,
            default_group,
        })
    }

    pub async fn user_subscription_view(
        &self,
        state: &AdminState,
        actor_id: i64,
    ) -> Result<Option<AdminSubscriptionView>, String> {
        let subscription = state
            .subscription_repo
            .find_active_for_user(actor_id)
            .await
            .map_err(|err| err.to_string())?;
        match subscription {
            Some(subscription) => {
                let plan = state
                    .subscription_plan_repo
                    .find_plan(subscription.plan_id)
                    .await
                    .map_err(|err| err.to_string())?;
                Ok(plan.map(|plan| Self::subscription_view(subscription, plan)))
            }
            None => Ok(None),
        }
    }

    pub async fn login_view(
        &self,
        state: &AdminState,
        username: &str,
    ) -> Result<Option<AdminLoginView>, String> {
        let actor = state
            .user_repo
            .find_session_actor_by_username(username)
            .await
            .map_err(|err| err.to_string())?;
        match actor {
            Some(actor) => {
                let user = self.user_profile_view(state, actor.clone()).await?;
                Ok(Some(AdminLoginView {
                    access_token: access_token_for(actor.actor_id, &actor.username),
                    user,
                }))
            }
            None => Ok(None),
        }
    }

    pub fn access_token_for_session(&self, session: &SessionActor) -> String {
        access_token_for(session.actor_id, &session.username)
    }

    pub fn default_user_profile(&self) -> AdminUserProfileView {
        Self::stub_user_profile()
    }

    pub fn default_user_groups(&self) -> AdminUserGroupsView {
        AdminUserGroupsView {
            groups: vec!["default".to_string()],
            default_group: "default".to_string(),
        }
    }

    pub fn fallback_group_list(&self) -> Vec<String> {
        vec!["default".into(), "fallback".into()]
    }

    pub fn fallback_access_token(&self) -> String {
        "stub-access-token".to_string()
    }

    pub(crate) async fn model_view(
        &self,
        state: &AdminState,
        model: ModelMeta,
    ) -> Result<AdminModelView, String> {
        let vendor = match model.vendor_id {
            Some(vendor_id) => match state.vendor_repo.find_vendor(vendor_id).await? {
                Some(vendor) => vendor.name,
                None => "unknown".into(),
            },
            None => "unknown".into(),
        };
        let status = if model.is_enabled() {
            "enabled".to_string()
        } else {
            "disabled".to_string()
        };
        Ok(AdminModelView {
            id: model.id,
            name: model.name,
            vendor,
            status,
        })
    }

    fn vendor_view(vendor: VendorMeta) -> AdminVendorView {
        AdminVendorView {
            id: vendor.id,
            name: vendor.name,
            description: vendor.description,
        }
    }

    fn log_view(record: AdminLogRecord) -> AdminLogView {
        AdminLogView {
            id: record.id,
            model: record.model,
            user: record.user,
            quota: record.quota,
            status: record.status,
        }
    }

    fn token_view(record: AdminTokenRecord) -> AdminTokenView {
        AdminTokenView {
            id: record.id,
            name: record.name,
            key: record.key,
            group: record.group,
            status: record.status,
        }
    }

    fn channel_view(record: AdminChannelRecord) -> AdminChannelView {
        AdminChannelView {
            id: record.id,
            name: record.name,
            group: record.group,
            status: record.status,
            models: record.models,
            priority: record.priority,
            weight: record.weight,
            base_url: record.base_url,
            credential: record.credentials.first().cloned().or(record.credential),
            credentials: record.credentials,
        }
    }

    fn subscription_view(
        subscription: UserSubscription,
        plan: SubscriptionPlan,
    ) -> AdminSubscriptionView {
        AdminSubscriptionView {
            active: subscription.is_active(),
            cycle: match subscription.cycle {
                SubscriptionBillingCycle::Daily => "daily",
                SubscriptionBillingCycle::Weekly => "weekly",
                SubscriptionBillingCycle::Monthly => "monthly",
                SubscriptionBillingCycle::Custom => "custom",
            },
            state: match subscription.state {
                SubscriptionState::Active => "active",
                SubscriptionState::Expired => "expired",
                SubscriptionState::Cancelled => "cancelled",
            },
            plan: AdminSubscriptionPlanView {
                id: plan.id,
                name: plan.name,
                quota_amount: plan.quota_amount,
                status: match plan.status {
                    PlanStatus::Draft => "draft",
                    PlanStatus::Active => "active",
                    PlanStatus::Disabled => "disabled",
                },
            },
        }
    }

    fn stub_user_profile() -> AdminUserProfileView {
        AdminUserProfileView {
            id: 1000,
            username: "root".into(),
            role: 100,
            group: "default".into(),
            permissions: vec![
                "dashboard.view".into(),
                "token.manage".into(),
                "channel.manage".into(),
                "pricing.view".into(),
            ],
            sidebar_modules: vec![
                "dashboard".into(),
                "channel".into(),
                "token".into(),
                "pricing".into(),
                "setting".into(),
            ],
        }
    }
}

fn role_code(role: &str) -> i32 {
    match Role::from_str(role) {
        Role::Root => 100,
        Role::Admin => 50,
        Role::User => 10,
    }
}

fn sidebar_modules(role: &str) -> Vec<String> {
    let mut modules = vec!["dashboard".to_string(), "setting".to_string()];
    if matches!(Role::from_str(role), Role::Admin | Role::Root) {
        modules.extend([
            "channel".to_string(),
            "token".to_string(),
            "pricing".to_string(),
        ]);
    }
    modules
}

fn permission_list_for_role(role: &str) -> Vec<String> {
    let mut values = vec!["dashboard.view".to_string()];
    if matches!(Role::from_str(role), Role::Admin | Role::Root) {
        values.extend([
            "token.manage".to_string(),
            "channel.manage".to_string(),
            "pricing.view".to_string(),
        ]);
    }
    if matches!(Role::from_str(role), Role::Root) {
        values.push("root.manage".to_string());
    }
    values
}

fn access_token_for(actor_id: i64, username: &str) -> String {
    format!("session-{actor_id}-{username}")
}
