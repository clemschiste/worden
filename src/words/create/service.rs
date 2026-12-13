use sqlx::SqlitePool;

use crate::words::{create::queries::{sql_insert_adjective, sql_insert_noun, sql_insert_verb}, error::WordServiceError, model::{Adjective, Noun, Verb}};

pub async fn insert_noun(
  db: &SqlitePool,
  word: String,
  translation: String,
  noun: Noun
) -> Result<(), WordServiceError> {
  sql_insert_noun(db, word, translation, noun)
    .await.map_err(|e| WordServiceError::Internal(e.to_string()))?;

  Ok(())
}

pub async fn insert_verb(
  db: &SqlitePool,
  word: String,
  translation: String,
  verb: Verb
) -> Result<(), WordServiceError> {
  sql_insert_verb(db, word, translation, verb)
    .await.map_err(|e| WordServiceError::Internal(e.to_string()))?;

  Ok(())
}

pub async fn insert_adjective(
  db: &SqlitePool,
  word: String,
  translation: String,
  adjective: Adjective
) -> Result<(), WordServiceError> {
  sql_insert_adjective(db, word, translation, adjective)
    .await.map_err(|e| WordServiceError::Internal(e.to_string()))?;

  Ok(())
}
