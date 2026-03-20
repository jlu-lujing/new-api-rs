use super::auth::session_from_headers;
use super::common::{ApiEnvelope, SelfUserData};
use crate::AdminState;
use crate::admin_service::{
    AdminLoginView, AdminReadService, AdminSubscriptionView, AdminUserGroupsView,
    AdminUserProfileView,
};
use axum::Json;
use axum::http::HeaderMap;
use axum::extract::State;
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize)]
pub(crate) struct SelfGroupsData {
    groups: Vec<String>,
    default_group: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct LoginRequest {
    username: String,
    password: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct LoginData {
    user: SelfUserData,
    access_token: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct UserTokenData {
    access_token: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct UserGroupsData {
    groups: Vec<String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct SelfSubscriptionPlanData {
    id: i64,
    name: String,
    quota_amount: i64,
    status: &'static str,
}

#[derive(Debug, Serialize)]
pub(crate) struct SelfSubscriptionData {
    active: bool,
    cycle: &'static str,
    state: &'static str,
    plan: SelfSubscriptionPlanData,
}

pub async fn self_profile(
    State(state): State<AdminState>,
    headers: HeaderMap,
) -> Json<ApiEnvelope<SelfUserData>> {
    let Some(session) = session_from_headers(&headers) else {
        return Json(ApiEnvelope::ok(
            AdminReadService.default_user_profile().into(),
        ));
    };

    let data = AdminReadService
        .user_profile_view(&state, session)
        .await
        .map(SelfUserData::from)
        .unwrap_or_else(|_| AdminReadService.default_user_profile().into());
    Json(ApiEnvelope::ok(data))
}

pub async fn self_groups(
    State(state): State<AdminState>,
    headers: HeaderMap,
) -> Json<ApiEnvelope<SelfGroupsData>> {
    let Some(session) = session_from_headers(&headers) else {
        return Json(ApiEnvelope::ok(
            AdminReadService.default_user_groups().into(),
        ));
    };
    let groups = AdminReadService
        .user_groups_view(&state, session.actor_id)
        .await
        .map(SelfGroupsData::from)
        .unwrap_or_else(|_| AdminReadService.default_user_groups().into());
    Json(ApiEnvelope::ok(groups))
}

pub async fn self_subscription(
    State(state): State<AdminState>,
    headers: HeaderMap,
) -> Json<ApiEnvelope<Option<SelfSubscriptionData>>> {
    let user_id = session_from_headers(&headers)
        .map(|session| session.actor_id)
        .unwrap_or(1000);
    let data = AdminReadService
        .user_subscription_view(&state, user_id)
        .await
        .ok()
        .flatten()
        .map(SelfSubscriptionData::from);
    Json(ApiEnvelope::ok(data))
}

pub async fn groups(
    State(state): State<AdminState>,
    headers: HeaderMap,
) -> Json<ApiEnvelope<UserGroupsData>> {
    let groups = match session_from_headers(&headers) {
        Some(session) => AdminReadService
            .user_groups_view(&state, session.actor_id)
            .await
            .map(|view| view.groups)
            .unwrap_or_else(|_| AdminReadService.fallback_group_list()),
        None => AdminReadService.fallback_group_list(),
    };
    Json(ApiEnvelope::ok(UserGroupsData {
        groups,
    }))
}

pub async fn login(
    State(state): State<AdminState>,
    Json(body): Json<LoginRequest>,
) -> Json<ApiEnvelope<LoginData>> {
    if body.username.is_empty() || body.password.is_empty() {
        return Json(ApiEnvelope::with_message(
            "missing credentials",
            LoginData {
                user: AdminReadService.default_user_profile().into(),
                access_token: AdminReadService.fallback_access_token(),
            },
        ));
    }

    let login = AdminReadService.login_view(&state, &body.username).await.ok().flatten();
    let Some(login) = login else {
        return Json(ApiEnvelope::with_message(
            "invalid credentials",
            LoginData {
                user: AdminReadService.default_user_profile().into(),
                access_token: AdminReadService.fallback_access_token(),
            },
        ));
    };

    Json(ApiEnvelope::with_message(
        "ok",
        LoginData::from(login),
    ))
}

pub async fn logout() -> Json<ApiEnvelope<serde_json::Value>> {
    Json(ApiEnvelope::ok(serde_json::json!({})))
}

pub async fn access_token(headers: HeaderMap) -> Json<ApiEnvelope<UserTokenData>> {
    let access_token = session_from_headers(&headers)
        .map(|session| AdminReadService.access_token_for_session(&session))
        .unwrap_or_else(|| AdminReadService.fallback_access_token());
    Json(ApiEnvelope::ok(UserTokenData {
        access_token,
    }))
}

impl From<AdminUserProfileView> for SelfUserData {
    fn from(value: AdminUserProfileView) -> Self {
        Self {
            id: value.id,
            username: value.username,
            role: value.role,
            group: value.group,
            permissions: value.permissions,
            sidebar_modules: value.sidebar_modules,
            setting: super::common::UserSettingData {
                theme: "light".into(),
                language: "en".into(),
                notifications: true,
            },
        }
    }
}

impl From<AdminUserGroupsView> for SelfGroupsData {
    fn from(value: AdminUserGroupsView) -> Self {
        Self {
            groups: value.groups,
            default_group: value.default_group,
        }
    }
}

impl From<AdminSubscriptionView> for SelfSubscriptionData {
    fn from(value: AdminSubscriptionView) -> Self {
        Self {
            active: value.active,
            cycle: value.cycle,
            state: value.state,
            plan: SelfSubscriptionPlanData {
                id: value.plan.id,
                name: value.plan.name,
                quota_amount: value.plan.quota_amount,
                status: value.plan.status,
            },
        }
    }
}

impl From<AdminLoginView> for LoginData {
    fn from(value: AdminLoginView) -> Self {
        Self {
            user: value.user.into(),
            access_token: value.access_token,
        }
    }
}
