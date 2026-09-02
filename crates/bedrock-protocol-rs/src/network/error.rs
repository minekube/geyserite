//! Network error types

use thiserror::Error;

/// Errors that can occur during network operations
#[derive(Debug, Error)]
pub enum ConnectionError {
    /// RakNet connection error
    #[error("RakNet error: {0}")]
    RakNet(String),

    /// Connection is closed
    #[error("Connection closed")]
    Closed,

    /// Packet encoding error
    #[error("Packet encode error: {0}")]
    EncodeError(String),

    /// Packet decoding error
    #[error("Packet decode error: {0}")]
    DecodeError(String),

    /// Compression error
    #[error("Compression error: {0}")]
    CompressionError(String),

    /// Bedrock encrypted batch error
    #[error("Bedrock encryption error: {0}")]
    EncryptionError(String),

    /// IO error
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    /// Invalid packet data
    #[error("Invalid packet: {0}")]
    InvalidPacket(String),

    /// Timeout
    #[error("Operation timed out")]
    Timeout,

    /// Address parse error
    #[error("Invalid address: {0}")]
    InvalidAddress(String),
}

impl From<rak_rs::error::server::ServerError> for ConnectionError {
    fn from(err: rak_rs::error::server::ServerError) -> Self {
        ConnectionError::RakNet(format!("{err:?}"))
    }
}

impl From<rak_rs::error::connection::ConnectionError> for ConnectionError {
    fn from(err: rak_rs::error::connection::ConnectionError) -> Self {
        ConnectionError::RakNet(format!("{err:?}"))
    }
}
