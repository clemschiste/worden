use crate::config::state::AppState;
use crate::routes::paths;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Redirect};
use axum::{middleware::Next, response::Response};
use axum::extract::{State, Request};
use axum_extra::extract::CookieJar;
use super::service;

#[derive(Debug, Clone)]
pub struct AuthContext {
    pub user_id: i64,
    pub session_id: i64,
    pub auth_method: AuthMethod
}

#[derive(Debug, Clone)]
pub enum AuthCredentials {
    Bearer(String),
    SessionCookie(String),
}

#[derive(Debug, Clone)]
pub enum AuthMethod {
    Bearer,
    Cookie,
}

#[allow(unused)]
#[derive(Debug)]
pub enum AuthError {
    AmbiguousCredentials,
    MissingCredentials,
    InvalidCredentials,
    SessionExpired,
    DatabaseError
}

// for the conversion to StatusCode error
impl IntoResponse for AuthError {
    fn into_response(self) -> Response {
        let (status, message) = match self {

            AuthError::AmbiguousCredentials => (
                StatusCode::UNAUTHORIZED,
                "Multiple authentication methods provided."
            ),

            AuthError::MissingCredentials => (
                StatusCode::UNAUTHORIZED,
                "Invalid or missing credentials."
            ),

            AuthError::InvalidCredentials => (
                StatusCode::UNAUTHORIZED,
                "Invalid credentials."
            ),

            AuthError::SessionExpired => (
                StatusCode::UNAUTHORIZED,
                "Session expired."
            ),

            AuthError::DatabaseError => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "Internal server error"
            ),
        };

        (status, message).into_response()
    }
}

pub async fn middleware_auth(State(state): State<AppState>, mut req: Request, next: Next) -> Result<Response, AuthError> {
    let path = req.uri().path().to_string();
    let credentials = match extract_credential(req.headers()) {
        Ok(credentials) => credentials,
        Err(e) => {eprintln!("{:?}", e); return Ok(Redirect::to(paths::LOGIN).into_response())},
    };

    let auth_method = match credentials {
        AuthCredentials::Bearer(_) => AuthMethod::Bearer,
        AuthCredentials::SessionCookie(_) => AuthMethod::Cookie,
    };

    // Session must exist and be unexpired. Otherwise redirect to /login
    let token = match credentials {
        AuthCredentials::Bearer(t) | AuthCredentials::SessionCookie(t) => t,
    };
    let session = match service::from_token(&state.db, &token).await.map_err(|_| AuthError::DatabaseError)? {
        Some(session) => session,
        None => return Ok(Redirect::to(paths::LOGIN).into_response()),
    };

    req.extensions_mut().insert(
        AuthContext {
            user_id: session.user_id,
            session_id: session.id,
            auth_method,
    });

    // Redirect to dashboard if the session is all valid
    if path == paths::ROOT {
        return Ok(Redirect::to(paths::DASHBOARD).into_response());
    }
    Ok(next.run(req).await)
}

fn extract_credential(headers: &HeaderMap) -> Result<AuthCredentials, AuthError> {
    let authorization = headers.get(header::AUTHORIZATION);
    let cookies = headers.get(header::COOKIE);

    // refuse ambiguous cookies (two "auth" headers)
    if authorization.is_some() && cookies.is_some() {
        return Err(AuthError::AmbiguousCredentials);
    }

    // Authorization header extract
    if let Some(value) = authorization {
        let value = value
            .to_str()
            .map_err(|_| AuthError::InvalidCredentials)?;

        let token = value
            .strip_prefix("Bearer ")
            .ok_or(AuthError::InvalidCredentials)?;

        return Ok(AuthCredentials::Bearer(token.to_string()));
    }

    // Cookie header extract
    if let Some(_value) = cookies {
        let jar = CookieJar::from_headers(headers);
        let cookie = jar
            .get("session_id")
            .ok_or(AuthError::InvalidCredentials)?;

        return Ok(AuthCredentials::SessionCookie(cookie.value().to_string()));
    }

    Err(AuthError::MissingCredentials)
    
}
