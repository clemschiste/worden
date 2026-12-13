use sqlx::SqlitePool;

use super::queries::sql_find_user_by_username;
use crate::auth::session;
use crate::auth::{AuthServiceError, Credentials};

/// Checks credentials, creates a session, returns the raw token.
pub async fn login(db: &SqlitePool, credentials: &Credentials) -> Result<String, AuthServiceError> {
    let user = sql_find_user_by_username(db, credentials.username())
        .await
        .map_err(|_| AuthServiceError::InvalidCredentials)?
        .ok_or(AuthServiceError::InvalidCredentials)?;

    if !bcrypt::verify(credentials.password(), &user.password_hash).unwrap_or(false) {
        return Err(AuthServiceError::InvalidCredentials);
    }

    session::service::create(db, user.id).await
}
