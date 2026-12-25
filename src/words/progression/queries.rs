use sqlx::SqlitePool;

pub async fn sql_update_progress(db: &SqlitePool, word_id: i64, success: bool) -> sqlx::Result<()> {
    sqlx::query(
        r#"
            UPDATE word_progress
            SET
                attempts = attempts + 1,
                correct_attempts = correct_attempts + ?,
                last_attempt_at = CURRENT_TIMESTAMP,
                last_correct_at = CASE
                    WHEN ? = 1 THEN CURRENT_TIMESTAMP
                    ELSE last_correct_at
                END
            WHERE word_id = ?
        "#,
    )
    .bind(i32::from(success))
    .bind(i32::from(success))
    .bind(word_id)
    .execute(db)
    .await?;

    Ok(())
}
