pub enum AppError {
    Challenge(String),
    Database(String),
    ChannelClosed,
}
