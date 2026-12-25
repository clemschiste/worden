//! For eventual api support
use axum::{Json, extract::State, http::StatusCode};

use crate::{
    config::AppState,
    words::{create::service::insert_entry, error::to_http, model::WordEntryPost},
};

pub async fn post_word(
    State(state): State<AppState>,
    Json(payload): Json<WordEntryPost>,
) -> Result<(), (StatusCode, String)> {
    insert_entry(&state.db, payload.entry, payload.translation)
        .await
        .map_err(to_http)?;
    Ok(())
}
