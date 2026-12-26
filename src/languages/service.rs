use sqlx::SqlitePool;

use crate::languages::{
    error::LanguageServiceError,
    model::{Language, LanguagePost, LanguageRole},
    queries::{
        sql_find_language, sql_get_setting, sql_insert_language, sql_list_languages,
        sql_set_setting,
    },
};

fn default_setting_key(role: LanguageRole) -> &'static str {
    match role {
        LanguageRole::Studied => "default_studied_language",
        LanguageRole::Translation => "default_translation_language",
    }
}

pub async fn default_language_code(
    db: &SqlitePool,
    role: LanguageRole,
) -> Result<Option<String>, LanguageServiceError> {
    Ok(sql_get_setting(db, default_setting_key(role)).await?)
}

pub async fn set_default_language(
    db: &SqlitePool,
    code: &str,
    role: LanguageRole,
) -> Result<(), LanguageServiceError> {
    let language = sql_find_language(db, code)
        .await?
        .ok_or_else(|| LanguageServiceError::NotFound(code.to_string()))?;

    if language.role != role {
        return Err(LanguageServiceError::WrongRole {
            code: code.to_string(),
            expected: role.as_db_str(),
        });
    }

    sql_set_setting(db, default_setting_key(role), code).await?;
    Ok(())
}

pub async fn list_languages(db: &SqlitePool) -> Result<Vec<Language>, LanguageServiceError> {
    let languages = sql_list_languages(db).await?;
    Ok(languages)
}

pub async fn add_language(
    db: &SqlitePool,
    language: LanguagePost,
) -> Result<i64, LanguageServiceError> {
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
