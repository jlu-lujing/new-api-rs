use kernel::ActorId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionActor {
    pub actor_id: ActorId,
    pub username: String,
    pub role: String,
}

impl SessionActor {
    pub fn is_admin_like(&self) -> bool {
        matches!(self.role.as_str(), "admin" | "root")
    }

    pub fn is_root(&self) -> bool {
        self.role == "root"
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthenticatedActor {
    pub actor_id: ActorId,
    pub username: String,
    pub group: Option<String>,
}

impl AuthenticatedActor {
    pub fn from_session(session: &SessionActor, group: Option<String>) -> Self {
        Self {
            actor_id: session.actor_id,
            username: session.username.clone(),
            group,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_actor_role_helpers_work() {
        let admin = SessionActor {
            actor_id: 1,
            username: "alice".into(),
            role: "admin".into(),
        };
        assert!(admin.is_admin_like());
        assert!(!admin.is_root());

        let root = SessionActor {
            actor_id: 2,
            username: "root".into(),
            role: "root".into(),
        };
        assert!(root.is_admin_like());
        assert!(root.is_root());
    }

    #[test]
    fn authenticated_actor_can_be_built_from_session() {
        let session = SessionActor {
            actor_id: 9,
            username: "bob".into(),
            role: "user".into(),
        };
        let actor = AuthenticatedActor::from_session(&session, Some("default".into()));
        assert_eq!(actor.actor_id, 9);
        assert_eq!(actor.group.as_deref(), Some("default"));
    }
}
