//! For eventual api support
use axum::{Json, extract::State, http::StatusCode};

use crate::{config::state::AppState, words::{create::service::insert_word, error::to_http, model::WordPost}};

pub async fn post_word(
    State(state): State<AppState>,
    Json(payload): Json<WordPost>,
) -> Result<(), (StatusCode, String)> {

    insert_word(&state.db, payload.word, payload.translation, payload.params)
        .await
        .map_err(to_http)?;

    Ok(())
}

