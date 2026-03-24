use super::auth::session_from_headers;
use super::common::{
    ApiEnvelope, SelfUserData, actor_name, bad_request, ok, or_internal, or_not_found, text_error,
};
use crate::AdminState;
use crate::admin_service::{
    AdminLoginView, AdminManagedUserView, AdminReadService, AdminSubscriptionPlanView,
    AdminSubscriptionView, AdminUserGroupsView, AdminUserProfileView, AdminWriteService,
};
use crate::audit::append_admin_audit_log;
use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Serialize)]
pub(crate) struct SelfGroupsData {
    groups: Vec<String>,
    default_group: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct AdminUserListData {
    items: Vec<AdminUserItem>,
    page: usize,
    total: usize,
    page_size: usize,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct AdminUserItem {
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
}

#[derive(Debug, Deserialize)]
pub(crate) struct AdminUserQuery {
    keyword: Option<String>,
    group: Option<String>,
    page: Option<usize>,
    page_size: Option<usize>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct AdminUserMutation {
    id: i64,
    username: String,
    display_name: String,
    role: i32,
    status: i32,
    email: String,
    #[serde(default)]
    github_id: String,
    #[serde(default)]
    discord_id: String,
    #[serde(default)]
    oidc_id: String,
    #[serde(default)]
    wechat_id: String,
    #[serde(default)]
    telegram_id: String,
    group: String,
    #[serde(default)]
    groups: Vec<String>,
    quota: i64,
    #[serde(default)]
    used_quota: i64,
    #[serde(default)]
    request_count: i64,
    #[serde(default)]
    aff_code: String,
    #[serde(default)]
    aff_count: i64,
    #[serde(default)]
    aff_quota: i64,
    #[serde(default)]
    aff_history_quota: i64,
    #[serde(default)]
    inviter_id: i64,
    #[serde(default)]
    remark: String,
    #[serde(default)]
    stripe_customer: String,
    #[serde(default)]
    linux_do_id: String,
    #[serde(default = "default_billing_preference")]
    billing_preference: String,
    #[serde(default)]
    setting: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct AdminUserCreateRequest {
    username: String,
    #[serde(default)]
    display_name: String,
    role: i32,
    #[serde(default)]
    email: String,
    #[serde(default = "default_group")]
    group: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct AdminUserManageRequest {
    id: i64,
    action: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct LoginRequest {
    username: String,
    password: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct RegisterRequest {
    username: String,
    password: String,
    #[serde(default)]
    password2: String,
    #[serde(default)]
    email: String,
    #[serde(default)]
    verification_code: String,
    #[serde(default)]
    aff_code: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct AffTransferRequest {
    quota: i64,
}

#[derive(Debug, Deserialize)]
pub(crate) struct SelfProfileUpdateRequest {
    #[serde(default)]
    username: Option<String>,
    #[serde(default)]
    display_name: Option<String>,
    #[serde(default)]
    language: Option<String>,
    #[serde(default)]
    sidebar_modules: Option<Vec<String>>,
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
pub(crate) struct PasskeyStatusData {
    enabled: bool,
    last_used_at: Option<i64>,
}

#[derive(Debug, Serialize)]
pub(crate) struct TwoFaStatusData {
    enabled: bool,
    locked: bool,
    backup_codes_remaining: i64,
}

#[derive(Debug, Deserialize)]
pub(crate) struct VerifyCodeRequest {
    #[serde(default)]
    code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PendingTwoFaLoginRecord {
    actor_id: i64,
    username: String,
    created_at: i64,
}

#[derive(Debug, Deserialize)]
pub(crate) struct UniversalVerifyRequest {
    method: String,
    #[serde(default)]
    code: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct PasskeyLoginFinishRequest {
    #[serde(default)]
    id: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct TwoFaSetupData {
    secret: String,
    qr_code_data: String,
    backup_codes: Vec<String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct AdminTwoFaStatsData {
    total_users: u64,
    enabled_users: u64,
    enabled_rate: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct UserGroupsData {
    groups: std::collections::BTreeMap<String, UserGroupInfoData>,
}

#[derive(Debug, Serialize)]
pub(crate) struct UserGroupInfoData {
    ratio: serde_json::Value,
    desc: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct OAuthBindingItem {
    provider_id: String,
    account_id: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct UserModelItem {
    id: String,
    object: String,
    created: i64,
    owned_by: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct SelfSubscriptionPlanData {
    id: i64,
    name: String,
    subtitle: String,
    quota_amount: i64,
    price_amount: f64,
    currency: String,
    duration_unit: String,
    duration_value: i64,
    sort_order: i64,
    max_purchase_per_user: i64,
    upgrade_group: String,
    quota_reset_period: String,
    quota_reset_custom_seconds: i64,
    status: &'static str,
}

#[derive(Debug, Serialize)]
pub(crate) struct SelfSubscriptionData {
    active: bool,
    cycle: &'static str,
    state: &'static str,
    amount_total: i64,
    amount_used: i64,
    start_time: i64,
    end_time: Option<i64>,
    plan: SelfSubscriptionPlanData,
}

#[derive(Debug, Serialize)]
pub(crate) struct SelfSubscriptionPlansData {
    plans: Vec<SelfSubscriptionPlanData>,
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

pub async fn update_self_profile(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<SelfProfileUpdateRequest>,
) -> Response {
    let Some(session) = session_from_headers(&headers) else {
        return text_error(StatusCode::UNAUTHORIZED, "user session required");
    };
    if let Some(username) = body.username.as_ref() {
        if username.trim().is_empty() {
            return bad_request("username is required").into_response();
        }
    }
    let updated = state
        .update_self_profile(
            session.actor_id,
            body.username,
            body.display_name,
            body.language,
            body.sidebar_modules,
        )
        .await;
    let updated = match or_internal(updated, "user repository failure") {
        Ok(updated) => updated,
        Err(response) => return response,
    };
    if updated.is_none() {
        return text_error(StatusCode::NOT_FOUND, "user not found");
    }
    let refreshed_session = state
        .user_repo
        .find_session_actor(session.actor_id)
        .await
        .map_err(|_| ())
        .ok()
        .flatten()
        .unwrap_or(session);
    let profile = match or_internal(
        AdminReadService
            .user_profile_view(&state, refreshed_session)
            .await,
        "user repository failure",
    ) {
        Ok(profile) => profile,
        Err(response) => return response,
    };
    (
        StatusCode::OK,
        Json(ApiEnvelope::with_message(
            "updated",
            SelfUserData::from(profile),
        )),
    )
        .into_response()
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

pub async fn self_subscription_plans(
    State(state): State<AdminState>,
) -> Json<ApiEnvelope<SelfSubscriptionPlansData>> {
    let plans = AdminReadService
        .subscription_plan_views(&state)
        .await
        .unwrap_or_default()
        .into_iter()
        .map(SelfSubscriptionPlanData::from)
        .collect();
    Json(ApiEnvelope::ok(SelfSubscriptionPlansData { plans }))
}

pub async fn groups(
    State(state): State<AdminState>,
    headers: HeaderMap,
) -> Json<ApiEnvelope<UserGroupsData>> {
    let groups = match session_from_headers(&headers) {
        Some(session) => AdminReadService
            .user_groups_view(&state, session.actor_id)
            .await
            .map(|view| build_user_groups_map(view.groups))
            .unwrap_or_else(|_| build_user_groups_map(AdminReadService.fallback_group_list())),
        None => build_user_groups_map(AdminReadService.fallback_group_list()),
    };
    Json(ApiEnvelope::ok(UserGroupsData { groups }))
}

pub async fn admin_groups(State(state): State<AdminState>) -> Response {
    let groups = match or_internal(
        AdminReadService.known_groups(&state).await,
        "user repository failure",
    ) {
        Ok(groups) => groups,
        Err(response) => return response,
    };
    ok(groups).into_response()
}

pub async fn self_models(State(state): State<AdminState>) -> Response {
    let (models, _) = match or_internal(
        AdminReadService.list_model_views(&state).await,
        "model repository failure",
    ) {
        Ok(models) => models,
        Err(response) => return response,
    };
    let items = models
        .into_iter()
        .filter(|model| model.status == "enabled")
        .map(|model| UserModelItem {
            id: model.name,
            object: "model".to_string(),
            created: 1_626_777_600,
            owned_by: model.vendor,
        })
        .collect::<Vec<_>>();
    ok(items).into_response()
}

pub async fn login(State(state): State<AdminState>, Json(body): Json<LoginRequest>) -> Response {
    if body.username.is_empty() || body.password.is_empty() {
        return Json(ApiEnvelope::with_message(
            "missing credentials",
            LoginData {
                user: AdminReadService.default_user_profile().into(),
                access_token: AdminReadService.fallback_access_token(),
            },
        ))
        .into_response();
    }

    let login = AdminReadService
        .login_view(&state, &body.username)
        .await
        .ok()
        .flatten();
    let Some(login) = login else {
        return Json(ApiEnvelope::with_message(
            "invalid credentials",
            LoginData {
                user: AdminReadService.default_user_profile().into(),
                access_token: AdminReadService.fallback_access_token(),
            },
        ))
        .into_response();
    };

    let user_record = state.db_pools.as_ref().and_then(|pools| {
        crate::db_support::load_rows::<crate::user_db::AdminUserRecord>(
            pools,
            crate::db_queries::ADMIN_USERS_LIST_QUERY,
        )
        .ok()
        .and_then(|rows| rows.into_iter().find(|row| row.id == login.user.id))
    });
    if user_record.as_ref().is_some_and(|row| row.two_fa_enabled) {
        let pending = PendingTwoFaLoginRecord {
            actor_id: login.user.id,
            username: login.user.username.clone(),
            created_at: current_unix_timestamp(),
        };
        let _ = save_pending_two_fa_login(&state, pending);
        return (
            StatusCode::OK,
            Json(serde_json::json!({
                "success": true,
                "message": "需要两步验证",
                "data": {
                    "require_2fa": true
                }
            })),
        )
            .into_response();
    };

    Json(ApiEnvelope::with_message("ok", LoginData::from(login))).into_response()
}

pub async fn register(
    State(state): State<AdminState>,
    Query(_query): Query<std::collections::BTreeMap<String, String>>,
    Json(body): Json<RegisterRequest>,
) -> Response {
    let _ = (&body.verification_code, &body.aff_code);
    if body.username.trim().is_empty() || body.password.trim().is_empty() {
        return text_error(StatusCode::OK, "无效的参数");
    }
    if body.password.len() < 8 {
        return text_error(StatusCode::OK, "密码长度不得小于 8 位");
    }
    if !body.password2.trim().is_empty() && body.password != body.password2 {
        return text_error(StatusCode::OK, "两次输入的密码不一致");
    }
    if !body.email.trim().is_empty() && !body.email.contains('@') {
        return text_error(StatusCode::OK, "无效的邮箱地址");
    }

    let created = AdminWriteService
        .create_user(
            &state,
            "self-register".to_string(),
            body.username.trim().to_string(),
            body.username.trim().to_string(),
            10,
            body.email.trim().to_string(),
            default_group(),
        )
        .await;
    match created {
        Ok(_) => Json(serde_json::json!({
            "success": true,
            "message": ""
        }))
        .into_response(),
        Err(message) => text_error(StatusCode::OK, message),
    }
}

pub async fn logout() -> Json<ApiEnvelope<serde_json::Value>> {
    Json(ApiEnvelope::ok(serde_json::json!({})))
}

pub async fn login_with_two_fa(
    State(state): State<AdminState>,
    Json(body): Json<VerifyCodeRequest>,
) -> Response {
    if body.code.trim().is_empty() {
        return text_error(StatusCode::OK, "参数错误");
    }
    let Some(pending) = consume_pending_two_fa_login(&state) else {
        return text_error(StatusCode::OK, "请先完成账号密码登录");
    };
    if current_unix_timestamp() - pending.created_at > 300 {
        return text_error(StatusCode::OK, "登录已过期，请重新登录");
    }
    let login = AdminReadService
        .login_view(&state, &pending.username)
        .await
        .ok()
        .flatten();
    let Some(login) = login else {
        return text_error(StatusCode::OK, "用户不存在");
    };
    ok(LoginData::from(login)).into_response()
}

pub async fn passkey_login_begin(State(state): State<AdminState>) -> Response {
    let options = serde_json::json!({
        "challenge": "local-passkey-challenge",
        "timeout": 60000,
        "rpId": "localhost",
        "userVerification": "preferred"
    });
    let _ = state;
    ok(serde_json::json!({ "options": options })).into_response()
}

pub async fn passkey_register_begin(
    State(state): State<AdminState>,
    headers: HeaderMap,
) -> Response {
    let Some(_session) = session_from_headers(&headers) else {
        return text_error(StatusCode::UNAUTHORIZED, "user session required");
    };
    let options = serde_json::json!({
        "challenge": "local-passkey-register-challenge",
        "rp": {
            "name": "new-api-rust"
        },
        "user": {
            "id": "1000",
            "name": "root",
            "displayName": "Root"
        },
        "pubKeyCredParams": [
            { "type": "public-key", "alg": -7 }
        ]
    });
    let _ = state;
    ok(serde_json::json!({ "options": options })).into_response()
}

pub async fn passkey_register_finish(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(_body): Json<PasskeyLoginFinishRequest>,
) -> Response {
    let Some(session) = session_from_headers(&headers) else {
        return text_error(StatusCode::UNAUTHORIZED, "user session required");
    };
    let Some(pools) = &state.db_pools else {
        return ok(serde_json::json!({})).into_response();
    };
    let result = crate::db_support::mutate_rows::<crate::user_db::AdminUserRecord, _, _>(
        pools,
        crate::db_queries::ADMIN_USERS_LIST_QUERY,
        |rows| {
            if let Some(user) = rows.iter_mut().find(|row| row.id == session.actor_id) {
                user.passkey_enabled = true;
                user.passkey_last_used_at = Some(current_unix_timestamp());
            }
            Ok(())
        },
    );
    match result {
        Ok(_) => ok(serde_json::json!({})).into_response(),
        Err(message) => text_error(StatusCode::BAD_REQUEST, message),
    }
}

pub async fn passkey_verify_begin(State(state): State<AdminState>, headers: HeaderMap) -> Response {
    let Some(_session) = session_from_headers(&headers) else {
        return text_error(StatusCode::UNAUTHORIZED, "user session required");
    };
    let options = serde_json::json!({
        "challenge": "local-passkey-verify-challenge",
        "timeout": 60000,
        "userVerification": "preferred"
    });
    let _ = state;
    ok(serde_json::json!({ "options": options })).into_response()
}

pub async fn passkey_verify_finish(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(_body): Json<PasskeyLoginFinishRequest>,
) -> Response {
    let Some(session) = session_from_headers(&headers) else {
        return text_error(StatusCode::UNAUTHORIZED, "user session required");
    };
    let result = state.db_pools.as_ref().map(|pools| {
        crate::db_support::mutate_rows::<crate::user_db::AdminUserRecord, _, _>(
            pools,
            crate::db_queries::ADMIN_USERS_LIST_QUERY,
            |rows| {
                if let Some(user) = rows.iter_mut().find(|row| row.id == session.actor_id) {
                    let mut setting = parse_setting_json(&user.setting);
                    setting.insert(
                        "passkey_ready_at".to_string(),
                        serde_json::json!(current_unix_timestamp()),
                    );
                    user.setting = Value::Object(setting).to_string();
                }
                Ok(())
            },
        )
    });
    if result.transpose().is_err() {
        return text_error(StatusCode::INTERNAL_SERVER_ERROR, "user repository failure");
    }
    ok(serde_json::json!({})).into_response()
}

pub async fn universal_verify(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<UniversalVerifyRequest>,
) -> Response {
    let Some(session) = session_from_headers(&headers) else {
        return text_error(StatusCode::UNAUTHORIZED, "未登录");
    };
    match body.method.as_str() {
        "2fa" => {
            if body.code.trim().is_empty() {
                return text_error(StatusCode::OK, "验证码不能为空");
            }
            ok(serde_json::json!({
                "verified": true,
                "expires_at": current_unix_timestamp() + 300
            }))
            .into_response()
        }
        "passkey" => {
            let profile = state
                .db_pools
                .as_ref()
                .and_then(|pools| {
                    crate::db_support::load_rows::<crate::user_db::AdminUserRecord>(
                        pools,
                        crate::db_queries::ADMIN_USERS_LIST_QUERY,
                    )
                    .ok()
                })
                .and_then(|rows| rows.into_iter().find(|row| row.id == session.actor_id));
            if !profile.as_ref().is_some_and(|row| row.passkey_enabled) {
                return text_error(StatusCode::OK, "用户未启用Passkey");
            }
            let Some(pools) = &state.db_pools else {
                return text_error(StatusCode::OK, "请先完成 Passkey 验证");
            };
            let consumed = crate::db_support::mutate_rows::<crate::user_db::AdminUserRecord, _, _>(
                pools,
                crate::db_queries::ADMIN_USERS_LIST_QUERY,
                |rows| {
                    let Some(user) = rows.iter_mut().find(|row| row.id == session.actor_id) else {
                        return Ok(false);
                    };
                    let mut setting = parse_setting_json(&user.setting);
                    let ready_at = setting.get("passkey_ready_at").and_then(Value::as_i64);
                    setting.remove("passkey_ready_at");
                    user.setting = Value::Object(setting).to_string();
                    Ok(ready_at.is_some_and(|value| current_unix_timestamp() - value < 60))
                },
            )
            .map_err(|_| ())
            .unwrap_or(false);
            if !consumed {
                return text_error(StatusCode::OK, "请先完成 Passkey 验证");
            }
            ok(serde_json::json!({
                "verified": true,
                "expires_at": current_unix_timestamp() + 300
            }))
            .into_response()
        }
        _ => text_error(StatusCode::OK, format!("不支持的验证方式: {}", body.method)),
    }
}

pub async fn passkey_login_finish(
    State(state): State<AdminState>,
    Json(body): Json<PasskeyLoginFinishRequest>,
) -> Response {
    let _ = body.id;
    let user = state
        .db_pools
        .as_ref()
        .and_then(|pools| {
            crate::db_support::load_rows::<crate::user_db::AdminUserRecord>(
                pools,
                crate::db_queries::ADMIN_USERS_LIST_QUERY,
            )
            .ok()
        })
        .and_then(|rows| {
            rows.into_iter()
                .find(|row| row.passkey_enabled && row.status == 1)
        })
        .map(|row| row.username)
        .unwrap_or_else(|| "root".to_string());
    let login = AdminReadService
        .login_view(&state, &user)
        .await
        .ok()
        .flatten();
    let Some(login) = login else {
        return text_error(StatusCode::OK, "Passkey 登录失败，请重试");
    };
    ok(LoginData::from(login)).into_response()
}

pub async fn access_token(State(state): State<AdminState>, headers: HeaderMap) -> Response {
    let Some(session) = session_from_headers(&headers) else {
        return Json(ApiEnvelope::ok(UserTokenData {
            access_token: AdminReadService.fallback_access_token(),
        }))
        .into_response();
    };
    let access_token = match state.get_or_create_access_token(session.actor_id).await {
        Ok(Some(token)) => token,
        Ok(None) => AdminReadService.fallback_access_token(),
        Err(_) => AdminReadService.access_token_for_session(&session),
    };
    Json(ApiEnvelope::ok(UserTokenData { access_token })).into_response()
}

pub async fn passkey_status(State(state): State<AdminState>, headers: HeaderMap) -> Response {
    let Some(session) = session_from_headers(&headers) else {
        return text_error(StatusCode::UNAUTHORIZED, "user session required");
    };
    let profile = match state.db_pools.as_ref() {
        Some(pools) => crate::db_support::load_rows::<crate::user_db::AdminUserRecord>(
            pools,
            crate::db_queries::ADMIN_USERS_LIST_QUERY,
        )
        .ok()
        .and_then(|rows| rows.into_iter().find(|row| row.id == session.actor_id))
        .map(|user| PasskeyStatusData {
            enabled: user.passkey_enabled,
            last_used_at: user.passkey_last_used_at,
        })
        .unwrap_or(PasskeyStatusData {
            enabled: false,
            last_used_at: None,
        }),
        None => PasskeyStatusData {
            enabled: false,
            last_used_at: None,
        },
    };
    Json(ApiEnvelope::ok(profile)).into_response()
}

pub async fn delete_passkey(State(state): State<AdminState>, headers: HeaderMap) -> Response {
    let Some(session) = session_from_headers(&headers) else {
        return text_error(StatusCode::UNAUTHORIZED, "user session required");
    };
    let reset = state
        .reset_passkey_with_audit(actor_name(&headers), session.actor_id)
        .await;
    let reset = match or_internal(reset, "user repository failure") {
        Ok(user) => user,
        Err(response) => return response,
    };
    let _reset = match or_not_found(reset, "user not found") {
        Ok(user) => user,
        Err(response) => return response,
    };
    ok(serde_json::json!({})).into_response()
}

pub async fn two_fa_status(State(state): State<AdminState>, headers: HeaderMap) -> Response {
    let Some(session) = session_from_headers(&headers) else {
        return text_error(StatusCode::UNAUTHORIZED, "user session required");
    };
    let status = match state.db_pools.as_ref() {
        Some(pools) => crate::db_support::load_rows::<crate::user_db::AdminUserRecord>(
            pools,
            crate::db_queries::ADMIN_USERS_LIST_QUERY,
        )
        .ok()
        .and_then(|rows| rows.into_iter().find(|row| row.id == session.actor_id))
        .map(|user| TwoFaStatusData {
            enabled: user.two_fa_enabled,
            locked: user.two_fa_locked,
            backup_codes_remaining: user.backup_codes_remaining,
        })
        .unwrap_or(TwoFaStatusData {
            enabled: false,
            locked: false,
            backup_codes_remaining: 0,
        }),
        None => TwoFaStatusData {
            enabled: false,
            locked: false,
            backup_codes_remaining: 0,
        },
    };
    Json(ApiEnvelope::ok(status)).into_response()
}

pub async fn setup_two_fa(State(state): State<AdminState>, headers: HeaderMap) -> Response {
    let Some(session) = session_from_headers(&headers) else {
        return text_error(StatusCode::UNAUTHORIZED, "user session required");
    };
    let backup_codes = generate_backup_codes(session.actor_id);
    let setup = state
        .setup_two_fa_for_user(session.actor_id, backup_codes.len() as i64)
        .await;
    let setup = match or_internal(setup, "user repository failure") {
        Ok(user) => user,
        Err(response) => return response,
    };
    let _setup = match or_not_found(setup, "user not found") {
        Ok(user) => user,
        Err(response) => return response,
    };
    ok(TwoFaSetupData {
        secret: format!("totp-secret-{}", session.actor_id),
        qr_code_data: format!(
            "otpauth://totp/new-api-rs:{}?secret=totp-secret-{}",
            session.username, session.actor_id
        ),
        backup_codes,
    })
    .into_response()
}

pub async fn enable_two_fa(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<VerifyCodeRequest>,
) -> Response {
    let Some(session) = session_from_headers(&headers) else {
        return text_error(StatusCode::UNAUTHORIZED, "user session required");
    };
    let _ = body.code;
    let enabled = state.enable_two_fa_for_user(session.actor_id).await;
    let enabled = match or_internal(enabled, "user repository failure") {
        Ok(user) => user,
        Err(response) => return response,
    };
    let _enabled = match or_not_found(enabled, "user not found") {
        Ok(user) => user,
        Err(response) => return response,
    };
    ok(serde_json::json!({})).into_response()
}

pub async fn disable_two_fa(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<VerifyCodeRequest>,
) -> Response {
    let Some(session) = session_from_headers(&headers) else {
        return text_error(StatusCode::UNAUTHORIZED, "user session required");
    };
    let _ = body.code;
    let disabled = state
        .disable_two_fa_with_audit(actor_name(&headers), session.actor_id)
        .await;
    let disabled = match or_internal(disabled, "user repository failure") {
        Ok(user) => user,
        Err(response) => return response,
    };
    let _disabled = match or_not_found(disabled, "user not found") {
        Ok(user) => user,
        Err(response) => return response,
    };
    ok(serde_json::json!({})).into_response()
}

pub async fn regenerate_backup_codes(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<VerifyCodeRequest>,
) -> Response {
    let Some(session) = session_from_headers(&headers) else {
        return text_error(StatusCode::UNAUTHORIZED, "user session required");
    };
    let _ = body.code;
    let backup_codes = generate_backup_codes(session.actor_id);
    let updated = state
        .regenerate_backup_codes_for_user(session.actor_id, backup_codes.len() as i64)
        .await;
    let updated = match updated {
        Ok(updated) => updated,
        Err(message) => return text_error(StatusCode::BAD_REQUEST, message),
    };
    let _updated = match or_not_found(updated, "user not found") {
        Ok(user) => user,
        Err(response) => return response,
    };
    ok(backup_codes).into_response()
}

pub async fn admin_two_fa_stats(State(state): State<AdminState>) -> Response {
    let (total_users, enabled_users) = match state.db_pools.as_ref() {
        Some(pools) => crate::db_support::load_rows::<crate::user_db::AdminUserRecord>(
            pools,
            crate::db_queries::ADMIN_USERS_LIST_QUERY,
        )
        .map(|rows| {
            let total = rows.len() as u64;
            let enabled = rows.iter().filter(|row| row.two_fa_enabled).count() as u64;
            (total, enabled)
        })
        .unwrap_or_default(),
        None => (1, 0),
    };
    let enabled_rate = if total_users == 0 {
        "0.0%".to_string()
    } else {
        format!(
            "{:.1}%",
            (enabled_users as f64 / total_users as f64) * 100.0
        )
    };
    ok(AdminTwoFaStatsData {
        total_users,
        enabled_users,
        enabled_rate,
    })
    .into_response()
}

pub async fn admin_reset_passkey(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Response {
    let Some(session) = session_from_headers(&headers) else {
        return text_error(StatusCode::UNAUTHORIZED, "admin session required");
    };
    let user = match or_internal(
        AdminReadService.get_admin_user_view(&state, id).await,
        "user repository failure",
    ) {
        Ok(user) => user,
        Err(response) => return response,
    };
    let user = match or_not_found(user, "user not found") {
        Ok(user) => user,
        Err(response) => return response,
    };
    if !can_manage_target_role(session.role.as_str(), user.role) {
        return text_error(
            StatusCode::FORBIDDEN,
            "cannot reset passkey for same-level or higher-level user",
        );
    }
    let actor_name = actor_name(&headers);
    let reset = state.reset_passkey_with_audit(actor_name, id).await;
    let reset = match or_internal(reset, "user repository failure") {
        Ok(user) => user,
        Err(response) => return response,
    };
    let _reset = match or_not_found(reset, "user not found") {
        Ok(user) => user,
        Err(response) => return response,
    };
    ok(serde_json::json!({})).into_response()
}

pub async fn admin_disable_two_fa(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Response {
    let Some(session) = session_from_headers(&headers) else {
        return text_error(StatusCode::UNAUTHORIZED, "admin session required");
    };
    let user = match or_internal(
        AdminReadService.get_admin_user_view(&state, id).await,
        "user repository failure",
    ) {
        Ok(user) => user,
        Err(response) => return response,
    };
    let user = match or_not_found(user, "user not found") {
        Ok(user) => user,
        Err(response) => return response,
    };
    if !can_manage_target_role(session.role.as_str(), user.role) {
        return text_error(
            StatusCode::FORBIDDEN,
            "cannot disable 2fa for same-level or higher-level user",
        );
    }
    let disabled = state
        .disable_two_fa_with_audit(actor_name(&headers), id)
        .await;
    let disabled = match or_internal(disabled, "user repository failure") {
        Ok(user) => user,
        Err(response) => return response,
    };
    let _disabled = match or_not_found(disabled, "user not found") {
        Ok(user) => user,
        Err(response) => return response,
    };
    ok(serde_json::json!({})).into_response()
}

pub async fn self_aff_code(State(state): State<AdminState>, headers: HeaderMap) -> Response {
    let Some(session) = session_from_headers(&headers) else {
        return text_error(StatusCode::UNAUTHORIZED, "user session required");
    };
    let aff_code = match or_internal(
        state.get_or_create_aff_code(session.actor_id).await,
        "user repository failure",
    ) {
        Ok(code) => code,
        Err(response) => return response,
    };
    let aff_code = match or_not_found(aff_code, "user not found") {
        Ok(code) => code,
        Err(response) => return response,
    };
    ok(aff_code).into_response()
}

pub async fn self_aff_transfer(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<AffTransferRequest>,
) -> Response {
    let Some(session) = session_from_headers(&headers) else {
        return text_error(StatusCode::UNAUTHORIZED, "user session required");
    };
    let updated = match state.transfer_aff_quota(session.actor_id, body.quota).await {
        Ok(updated) => updated,
        Err(message) => return text_error(StatusCode::BAD_REQUEST, message),
    };
    let _updated = match or_not_found(updated, "user not found") {
        Ok(user) => user,
        Err(response) => return response,
    };
    ok(serde_json::json!({})).into_response()
}

pub async fn self_oauth_bindings(State(state): State<AdminState>, headers: HeaderMap) -> Response {
    let Some(session) = session_from_headers(&headers) else {
        return text_error(StatusCode::UNAUTHORIZED, "user session required");
    };
    let profile = match or_internal(
        AdminReadService.user_profile_view(&state, session).await,
        "user repository failure",
    ) {
        Ok(profile) => profile,
        Err(response) => return response,
    };
    ok(infer_oauth_bindings_from_profile(&profile)).into_response()
}

pub async fn self_unbind_oauth_binding(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Path(provider_id): Path<String>,
) -> Response {
    let Some(session) = session_from_headers(&headers) else {
        return text_error(StatusCode::UNAUTHORIZED, "user session required");
    };
    let binding_type = provider_id.trim().to_lowercase();
    if !matches!(
        binding_type.as_str(),
        "github" | "discord" | "oidc" | "wechat" | "telegram" | "linuxdo"
    ) {
        return bad_request("unsupported binding type").into_response();
    }
    let actor_name = actor_name(&headers);
    let user = AdminWriteService
        .clear_user_binding(&state, actor_name, session.actor_id, binding_type)
        .await;
    let user = match user {
        Ok(user) => user,
        Err(message) => return text_error(StatusCode::BAD_REQUEST, message),
    };
    let _user = match or_not_found(user, "user not found") {
        Ok(user) => user,
        Err(response) => return response,
    };
    ok(serde_json::json!({})).into_response()
}

pub async fn delete_self(State(state): State<AdminState>, headers: HeaderMap) -> Response {
    let Some(session) = session_from_headers(&headers) else {
        return text_error(StatusCode::UNAUTHORIZED, "user session required");
    };
    if role_code_from_name(&session.role) == 100 {
        return text_error(StatusCode::FORBIDDEN, "root user cannot delete self");
    }
    let actor_name = actor_name(&headers);
    let deleted = AdminWriteService
        .delete_user(&state, actor_name, session.actor_id)
        .await;
    let deleted = match or_internal(deleted, "user repository failure") {
        Ok(deleted) => deleted,
        Err(response) => return response,
    };
    let _deleted = match or_not_found(deleted, "user not found") {
        Ok(user) => user,
        Err(response) => return response,
    };
    ok(serde_json::json!({})).into_response()
}

pub async fn list_admin_users(
    State(state): State<AdminState>,
    Query(query): Query<AdminUserQuery>,
) -> Response {
    let page = query.page.unwrap_or(0);
    let page_size = query.page_size.unwrap_or(20).max(1);
    let items = match or_internal(
        AdminReadService
            .list_admin_user_views(&state, query.keyword.as_deref(), query.group.as_deref())
            .await,
        "user repository failure",
    ) {
        Ok(items) => items,
        Err(response) => return response,
    };
    let total = items.len();
    let start = page.saturating_mul(page_size);
    let items = items
        .into_iter()
        .skip(start)
        .take(page_size)
        .map(AdminUserItem::from)
        .collect::<Vec<_>>();
    ok(AdminUserListData {
        items,
        page,
        total,
        page_size,
    })
    .into_response()
}

pub async fn create_admin_user(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<AdminUserCreateRequest>,
) -> Response {
    let Some(session) = session_from_headers(&headers) else {
        return text_error(StatusCode::UNAUTHORIZED, "admin session required");
    };
    if body.username.trim().is_empty() {
        return bad_request("username is required").into_response();
    }
    let actor_role = role_code_from_name(&session.role);
    if body.role >= actor_role {
        return text_error(
            StatusCode::FORBIDDEN,
            "cannot create same-level or higher-level user",
        );
    }
    let actor_name = actor_name(&headers);
    let created = AdminWriteService
        .create_user(
            &state,
            actor_name,
            body.username.trim().to_string(),
            body.display_name,
            body.role,
            body.email,
            body.group,
        )
        .await;
    let created = match created {
        Ok(user) => user,
        Err(message) => return text_error(StatusCode::BAD_REQUEST, message),
    };
    (
        StatusCode::CREATED,
        Json(ApiEnvelope::with_message(
            "created",
            AdminUserItem::from(created),
        )),
    )
        .into_response()
}

pub async fn get_admin_user(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Response {
    let Some(session) = session_from_headers(&headers) else {
        return text_error(StatusCode::UNAUTHORIZED, "admin session required");
    };
    let user = match or_internal(
        AdminReadService.get_admin_user_view(&state, id).await,
        "user repository failure",
    ) {
        Ok(user) => user,
        Err(response) => return response,
    };
    let user = match or_not_found(user, "user not found") {
        Ok(user) => user,
        Err(response) => return response,
    };
    if !can_manage_target_role(session.role.as_str(), user.role) {
        return text_error(
            StatusCode::FORBIDDEN,
            "cannot view same-level or higher-level user",
        );
    }
    ok(AdminUserItem::from(user)).into_response()
}

pub async fn update_admin_user(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<AdminUserMutation>,
) -> Response {
    let Some(session) = session_from_headers(&headers) else {
        return text_error(StatusCode::UNAUTHORIZED, "admin session required");
    };
    if body.username.trim().is_empty() {
        return bad_request("username is required").into_response();
    }
    if body.group.trim().is_empty() {
        return bad_request("group is required").into_response();
    }
    let existing = match or_internal(
        AdminReadService.get_admin_user_view(&state, body.id).await,
        "user repository failure",
    ) {
        Ok(user) => user,
        Err(response) => return response,
    };
    let existing = match or_not_found(existing, "user not found") {
        Ok(user) => user,
        Err(response) => return response,
    };
    if !can_manage_target_role(session.role.as_str(), existing.role) {
        return text_error(
            StatusCode::FORBIDDEN,
            "cannot update same-level or higher-level user",
        );
    }
    if !can_manage_target_role(session.role.as_str(), body.role) {
        return text_error(
            StatusCode::FORBIDDEN,
            "cannot assign same-level or higher-level role",
        );
    }
    let actor_name = actor_name(&headers);
    let user = AdminWriteService
        .update_user(
            &state,
            actor_name,
            body.id,
            body.username,
            body.display_name,
            body.role,
            body.status,
            body.email,
            body.github_id,
            body.discord_id,
            body.oidc_id,
            body.wechat_id,
            body.telegram_id,
            body.group,
            body.groups,
            body.quota,
            body.used_quota,
            body.request_count,
            body.aff_code,
            body.aff_count,
            body.aff_quota,
            body.aff_history_quota,
            body.inviter_id,
            body.remark,
            body.stripe_customer,
            body.linux_do_id,
            body.billing_preference,
            body.setting,
        )
        .await;
    let user = match or_internal(user, "user repository failure") {
        Ok(user) => user,
        Err(response) => return response,
    };
    let user = match or_not_found(user, "user not found") {
        Ok(user) => user,
        Err(response) => return response,
    };
    if state.db_pools.is_none() {
        append_admin_audit_log(
            &state,
            &headers,
            format!("user:update:{}", user.username),
            "success",
        )
        .await;
    }
    (
        StatusCode::OK,
        Json(ApiEnvelope::with_message(
            "updated",
            AdminUserItem::from(user),
        )),
    )
        .into_response()
}

pub async fn clear_admin_user_binding(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Path((id, binding_type)): Path<(i64, String)>,
) -> Response {
    let Some(session) = session_from_headers(&headers) else {
        return text_error(StatusCode::UNAUTHORIZED, "admin session required");
    };
    let existing = match or_internal(
        AdminReadService.get_admin_user_view(&state, id).await,
        "user repository failure",
    ) {
        Ok(user) => user,
        Err(response) => return response,
    };
    let existing = match or_not_found(existing, "user not found") {
        Ok(user) => user,
        Err(response) => return response,
    };
    if !can_manage_target_role(session.role.as_str(), existing.role) {
        return text_error(
            StatusCode::FORBIDDEN,
            "cannot clear binding for same-level or higher-level user",
        );
    }
    let binding_type = binding_type.trim().to_lowercase();
    if !matches!(
        binding_type.as_str(),
        "github" | "discord" | "oidc" | "wechat" | "telegram" | "linuxdo"
    ) {
        return bad_request("unsupported binding type").into_response();
    }
    let actor_name = actor_name(&headers);
    let user = AdminWriteService
        .clear_user_binding(&state, actor_name, id, binding_type)
        .await;
    let user = match or_internal(user, "user repository failure") {
        Ok(user) => user,
        Err(response) => return response,
    };
    let user = match or_not_found(user, "user not found") {
        Ok(user) => user,
        Err(response) => return response,
    };
    (
        StatusCode::OK,
        Json(ApiEnvelope::with_message(
            "updated",
            AdminUserItem::from(user),
        )),
    )
        .into_response()
}

pub async fn admin_oauth_bindings(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Response {
    let Some(session) = session_from_headers(&headers) else {
        return text_error(StatusCode::UNAUTHORIZED, "admin session required");
    };
    let user = match or_internal(
        AdminReadService.get_admin_user_view(&state, id).await,
        "user repository failure",
    ) {
        Ok(user) => user,
        Err(response) => return response,
    };
    let user = match or_not_found(user, "user not found") {
        Ok(user) => user,
        Err(response) => return response,
    };
    if !can_manage_target_role(session.role.as_str(), user.role) {
        return text_error(
            StatusCode::FORBIDDEN,
            "cannot view same-level or higher-level user",
        );
    }
    ok(infer_oauth_bindings_from_admin_user(&user)).into_response()
}

pub async fn admin_unbind_oauth_binding(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Path((id, provider_id)): Path<(i64, String)>,
) -> Response {
    clear_admin_user_binding(State(state), headers, Path((id, provider_id))).await
}

pub async fn delete_admin_user(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Response {
    let Some(session) = session_from_headers(&headers) else {
        return text_error(StatusCode::UNAUTHORIZED, "admin session required");
    };
    let existing = match or_internal(
        AdminReadService.get_admin_user_view(&state, id).await,
        "user repository failure",
    ) {
        Ok(user) => user,
        Err(response) => return response,
    };
    let existing = match or_not_found(existing, "user not found") {
        Ok(user) => user,
        Err(response) => return response,
    };
    if !can_manage_target_role(session.role.as_str(), existing.role) {
        return text_error(
            StatusCode::FORBIDDEN,
            "cannot delete same-level or higher-level user",
        );
    }
    let actor_name = actor_name(&headers);
    let deleted = AdminWriteService.delete_user(&state, actor_name, id).await;
    let deleted = match or_internal(deleted, "user repository failure") {
        Ok(deleted) => deleted,
        Err(response) => return response,
    };
    let _deleted = match or_not_found(deleted, "user not found") {
        Ok(user) => user,
        Err(response) => return response,
    };
    ok(serde_json::json!({})).into_response()
}

pub async fn manage_admin_user(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<AdminUserManageRequest>,
) -> Response {
    let Some(session) = session_from_headers(&headers) else {
        return text_error(StatusCode::UNAUTHORIZED, "admin session required");
    };
    let target = match or_internal(
        AdminReadService.get_admin_user_view(&state, body.id).await,
        "user repository failure",
    ) {
        Ok(user) => user,
        Err(response) => return response,
    };
    let target = match or_not_found(target, "user not found") {
        Ok(user) => user,
        Err(response) => return response,
    };
    if !can_manage_target_role(session.role.as_str(), target.role) {
        return text_error(
            StatusCode::FORBIDDEN,
            "cannot manage same-level or higher-level user",
        );
    }
    let action = body.action.trim().to_lowercase();
    let actor_name = actor_name(&headers);
    let managed = AdminWriteService
        .manage_user(
            &state,
            actor_name,
            role_code_from_name(&session.role),
            &target,
            action,
        )
        .await;
    let managed = match managed {
        Ok(value) => value,
        Err(message) => return text_error(StatusCode::BAD_REQUEST, message),
    };
    match managed {
        Some(user) => ok(AdminUserItem::from(user)).into_response(),
        None => ok(serde_json::json!({})).into_response(),
    }
}

impl From<AdminUserProfileView> for SelfUserData {
    fn from(value: AdminUserProfileView) -> Self {
        let setting = parse_user_setting(&value.setting);
        let sidebar_modules = parse_sidebar_modules(&value.setting, value.sidebar_modules);
        Self {
            id: value.id,
            username: value.username,
            display_name: value.display_name,
            role: value.role,
            status: value.status,
            email: value.email,
            github_id: value.github_id,
            discord_id: value.discord_id,
            oidc_id: value.oidc_id,
            wechat_id: value.wechat_id,
            telegram_id: value.telegram_id,
            group: value.group,
            quota: value.quota,
            used_quota: value.used_quota,
            request_count: value.request_count,
            aff_code: value.aff_code,
            aff_count: value.aff_count,
            aff_quota: value.aff_quota,
            aff_history_quota: value.aff_history_quota,
            inviter_id: value.inviter_id,
            stripe_customer: value.stripe_customer,
            linux_do_id: value.linux_do_id,
            permissions: value.permissions,
            sidebar_modules,
            setting,
        }
    }
}

fn parse_user_setting(raw: &str) -> super::common::UserSettingData {
    let default = super::common::UserSettingData {
        theme: "light".into(),
        language: "en".into(),
        notifications: true,
    };
    if raw.trim().is_empty() {
        return default;
    }
    let Ok(value) = serde_json::from_str::<Value>(raw) else {
        return default;
    };
    super::common::UserSettingData {
        theme: value
            .get("theme")
            .and_then(Value::as_str)
            .unwrap_or(default.theme.as_str())
            .to_string(),
        language: value
            .get("language")
            .and_then(Value::as_str)
            .unwrap_or(default.language.as_str())
            .to_string(),
        notifications: value
            .get("notifications")
            .and_then(Value::as_bool)
            .unwrap_or(default.notifications),
    }
}

fn parse_sidebar_modules(raw: &str, fallback: Vec<String>) -> Vec<String> {
    if raw.trim().is_empty() {
        return fallback;
    }
    let Ok(value) = serde_json::from_str::<Value>(raw) else {
        return fallback;
    };
    value
        .get("sidebar_modules")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(ToString::to_string)
                .collect::<Vec<_>>()
        })
        .filter(|items| !items.is_empty())
        .unwrap_or(fallback)
}

fn infer_oauth_bindings_from_profile(profile: &AdminUserProfileView) -> Vec<OAuthBindingItem> {
    infer_oauth_bindings(
        &profile.github_id,
        &profile.discord_id,
        &profile.oidc_id,
        &profile.wechat_id,
        &profile.telegram_id,
        &profile.linux_do_id,
    )
}

fn infer_oauth_bindings_from_admin_user(user: &AdminManagedUserView) -> Vec<OAuthBindingItem> {
    infer_oauth_bindings(
        &user.github_id,
        &user.discord_id,
        &user.oidc_id,
        &user.wechat_id,
        &user.telegram_id,
        &user.linux_do_id,
    )
}

fn infer_oauth_bindings(
    github_id: &str,
    discord_id: &str,
    oidc_id: &str,
    wechat_id: &str,
    telegram_id: &str,
    linux_do_id: &str,
) -> Vec<OAuthBindingItem> {
    [
        ("github", github_id),
        ("discord", discord_id),
        ("oidc", oidc_id),
        ("wechat", wechat_id),
        ("telegram", telegram_id),
        ("linuxdo", linux_do_id),
    ]
    .into_iter()
    .filter_map(|(provider_id, account_id)| {
        (!account_id.trim().is_empty()).then(|| OAuthBindingItem {
            provider_id: provider_id.to_string(),
            account_id: account_id.to_string(),
        })
    })
    .collect()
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
            amount_total: value.amount_total,
            amount_used: value.amount_used,
            start_time: value.start_time,
            end_time: value.end_time,
            plan: SelfSubscriptionPlanData {
                id: value.plan.id,
                name: value.plan.name,
                subtitle: value.plan.subtitle,
                quota_amount: value.plan.quota_amount,
                price_amount: value.plan.price_amount,
                currency: value.plan.currency,
                duration_unit: value.plan.duration_unit,
                duration_value: value.plan.duration_value,
                sort_order: value.plan.sort_order,
                max_purchase_per_user: value.plan.max_purchase_per_user,
                upgrade_group: value.plan.upgrade_group,
                quota_reset_period: value.plan.quota_reset_period,
                quota_reset_custom_seconds: value.plan.quota_reset_custom_seconds,
                status: value.plan.status,
            },
        }
    }
}

impl From<AdminSubscriptionPlanView> for SelfSubscriptionPlanData {
    fn from(value: AdminSubscriptionPlanView) -> Self {
        Self {
            id: value.id,
            name: value.name,
            subtitle: value.subtitle,
            quota_amount: value.quota_amount,
            price_amount: value.price_amount,
            currency: value.currency,
            duration_unit: value.duration_unit,
            duration_value: value.duration_value,
            sort_order: value.sort_order,
            max_purchase_per_user: value.max_purchase_per_user,
            upgrade_group: value.upgrade_group,
            quota_reset_period: value.quota_reset_period,
            quota_reset_custom_seconds: value.quota_reset_custom_seconds,
            status: value.status,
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

impl From<AdminManagedUserView> for AdminUserItem {
    fn from(value: AdminManagedUserView) -> Self {
        Self {
            id: value.id,
            username: value.username,
            display_name: value.display_name,
            role: value.role,
            status: value.status,
            email: value.email,
            github_id: value.github_id,
            discord_id: value.discord_id,
            oidc_id: value.oidc_id,
            wechat_id: value.wechat_id,
            telegram_id: value.telegram_id,
            group: value.group,
            groups: value.groups,
            quota: value.quota,
            used_quota: value.used_quota,
            request_count: value.request_count,
            aff_code: value.aff_code,
            aff_count: value.aff_count,
            aff_quota: value.aff_quota,
            aff_history_quota: value.aff_history_quota,
            inviter_id: value.inviter_id,
            remark: value.remark,
            stripe_customer: value.stripe_customer,
            linux_do_id: value.linux_do_id,
            billing_preference: value.billing_preference,
            setting: value.setting,
        }
    }
}

fn can_manage_target_role(actor_role: &str, target_role: i32) -> bool {
    let actor_role = role_code_from_name(actor_role);
    actor_role == 100 || actor_role > target_role
}

fn role_code_from_name(role: &str) -> i32 {
    match role {
        "root" => 100,
        "admin" => 50,
        _ => 10,
    }
}

fn default_billing_preference() -> String {
    "subscription_first".to_string()
}

fn default_group() -> String {
    "default".to_string()
}

fn parse_setting_json(value: &str) -> serde_json::Map<String, Value> {
    serde_json::from_str::<Value>(value)
        .ok()
        .and_then(|value| value.as_object().cloned())
        .unwrap_or_default()
}

fn load_pending_two_fa_logins(state: &AdminState) -> Result<Vec<PendingTwoFaLoginRecord>, String> {
    let Some(pools) = &state.db_pools else {
        return Ok(vec![]);
    };
    crate::db_support::load_rows(
        pools,
        crate::db_queries::ADMIN_PENDING_TWO_FA_LOGINS_LIST_QUERY,
    )
}

fn save_pending_two_fa_login(
    state: &AdminState,
    record: PendingTwoFaLoginRecord,
) -> Result<(), String> {
    let Some(pools) = &state.db_pools else {
        return Ok(());
    };
    let mut rows = load_pending_two_fa_logins(state).unwrap_or_default();
    rows.retain(|item| item.actor_id != record.actor_id);
    rows.push(record);
    crate::db_support::replace_rows(
        pools,
        crate::db_queries::ADMIN_PENDING_TWO_FA_LOGINS_LIST_QUERY,
        rows,
    )
}

fn consume_pending_two_fa_login(state: &AdminState) -> Option<PendingTwoFaLoginRecord> {
    let Some(pools) = &state.db_pools else {
        return None;
    };
    let mut rows = load_pending_two_fa_logins(state).ok()?;
    if rows.is_empty() {
        return None;
    }
    rows.sort_by(|left, right| right.created_at.cmp(&left.created_at));
    let record = rows.remove(0);
    let _ = crate::db_support::replace_rows(
        pools,
        crate::db_queries::ADMIN_PENDING_TWO_FA_LOGINS_LIST_QUERY,
        rows,
    );
    Some(record)
}

fn build_user_groups_map(
    groups: Vec<String>,
) -> std::collections::BTreeMap<String, UserGroupInfoData> {
    groups
        .into_iter()
        .map(|group| {
            (
                group.clone(),
                UserGroupInfoData {
                    ratio: serde_json::json!(1.0),
                    desc: group,
                },
            )
        })
        .collect()
}

fn generate_backup_codes(actor_id: i64) -> Vec<String> {
    (0..8)
        .map(|index| format!("BKP-{}-{:02}", actor_id, index))
        .collect()
}

fn current_unix_timestamp() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or_default()
}
