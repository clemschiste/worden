use sqlx::SqlitePool;

use crate::words::{
    create::queries::{
        sql_insert_translation_link, sql_insert_word_params, sql_insert_word_row,
    },
    model::{WordParams, WordTranslationPost},
};

pub async fn sql_update_word(
    db: &SqlitePool,
    word_id: i64,
    word: &str,
    language_id: i64,
    word_params: &WordParams,
    translation: &WordTranslationPost,
    translation_language_id: i64,
) -> sqlx::Result<()> {
    let mut tx = db.begin().await?;

    let result = sqlx::query(
        r#"
            UPDATE words
            SET word = ?, language_id = ?
            WHERE id = ?
        "#,
    )
    .bind(word)
    .bind(language_id)
    .bind(word_id)
    .execute(&mut *tx)
    .await?;

    if result.rows_affected() == 0 {
        return Err(sqlx::Error::RowNotFound);
    }

    sqlx::query("DELETE FROM nouns WHERE word_id = ?")
        .bind(word_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM verbs WHERE word_id = ?")
        .bind(word_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM adjectives WHERE word_id = ?")
        .bind(word_id)
        .execute(&mut *tx)
        .await?;

    sql_insert_word_params(&mut tx, word_id, word_params).await?;

    let translation_id: Option<i64> = sqlx::query_scalar(
        r#"
            SELECT translation_word_id
            FROM translations
            WHERE word_id = ?
            ORDER BY id
            LIMIT 1
        "#,
    )
    .bind(word_id)
    .fetch_optional(&mut *tx)
    .await?;

    if let Some(translation_id) = translation_id {
        let result = sqlx::query(
            r#"
                UPDATE words
                SET word = ?, language_id = ?
                WHERE id = ?
            "#,
        )
        .bind(&translation.word)
        .bind(translation_language_id)
        .bind(translation_id)
        .execute(&mut *tx)
        .await?;

        if result.rows_affected() == 0 {
            return Err(sqlx::Error::RowNotFound);
        }
    } else {
        let translation_id =
            sql_insert_word_row(&mut tx, &translation.word, translation_language_id).await?;
        sql_insert_translation_link(&mut tx, word_id, translation_id).await?;
    }

    tx.commit().await?;

    Ok(())
}
