use crate::session::Session;
use chrono::{Duration, Utc};
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;
use uuid::Uuid;

use super::queries::*;
use crate::auth::AuthServiceError;

fn sha256_hash(value: &str) -> String {
    hex::encode(Sha256::digest(value.as_bytes()))
}

/// Creates a session for the user, returns the raw token (only its sha256 is stored).
pub async fn create(db: &SqlitePool, user_id: i64) -> Result<String, AuthServiceError> {
    let token = Uuid::new_v4().to_string();
    let expires_at = Utc::now().naive_utc() + Duration::days(30);
    sql_insert_session(db, &sha256_hash(&token), user_id, expires_at).await?;
    Ok(token)
}

/// Valid session for token, None if unknown or expired (expired ones get deleted).
pub async fn from_token(db: &SqlitePool, token: &str) -> Result<Option<Session>, AuthServiceError> {
    let Some(session) = sql_find_session_by_hash(db, &sha256_hash(token)).await? else {
        return Ok(None);
    };
    if session.expires_at < Utc::now().naive_utc() {
        delete(db, session.user_id, session.id).await?;
        return Ok(None);
    }
    Ok(Some(session))
}

pub async fn delete(db: &SqlitePool, user_id: i64, session_id: i64) -> Result<(), AuthServiceError> {
    Ok(sql_delete_user_session(db, user_id, session_id).await?)
}

pub async fn delete_all(db: &SqlitePool, user_id: i64) -> Result<(), AuthServiceError> {
    Ok(sql_delete_all_user_sessions(db, user_id).await?)
}
