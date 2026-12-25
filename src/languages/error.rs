#[derive(Debug, thiserror::Error)]
pub enum LanguageServiceError {
    #[error("This language already exists.")]
    AlreadyExists,
    #[error("Language not found: {0}")]
    NotFound(String),
    #[error("Language '{code}' cannot be used as a {expected} language.")]
    WrongRole {
        code: String,
        expected: &'static str,
    },
    #[error("Database error: {0}")]
    Internal(sqlx::Error),
}

impl From<sqlx::Error> for LanguageServiceError {
    fn from(error: sqlx::Error) -> Self {
        if let sqlx::Error::Database(db_error) = &error {
            if db_error.is_unique_violation() {
                return LanguageServiceError::AlreadyExists;
            }
        }
        LanguageServiceError::Internal(error)
    }
}
