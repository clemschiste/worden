use crate::languages::error::LanguageServiceError;
use crate::words::error::WordServiceError;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("Challenge not found in the register")]
    Challenge,
    #[error("Database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error(transparent)]
    WordService(#[from] WordServiceError),
    #[error(transparent)]
    LanguageService(#[from] LanguageServiceError),
    #[error("Failed to receive: sender dropped")]
    ChannelReceive,
    #[error("Failed to send: receiver dropped")]
    ChannelSend,
    #[error("App initialization error: could not find $HOME directory path from the system.")]
    PathError,
    #[error("Could not convert path directory")]
    InitializationError,
    #[error("Could not initialize database: {0}")]
    DatabaseInitError(#[from] std::io::Error),
    #[error("Could not migrate database: {0}")]
    MigrateError(#[from] sqlx::migrate::MigrateError),
}
