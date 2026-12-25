use sqlx::SqlitePool;

use super::queries::sql_update_progress;
use crate::words::error::WordServiceError;

pub async fn update_word_progression(
    db: &SqlitePool,
    word_id: i64,
    success: bool,
) -> Result<(), WordServiceError> {
    sql_update_progress(db, word_id, success).await?;

    Ok(())
}
