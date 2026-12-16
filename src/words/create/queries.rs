use sqlx::SqlitePool;
use crate::words::model::{Adjective, Gender, Noun, Verb};

pub async fn sql_insert_noun(
  db: &SqlitePool,
  word: String,
  translation: String,
  noun: Noun
) -> sqlx::Result<()> {

  let mut tx = db.begin().await?;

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

  let gender = match noun.gender {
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
  .bind(noun.plural)
  .execute(&mut *tx)
  .await?;

  tx.commit().await?;

  Ok(())
}

pub async fn sql_insert_verb(
  db: &SqlitePool,
  word: String,
  translation: String,
  verb: Verb
) -> sqlx::Result<()> {

  let mut tx = db.begin().await?;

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

  sqlx::query(
    r#"
      INSERT INTO verbs (word_id, past_participle)
      VALUES (?, ?)
    "#
  )
  .bind(word_id)
  .bind(verb.past_participle)
  .execute(&mut *tx)
  .await?;

  tx.commit().await?;

  Ok(())
}

pub async fn sql_insert_adjective(
  db: &SqlitePool,
  word: String,
  translation: String,
  adjective: Adjective
) -> sqlx::Result<()> {

  let mut tx = db.begin().await?;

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

  sqlx::query(
    r#"
      INSERT INTO adjectives (word_id, comparative, superlative)
      VALUES (?, ?, ?)
    "#
  )
  .bind(word_id)
  .bind(adjective.comparative)
  .bind(adjective.superlative)
  .execute(&mut *tx)
  .await?;

  tx.commit().await?;

  Ok(())
}
