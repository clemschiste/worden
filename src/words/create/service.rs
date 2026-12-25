use sqlx::SqlitePool;

use crate::languages::{
    model::LanguageRole,
    service::language_id_with_role,
};
use crate::words::{
    create::queries::{
        sql_find_word_id, sql_insert_progress_row, sql_insert_translation_link,
        sql_insert_word_params, sql_insert_word_row, sql_translation_link_exists,
    },
    error::WordServiceError,
    model::{WordPost, WordTranslationPost},
};

/// Insert a studied word with its translation atomically.
///
/// If the studied word already exists, reuse it and only add the translation
/// and link (params and progress are left untouched). If the translation word
/// already exists in the target language, reuse it as well.
pub async fn insert_entry(
    db: &SqlitePool,
    entry: WordPost,
    translation: WordTranslationPost,
) -> Result<(), WordServiceError> {
    let word_language_id =
        language_id_with_role(db, &entry.language_code, LanguageRole::Studied).await?;
    let translation_language_id =
        language_id_with_role(db, &translation.language_code, LanguageRole::Translation).await?;

    let mut tx = db.begin().await?;

    let word_id = match sql_find_word_id(&mut tx, &entry.word, word_language_id).await? {
        Some(word_id) => word_id,
        None => {
            let word_id = sql_insert_word_row(&mut tx, &entry.word, word_language_id).await?;
            sql_insert_progress_row(&mut tx, word_id).await?;
            sql_insert_word_params(&mut tx, word_id, &entry.params).await?;
            word_id
        }
    };

    let translation_id =
        match sql_find_word_id(&mut tx, &translation.word, translation_language_id).await? {
            Some(translation_id) => translation_id,
            None => {
                sql_insert_word_row(&mut tx, &translation.word, translation_language_id).await?
            }
        };

    if sql_translation_link_exists(&mut tx, word_id, translation_id).await? {
        return Err(WordServiceError::TranslationAlreadyExists);
    }

    sql_insert_translation_link(&mut tx, word_id, translation_id).await?;

    tx.commit().await?;

    Ok(())
}
