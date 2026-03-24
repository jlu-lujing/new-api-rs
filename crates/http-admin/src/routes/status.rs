use super::common::{ApiEnvelope, ok};
use super::custom_oauth_provider::status_custom_oauth_providers;
use crate::AdminState;
use crate::admin_service::AdminReadService;
use axum::{
    Json,
    extract::State,
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Debug, Serialize)]
pub(crate) struct StatusData {
    version: &'static str,
    service_name: &'static str,
    system_name: String,
    logo: String,
    footer_html: String,
    server_address: String,
    top_up_link: String,
    docs_link: String,
    quota_per_unit: f64,
    display_in_currency: bool,
    quota_display_type: String,
    custom_currency_symbol: String,
    custom_currency_exchange_rate: f64,
    usd_exchange_rate: f64,
    price: f64,
    stripe_unit_price: f64,
    chat_enabled: bool,
    email_verification: bool,
    github_oauth: bool,
    github_client_id: String,
    discord_oauth: bool,
    discord_client_id: String,
    linuxdo_oauth: bool,
    linuxdo_client_id: String,
    linuxdo_minimum_trust_level: i64,
    telegram_oauth: bool,
    telegram_bot_name: String,
    wechat_login: bool,
    wechat_qrcode: String,
    oidc_enabled: bool,
    oidc_client_id: String,
    oidc_authorization_endpoint: String,
    turnstile_check: bool,
    turnstile_site_key: String,
    passkey_login: bool,
    passkey_display_name: String,
    passkey_rp_id: String,
    passkey_origins: Vec<String>,
    passkey_allow_insecure: bool,
    passkey_user_verification: String,
    passkey_attachment: String,
    demo_site_enabled: bool,
    self_use_mode_enabled: bool,
    default_use_auto_group: bool,
    enable_batch_update: bool,
    enable_drawing: bool,
    enable_task: bool,
    enable_data_export: bool,
    data_export_default_time: String,
    default_collapse_sidebar: bool,
    mj_notify_enabled: bool,
    chats: Vec<String>,
    api_info_enabled: bool,
    uptime_kuma_enabled: bool,
    announcements_enabled: bool,
    faq_enabled: bool,
    api_info: Vec<Value>,
    announcements: Vec<Value>,
    faq: Vec<Value>,
    #[serde(rename = "HeaderNavModules")]
    header_nav_modules: String,
    #[serde(rename = "SidebarModulesAdmin")]
    sidebar_modules_admin: String,
    custom_oauth_providers: Vec<Value>,
    setup: bool,
    user_agreement_enabled: bool,
    privacy_policy_enabled: bool,
    checkin_enabled: bool,
    #[serde(rename = "_qn")]
    qn: &'static str,
    admin_backend: &'static str,
    admin_persistent: bool,
    admin_backend_path: Option<String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct UptimeGroupResult {
    #[serde(rename = "categoryName")]
    category_name: String,
    monitors: Vec<UptimeMonitor>,
}

#[derive(Debug, Serialize)]
pub(crate) struct UptimeMonitor {
    name: String,
    uptime: f64,
    status: i32,
    #[serde(skip_serializing_if = "String::is_empty")]
    group: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct HttpStatsData {
    requests_total: i64,
    requests_success: i64,
    requests_error: i64,
    in_flight: i64,
}

#[derive(Debug, Deserialize)]
struct UptimeGroupConfig {
    #[serde(rename = "categoryName")]
    category_name: Option<String>,
}

pub async fn status(State(state): State<AdminState>) -> Json<ApiEnvelope<StatusData>> {
    let options = AdminReadService
        .options_map(&state)
        .await
        .unwrap_or_default();
    Json(ApiEnvelope::with_message(
        "service is running",
        StatusData {
            version: env!("CARGO_PKG_VERSION"),
            service_name: "new-api-rust",
            system_name: string_option(&options, "SystemName", "new-api-rust"),
            logo: string_option(&options, "Logo", ""),
            footer_html: string_option(&options, "Footer", ""),
            server_address: string_option(&options, "ServerAddress", ""),
            top_up_link: string_option(&options, "TopUpLink", ""),
            docs_link: string_option(&options, "DocsLink", ""),
            quota_per_unit: float_option(&options, "QuotaPerUnit", 500_000.0),
            display_in_currency: bool_option(&options, "DisplayInCurrency", true),
            quota_display_type: string_option(&options, "QuotaDisplayType", "USD"),
            custom_currency_symbol: string_option(&options, "CustomCurrencySymbol", "¤"),
            custom_currency_exchange_rate: float_option(
                &options,
                "CustomCurrencyExchangeRate",
                1.0,
            ),
            usd_exchange_rate: float_option(&options, "USDExchangeRate", 7.2),
            price: float_option(&options, "Price", 1.0),
            stripe_unit_price: float_option(&options, "StripeUnitPrice", 0.0),
            chat_enabled: true,
            email_verification: bool_option(&options, "EmailVerificationEnabled", false),
            github_oauth: bool_option(&options, "GitHubOAuthEnabled", false),
            github_client_id: string_option(&options, "GitHubClientId", ""),
            discord_oauth: bool_option(&options, "DiscordOAuthEnabled", false),
            discord_client_id: string_option(&options, "DiscordClientId", ""),
            linuxdo_oauth: bool_option(&options, "LinuxDOOAuthEnabled", false),
            linuxdo_client_id: string_option(&options, "LinuxDOClientId", ""),
            linuxdo_minimum_trust_level: int_option(&options, "LinuxDOMinimumTrustLevel", 0),
            telegram_oauth: bool_option(&options, "TelegramOAuthEnabled", false),
            telegram_bot_name: string_option(&options, "TelegramBotName", ""),
            wechat_login: bool_option(&options, "WeChatAuthEnabled", false),
            wechat_qrcode: string_option(&options, "WeChatAccountQRCodeImageURL", ""),
            oidc_enabled: bool_option(&options, "OIDCEnabled", false),
            oidc_client_id: string_option(&options, "OIDCClientId", ""),
            oidc_authorization_endpoint: string_option(&options, "OIDCAuthorizationEndpoint", ""),
            turnstile_check: bool_option(&options, "TurnstileCheckEnabled", false),
            turnstile_site_key: string_option(&options, "TurnstileSiteKey", ""),
            passkey_login: bool_option(&options, "PasskeyEnabled", false),
            passkey_display_name: string_option(&options, "PasskeyDisplayName", "New API Rust"),
            passkey_rp_id: string_option(&options, "PasskeyRPID", ""),
            passkey_origins: json_array_option(&options, "PasskeyOrigins"),
            passkey_allow_insecure: bool_option(&options, "PasskeyAllowInsecureOrigin", false),
            passkey_user_verification: string_option(
                &options,
                "PasskeyUserVerification",
                "preferred",
            ),
            passkey_attachment: string_option(&options, "PasskeyAttachmentPreference", ""),
            demo_site_enabled: bool_option(&options, "DemoSiteEnabled", false),
            self_use_mode_enabled: bool_option(&options, "SelfUseModeEnabled", false),
            default_use_auto_group: bool_option(&options, "DefaultUseAutoGroup", false),
            enable_batch_update: bool_option(&options, "BatchUpdateEnabled", false),
            enable_drawing: bool_option(&options, "DrawingEnabled", false),
            enable_task: bool_option(&options, "TaskEnabled", false),
            enable_data_export: bool_option(&options, "DataExportEnabled", false),
            data_export_default_time: string_option(&options, "DataExportDefaultTime", ""),
            default_collapse_sidebar: bool_option(&options, "DefaultCollapseSidebar", false),
            mj_notify_enabled: bool_option(&options, "MjNotifyEnabled", false),
            chats: json_array_option(&options, "Chats"),
            api_info_enabled: bool_option(&options, "console_setting.api_info_enabled", false),
            uptime_kuma_enabled: bool_option(
                &options,
                "console_setting.uptime_kuma_enabled",
                false,
            ),
            announcements_enabled: bool_option(
                &options,
                "console_setting.announcements_enabled",
                false,
            ),
            faq_enabled: bool_option(&options, "console_setting.faq_enabled", false),
            api_info: json_vec_option_with_fallback(
                &options,
                "console_setting.api_info",
                "ApiInfo",
            ),
            announcements: json_vec_option_with_fallback(
                &options,
                "console_setting.announcements",
                "Announcements",
            ),
            faq: json_vec_option_with_fallback(&options, "console_setting.faq", "FAQ"),
            header_nav_modules: string_option(&options, "HeaderNavModules", "[]"),
            sidebar_modules_admin: string_option(&options, "SidebarModulesAdmin", "[]"),
            custom_oauth_providers: build_custom_oauth_providers(&state, &options),
            setup: bool_option(&options, "Initialized", true),
            user_agreement_enabled: options
                .get("UserAgreement")
                .is_some_and(|value| !value.trim().is_empty()),
            privacy_policy_enabled: options
                .get("PrivacyPolicy")
                .is_some_and(|value| !value.trim().is_empty()),
            checkin_enabled: options
                .get("checkin_setting.enabled")
                .and_then(|value| value.parse::<bool>().ok())
                .unwrap_or(false),
            qn: "new-api",
            admin_backend: state.backend_label(),
            admin_persistent: state.is_persistent(),
            admin_backend_path: state.backend_path().map(ToOwned::to_owned),
        },
    ))
}

pub async fn uptime_status(State(state): State<AdminState>) -> Response {
    let options = AdminReadService
        .options_map(&state)
        .await
        .unwrap_or_default();
    let groups = options
        .get("console_setting.uptime_kuma_groups")
        .and_then(|value| serde_json::from_str::<Vec<UptimeGroupConfig>>(value).ok())
        .unwrap_or_default()
        .into_iter()
        .enumerate()
        .map(|(index, item)| UptimeGroupResult {
            category_name: item
                .category_name
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_else(|| format!("group-{}", index + 1)),
            monitors: Vec::new(),
        })
        .collect::<Vec<_>>();
    ok(groups).into_response()
}

pub async fn status_test(State(state): State<AdminState>) -> Response {
    let options = AdminReadService
        .options_map(&state)
        .await
        .unwrap_or_default();
    (
        axum::http::StatusCode::OK,
        Json(serde_json::json!({
            "success": true,
            "message": "Server is running",
            "http_stats": HttpStatsData {
                requests_total: 0,
                requests_success: 0,
                requests_error: 0,
                in_flight: 0,
            },
            "data": {
                "admin_backend": state.backend_label(),
                "admin_persistent": state.is_persistent(),
                "checks": BTreeMap::<String, Value>::from([
                    ("database".to_string(), Value::String(if state.db_pools.is_some() { "ok".into() } else { "memory".into() })),
                    ("options".to_string(), Value::String(if options.is_empty() { "default".into() } else { "loaded".into() })),
                ])
            }
        })),
    )
        .into_response()
}

fn bool_option(
    options: &std::collections::BTreeMap<String, String>,
    key: &str,
    default: bool,
) -> bool {
    options
        .get(key)
        .and_then(|value| value.parse::<bool>().ok())
        .unwrap_or(default)
}

fn int_option(
    options: &std::collections::BTreeMap<String, String>,
    key: &str,
    default: i64,
) -> i64 {
    options
        .get(key)
        .and_then(|value| value.parse::<i64>().ok())
        .unwrap_or(default)
}

fn float_option(
    options: &std::collections::BTreeMap<String, String>,
    key: &str,
    default: f64,
) -> f64 {
    options
        .get(key)
        .and_then(|value| value.parse::<f64>().ok())
        .unwrap_or(default)
}

fn string_option(
    options: &std::collections::BTreeMap<String, String>,
    key: &str,
    default: &str,
) -> String {
    options
        .get(key)
        .cloned()
        .unwrap_or_else(|| default.to_string())
}

fn json_array_option(
    options: &std::collections::BTreeMap<String, String>,
    key: &str,
) -> Vec<String> {
    options
        .get(key)
        .and_then(|value| serde_json::from_str::<Vec<String>>(value).ok())
        .unwrap_or_default()
}

fn json_value_option(
    options: &std::collections::BTreeMap<String, String>,
    key: &str,
) -> Option<Value> {
    options
        .get(key)
        .and_then(|value| serde_json::from_str::<Value>(value).ok())
}

fn json_vec_option_with_fallback(
    options: &std::collections::BTreeMap<String, String>,
    primary: &str,
    fallback: &str,
) -> Vec<Value> {
    options
        .get(primary)
        .or_else(|| options.get(fallback))
        .and_then(|value| serde_json::from_str::<Vec<Value>>(value).ok())
        .unwrap_or_default()
}

fn build_custom_oauth_providers(
    state: &AdminState,
    options: &std::collections::BTreeMap<String, String>,
) -> Vec<Value> {
    let providers = status_custom_oauth_providers(state);
    if !providers.is_empty() {
        return providers;
    }
    json_value_option(options, "custom_oauth_providers")
        .and_then(|value| value.as_array().cloned())
        .unwrap_or_default()
}
