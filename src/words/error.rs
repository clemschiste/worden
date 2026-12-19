use axum::http::StatusCode;

#[derive(Debug, thiserror::Error)]
pub enum WordServiceError {
    #[error("Database error: {0}")]
    Internal(#[from] sqlx::Error),
}

pub fn to_http(e: WordServiceError) -> (StatusCode, String) {
    match e {
        WordServiceError::Internal(m) => (StatusCode::INTERNAL_SERVER_ERROR, m.to_string()),
    }
}
