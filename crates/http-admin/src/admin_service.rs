use crate::AdminState;
use crate::repository::{
    AdminChannelRecord, AdminChannelUpsert, AdminLogRecord, AdminOptionRecord,
    AdminSubscriptionOrderRecord, AdminSubscriptionReservationRecord, AdminTokenRecord,
    AdminTopUpRecord,
};
use domain_model::{ModelMeta, ModelStatus, VendorMeta};
use domain_subscription::{
    PlanStatus, SubscriptionBillingCycle, SubscriptionPlan, SubscriptionState, UserSubscription,
};
use domain_user::{AuthzContext, AuthzService, Role, SessionActor};
use serde_json::Value;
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
    pub user_id: i64,
    pub name: String,
    pub key: String,
    pub group: String,
    pub status: String,
    pub created_time: i64,
    pub accessed_time: i64,
    pub expired_time: i64,
    pub remain_quota: i64,
    pub unlimited_quota: bool,
    pub model_limits_enabled: bool,
    pub model_limits: Vec<String>,
    pub used_quota: i64,
    pub cross_group_retry: bool,
    pub allowed_ips: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdminChannelView {
    pub id: i64,
    pub channel_type: i32,
    pub name: String,
    pub key: String,
    pub openai_organization: String,
    pub test_model: String,
    pub group: String,
    pub status: String,
    pub models: Vec<String>,
    pub weight: u32,
    pub priority: i64,
    pub created_time: i64,
    pub base_url: String,
    pub balance: f64,
    pub balance_updated_time: i64,
    pub used_quota: i64,
    pub test_time: i64,
    pub response_time: i64,
    pub auto_ban: i32,
    pub model_mapping: String,
    pub status_code_mapping: String,
    pub other_info: String,
    pub setting: String,
    pub settings: String,
    pub channel_info: Value,
    pub param_override: String,
    pub header_override: String,
    pub remark: String,
    pub tag: String,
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
    pub user_id: i64,
    pub created_at: i64,
    pub log_type: i32,
    pub content: String,
    pub model: String,
    pub user: String,
    pub token_name: String,
    pub model_name: String,
    pub quota: i64,
    pub prompt_tokens: i64,
    pub completion_tokens: i64,
    pub use_time: i64,
    pub is_stream: bool,
    pub channel_id: i64,
    pub channel_name: String,
    pub token_id: i64,
    pub group: String,
    pub request_id: String,
    pub ip: String,
    pub other: String,
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AdminTaskView {
    pub id: i64,
    pub user_id: i64,
    pub username: String,
    pub platform: String,
    pub task_id: String,
    pub status: String,
    pub action: String,
    pub channel_id: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AdminMjView {
    pub id: i64,
    pub user_id: i64,
    pub mj_id: String,
    pub channel_id: String,
    pub image_url: String,
    pub progress: String,
    pub status: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct AdminPaged<T> {
    pub items: Vec<T>,
    pub total: usize,
    pub page: usize,
    pub page_size: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdminTopUpView {
    pub id: i64,
    pub user_id: i64,
    pub username: String,
    pub amount: i64,
    pub money: f64,
    pub status: String,
    pub payment_method: String,
    pub trade_no: String,
    pub create_time: i64,
    pub complete_time: Option<i64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdminTopUpInfoView {
    pub enable_online_topup: bool,
    pub enable_stripe_topup: bool,
    pub enable_creem_topup: bool,
    pub enable_waffo_topup: bool,
    pub min_topup: i64,
    pub stripe_min_topup: i64,
    pub waffo_min_topup: i64,
    pub supported_methods: Vec<String>,
    pub amount_options: Vec<i64>,
    pub discount: BTreeMap<i64, f64>,
    pub pay_methods: Vec<AdminTopUpPayMethodView>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdminTopUpPayMethodView {
    pub name: String,
    pub method_type: String,
    pub color: String,
    pub min_topup: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminUserProfileView {
    pub id: i64,
    pub username: String,
    pub display_name: String,
    pub role: i32,
    pub status: i32,
    pub email: String,
    pub github_id: String,
    pub discord_id: String,
    pub oidc_id: String,
    pub wechat_id: String,
    pub telegram_id: String,
    pub group: String,
    pub quota: i64,
    pub used_quota: i64,
    pub request_count: i64,
    pub aff_code: String,
    pub aff_count: i64,
    pub aff_quota: i64,
    pub aff_history_quota: i64,
    pub inviter_id: i64,
    pub stripe_customer: String,
    pub linux_do_id: String,
    pub permissions: Vec<String>,
    pub sidebar_modules: Vec<String>,
    pub setting: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminUserGroupsView {
    pub groups: Vec<String>,
    pub default_group: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminManagedUserView {
    pub id: i64,
    pub username: String,
    pub display_name: String,
    pub role: i32,
    pub status: i32,
    pub email: String,
    pub github_id: String,
    pub discord_id: String,
    pub oidc_id: String,
    pub wechat_id: String,
    pub telegram_id: String,
    pub group: String,
    pub groups: Vec<String>,
    pub quota: i64,
    pub used_quota: i64,
    pub request_count: i64,
    pub aff_code: String,
    pub aff_count: i64,
    pub aff_quota: i64,
    pub aff_history_quota: i64,
    pub inviter_id: i64,
    pub remark: String,
    pub stripe_customer: String,
    pub linux_do_id: String,
    pub billing_preference: String,
    pub setting: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdminSubscriptionPlanView {
    pub id: i64,
    pub name: String,
    pub subtitle: String,
    pub quota_amount: i64,
    pub price_amount: f64,
    pub currency: String,
    pub duration_unit: String,
    pub duration_value: i64,
    pub custom_seconds: i64,
    pub sort_order: i64,
    pub stripe_price_id: String,
    pub creem_product_id: String,
    pub max_purchase_per_user: i64,
    pub upgrade_group: String,
    pub quota_reset_period: String,
    pub quota_reset_custom_seconds: i64,
    pub created_at: i64,
    pub updated_at: i64,
    pub status: &'static str,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdminSubscriptionView {
    pub active: bool,
    pub cycle: &'static str,
    pub state: &'static str,
    pub source: String,
    pub amount_total: i64,
    pub amount_used: i64,
    pub start_time: i64,
    pub end_time: Option<i64>,
    pub plan: AdminSubscriptionPlanView,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdminManagedSubscriptionView {
    pub id: i64,
    pub user_id: i64,
    pub username: String,
    pub active: bool,
    pub cycle: &'static str,
    pub state: &'static str,
    pub source: String,
    pub amount_total: i64,
    pub amount_used: i64,
    pub start_time: i64,
    pub end_time: Option<i64>,
    pub plan: AdminSubscriptionPlanView,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdminSubscriptionOrderView {
    pub id: i64,
    pub user_id: i64,
    pub username: String,
    pub plan_id: i64,
    pub plan_name: String,
    pub money: f64,
    pub trade_no: String,
    pub payment_method: String,
    pub status: String,
    pub create_time: i64,
    pub complete_time: Option<i64>,
    pub provider_payload: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminSubscriptionReservationView {
    pub request_id: String,
    pub user_id: i64,
    pub username: String,
    pub user_subscription_id: i64,
    pub plan_id: i64,
    pub plan_name: String,
    pub amount: i64,
    pub amount_total: i64,
    pub amount_used: i64,
    pub created_time: i64,
    pub status: String,
    pub settled_amount: Option<i64>,
    pub finalized_time: Option<i64>,
    pub anomaly_flags: Vec<String>,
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
        allowed_ips: Vec<String>,
    ) -> Result<AdminTokenRecord, String> {
        if state.db_pools.is_some() {
            state
                .create_token_with_audit(actor_name, name, group, allowed_ips)
                .await
        } else {
            state
                .token_repo
                .create_token(name, group, allowed_ips)
                .await
        }
    }

    pub async fn update_token(
        &self,
        state: &AdminState,
        actor_name: String,
        id: i64,
        name: String,
        group: String,
        allowed_ips: Vec<String>,
    ) -> Result<Option<AdminTokenRecord>, String> {
        if state.db_pools.is_some() {
            state
                .update_token_with_audit(actor_name, id, name, group, allowed_ips)
                .await
        } else {
            state
                .token_repo
                .update_token(id, name, group, allowed_ips)
                .await
        }
    }

    pub async fn delete_token(
        &self,
        state: &AdminState,
        actor_name: String,
        id: i64,
    ) -> Result<Option<AdminTokenRecord>, String> {
        if state.db_pools.is_some() {
            state.delete_token_with_audit(actor_name, id).await
        } else {
            Err("token delete requires persistent admin state".to_string())
        }
    }

    pub async fn delete_tokens(
        &self,
        state: &AdminState,
        actor_name: String,
        ids: Vec<i64>,
    ) -> Result<u64, String> {
        if state.db_pools.is_some() {
            state.delete_tokens_with_audit(actor_name, ids).await
        } else {
            Err("token delete requires persistent admin state".to_string())
        }
    }

    pub async fn create_channel(
        &self,
        state: &AdminState,
        actor_name: String,
        input: AdminChannelUpsert,
    ) -> Result<AdminChannelRecord, String> {
        if state.db_pools.is_some() {
            state.create_channel_with_audit(actor_name, input).await
        } else {
            state.channel_repo.create_channel(input).await
        }
    }

    pub async fn update_channel(
        &self,
        state: &AdminState,
        actor_name: String,
        id: i64,
        input: AdminChannelUpsert,
    ) -> Result<Option<AdminChannelRecord>, String> {
        if state.db_pools.is_some() {
            state.update_channel_with_audit(actor_name, id, input).await
        } else {
            state.channel_repo.update_channel(id, input).await
        }
    }

    pub async fn delete_channel(
        &self,
        state: &AdminState,
        actor_name: String,
        id: i64,
    ) -> Result<Option<AdminChannelRecord>, String> {
        if state.db_pools.is_some() {
            state.delete_channel_with_audit(actor_name, id).await
        } else {
            Err("channel delete requires persistent admin state".to_string())
        }
    }

    pub async fn copy_channel(
        &self,
        state: &AdminState,
        actor_name: String,
        id: i64,
        suffix: String,
        reset_balance: bool,
    ) -> Result<Option<AdminChannelRecord>, String> {
        if state.db_pools.is_some() {
            state
                .copy_channel_with_audit(actor_name, id, suffix, reset_balance)
                .await
        } else {
            Err("channel copy requires persistent admin state".to_string())
        }
    }

    pub async fn refresh_channel_balance(
        &self,
        state: &AdminState,
        actor_name: String,
        id: i64,
    ) -> Result<Option<AdminChannelRecord>, String> {
        if state.db_pools.is_some() {
            state
                .refresh_channel_balance_with_audit(actor_name, id)
                .await
        } else {
            Err("channel balance refresh requires persistent admin state".to_string())
        }
    }

    pub async fn refresh_all_channel_balances(
        &self,
        state: &AdminState,
        actor_name: String,
    ) -> Result<u64, String> {
        if state.db_pools.is_some() {
            state
                .refresh_all_channel_balances_with_audit(actor_name)
                .await
        } else {
            Err("channel balance refresh requires persistent admin state".to_string())
        }
    }

    pub async fn delete_disabled_channels(
        &self,
        state: &AdminState,
        actor_name: String,
    ) -> Result<u64, String> {
        if state.db_pools.is_some() {
            state.delete_disabled_channels_with_audit(actor_name).await
        } else {
            Err("channel delete requires persistent admin state".to_string())
        }
    }

    pub async fn set_channel_tag_status(
        &self,
        state: &AdminState,
        actor_name: String,
        tag: String,
        status: String,
    ) -> Result<u64, String> {
        if state.db_pools.is_some() {
            state
                .set_channel_tag_status_with_audit(actor_name, tag, status)
                .await
        } else {
            Err("channel tag update requires persistent admin state".to_string())
        }
    }

    pub async fn edit_channel_tag(
        &self,
        state: &AdminState,
        actor_name: String,
        tag: String,
        new_tag: Option<String>,
        priority: Option<i64>,
        weight: Option<u32>,
        models: Option<Vec<String>>,
        group: Option<String>,
        model_mapping: Option<String>,
        param_override: Option<String>,
        header_override: Option<String>,
    ) -> Result<u64, String> {
        if state.db_pools.is_some() {
            state
                .edit_channel_tag_with_audit(
                    actor_name,
                    tag,
                    new_tag,
                    priority,
                    weight,
                    models,
                    group,
                    model_mapping,
                    param_override,
                    header_override,
                )
                .await
        } else {
            Err("channel tag update requires persistent admin state".to_string())
        }
    }

    pub async fn batch_set_channel_tag(
        &self,
        state: &AdminState,
        actor_name: String,
        ids: Vec<i64>,
        tag: String,
    ) -> Result<u64, String> {
        if state.db_pools.is_some() {
            state
                .batch_set_channel_tag_with_audit(actor_name, ids, tag)
                .await
        } else {
            Err("channel tag update requires persistent admin state".to_string())
        }
    }

    pub async fn fix_channels(
        &self,
        state: &AdminState,
        actor_name: String,
    ) -> Result<(u64, u64), String> {
        if state.db_pools.is_some() {
            state.fix_channels_with_audit(actor_name).await
        } else {
            Err("channel fix requires persistent admin state".to_string())
        }
    }

    pub async fn delete_channels(
        &self,
        state: &AdminState,
        actor_name: String,
        ids: Vec<i64>,
    ) -> Result<u64, String> {
        if state.db_pools.is_some() {
            state.delete_channels_with_audit(actor_name, ids).await
        } else {
            Err("channel delete requires persistent admin state".to_string())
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
            state
                .upsert_model_with_audit(actor_name, model, action)
                .await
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
        if existing.iter().any(|model| model.name == name) {
            return Err("模型名称已存在".to_string());
        }
        let next_id = existing
            .iter()
            .map(|model| model.id)
            .max()
            .unwrap_or_default()
            + 1;
        self.upsert_model(
            state, actor_name, next_id, name, vendor_id, enabled, "create",
        )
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
        if state
            .model_repo
            .find_model_by_name(&name)
            .await?
            .is_some_and(|model| model.id != id)
        {
            return Err("模型名称已存在".to_string());
        }
        self.upsert_model(state, actor_name, id, name, vendor_id, enabled, "update")
            .await
            .map(Some)
    }

    pub async fn update_model_status_only(
        &self,
        state: &AdminState,
        actor_name: String,
        id: i64,
        enabled: bool,
    ) -> Result<Option<ModelMeta>, String> {
        let service = domain_model::ModelService;
        let Some(existing) = service.get_model(&*state.model_repo, id).await? else {
            return Ok(None);
        };
        self.upsert_model(
            state,
            actor_name,
            id,
            existing.name,
            existing.vendor_id,
            enabled,
            "update",
        )
        .await
        .map(Some)
    }

    pub async fn delete_model(
        &self,
        state: &AdminState,
        actor_name: String,
        id: i64,
    ) -> Result<Option<ModelMeta>, String> {
        let service = domain_model::ModelService;
        let existing = service.get_model(&*state.model_repo, id).await?;
        if existing.is_none() {
            return Ok(None);
        }
        if state.db_pools.is_some() {
            state.delete_model_with_audit(actor_name, id).await
        } else {
            Err("model delete requires persistent admin state".to_string())
        }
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
        if existing.iter().any(|vendor| vendor.name == name) {
            return Err("供应商名称已存在".to_string());
        }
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
        if state
            .vendor_repo
            .find_vendor_by_name(&name)
            .await?
            .is_some_and(|vendor| vendor.id != id)
        {
            return Err("供应商名称已存在".to_string());
        }
        self.upsert_vendor(state, actor_name, id, name, description, "update")
            .await
            .map(Some)
    }

    pub async fn delete_vendor(
        &self,
        state: &AdminState,
        actor_name: String,
        id: i64,
    ) -> Result<Option<VendorMeta>, String> {
        let service = domain_model::VendorService;
        let existing = service.get_vendor(&*state.vendor_repo, id).await?;
        if existing.is_none() {
            return Ok(None);
        }
        if state.db_pools.is_some() {
            state.delete_vendor_with_audit(actor_name, id).await
        } else {
            Err("vendor delete requires persistent admin state".to_string())
        }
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

    pub async fn create_topup(
        &self,
        state: &AdminState,
        user_id: i64,
        username: String,
        amount: i64,
        payment_method: String,
    ) -> Result<AdminTopUpRecord, String> {
        let info = AdminReadService.topup_info_view(state).await?;
        let mut supported_methods = info.supported_methods.clone();
        if info.enable_waffo_topup && !supported_methods.iter().any(|method| method == "waffo") {
            supported_methods.push("waffo".to_string());
        }
        if info.enable_creem_topup && !supported_methods.iter().any(|method| method == "creem") {
            supported_methods.push("creem".to_string());
        }
        if !supported_methods
            .iter()
            .any(|method| method == &payment_method)
        {
            return Err("unsupported payment method".to_string());
        }
        let min_topup = match payment_method.as_str() {
            "stripe" => info.stripe_min_topup,
            "waffo" => info.waffo_min_topup,
            _ => info.min_topup,
        };
        if amount < min_topup {
            return Err(format!("topup amount must be >= {min_topup}"));
        }
        let group = state
            .user_repo
            .find_default_group(user_id)
            .await
            .map_err(|err| err.to_string())?
            .unwrap_or_else(|| "default".to_string());
        let money = compute_topup_money(amount, &group, &payment_method, &info.discount);
        state
            .topup_repo
            .create_topup(user_id, username, amount, money, payment_method)
            .await
    }

    pub async fn complete_topup(
        &self,
        state: &AdminState,
        actor_name: String,
        trade_no: &str,
    ) -> Result<Option<AdminTopUpRecord>, String> {
        if state.db_pools.is_some() {
            state
                .complete_topup_with_credit(actor_name, trade_no.to_string())
                .await
        } else {
            state.topup_repo.complete_topup(trade_no).await
        }
    }

    pub async fn fail_topup(
        &self,
        state: &AdminState,
        actor_name: String,
        trade_no: &str,
    ) -> Result<Option<AdminTopUpRecord>, String> {
        if state.db_pools.is_some() {
            state
                .fail_topup_with_audit(actor_name, trade_no.to_string())
                .await
        } else {
            state.topup_repo.fail_topup(trade_no).await
        }
    }

    pub async fn create_subscription_order(
        &self,
        state: &AdminState,
        actor_name: String,
        user_id: i64,
        username: String,
        plan_id: i64,
        payment_method: String,
    ) -> Result<AdminSubscriptionOrderRecord, String> {
        let info = AdminReadService.topup_info_view(state).await?;
        if !info
            .supported_methods
            .iter()
            .any(|method| method == &payment_method)
        {
            return Err("unsupported payment method".to_string());
        }
        let plan = state
            .subscription_plan_repo
            .find_plan(plan_id)
            .await
            .map_err(|err| err.to_string())?
            .ok_or_else(|| "subscription plan not found".to_string())?;
        if !plan.is_active() {
            return Err("subscription plan is not active".to_string());
        }
        if plan.max_purchase_per_user > 0 {
            let existing_count = AdminReadService
                .all_user_subscription_views_filtered(state, None)
                .await?
                .into_iter()
                .filter(|subscription| {
                    subscription.user_id == user_id && subscription.plan.id == plan.id
                })
                .count() as i64;
            if existing_count >= plan.max_purchase_per_user {
                return Err("subscription purchase limit reached".to_string());
            }
        }
        let money = plan.price_amount.max(0.01);
        if state.db_pools.is_some() {
            state
                .create_subscription_order_with_audit(
                    actor_name,
                    user_id,
                    username,
                    plan.id,
                    plan.name,
                    money,
                    payment_method,
                )
                .await
        } else {
            state
                .subscription_order_repo
                .create_order(user_id, username, plan.id, plan.name, money, payment_method)
                .await
        }
    }

    pub async fn complete_subscription_order(
        &self,
        state: &AdminState,
        actor_name: String,
        trade_no: &str,
        provider_payload: Option<String>,
    ) -> Result<Option<AdminSubscriptionOrderRecord>, String> {
        if state.db_pools.is_some() {
            state
                .complete_subscription_order_with_audit(
                    actor_name,
                    trade_no.to_string(),
                    provider_payload,
                )
                .await
        } else {
            state
                .subscription_order_repo
                .complete_order(trade_no, provider_payload)
                .await
        }
    }

    pub async fn fail_subscription_order(
        &self,
        state: &AdminState,
        actor_name: String,
        trade_no: &str,
        provider_payload: Option<String>,
    ) -> Result<Option<AdminSubscriptionOrderRecord>, String> {
        if state.db_pools.is_some() {
            state
                .fail_subscription_order_with_audit(
                    actor_name,
                    trade_no.to_string(),
                    provider_payload,
                )
                .await
        } else {
            state
                .subscription_order_repo
                .fail_order(trade_no, provider_payload)
                .await
        }
    }

    pub async fn upsert_subscription_plan(
        &self,
        state: &AdminState,
        actor_name: String,
        id: i64,
        name: String,
        subtitle: String,
        quota_amount: i64,
        price_amount: f64,
        currency: String,
        duration_unit: String,
        duration_value: i64,
        custom_seconds: i64,
        sort_order: i64,
        stripe_price_id: String,
        creem_product_id: String,
        max_purchase_per_user: i64,
        upgrade_group: String,
        quota_reset_period: String,
        quota_reset_custom_seconds: i64,
        status: PlanStatus,
        action: &'static str,
    ) -> Result<SubscriptionPlan, String> {
        let existing = state
            .subscription_plan_repo
            .find_plan(id)
            .await
            .map_err(|err| err.to_string())?;
        let now = current_unix_timestamp();
        let plan = SubscriptionPlan {
            id,
            name,
            subtitle,
            quota_amount,
            price_amount,
            currency,
            duration_unit,
            duration_value,
            custom_seconds,
            sort_order,
            stripe_price_id,
            creem_product_id,
            max_purchase_per_user,
            upgrade_group,
            quota_reset_period,
            quota_reset_custom_seconds,
            created_at: existing.as_ref().map(|plan| plan.created_at).unwrap_or(now),
            updated_at: now,
            status,
        };
        if state.db_pools.is_some() {
            state
                .upsert_subscription_plan_with_audit(actor_name, plan, action)
                .await
        } else {
            Err("subscription plan writes require persistent admin state".to_string())
        }
    }

    pub async fn create_subscription_plan(
        &self,
        state: &AdminState,
        actor_name: String,
        name: String,
        subtitle: String,
        quota_amount: i64,
        price_amount: f64,
        currency: String,
        duration_unit: String,
        duration_value: i64,
        custom_seconds: i64,
        sort_order: i64,
        stripe_price_id: String,
        creem_product_id: String,
        max_purchase_per_user: i64,
        upgrade_group: String,
        quota_reset_period: String,
        quota_reset_custom_seconds: i64,
        status: PlanStatus,
    ) -> Result<SubscriptionPlan, String> {
        let mut next_id = 1;
        loop {
            let existing = state
                .subscription_plan_repo
                .find_plan(next_id)
                .await
                .map_err(|err| err.to_string())?;
            if existing.is_none() {
                break;
            }
            next_id += 1;
        }
        self.upsert_subscription_plan(
            state,
            actor_name,
            next_id,
            name,
            subtitle,
            quota_amount,
            price_amount,
            currency,
            duration_unit,
            duration_value,
            custom_seconds,
            sort_order,
            stripe_price_id,
            creem_product_id,
            max_purchase_per_user,
            upgrade_group,
            quota_reset_period,
            quota_reset_custom_seconds,
            status,
            "create",
        )
        .await
    }

    pub async fn update_subscription_plan(
        &self,
        state: &AdminState,
        actor_name: String,
        id: i64,
        name: String,
        subtitle: String,
        quota_amount: i64,
        price_amount: f64,
        currency: String,
        duration_unit: String,
        duration_value: i64,
        custom_seconds: i64,
        sort_order: i64,
        stripe_price_id: String,
        creem_product_id: String,
        max_purchase_per_user: i64,
        upgrade_group: String,
        quota_reset_period: String,
        quota_reset_custom_seconds: i64,
        status: PlanStatus,
    ) -> Result<Option<SubscriptionPlan>, String> {
        let existing = state
            .subscription_plan_repo
            .find_plan(id)
            .await
            .map_err(|err| err.to_string())?;
        if existing.is_none() {
            return Ok(None);
        }
        self.upsert_subscription_plan(
            state,
            actor_name,
            id,
            name,
            subtitle,
            quota_amount,
            price_amount,
            currency,
            duration_unit,
            duration_value,
            custom_seconds,
            sort_order,
            stripe_price_id,
            creem_product_id,
            max_purchase_per_user,
            upgrade_group,
            quota_reset_period,
            quota_reset_custom_seconds,
            status,
            "update",
        )
        .await
        .map(Some)
    }

    pub async fn bind_user_subscription(
        &self,
        state: &AdminState,
        actor_name: String,
        user_id: i64,
        plan_id: i64,
        cycle: SubscriptionBillingCycle,
    ) -> Result<UserSubscription, String> {
        if state.db_pools.is_some() {
            state
                .bind_subscription_with_audit(actor_name, user_id, plan_id, cycle)
                .await
        } else {
            Err("user subscription binding requires persistent admin state".to_string())
        }
    }

    pub async fn invalidate_user_subscription(
        &self,
        state: &AdminState,
        actor_name: String,
        subscription_id: i64,
    ) -> Result<Option<UserSubscription>, String> {
        if state.db_pools.is_some() {
            state
                .invalidate_subscription_with_audit(actor_name, subscription_id)
                .await
        } else {
            Err("user subscription invalidation requires persistent admin state".to_string())
        }
    }

    pub async fn delete_user_subscription(
        &self,
        state: &AdminState,
        actor_name: String,
        subscription_id: i64,
    ) -> Result<Option<UserSubscription>, String> {
        if state.db_pools.is_some() {
            state
                .delete_subscription_with_audit(actor_name, subscription_id)
                .await
        } else {
            Err("user subscription deletion requires persistent admin state".to_string())
        }
    }

    pub async fn update_user(
        &self,
        state: &AdminState,
        actor_name: String,
        id: i64,
        username: String,
        display_name: String,
        role: i32,
        status: i32,
        email: String,
        github_id: String,
        discord_id: String,
        oidc_id: String,
        wechat_id: String,
        telegram_id: String,
        group: String,
        groups: Vec<String>,
        quota: i64,
        used_quota: i64,
        request_count: i64,
        aff_code: String,
        aff_count: i64,
        aff_quota: i64,
        aff_history_quota: i64,
        inviter_id: i64,
        remark: String,
        stripe_customer: String,
        linux_do_id: String,
        billing_preference: String,
        setting: String,
    ) -> Result<Option<AdminManagedUserView>, String> {
        let role = role_name_from_code(role)?.to_string();
        let groups = normalize_groups(group.clone(), groups);
        if state.db_pools.is_some() {
            let record = state
                .update_user_with_audit(
                    actor_name,
                    id,
                    username,
                    display_name,
                    role,
                    status,
                    email,
                    github_id,
                    discord_id,
                    oidc_id,
                    wechat_id,
                    telegram_id,
                    group,
                    groups,
                    quota,
                    used_quota,
                    request_count,
                    aff_code,
                    aff_count,
                    aff_quota,
                    aff_history_quota,
                    inviter_id,
                    remark,
                    stripe_customer,
                    linux_do_id,
                    billing_preference,
                    setting,
                )
                .await?;
            Ok(record.map(AdminReadService::managed_user_view))
        } else {
            Err("user update requires persistent admin state".to_string())
        }
    }

    pub async fn clear_user_binding(
        &self,
        state: &AdminState,
        actor_name: String,
        id: i64,
        binding_type: String,
    ) -> Result<Option<AdminManagedUserView>, String> {
        if !matches!(
            binding_type.as_str(),
            "github" | "discord" | "oidc" | "wechat" | "telegram" | "linuxdo"
        ) {
            return Err("unsupported binding type".to_string());
        }
        if state.db_pools.is_some() {
            let record = state
                .clear_user_binding_with_audit(actor_name, id, binding_type)
                .await?;
            Ok(record.map(AdminReadService::managed_user_view))
        } else {
            Err("user binding clear requires persistent admin state".to_string())
        }
    }

    pub async fn delete_user(
        &self,
        state: &AdminState,
        actor_name: String,
        id: i64,
    ) -> Result<Option<AdminManagedUserView>, String> {
        if state.db_pools.is_some() {
            let record = state.delete_user_with_audit(actor_name, id).await?;
            Ok(record.map(AdminReadService::managed_user_view))
        } else {
            Err("user delete requires persistent admin state".to_string())
        }
    }

    pub async fn create_user(
        &self,
        state: &AdminState,
        actor_name: String,
        username: String,
        display_name: String,
        role: i32,
        email: String,
        group: String,
    ) -> Result<AdminManagedUserView, String> {
        let role = role_name_from_code(role)?.to_string();
        if state.db_pools.is_some() {
            let record = state
                .create_user_with_audit(actor_name, username, display_name, role, email, group)
                .await?;
            Ok(AdminReadService::managed_user_view(record))
        } else {
            Err("user create requires persistent admin state".to_string())
        }
    }

    pub async fn manage_user(
        &self,
        state: &AdminState,
        actor_name: String,
        actor_role: i32,
        target: &AdminManagedUserView,
        action: String,
    ) -> Result<Option<AdminManagedUserView>, String> {
        match action.as_str() {
            "enable" => {}
            "disable" => {
                if target.role == 100 {
                    return Err("cannot disable root user".to_string());
                }
            }
            "delete" => {
                if target.role == 100 {
                    return Err("cannot delete root user".to_string());
                }
            }
            "promote" => {
                if actor_role != 100 {
                    return Err("only root can promote users".to_string());
                }
                if target.role >= 50 {
                    return Err("user already admin".to_string());
                }
            }
            "demote" => {
                if actor_role != 100 {
                    return Err("only root can demote users".to_string());
                }
                if target.role == 100 {
                    return Err("cannot demote root user".to_string());
                }
                if target.role == 10 {
                    return Err("user already common".to_string());
                }
            }
            _ => return Err("unsupported manage action".to_string()),
        }
        if state.db_pools.is_some() {
            let record = state
                .manage_user_with_audit(actor_name, target.id, action)
                .await?;
            Ok(record.map(AdminReadService::managed_user_view))
        } else {
            Err("user manage requires persistent admin state".to_string())
        }
    }
}

impl AdminReadService {
    const STALE_RESERVATION_TTL_SECONDS: i64 = 60 * 60;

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
        let models = state.model_repo.list_models(100, 0).await?;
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

    pub async fn list_log_views_filtered(
        &self,
        state: &AdminState,
        log_type: Option<i32>,
        status: Option<&str>,
        user: Option<&str>,
        model: Option<&str>,
        token_name: Option<&str>,
        request_id: Option<&str>,
        channel_id: Option<i64>,
        token_id: Option<i64>,
        group: Option<&str>,
        created_from: Option<i64>,
        created_to: Option<i64>,
    ) -> Result<Vec<AdminLogView>, String> {
        let mut items = state
            .log_repo
            .list_logs()
            .await?
            .into_iter()
            .map(Self::log_view)
            .collect::<Vec<_>>();
        if let Some(log_type) = log_type {
            items.retain(|item| item.log_type == log_type);
        }
        if let Some(status) = status {
            items.retain(|item| item.status == status);
        }
        if let Some(user) = user {
            items.retain(|item| item.user.contains(user));
        }
        if let Some(model) = model {
            items.retain(|item| item.model.contains(model) || item.model_name.contains(model));
        }
        if let Some(token_name) = token_name {
            items.retain(|item| item.token_name == token_name);
        }
        if let Some(request_id) = request_id {
            items.retain(|item| item.request_id.contains(request_id));
        }
        if let Some(channel_id) = channel_id {
            items.retain(|item| item.channel_id == channel_id);
        }
        if let Some(token_id) = token_id {
            items.retain(|item| item.token_id == token_id);
        }
        if let Some(group) = group {
            items.retain(|item| item.group.contains(group));
        }
        if let Some(created_from) = created_from {
            items.retain(|item| item.created_at >= created_from);
        }
        if let Some(created_to) = created_to {
            items.retain(|item| item.created_at <= created_to);
        }
        Ok(items)
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn list_task_views_filtered(
        &self,
        state: &AdminState,
        user_id: Option<i64>,
        task_id: Option<&str>,
        channel_id: Option<&str>,
        status: Option<&str>,
        action: Option<&str>,
        platform: Option<&str>,
        start_timestamp: Option<i64>,
        end_timestamp: Option<i64>,
        page: usize,
        page_size: usize,
    ) -> Result<AdminPaged<AdminTaskView>, String> {
        let page = page.max(1);
        let page_size = page_size.max(1);
        let Some(pools) = &state.db_pools else {
            return Ok(AdminPaged {
                items: vec![],
                total: 0,
                page,
                page_size,
            });
        };
        let items = crate::db_support::load_rows::<AdminTaskView>(
            pools,
            crate::db_queries::ADMIN_TASKS_LIST_QUERY,
        )?;
        Ok(filter_and_paginate(items, page, page_size, |item| {
            user_id.is_none_or(|id| item.user_id == id)
                && task_id.is_none_or(|value| item.task_id.contains(value))
                && channel_id.is_none_or(|value| item.channel_id == value)
                && status.is_none_or(|value| item.status == value)
                && action.is_none_or(|value| item.action == value)
                && platform.is_none_or(|value| item.platform == value)
                && start_timestamp.is_none_or(|value| item.created_at >= value)
                && end_timestamp.is_none_or(|value| item.created_at <= value)
        }))
    }

    pub async fn list_mj_views_filtered(
        &self,
        state: &AdminState,
        user_id: Option<i64>,
        mj_id: Option<&str>,
        channel_id: Option<&str>,
        start_timestamp: Option<i64>,
        end_timestamp: Option<i64>,
        page: usize,
        page_size: usize,
    ) -> Result<AdminPaged<AdminMjView>, String> {
        let page = page.max(1);
        let page_size = page_size.max(1);
        let Some(pools) = &state.db_pools else {
            return Ok(AdminPaged {
                items: vec![],
                total: 0,
                page,
                page_size,
            });
        };
        let items = crate::db_support::load_rows::<AdminMjView>(
            pools,
            crate::db_queries::ADMIN_MJ_LIST_QUERY,
        )?;
        Ok(filter_and_paginate(items, page, page_size, |item| {
            user_id.is_none_or(|id| item.user_id == id)
                && mj_id.is_none_or(|value| item.mj_id.contains(value))
                && channel_id.is_none_or(|value| item.channel_id == value)
                && start_timestamp.is_none_or(|value| item.created_at >= value)
                && end_timestamp.is_none_or(|value| item.created_at <= value)
        }))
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

    pub async fn known_groups(&self, state: &AdminState) -> Result<Vec<String>, String> {
        let Some(pools) = &state.db_pools else {
            return Ok(self.fallback_group_list());
        };
        let users = crate::db_support::load_rows::<crate::user_db::AdminUserRecord>(
            pools,
            crate::db_queries::ADMIN_USERS_LIST_QUERY,
        )?;
        let mut groups = users
            .into_iter()
            .flat_map(|user| user.groups.into_iter())
            .collect::<Vec<_>>();
        groups.sort();
        groups.dedup();
        if groups.is_empty() {
            groups = self.fallback_group_list();
        }
        Ok(groups)
    }

    pub async fn billing_preference_view(
        &self,
        state: &AdminState,
        actor_id: i64,
    ) -> Result<String, String> {
        let Some(pools) = &state.db_pools else {
            return Ok("subscription_first".to_string());
        };
        let users = crate::db_support::load_rows::<crate::user_db::AdminUserRecord>(
            pools,
            crate::db_queries::ADMIN_USERS_LIST_QUERY,
        )?;
        Ok(users
            .into_iter()
            .find(|user| user.id == actor_id)
            .map(|user| user.billing_preference)
            .unwrap_or_else(|| "subscription_first".to_string()))
    }

    async fn user_record(
        &self,
        state: &AdminState,
        actor_id: i64,
    ) -> Result<Option<crate::user_db::AdminUserRecord>, String> {
        let Some(pools) = &state.db_pools else {
            return Ok(None);
        };
        let users = crate::db_support::load_rows::<crate::user_db::AdminUserRecord>(
            pools,
            crate::db_queries::ADMIN_USERS_LIST_QUERY,
        )?;
        Ok(users.into_iter().find(|user| user.id == actor_id))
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
        let allowed = AuthzService
            .authorize_min_role(AuthzContext::from_session(&actor), Role::User)
            .allowed;
        if !allowed {
            return Ok(Self::stub_user_profile());
        }
        let user_record = self.user_record(state, actor.actor_id).await?;
        Ok(AdminUserProfileView {
            id: actor.actor_id,
            username: actor.username.clone(),
            display_name: user_record
                .as_ref()
                .map(|user| user.display_name.clone())
                .filter(|value| !value.is_empty())
                .unwrap_or_else(|| actor.username.clone()),
            role: role_code(&actor.role),
            status: user_record.as_ref().map(|user| user.status).unwrap_or(1),
            email: user_record
                .as_ref()
                .map(|user| user.email.clone())
                .unwrap_or_default(),
            github_id: user_record
                .as_ref()
                .map(|user| user.github_id.clone())
                .unwrap_or_default(),
            discord_id: user_record
                .as_ref()
                .map(|user| user.discord_id.clone())
                .unwrap_or_default(),
            oidc_id: user_record
                .as_ref()
                .map(|user| user.oidc_id.clone())
                .unwrap_or_default(),
            wechat_id: user_record
                .as_ref()
                .map(|user| user.wechat_id.clone())
                .unwrap_or_default(),
            telegram_id: user_record
                .as_ref()
                .map(|user| user.telegram_id.clone())
                .unwrap_or_default(),
            group,
            quota: user_record
                .as_ref()
                .map(|user| user.quota)
                .unwrap_or_default(),
            used_quota: user_record
                .as_ref()
                .map(|user| user.used_quota)
                .unwrap_or_default(),
            request_count: user_record
                .as_ref()
                .map(|user| user.request_count)
                .unwrap_or_default(),
            aff_code: user_record
                .as_ref()
                .map(|user| user.aff_code.clone())
                .unwrap_or_default(),
            aff_count: user_record
                .as_ref()
                .map(|user| user.aff_count)
                .unwrap_or_default(),
            aff_quota: user_record
                .as_ref()
                .map(|user| user.aff_quota)
                .unwrap_or_default(),
            aff_history_quota: user_record
                .as_ref()
                .map(|user| user.aff_history_quota)
                .unwrap_or_default(),
            inviter_id: user_record
                .as_ref()
                .map(|user| user.inviter_id)
                .unwrap_or_default(),
            stripe_customer: user_record
                .as_ref()
                .map(|user| user.stripe_customer.clone())
                .unwrap_or_default(),
            linux_do_id: user_record
                .as_ref()
                .map(|user| user.linux_do_id.clone())
                .unwrap_or_default(),
            permissions: permission_list_for_role(&actor.role),
            sidebar_modules: sidebar_modules(&actor.role),
            setting: user_record
                .as_ref()
                .map(|user| user.setting.clone())
                .unwrap_or_default(),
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

    pub async fn list_admin_user_views(
        &self,
        state: &AdminState,
        keyword: Option<&str>,
        group: Option<&str>,
    ) -> Result<Vec<AdminManagedUserView>, String> {
        let Some(pools) = &state.db_pools else {
            return Ok(vec![Self::managed_user_view(Self::stub_user_record())]);
        };
        let mut items = crate::db_support::load_rows::<crate::user_db::AdminUserRecord>(
            pools,
            crate::db_queries::ADMIN_USERS_LIST_QUERY,
        )?
        .into_iter()
        .map(Self::managed_user_view)
        .collect::<Vec<_>>();
        if let Some(keyword) = keyword {
            items.retain(|item| {
                item.username.contains(keyword)
                    || item.display_name.contains(keyword)
                    || item.email.contains(keyword)
                    || item.id.to_string() == keyword
            });
        }
        if let Some(group) = group {
            items.retain(|item| {
                item.group == group || item.groups.iter().any(|value| value == group)
            });
        }
        items.sort_by(|left, right| right.id.cmp(&left.id));
        Ok(items)
    }

    pub async fn get_admin_user_view(
        &self,
        state: &AdminState,
        actor_id: i64,
    ) -> Result<Option<AdminManagedUserView>, String> {
        let Some(pools) = &state.db_pools else {
            return Ok(Some(Self::managed_user_view(Self::stub_user_record())));
        };
        Ok(
            crate::db_support::load_rows::<crate::user_db::AdminUserRecord>(
                pools,
                crate::db_queries::ADMIN_USERS_LIST_QUERY,
            )?
            .into_iter()
            .find(|user| user.id == actor_id)
            .map(Self::managed_user_view),
        )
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

    pub async fn admin_user_subscription_views(
        &self,
        state: &AdminState,
        actor_id: i64,
    ) -> Result<Vec<AdminSubscriptionView>, String> {
        Ok(self
            .user_subscription_view(state, actor_id)
            .await?
            .into_iter()
            .collect())
    }

    pub async fn all_user_subscription_views_filtered(
        &self,
        state: &AdminState,
        keyword: Option<&str>,
    ) -> Result<Vec<AdminManagedSubscriptionView>, String> {
        let Some(pools) = &state.db_pools else {
            return Ok(Vec::new());
        };
        let subscriptions = crate::db_support::load_rows::<UserSubscription>(
            pools,
            crate::db_queries::ADMIN_USER_SUBSCRIPTIONS_LIST_QUERY,
        )?;
        let users = crate::db_support::load_rows::<crate::user_db::AdminUserRecord>(
            pools,
            crate::db_queries::ADMIN_USERS_LIST_QUERY,
        )?;

        let mut items = Vec::new();
        for subscription in subscriptions {
            let Some(plan) = state
                .subscription_plan_repo
                .find_plan(subscription.plan_id)
                .await
                .map_err(|err| err.to_string())?
            else {
                continue;
            };
            let username = users
                .iter()
                .find(|user| user.id == subscription.user_id)
                .map(|user| user.username.clone())
                .unwrap_or_else(|| "unknown".to_string());
            items.push(Self::managed_subscription_view(
                subscription,
                username,
                plan,
            ));
        }

        if let Some(keyword) = keyword {
            items.retain(|item| {
                item.username.contains(keyword)
                    || item.plan.name.contains(keyword)
                    || item.state.contains(keyword)
                    || item.user_id.to_string().contains(keyword)
            });
        }
        Ok(items)
    }

    pub async fn get_managed_subscription_view(
        &self,
        state: &AdminState,
        subscription_id: i64,
    ) -> Result<Option<AdminManagedSubscriptionView>, String> {
        Ok(self
            .all_user_subscription_views_filtered(state, None)
            .await?
            .into_iter()
            .find(|item| item.id == subscription_id))
    }

    pub async fn subscription_self_view(
        &self,
        state: &AdminState,
        actor_id: i64,
    ) -> Result<Vec<AdminSubscriptionView>, String> {
        self.admin_user_subscription_views(state, actor_id).await
    }

    pub async fn subscription_plan_views(
        &self,
        state: &AdminState,
    ) -> Result<Vec<AdminSubscriptionPlanView>, String> {
        let plans = state
            .subscription_plan_repo
            .list_active_plans()
            .await
            .map_err(|err| err.to_string())?;
        Ok(plans
            .into_iter()
            .map(|plan| AdminSubscriptionPlanView {
                id: plan.id,
                name: plan.name,
                subtitle: plan.subtitle,
                quota_amount: plan.quota_amount,
                price_amount: plan.price_amount,
                currency: plan.currency,
                duration_unit: plan.duration_unit,
                duration_value: plan.duration_value,
                custom_seconds: plan.custom_seconds,
                sort_order: plan.sort_order,
                stripe_price_id: plan.stripe_price_id,
                creem_product_id: plan.creem_product_id,
                max_purchase_per_user: plan.max_purchase_per_user,
                upgrade_group: plan.upgrade_group,
                quota_reset_period: plan.quota_reset_period,
                quota_reset_custom_seconds: plan.quota_reset_custom_seconds,
                created_at: plan.created_at,
                updated_at: plan.updated_at,
                status: match plan.status {
                    PlanStatus::Draft => "draft",
                    PlanStatus::Active => "active",
                    PlanStatus::Disabled => "disabled",
                },
            })
            .collect())
    }

    pub async fn get_subscription_plan_view(
        &self,
        state: &AdminState,
        plan_id: i64,
    ) -> Result<Option<AdminSubscriptionPlanView>, String> {
        let plan = state
            .subscription_plan_repo
            .find_plan(plan_id)
            .await
            .map_err(|err| err.to_string())?;
        Ok(plan.map(Self::subscription_plan_view))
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

    pub async fn user_topup_views(
        &self,
        state: &AdminState,
        actor_id: i64,
    ) -> Result<Vec<AdminTopUpView>, String> {
        Ok(state
            .topup_repo
            .list_user_topups(actor_id)
            .await
            .map_err(|err| err.to_string())?
            .into_iter()
            .map(Self::topup_view)
            .collect())
    }

    pub async fn user_topup_views_filtered(
        &self,
        state: &AdminState,
        actor_id: i64,
        status: Option<&str>,
        keyword: Option<&str>,
    ) -> Result<Vec<AdminTopUpView>, String> {
        let mut items = self.user_topup_views(state, actor_id).await?;
        if let Some(status) = status {
            items.retain(|item| item.status == status);
        }
        if let Some(keyword) = keyword {
            items.retain(|item| item.trade_no.contains(keyword));
        }
        Ok(items)
    }

    pub async fn user_subscription_order_views(
        &self,
        state: &AdminState,
        actor_id: i64,
    ) -> Result<Vec<AdminSubscriptionOrderView>, String> {
        Ok(state
            .subscription_order_repo
            .list_user_orders(actor_id)
            .await
            .map_err(|err| err.to_string())?
            .into_iter()
            .map(Self::subscription_order_view)
            .collect())
    }

    pub async fn all_subscription_order_views(
        &self,
        state: &AdminState,
    ) -> Result<Vec<AdminSubscriptionOrderView>, String> {
        Ok(state
            .subscription_order_repo
            .list_orders()
            .await
            .map_err(|err| err.to_string())?
            .into_iter()
            .map(Self::subscription_order_view)
            .collect())
    }

    pub async fn all_subscription_order_views_filtered(
        &self,
        state: &AdminState,
        keyword: Option<&str>,
    ) -> Result<Vec<AdminSubscriptionOrderView>, String> {
        let mut items = self.all_subscription_order_views(state).await?;
        if let Some(keyword) = keyword {
            items.retain(|item| {
                item.trade_no.contains(keyword)
                    || item.username.contains(keyword)
                    || item.plan_name.contains(keyword)
            });
        }
        Ok(items)
    }

    pub async fn list_subscription_order_views(
        &self,
        state: &AdminState,
        actor_id: i64,
    ) -> Result<Vec<AdminSubscriptionOrderView>, String> {
        self.user_subscription_order_views(state, actor_id).await
    }

    pub async fn get_subscription_order_view(
        &self,
        state: &AdminState,
        trade_no: &str,
    ) -> Result<Option<AdminSubscriptionOrderView>, String> {
        Ok(self
            .all_subscription_order_views(state)
            .await?
            .into_iter()
            .find(|item| item.trade_no == trade_no))
    }

    pub async fn all_subscription_reservation_views_filtered(
        &self,
        state: &AdminState,
        keyword: Option<&str>,
        status: Option<&str>,
        anomalies_only: bool,
        user_id: Option<i64>,
        plan_id: Option<i64>,
        created_from: Option<i64>,
        created_to: Option<i64>,
        finalized_from: Option<i64>,
        finalized_to: Option<i64>,
    ) -> Result<Vec<AdminSubscriptionReservationView>, String> {
        let Some(pools) = &state.db_pools else {
            return Ok(Vec::new());
        };
        let reservations = crate::db_support::load_rows::<AdminSubscriptionReservationRecord>(
            pools,
            crate::db_queries::ADMIN_SUBSCRIPTION_RESERVATIONS_LIST_QUERY,
        )?;
        let users = crate::db_support::load_rows::<crate::user_db::AdminUserRecord>(
            pools,
            crate::db_queries::ADMIN_USERS_LIST_QUERY,
        )?;
        let subscriptions = crate::db_support::load_rows::<UserSubscription>(
            pools,
            crate::db_queries::ADMIN_USER_SUBSCRIPTIONS_LIST_QUERY,
        )?;
        let plans = crate::db_support::load_rows::<SubscriptionPlan>(
            pools,
            crate::db_queries::ADMIN_SUBSCRIPTION_PLANS_LIST_QUERY,
        )?;

        let mut items = reservations
            .into_iter()
            .map(|reservation| {
                let subscription = subscriptions
                    .iter()
                    .find(|subscription| subscription.id == reservation.user_subscription_id)
                    .cloned();
                let plan = subscription.as_ref().and_then(|subscription| {
                    plans
                        .iter()
                        .find(|plan| plan.id == subscription.plan_id)
                        .cloned()
                });
                let username = users
                    .iter()
                    .find(|user| user.id == reservation.user_id)
                    .map(|user| user.username.clone())
                    .unwrap_or_else(|| "unknown".to_string());
                Self::subscription_reservation_view(reservation, username, subscription, plan)
            })
            .collect::<Vec<_>>();
        if let Some(keyword) = keyword {
            items.retain(|item| {
                item.request_id.contains(keyword)
                    || item.username.contains(keyword)
                    || item.plan_name.contains(keyword)
                    || item.user_id.to_string().contains(keyword)
                    || item.user_subscription_id.to_string().contains(keyword)
            });
        }
        if let Some(status) = status {
            items.retain(|item| item.status == status);
        }
        if anomalies_only {
            items.retain(|item| !item.anomaly_flags.is_empty());
        }
        if let Some(user_id) = user_id {
            items.retain(|item| item.user_id == user_id);
        }
        if let Some(plan_id) = plan_id {
            items.retain(|item| item.plan_id == plan_id);
        }
        if let Some(created_from) = created_from {
            items.retain(|item| item.created_time >= created_from);
        }
        if let Some(created_to) = created_to {
            items.retain(|item| item.created_time <= created_to);
        }
        if let Some(finalized_from) = finalized_from {
            items.retain(|item| {
                item.finalized_time
                    .map(|value| value >= finalized_from)
                    .unwrap_or(false)
            });
        }
        if let Some(finalized_to) = finalized_to {
            items.retain(|item| {
                item.finalized_time
                    .map(|value| value <= finalized_to)
                    .unwrap_or(false)
            });
        }
        items.sort_by(|left, right| {
            right
                .finalized_time
                .unwrap_or(right.created_time)
                .cmp(&left.finalized_time.unwrap_or(left.created_time))
                .then_with(|| right.request_id.cmp(&left.request_id))
        });
        Ok(items)
    }

    pub async fn get_subscription_reservation_view(
        &self,
        state: &AdminState,
        request_id: &str,
    ) -> Result<Option<AdminSubscriptionReservationView>, String> {
        Ok(self
            .all_subscription_reservation_views_filtered(
                state, None, None, false, None, None, None, None, None, None,
            )
            .await?
            .into_iter()
            .find(|item| item.request_id == request_id))
    }

    pub async fn all_topup_views(&self, state: &AdminState) -> Result<Vec<AdminTopUpView>, String> {
        Ok(state
            .topup_repo
            .list_topups()
            .await
            .map_err(|err| err.to_string())?
            .into_iter()
            .map(Self::topup_view)
            .collect())
    }

    pub async fn all_topup_views_filtered(
        &self,
        state: &AdminState,
        keyword: Option<&str>,
    ) -> Result<Vec<AdminTopUpView>, String> {
        let mut items = self.all_topup_views(state).await?;
        if let Some(keyword) = keyword {
            items.retain(|item| item.trade_no.contains(keyword));
        }
        Ok(items)
    }

    pub async fn get_topup_view(
        &self,
        state: &AdminState,
        trade_no: &str,
    ) -> Result<Option<AdminTopUpView>, String> {
        Ok(self
            .all_topup_views(state)
            .await?
            .into_iter()
            .find(|item| item.trade_no == trade_no))
    }

    pub async fn topup_info_view(&self, state: &AdminState) -> Result<AdminTopUpInfoView, String> {
        let options = self.options_map(state).await.unwrap_or_default();
        Ok(topup_info_from_options(&options))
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
            user_id: record.user_id,
            created_at: record.created_at,
            log_type: record.log_type,
            content: record.content,
            model: record.model,
            user: record.user,
            token_name: record.token_name,
            model_name: record.model_name,
            quota: record.quota,
            prompt_tokens: record.prompt_tokens,
            completion_tokens: record.completion_tokens,
            use_time: record.use_time,
            is_stream: record.is_stream,
            channel_id: record.channel_id,
            channel_name: record.channel_name,
            token_id: record.token_id,
            group: record.group,
            request_id: record.request_id,
            ip: record.ip,
            other: record.other,
            status: record.status,
        }
    }

    fn topup_view(record: AdminTopUpRecord) -> AdminTopUpView {
        AdminTopUpView {
            id: record.id,
            user_id: record.user_id,
            username: record.username,
            amount: record.amount,
            money: record.money,
            status: record.status,
            payment_method: record.payment_method,
            trade_no: record.trade_no,
            create_time: record.create_time,
            complete_time: record.complete_time,
        }
    }

    fn token_view(record: AdminTokenRecord) -> AdminTokenView {
        AdminTokenView {
            id: record.id,
            user_id: record.user_id,
            name: record.name,
            key: record.key,
            group: record.group,
            status: record.status,
            created_time: record.created_time,
            accessed_time: record.accessed_time,
            expired_time: record.expired_time,
            remain_quota: record.remain_quota,
            unlimited_quota: record.unlimited_quota,
            model_limits_enabled: record.model_limits_enabled,
            model_limits: record.model_limits,
            used_quota: record.used_quota,
            cross_group_retry: record.cross_group_retry,
            allowed_ips: record.allowed_ips,
        }
    }

    fn split_channel_keys(value: &str) -> Vec<String> {
        value
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(ToString::to_string)
            .collect()
    }

    fn channel_view(record: AdminChannelRecord) -> AdminChannelView {
        let credentials = Self::split_channel_keys(&record.key);
        AdminChannelView {
            id: record.id,
            channel_type: record.channel_type,
            name: record.name,
            key: record.key,
            openai_organization: record.openai_organization,
            test_model: record.test_model,
            group: record.group,
            status: record.status,
            models: record.models,
            weight: record.weight,
            priority: record.priority,
            created_time: record.created_time,
            base_url: record.base_url,
            balance: record.balance,
            balance_updated_time: record.balance_updated_time,
            used_quota: record.used_quota,
            test_time: record.test_time,
            response_time: record.response_time,
            auto_ban: record.auto_ban,
            model_mapping: record.model_mapping,
            status_code_mapping: record.status_code_mapping,
            other_info: record.other_info,
            setting: record.setting,
            settings: record.settings,
            channel_info: record.channel_info,
            param_override: record.param_override,
            header_override: record.header_override,
            remark: record.remark,
            tag: record.tag,
            credential: credentials.first().cloned(),
            credentials,
        }
    }

    fn subscription_view(
        subscription: UserSubscription,
        plan: SubscriptionPlan,
    ) -> AdminSubscriptionView {
        let effective_state = subscription.effective_state(current_unix_timestamp());
        AdminSubscriptionView {
            active: matches!(effective_state, SubscriptionState::Active),
            cycle: match subscription.cycle {
                SubscriptionBillingCycle::Daily => "daily",
                SubscriptionBillingCycle::Weekly => "weekly",
                SubscriptionBillingCycle::Monthly => "monthly",
                SubscriptionBillingCycle::Custom => "custom",
            },
            state: match effective_state {
                SubscriptionState::Active => "active",
                SubscriptionState::Expired => "expired",
                SubscriptionState::Cancelled => "cancelled",
            },
            source: subscription.source,
            amount_total: subscription.amount_total,
            amount_used: subscription.amount_used,
            start_time: subscription.start_time,
            end_time: subscription.end_time,
            plan: AdminSubscriptionPlanView {
                id: plan.id,
                name: plan.name,
                subtitle: plan.subtitle,
                quota_amount: plan.quota_amount,
                price_amount: plan.price_amount,
                currency: plan.currency,
                duration_unit: plan.duration_unit,
                duration_value: plan.duration_value,
                custom_seconds: plan.custom_seconds,
                sort_order: plan.sort_order,
                stripe_price_id: plan.stripe_price_id,
                creem_product_id: plan.creem_product_id,
                max_purchase_per_user: plan.max_purchase_per_user,
                upgrade_group: plan.upgrade_group,
                quota_reset_period: plan.quota_reset_period,
                quota_reset_custom_seconds: plan.quota_reset_custom_seconds,
                created_at: plan.created_at,
                updated_at: plan.updated_at,
                status: match plan.status {
                    PlanStatus::Draft => "draft",
                    PlanStatus::Active => "active",
                    PlanStatus::Disabled => "disabled",
                },
            },
        }
    }

    fn managed_subscription_view(
        subscription: UserSubscription,
        username: String,
        plan: SubscriptionPlan,
    ) -> AdminManagedSubscriptionView {
        let view = Self::subscription_view(subscription.clone(), plan);
        AdminManagedSubscriptionView {
            id: subscription.id,
            user_id: subscription.user_id,
            username,
            active: view.active,
            cycle: view.cycle,
            state: view.state,
            source: view.source,
            amount_total: view.amount_total,
            amount_used: view.amount_used,
            start_time: view.start_time,
            end_time: view.end_time,
            plan: view.plan,
        }
    }

    fn subscription_plan_view(plan: SubscriptionPlan) -> AdminSubscriptionPlanView {
        AdminSubscriptionPlanView {
            id: plan.id,
            name: plan.name,
            subtitle: plan.subtitle,
            quota_amount: plan.quota_amount,
            price_amount: plan.price_amount,
            currency: plan.currency,
            duration_unit: plan.duration_unit,
            duration_value: plan.duration_value,
            custom_seconds: plan.custom_seconds,
            sort_order: plan.sort_order,
            stripe_price_id: plan.stripe_price_id,
            creem_product_id: plan.creem_product_id,
            max_purchase_per_user: plan.max_purchase_per_user,
            upgrade_group: plan.upgrade_group,
            quota_reset_period: plan.quota_reset_period,
            quota_reset_custom_seconds: plan.quota_reset_custom_seconds,
            created_at: plan.created_at,
            updated_at: plan.updated_at,
            status: match plan.status {
                PlanStatus::Draft => "draft",
                PlanStatus::Active => "active",
                PlanStatus::Disabled => "disabled",
            },
        }
    }

    fn subscription_order_view(order: AdminSubscriptionOrderRecord) -> AdminSubscriptionOrderView {
        AdminSubscriptionOrderView {
            id: order.id,
            user_id: order.user_id,
            username: order.username,
            plan_id: order.plan_id,
            plan_name: order.plan_name,
            money: order.money,
            status: order.status,
            payment_method: order.payment_method,
            trade_no: order.trade_no,
            create_time: order.create_time,
            complete_time: order.complete_time,
            provider_payload: order.provider_payload,
        }
    }

    fn stub_user_profile() -> AdminUserProfileView {
        AdminUserProfileView {
            id: 1000,
            username: "root".into(),
            display_name: "Root".into(),
            role: 100,
            status: 1,
            email: "root@example.com".into(),
            github_id: "gh_root_1".into(),
            discord_id: "discord_root_1".into(),
            oidc_id: "oidc_root_1".into(),
            wechat_id: "wechat_root_1".into(),
            telegram_id: "telegram_root_1".into(),
            group: "default".into(),
            quota: 5000,
            used_quota: 2048,
            request_count: 88,
            aff_code: "AFFROOT".into(),
            aff_count: 3,
            aff_quota: 120,
            aff_history_quota: 360,
            inviter_id: 0,
            stripe_customer: "cus_root_001".into(),
            linux_do_id: "linuxdo_root_1".into(),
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
            setting: "{\"theme\":\"light\",\"language\":\"en\",\"notifications\":true}".into(),
        }
    }

    fn stub_user_record() -> crate::user_db::AdminUserRecord {
        crate::user_db::AdminUserRecord {
            id: 1000,
            username: "root".into(),
            display_name: "Root".into(),
            role: "root".into(),
            status: 1,
            email: "root@example.com".into(),
            github_id: "gh_root_1".into(),
            discord_id: "discord_root_1".into(),
            oidc_id: "oidc_root_1".into(),
            wechat_id: "wechat_root_1".into(),
            telegram_id: "telegram_root_1".into(),
            default_group: Some("default".into()),
            groups: vec!["default".into(), "fallback".into()],
            quota: 5000,
            used_quota: 2048,
            request_count: 88,
            aff_code: "AFFROOT".into(),
            aff_count: 3,
            aff_quota: 120,
            aff_history_quota: 360,
            inviter_id: 0,
            remark: "platform owner".into(),
            stripe_customer: "cus_root_001".into(),
            linux_do_id: "linuxdo_root_1".into(),
            access_token: String::new(),
            passkey_enabled: true,
            passkey_last_used_at: Some(1710000200),
            two_fa_enabled: true,
            two_fa_locked: false,
            backup_codes_remaining: 6,
            billing_preference: "subscription_first".into(),
            setting: "{\"theme\":\"dark\",\"language\":\"zh-CN\",\"notifications\":false}".into(),
        }
    }

    fn managed_user_view(user: crate::user_db::AdminUserRecord) -> AdminManagedUserView {
        let group = user
            .default_group
            .clone()
            .or_else(|| user.groups.first().cloned())
            .unwrap_or_else(|| "default".to_string());
        let username = user.username;
        AdminManagedUserView {
            id: user.id,
            username: username.clone(),
            display_name: if user.display_name.is_empty() {
                username
            } else {
                user.display_name
            },
            role: role_code(&user.role),
            status: user.status,
            email: user.email,
            github_id: user.github_id,
            discord_id: user.discord_id,
            oidc_id: user.oidc_id,
            wechat_id: user.wechat_id,
            telegram_id: user.telegram_id,
            group,
            groups: user.groups,
            quota: user.quota,
            used_quota: user.used_quota,
            request_count: user.request_count,
            aff_code: user.aff_code,
            aff_count: user.aff_count,
            aff_quota: user.aff_quota,
            aff_history_quota: user.aff_history_quota,
            inviter_id: user.inviter_id,
            remark: user.remark,
            stripe_customer: user.stripe_customer,
            linux_do_id: user.linux_do_id,
            billing_preference: user.billing_preference,
            setting: user.setting,
        }
    }

    fn subscription_reservation_view(
        reservation: AdminSubscriptionReservationRecord,
        username: String,
        subscription: Option<UserSubscription>,
        plan: Option<SubscriptionPlan>,
    ) -> AdminSubscriptionReservationView {
        let mut anomaly_flags = Vec::new();
        let now = current_unix_timestamp();
        let subscription_missing = subscription.is_none();
        let plan_missing = !subscription_missing && plan.is_none();
        let user_missing = username == "unknown";
        if user_missing {
            anomaly_flags.push("orphaned_user".to_string());
        }
        if subscription_missing {
            anomaly_flags.push("orphaned_subscription".to_string());
        }
        if plan_missing {
            anomaly_flags.push("orphaned_plan".to_string());
        }
        if reservation.status == "reserved"
            && reservation.finalized_time.is_none()
            && now - reservation.created_time > Self::STALE_RESERVATION_TTL_SECONDS
        {
            anomaly_flags.push("stale_reserved".to_string());
        }
        if reservation.status == "settled" && reservation.settled_amount != Some(reservation.amount)
        {
            anomaly_flags.push("settled_amount_mismatch".to_string());
        }
        if reservation.finalized_time.is_some()
            && reservation.status != "settled"
            && reservation.status != "refunded"
            && reservation.status != "expired"
        {
            anomaly_flags.push("finalized_non_terminal_status".to_string());
        }
        if reservation.finalized_time.is_some() && reservation.settled_amount.is_none() {
            anomaly_flags.push("finalized_without_settled_amount".to_string());
        }

        let (plan_id, plan_name) = match (&subscription, &plan) {
            (Some(_subscription), Some(plan)) => (plan.id, plan.name.clone()),
            (Some(subscription), None) => (subscription.plan_id, "unknown".to_string()),
            (None, _) => (0, "unknown".to_string()),
        };
        let (amount_total, amount_used) = match &subscription {
            Some(subscription) => {
                if subscription.amount_used > subscription.amount_total {
                    anomaly_flags.push("subscription_overdrawn".to_string());
                }
                (subscription.amount_total, subscription.amount_used)
            }
            None => (0, 0),
        };

        AdminSubscriptionReservationView {
            request_id: reservation.request_id,
            user_id: reservation.user_id,
            username,
            user_subscription_id: reservation.user_subscription_id,
            plan_id,
            plan_name,
            amount: reservation.amount,
            amount_total,
            amount_used,
            created_time: reservation.created_time,
            status: reservation.status,
            settled_amount: reservation.settled_amount,
            finalized_time: reservation.finalized_time,
            anomaly_flags,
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

fn role_name_from_code(role: i32) -> Result<&'static str, String> {
    match role {
        100 => Ok("root"),
        50 => Ok("admin"),
        10 => Ok("user"),
        other => Err(format!("unsupported role code: {other}")),
    }
}

fn normalize_groups(group: String, groups: Vec<String>) -> Vec<String> {
    let mut values = groups
        .into_iter()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .collect::<Vec<_>>();
    if !group.trim().is_empty() && !values.iter().any(|value| value == &group) {
        values.push(group);
    }
    if values.is_empty() {
        values.push("default".to_string());
    }
    values.sort();
    values.dedup();
    values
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

fn topup_info_from_options(options: &BTreeMap<String, String>) -> AdminTopUpInfoView {
    let default_pay_methods = vec![
        AdminTopUpPayMethodView {
            name: "Stripe".into(),
            method_type: "stripe".into(),
            color: "rgba(var(--semi-purple-5), 1)".into(),
            min_topup: 1,
        },
        AdminTopUpPayMethodView {
            name: "Epay".into(),
            method_type: "epay".into(),
            color: "rgba(var(--semi-blue-5), 1)".into(),
            min_topup: 10,
        },
        AdminTopUpPayMethodView {
            name: "Codex".into(),
            method_type: "codex".into(),
            color: "rgba(var(--semi-green-5), 1)".into(),
            min_topup: 10,
        },
    ];

    AdminTopUpInfoView {
        enable_online_topup: parse_bool_option(options, "TopupEnableOnline", true),
        enable_stripe_topup: parse_bool_option(options, "TopupEnableStripe", true),
        enable_creem_topup: parse_bool_option(options, "TopupEnableCreem", false),
        enable_waffo_topup: parse_bool_option(options, "TopupEnableWaffo", false),
        min_topup: parse_i64_option(options, "TopupMinTopup", 10),
        stripe_min_topup: parse_i64_option(options, "TopupStripeMinTopup", 1),
        waffo_min_topup: parse_i64_option(options, "TopupWaffoMinTopup", 1),
        supported_methods: options
            .get("TopupSupportedMethods")
            .map(|value| {
                value
                    .split(',')
                    .map(str::trim)
                    .filter(|item| !item.is_empty())
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
            })
            .filter(|items| !items.is_empty())
            .unwrap_or_else(|| vec!["stripe".into(), "epay".into(), "codex".into()]),
        amount_options: options
            .get("TopupAmountOptions")
            .and_then(|value| serde_json::from_str::<Vec<i64>>(value).ok())
            .filter(|items| !items.is_empty())
            .unwrap_or_else(|| vec![10, 20, 50, 100, 300, 500]),
        discount: options
            .get("TopupDiscount")
            .and_then(|value| serde_json::from_str::<BTreeMap<String, f64>>(value).ok())
            .map(|entries| {
                entries
                    .into_iter()
                    .filter_map(|(key, value)| key.parse::<i64>().ok().map(|key| (key, value)))
                    .collect::<BTreeMap<_, _>>()
            })
            .filter(|items| !items.is_empty())
            .unwrap_or_else(|| BTreeMap::from([(100, 0.95), (300, 0.90), (500, 0.85)])),
        pay_methods: options
            .get("TopupPayMethods")
            .and_then(|value| serde_json::from_str::<Vec<AdminTopUpPayMethodWire>>(value).ok())
            .map(|items| {
                items
                    .into_iter()
                    .map(AdminTopUpPayMethodView::from)
                    .collect::<Vec<_>>()
            })
            .filter(|items| !items.is_empty())
            .unwrap_or(default_pay_methods),
    }
}

fn parse_bool_option(options: &BTreeMap<String, String>, key: &str, default: bool) -> bool {
    options
        .get(key)
        .and_then(|value| value.parse::<bool>().ok())
        .unwrap_or(default)
}

fn parse_i64_option(options: &BTreeMap<String, String>, key: &str, default: i64) -> i64 {
    options
        .get(key)
        .and_then(|value| value.parse::<i64>().ok())
        .unwrap_or(default)
}

#[derive(Debug, serde::Deserialize)]
struct AdminTopUpPayMethodWire {
    name: String,
    #[serde(rename = "type")]
    method_type: String,
    color: String,
    min_topup: i64,
}

impl From<AdminTopUpPayMethodWire> for AdminTopUpPayMethodView {
    fn from(value: AdminTopUpPayMethodWire) -> Self {
        Self {
            name: value.name,
            method_type: value.method_type,
            color: value.color,
            min_topup: value.min_topup,
        }
    }
}

fn compute_topup_money(
    amount: i64,
    group: &str,
    payment_method: &str,
    discount_map: &BTreeMap<i64, f64>,
) -> f64 {
    let base_price = match payment_method {
        "stripe" => 8.0,
        "codex" => 6.5,
        _ => 7.3,
    };
    let group_ratio = match group {
        "fallback" => 1.15,
        "vip" => 0.9,
        _ => 1.0,
    };
    let discount = discount_map.get(&amount).copied().unwrap_or(1.0);
    ((amount as f64) * base_price / 100.0) * group_ratio * discount
}

fn filter_and_paginate<T, F>(
    items: Vec<T>,
    page: usize,
    page_size: usize,
    predicate: F,
) -> AdminPaged<T>
where
    F: Fn(&T) -> bool,
{
    let filtered = items.into_iter().filter(predicate).collect::<Vec<_>>();
    let total = filtered.len();
    let start = (page - 1) * page_size;
    let items = filtered.into_iter().skip(start).take(page_size).collect();
    AdminPaged {
        items,
        total,
        page,
        page_size,
    }
}

fn current_unix_timestamp() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};

    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::{AdminReadService, AdminTaskView};
    use crate::AdminState;
    use infra_db::DbPools;

    #[tokio::test]
    async fn list_task_views_filtered_applies_user_filter_and_preserves_total_on_empty_page() {
        let state = AdminState::with_db(DbPools::default());

        let page = AdminReadService
            .list_task_views_filtered(
                &state,
                Some(1000),
                Some("task-"),
                None,
                None,
                None,
                None,
                None,
                None,
                2,
                1,
            )
            .await
            .unwrap();

        assert_eq!(page.total, 1);
        assert_eq!(page.page, 2);
        assert_eq!(page.page_size, 1);
        assert!(page.items.is_empty());
    }

    #[tokio::test]
    async fn list_mj_views_filtered_applies_channel_and_time_filters() {
        let state = AdminState::with_db(DbPools::default());

        let page = AdminReadService
            .list_mj_views_filtered(
                &state,
                Some(1000),
                Some("mj-"),
                Some("1"),
                Some(1_710_000_000),
                Some(1_710_000_000),
                1,
                10,
            )
            .await
            .unwrap();

        assert_eq!(page.total, 1);
        assert_eq!(page.items.len(), 1);
        assert_eq!(page.items[0].mj_id, "mj-1");
    }

    #[test]
    fn filter_and_paginate_keeps_first_page_shape() {
        let page = super::filter_and_paginate(
            vec![
                AdminTaskView {
                    id: 1,
                    user_id: 1000,
                    username: "root".into(),
                    platform: "suno".into(),
                    task_id: "task-1".into(),
                    status: "success".into(),
                    action: "generate".into(),
                    channel_id: "1".into(),
                    created_at: 1,
                },
                AdminTaskView {
                    id: 2,
                    user_id: 1000,
                    username: "root".into(),
                    platform: "suno".into(),
                    task_id: "task-2".into(),
                    status: "success".into(),
                    action: "generate".into(),
                    channel_id: "1".into(),
                    created_at: 2,
                },
            ],
            1,
            1,
            |_| true,
        );

        assert_eq!(page.total, 2);
        assert_eq!(page.items.len(), 1);
        assert_eq!(page.items[0].task_id, "task-1");
    }
}
