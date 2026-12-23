use sqlx::SqlitePool;

use crate::words::{error::WordServiceError, list::queries::sql_list_words, model::WordEntry};

pub async fn list_words(db: &SqlitePool) -> Result<Vec<WordEntry>, WordServiceError> {
    let words = sql_list_words(db).await?;
    Ok(words)
}
