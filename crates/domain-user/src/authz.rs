use crate::identity::SessionActor;
use kernel::{AppError, AppResult};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Role {
    User,
    Admin,
    Root,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthzContext {
    pub role: Role,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthzDecision {
    pub allowed: bool,
}

#[derive(Default)]
pub struct AuthzService;

impl Role {
    pub fn from_str(value: &str) -> Self {
        match value {
            "root" => Role::Root,
            "admin" => Role::Admin,
            _ => Role::User,
        }
    }

    pub fn level(self) -> u8 {
        match self {
            Role::User => 10,
            Role::Admin => 50,
            Role::Root => 100,
        }
    }
}

impl AuthzContext {
    pub fn from_session(session: &SessionActor) -> Self {
        Self {
            role: Role::from_str(&session.role),
        }
    }
}

impl AuthzDecision {
    pub fn allow() -> Self {
        Self { allowed: true }
    }

    pub fn deny() -> Self {
        Self { allowed: false }
    }
}

impl AuthzService {
    pub fn authorize_min_role(&self, ctx: AuthzContext, minimum: Role) -> AuthzDecision {
        if ctx.role.level() >= minimum.level() {
            AuthzDecision::allow()
        } else {
            AuthzDecision::deny()
        }
    }

    pub fn require_min_role(&self, ctx: AuthzContext, minimum: Role) -> AppResult<()> {
        self.authorize_min_role(ctx, minimum)
            .allowed
            .then_some(())
            .ok_or_else(|| AppError::Unavailable(format!("requires {:?} role", minimum)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn role_levels_order_correctly() {
        assert!(Role::Root.level() > Role::Admin.level());
        assert!(Role::Admin.level() > Role::User.level());
    }

    #[test]
    fn authz_service_enforces_minimum_role() {
        let service = AuthzService;
        let admin = AuthzContext { role: Role::Admin };
        assert!(service.authorize_min_role(admin, Role::User).allowed);
        assert!(!service.authorize_min_role(admin, Role::Root).allowed);
    }
}
