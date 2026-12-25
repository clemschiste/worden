use sqlx::SqlitePool;

pub async fn sql_remove_word(db: &SqlitePool, word_id: i64) -> sqlx::Result<()> {
    let mut tx = db.begin().await?;

    let translation_ids: Vec<i64> = sqlx::query_scalar(
        r#"
            SELECT translation_word_id
            FROM translations
            WHERE word_id = ?
        "#,
    )
    .bind(word_id)
    .fetch_all(&mut *tx)
    .await?;

    sqlx::query("DELETE FROM words WHERE id = ?")
        .bind(word_id)
        .execute(&mut *tx)
        .await?;

    for translation_id in translation_ids {
        sqlx::query(
            r#"
                DELETE FROM words
                WHERE id = ?
                  AND NOT EXISTS (
                      SELECT 1 FROM translations WHERE translation_word_id = ?
                  )
            "#,
        )
        .bind(translation_id)
        .bind(translation_id)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;

    Ok(())
}
