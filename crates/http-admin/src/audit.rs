use crate::AdminState;
use axum::http::HeaderMap;

pub async fn append_admin_audit_log(
    state: &AdminState,
    headers: &HeaderMap,
    model: impl Into<String>,
    status: impl Into<String>,
) {
    let user = headers
        .get("x-user-name")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("system")
        .to_string();
    let _ = state
        .log_repo
        .append_log(model.into(), user, 0, status.into())
        .await;
}
