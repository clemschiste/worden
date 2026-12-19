use crate::words::error::WordServiceError;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("Challenge not found in the register")]
    Challenge,
    #[error("Database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("Failed to receive: sender dropped")]
    WordService(#[from] WordServiceError),
    #[error("Failed to receive: sender dropped")]
    ChannelReceive,
    #[error("Failed to send: receiver dropped")]
    ChannelSend,
}
