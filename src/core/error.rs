#[derive(Debug, PartialEq)]
pub enum CoreError {
    DatabaseError,
    ChannelClosed,
}
