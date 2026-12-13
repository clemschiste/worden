use axum::http::StatusCode;

#[derive(Debug, PartialEq)]
pub enum WordServiceError {
    Internal(String),
}

impl From<sqlx::Error> for WordServiceError {
    fn from(e: sqlx::Error) -> Self {
        eprintln!("Database error {e}");
        Self::Internal(format!("Database error : {e}"))
    }
}

pub fn to_http(e: WordServiceError) -> (StatusCode, String) {
    match e {
        WordServiceError::Internal(m) => (StatusCode::INTERNAL_SERVER_ERROR, m),
    }
}
