use sqlx::SqlitePool;

pub async fn sql_remove_word(db: &SqlitePool, word_id: i64) -> sqlx::Result<()> {
  sqlx::query(
    r#"
      DELETE FROM words WHERE id = (?)
    "#
  )
  .bind(word_id)
  .execute(db)
  .await?;

  Ok(())
}
