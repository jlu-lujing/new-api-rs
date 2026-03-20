use serde::Serialize;

#[derive(Debug, Serialize)]
pub(crate) struct ApiEnvelope<T> {
    success: bool,
    message: &'static str,
    data: T,
}

impl<T> ApiEnvelope<T> {
    pub(crate) fn ok(data: T) -> Self {
        Self {
            success: true,
            message: "ok",
            data,
        }
    }

    pub(crate) fn with_message(message: &'static str, data: T) -> Self {
        Self {
            success: true,
            message,
            data,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct UserSettingData {
    theme: &'static str,
    language: &'static str,
    notifications: bool,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct SelfUserData {
    id: i64,
    username: &'static str,
    role: i32,
    group: &'static str,
    permissions: Vec<&'static str>,
    sidebar_modules: Vec<&'static str>,
    setting: UserSettingData,
}

pub(crate) fn stub_user() -> SelfUserData {
    SelfUserData {
        id: 1000,
        username: "root",
        role: 100,
        group: "default",
        permissions: vec![
            "dashboard.view",
            "token.manage",
            "channel.manage",
            "pricing.view",
        ],
        sidebar_modules: vec![
            "dashboard",
            "channel",
            "token",
            "pricing",
            "setting",
        ],
        setting: UserSettingData {
            theme: "light",
            language: "en",
            notifications: true,
        },
    }
}
