//! For eventual api support
use axum::{Json, extract::State, http::StatusCode};

use crate::{config::state::AppState, words::{create::service::{insert_adjective, insert_noun, insert_verb}, error::to_http, model::{WordParams, WordPost}}};

pub async fn post_word(
    State(state): State<AppState>,
    Json(payload): Json<WordPost>,
) -> Result<(), (StatusCode, String)> {
    match payload.params {
        WordParams::Noun { params } =>
            insert_noun(&state.db, payload.word, payload.translation, params)
                .await
                .map_err(to_http)?,

        WordParams::Verb { params } =>
            insert_verb(&state.db, payload.word, payload.translation, params)
                .await
                .map_err(to_http)?,

        WordParams::Adjective { params } =>
            insert_adjective(&state.db, payload.word, payload.translation, params)
                .await
                .map_err(to_http)?,
    }

    Ok(())
}

