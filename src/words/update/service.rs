use sqlx::SqlitePool;

use crate::words::{
    error::WordServiceError, model::WordParams, update::queries::sql_update_word,
};

pub async fn update_word(
    db: &SqlitePool,
    word_id: i64,
    word: String,
    translation: String,
    word_params: WordParams,
) -> Result<(), WordServiceError> {
    sql_update_word(db, word_id, word, translation, word_params).await?;

    Ok(())
}
