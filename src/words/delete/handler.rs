//! For eventual api support
use axum::{extract::{Path, State}, http::StatusCode};

use crate::{config::state::AppState, words::error::to_http};
use super::service::remove_word;

pub async fn delete_word(
  State(state): State<AppState>,
  Path(word_id): Path<i64>
) -> Result<(), (StatusCode, String)> {

  remove_word(&state.db, word_id)
    .await
    .map_err(to_http)?;

  Ok(())
}
