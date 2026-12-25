use sqlx::SqlitePool;

use crate::languages::{
    model::LanguageRole,
    service::language_id_with_role,
};
use crate::words::{
    error::WordServiceError,
    model::{WordPost, WordTranslationPost},
    update::queries::sql_update_word,
};

pub async fn update_word(
    db: &SqlitePool,
    word_id: i64,
    entry: WordPost,
    translation: WordTranslationPost,
) -> Result<(), WordServiceError> {
    let word_language_id =
        language_id_with_role(db, &entry.language_code, LanguageRole::Studied).await?;
    let translation_language_id =
        language_id_with_role(db, &translation.language_code, LanguageRole::Translation).await?;

    sql_update_word(
        db,
        word_id,
        &entry.word,
        word_language_id,
        &entry.params,
        &translation,
        translation_language_id,
    )
    .await?;

    Ok(())
}
