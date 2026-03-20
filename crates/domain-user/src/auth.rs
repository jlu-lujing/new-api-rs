use crate::identity::SessionActor;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TokenKind {
    Bearer,
    Anthropic,
    Gemini,
    Realtime,
    Midjourney,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthToken {
    pub kind: TokenKind,
    pub value: String,
    pub source: AuthTokenSource,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AuthTokenSource {
    Header(String),
    Query(String),
    Unknown,
}

impl AuthToken {
    fn new(kind: TokenKind, value: impl Into<String>, source: AuthTokenSource) -> Self {
        Self {
            kind,
            value: value.into(),
            source,
        }
    }

    fn from_header(name: &str, value: &str) -> Option<Self> {
        let name_lc = name.to_ascii_lowercase();
        if name_lc == "authorization" {
            return parse_authorization(value).map(|mut token| {
                token.source = AuthTokenSource::Header(name.into());
                token
            });
        }
        if name_lc == "x-api-key" && !value.is_empty() {
            return Some(AuthToken::new(
                TokenKind::Anthropic,
                value,
                AuthTokenSource::Header(name.into()),
            ));
        }
        if name_lc == "x-goog-api-key" && !value.is_empty() {
            return Some(AuthToken::new(
                TokenKind::Gemini,
                value,
                AuthTokenSource::Header(name.into()),
            ));
        }
        if name_lc == "sec-websocket-protocol" {
            return parse_websocket_protocol(value);
        }
        if name_lc == "mj-api-secret" && !value.is_empty() {
            return Some(AuthToken::new(
                TokenKind::Midjourney,
                value,
                AuthTokenSource::Header(name.into()),
            ));
        }
        None
    }
}

fn parse_authorization(value: &str) -> Option<AuthToken> {
    let mut parts = value.split_whitespace();
    match parts.next() {
        Some(kind) if kind.eq_ignore_ascii_case("bearer") => {
            if let Some(token) = parts.next() {
                if !token.is_empty() {
                    return Some(AuthToken::new(
                        TokenKind::Bearer,
                        token,
                        AuthTokenSource::Header("authorization".into()),
                    ));
                }
            }
        }
        _ => {}
    }
    None
}

fn parse_websocket_protocol(value: &str) -> Option<AuthToken> {
    value
        .split(',')
        .filter_map(|part| Some(part.trim()))
        .find_map(|segment| {
            if let Some(start) = segment.find("sk-") {
                let token = segment[start..].trim();
                if !token.is_empty() {
                    return Some(AuthToken::new(
                        TokenKind::Realtime,
                        token,
                        AuthTokenSource::Header("sec-websocket-protocol".into()),
                    ));
                }
            }
            None
        })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthResolutionContext {
    pub token: Option<AuthToken>,
    pub session_actor: Option<SessionActor>,
}

impl AuthResolutionContext {
    pub fn from_parts<'a, I, J>(headers: I, query: J, session_actor: Option<SessionActor>) -> Self
    where
        I: IntoIterator<Item = (&'a str, &'a str)>,
        J: IntoIterator<Item = (&'a str, &'a str)>,
    {
        let token = extract_token(headers, query);
        Self {
            token,
            session_actor,
        }
    }

    pub fn has_session(&self) -> bool {
        self.session_actor.is_some()
    }

    pub fn token_kind(&self) -> Option<TokenKind> {
        self.token.as_ref().map(|token| token.kind)
    }

    pub fn token_source(&self) -> Option<&AuthTokenSource> {
        self.token.as_ref().map(|token| &token.source)
    }
}

pub fn extract_token<'a, I, J>(headers: I, query: J) -> Option<AuthToken>
where
    I: IntoIterator<Item = (&'a str, &'a str)>,
    J: IntoIterator<Item = (&'a str, &'a str)>,
{
    for (name, value) in headers.into_iter() {
        if let Some(token) = AuthToken::from_header(name, value) {
            return Some(token);
        }
    }
    for (name, value) in query.into_iter() {
        if name.eq_ignore_ascii_case("key") && !value.is_empty() {
            return Some(AuthToken::new(
                TokenKind::Gemini,
                value,
                AuthTokenSource::Query(name.into()),
            ));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bearer_authorization_wins() {
        let headers = [("authorization", "Bearer tok-123")];
        let token = extract_token(headers, std::iter::empty::<(&str, &str)>());
        assert_eq!(
            token,
            Some(AuthToken {
                kind: TokenKind::Bearer,
                value: "tok-123".to_string(),
                source: AuthTokenSource::Header("authorization".into()),
            })
        );
    }

    #[test]
    fn anthropic_key_falls_back_after_bearer() {
        let headers = [("x-api-key", "anthropic-key")];
        let token = extract_token(headers, std::iter::empty::<(&str, &str)>());
        assert_eq!(
            token,
            Some(AuthToken {
                kind: TokenKind::Anthropic,
                value: "anthropic-key".to_string(),
                source: AuthTokenSource::Header("x-api-key".into()),
            })
        );
    }

    #[test]
    fn gemini_query_key_used_if_no_headers() {
        let query = [("key", "gemini-query")];
        let token = extract_token(std::iter::empty::<(&str, &str)>(), query);
        assert_eq!(
            token,
            Some(AuthToken {
                kind: TokenKind::Gemini,
                value: "gemini-query".to_string(),
                source: AuthTokenSource::Query("key".into())
            })
        );
    }

    #[test]
    fn context_tracks_session_and_token() {
        let session = SessionActor {
            actor_id: 123,
            username: "alice".into(),
            role: "user".into(),
        };
        let ctx = AuthResolutionContext::from_parts(
            [("Authorization", "Bearer tok-xyz")],
            std::iter::empty::<(&str, &str)>(),
            Some(session.clone()),
        );
        assert_eq!(
            ctx.token.as_ref().unwrap().value,
            "tok-xyz".to_string(),
            "should capture token"
        );
        assert_eq!(ctx.session_actor, Some(session));
        assert!(ctx.has_session());
        assert_eq!(
            ctx.token_source(),
            Some(&AuthTokenSource::Header("Authorization".into()))
        );
    }

    #[test]
    fn sec_websocket_protocol_parses_realtime_token() {
        let header = [(
            "Sec-WebSocket-Protocol",
            "realtime, openai-insecure-api-key.sk-abc-123",
        )];
        let token = extract_token(header, std::iter::empty::<(&str, &str)>()).unwrap();
        assert_eq!(token.kind, TokenKind::Realtime);
        assert_eq!(token.value, "sk-abc-123");
        assert_eq!(
            token.source,
            AuthTokenSource::Header("sec-websocket-protocol".into())
        );
    }

    #[test]
    fn mj_api_secret_yields_midjourney_token() {
        let header = [("mj-api-secret", "midjourney-secret")];
        let token = extract_token(header, std::iter::empty::<(&str, &str)>()).unwrap();
        assert_eq!(token.kind, TokenKind::Midjourney);
        assert_eq!(token.value, "midjourney-secret");
        assert_eq!(
            token.source,
            AuthTokenSource::Header("mj-api-secret".into())
        );
    }

    #[test]
    fn context_can_detect_query_token_source() {
        let ctx = AuthResolutionContext::from_parts(
            std::iter::empty::<(&str, &str)>(),
            [("key", "gemini")],
            None,
        );
        assert!(ctx.token.is_some());
        assert_eq!(ctx.token_kind(), Some(TokenKind::Gemini));
        assert_eq!(
            ctx.token_source(),
            Some(&AuthTokenSource::Query("key".into()))
        );
    }
}
