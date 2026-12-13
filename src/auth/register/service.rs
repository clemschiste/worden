use sqlx::SqlitePool;

use super::queries::sql_insert_user;
use crate::auth::{AuthServiceError, Credentials};

pub async fn register(db: &SqlitePool, credentials: &Credentials) -> Result<(), AuthServiceError> {
    let hash = bcrypt::hash(credentials.password(), 10).map_err(|e| AuthServiceError::Internal(e.to_string()))?;
    Ok(sql_insert_user(db, credentials.username(), &hash).await?)
}
