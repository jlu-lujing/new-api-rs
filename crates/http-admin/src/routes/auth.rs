use axum::{
    body::Body,
    http::{HeaderMap, Request, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use domain_user::{AuthzContext, AuthzService, Role, SessionActor};

pub(crate) fn session_from_headers(headers: &HeaderMap) -> Option<SessionActor> {
    let actor_id = headers
        .get("x-user-id")?
        .to_str()
        .ok()?
        .parse::<i64>()
        .ok()?;
    let username = headers.get("x-user-name")?.to_str().ok()?.to_string();
    let role = headers.get("x-user-role")?.to_str().ok()?.to_string();
    Some(SessionActor {
        actor_id,
        username,
        role,
    })
}

fn unauthorized(message: &str) -> Response {
    (
        StatusCode::UNAUTHORIZED,
        [("content-type", "application/json")],
        serde_json::json!({
            "success": false,
            "message": message,
            "data": {}
        })
        .to_string(),
    )
        .into_response()
}

pub async fn require_user(headers: HeaderMap, req: Request<Body>, next: Next) -> Response {
    if session_from_headers(&headers).is_some() {
        next.run(req).await
    } else {
        unauthorized("user session required")
    }
}

pub async fn require_admin(headers: HeaderMap, req: Request<Body>, next: Next) -> Response {
    let Some(session) = session_from_headers(&headers) else {
        return unauthorized("admin session required");
    };
    let service = AuthzService;
    let ctx = AuthzContext::from_session(&session);
    if service.authorize_min_role(ctx, Role::Admin).allowed {
        next.run(req).await
    } else {
        unauthorized("admin role required")
    }
}

pub async fn require_root(headers: HeaderMap, req: Request<Body>, next: Next) -> Response {
    let Some(session) = session_from_headers(&headers) else {
        return unauthorized("root session required");
    };
    let service = AuthzService;
    let ctx = AuthzContext::from_session(&session);
    if service.authorize_min_role(ctx, Role::Root).allowed {
        next.run(req).await
    } else {
        unauthorized("root role required")
    }
}
