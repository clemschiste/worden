use axum::http::StatusCode;

#[derive(Debug, thiserror::Error)]
pub enum WordServiceError {
    #[error("This word already exists in the dictionary.")]
    AlreadyExists,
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
    match e {
        WordServiceError::AlreadyExists => (StatusCode::CONFLICT, e.to_string()),
        WordServiceError::Internal(m) => (StatusCode::INTERNAL_SERVER_ERROR, m.to_string()),
    }
}
