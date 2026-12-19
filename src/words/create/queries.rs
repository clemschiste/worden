use sqlx::SqlitePool;
use crate::words::model::{Gender, WordParams};

pub async fn sql_insert_word(
  db: &SqlitePool,
  word: String,
  translation: String,
  word_params: WordParams
) -> sqlx::Result<()> {

  let mut tx = db.begin().await?;

  // words table
  let word_id: i64 = sqlx::query_scalar(
    r#"
      INSERT INTO words (word, translation)
      VALUES (?, ?)
      RETURNING id
    "#
  )
  .bind(word)
  .bind(translation)
  .fetch_one(&mut *tx)
  .await?;

  // word_progress table
  sqlx::query(
    r#"
      INSERT INTO word_progress (word_id)
      VALUES (?)
    "#
  )
  .bind(word_id)
  .execute(&mut *tx)
  .await?;

  // verb, adj or noun table
  match word_params {
    WordParams::Noun { params } => {
      let gender = match params.gender {
        Gender::Het => "het",
        Gender::De => "de"
      };

      sqlx::query(
        r#"
          INSERT INTO nouns (word_id, gender, plural)
          VALUES (?, ?, ?)
        "#
      )
      .bind(word_id)
      .bind(gender)
      .bind(params.plural)
      .execute(&mut *tx)
      .await?;
    },

    WordParams::Adjective { params } => {
      sqlx::query(
        r#"
          INSERT INTO adjectives (word_id, comparative, superlative)
          VALUES (?, ?, ?)
        "#
      )
      .bind(word_id)
      .bind(params.comparative)
      .bind(params.superlative)
      .execute(&mut *tx)
      .await?;
      
    },

    WordParams::Verb { params } => {
      sqlx::query(
        r#"
          INSERT INTO verbs (word_id, past_participle)
          VALUES (?, ?)
        "#
      )
      .bind(word_id)
      .bind(params.past_participle)
      .execute(&mut *tx)
      .await?;
    }
  }

  tx.commit().await?;

  Ok(())
}
