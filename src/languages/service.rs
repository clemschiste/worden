use sqlx::SqlitePool;

use crate::languages::{
    error::LanguageServiceError,
    model::{Language, LanguagePost, LanguageRole},
    queries::{sql_find_language, sql_insert_language, sql_list_languages},
};

pub async fn list_languages(db: &SqlitePool) -> Result<Vec<Language>, LanguageServiceError> {
    let languages = sql_list_languages(db).await?;
    Ok(languages)
}

pub async fn add_language(db: &SqlitePool, language: LanguagePost) -> Result<i64, LanguageServiceError> {
    let id = sql_insert_language(db, &language).await?;
    Ok(id)
}

pub async fn language_id_with_role(
    db: &SqlitePool,
    code: &str,
    expected_role: LanguageRole,
) -> Result<i64, LanguageServiceError> {
    let language = sql_find_language(db, code)
        .await?
        .ok_or_else(|| LanguageServiceError::NotFound(code.to_string()))?;

    if language.role != expected_role {
        return Err(LanguageServiceError::WrongRole {
            code: code.to_string(),
            expected: expected_role.as_db_str(),
        });
    }

    Ok(language.id)
}
