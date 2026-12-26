use sqlx::{FromRow, SqlitePool};

use crate::languages::model::{Language, LanguagePost, LanguageRole};

#[derive(FromRow)]
struct LanguageRow {
    id: i64,
    code: String,
    name: String,
    role: String,
}

impl LanguageRow {
    fn into_language(self) -> Option<Language> {
        let role = LanguageRole::from_db_str(&self.role)?;
        Some(Language {
            id: self.id,
            code: self.code,
            name: self.name,
            role,
        })
    }
}

pub async fn sql_list_languages(db: &SqlitePool) -> sqlx::Result<Vec<Language>> {
    let rows = sqlx::query_as::<_, LanguageRow>(
        r#"
            SELECT id, code, name, role
            FROM languages
            ORDER BY role ASC, code COLLATE NOCASE ASC
        "#,
    )
    .fetch_all(db)
    .await?;

    Ok(rows
        .into_iter()
        .filter_map(LanguageRow::into_language)
        .collect())
}

pub async fn sql_insert_language(db: &SqlitePool, language: &LanguagePost) -> sqlx::Result<i64> {
    let id = sqlx::query_scalar(
        r#"
            INSERT INTO languages (code, name, role)
            VALUES (?, ?, ?)
            RETURNING id
        "#,
    )
    .bind(&language.code)
    .bind(&language.name)
    .bind(language.role.as_db_str())
    .fetch_one(db)
    .await?;

    Ok(id)
}

pub async fn sql_find_language(db: &SqlitePool, code: &str) -> sqlx::Result<Option<Language>> {
    let row = sqlx::query_as::<_, LanguageRow>(
        r#"
            SELECT id, code, name, role
            FROM languages
            WHERE code = ?
        "#,
    )
    .bind(code)
    .fetch_optional(db)
    .await?;

    Ok(row.and_then(LanguageRow::into_language))
}

pub async fn sql_get_setting(db: &SqlitePool, key: &str) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar(
        r#"
            SELECT value
            FROM settings
            WHERE key = ?
        "#,
    )
    .bind(key)
    .fetch_optional(db)
    .await
}

pub async fn sql_set_setting(db: &SqlitePool, key: &str, value: &str) -> sqlx::Result<()> {
    sqlx::query(
        r#"
            INSERT INTO settings (key, value)
            VALUES (?, ?)
            ON CONFLICT(key) DO UPDATE SET value = excluded.value
        "#,
    )
    .bind(key)
    .bind(value)
    .execute(db)
    .await?;

    Ok(())
}
