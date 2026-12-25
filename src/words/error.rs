use axum::http::StatusCode;

use crate::languages::error::LanguageServiceError;

#[derive(Debug, thiserror::Error)]
pub enum WordServiceError {
    #[error("This word already exists in the dictionary.")]
    AlreadyExists,
    #[error("This translation is already linked to this word.")]
    TranslationAlreadyExists,
    #[error("Language error: {0}")]
    Language(#[from] LanguageServiceError),
    #[error("Word not found.")]
    NotFound,
    #[error("Database error: {0}")]
    Internal(sqlx::Error),
}

impl From<sqlx::Error> for WordServiceError {
    fn from(error: sqlx::Error) -> Self {
        if let sqlx::Error::Database(db_error) = &error {
            if db_error.is_unique_violation() {
                return WordServiceError::AlreadyExists;
            }
        }
        WordServiceError::Internal(error)
    }
}

pub fn to_http(e: WordServiceError) -> (StatusCode, String) {
    match &e {
        WordServiceError::AlreadyExists => (StatusCode::CONFLICT, e.to_string()),
        WordServiceError::TranslationAlreadyExists => (StatusCode::CONFLICT, e.to_string()),
        WordServiceError::NotFound => (StatusCode::NOT_FOUND, e.to_string()),
        WordServiceError::Language(LanguageServiceError::AlreadyExists) => {
            (StatusCode::CONFLICT, e.to_string())
        }
        WordServiceError::Language(LanguageServiceError::NotFound(_)) => {
            (StatusCode::NOT_FOUND, e.to_string())
        }
        WordServiceError::Language(LanguageServiceError::WrongRole { .. }) => {
            (StatusCode::BAD_REQUEST, e.to_string())
        }
        WordServiceError::Language(LanguageServiceError::Internal(m)) => {
            (StatusCode::INTERNAL_SERVER_ERROR, m.to_string())
        }
        WordServiceError::Internal(m) => (StatusCode::INTERNAL_SERVER_ERROR, m.to_string()),
    }
}
