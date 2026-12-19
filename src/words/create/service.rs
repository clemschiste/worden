use sqlx::SqlitePool;

use crate::words::{create::queries::sql_insert_word, error::WordServiceError, model::WordParams};

pub async fn insert_word(
  db: &SqlitePool,
  word: String,
  translation: String,
  word_params: WordParams
) -> Result<(), WordServiceError> {
  sql_insert_word(db, word, translation, word_params).await?;

  Ok(())
}
