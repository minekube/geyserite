//! Network error types
//!
//! No Java counterpart: Java throws general exceptions at these places.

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

impl From<rak_rs::SendError> for ConnectionError {
    fn from(error: rak_rs::SendError) -> Self {
        match error {
            rak_rs::SendError::Closed => Self::Closed,
            rak_rs::SendError::TooLarge { .. } | rak_rs::SendError::Invalid => Self::RakNet(error.to_string()),
        }
    }
}
