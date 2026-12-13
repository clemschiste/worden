use sqlx::SqlitePool;

use crate::words::error::WordServiceError;
use super::queries::sql_remove_word;

pub async fn remove_word(db: &SqlitePool, word_id: i64) -> Result<(), WordServiceError> {
  sql_remove_word(db, word_id)
    .await.map_err(|e| WordServiceError::Internal(e.to_string()))?;

  Ok(())
}
