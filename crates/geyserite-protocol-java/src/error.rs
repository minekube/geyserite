//! Error types for the Java protocol
//!
//! No single corresponding Java file: MCProtocolLib signals these conditions via generic
//! `java.io.IOException`/`RuntimeException` thrown inline at call sites (see
//! `org/geysermc/mcprotocollib/network/packet/Packet.java` and
//! `org/geysermc/mcprotocollib/network/ClientSession.java`) rather than a dedicated exception
//! hierarchy. This enum consolidates those failure modes into Rust's `Result`-based error
//! handling convention.

use thiserror::Error;

/// Errors that can occur in the Java protocol implementation
#[derive(Error, Debug)]
pub enum JavaProtocolError {
    /// IO error during network operations
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    /// Connection was closed unexpectedly
    #[error("Connection closed")]
    ConnectionClosed,

    /// Failed to connect to the server
    #[error("Failed to connect: {0}")]
    ConnectionFailed(String),

    /// Protocol error (invalid packet, wrong state, etc.)
    #[error("Protocol error: {0}")]
    Protocol(String),

    /// Packet encoding error
    #[error("Encoding error: {0}")]
    Encoding(String),

    /// Packet decoding error
    #[error("Decoding error: {0}")]
    Decoding(String),

    /// Authentication error
    #[error("Authentication error: {0}")]
    Authentication(String),

    /// Compression error
    #[error("Compression error: {0}")]
    Compression(String),

    /// Encryption error
    #[error("Encryption error: {0}")]
    Encryption(String),

    /// Timeout waiting for response
    #[error("Timeout: {0}")]
    Timeout(String),

    /// Server disconnected with reason
    #[error("Disconnected: {0}")]
    Disconnected(String),

    /// Unknown packet ID received
    #[error("Unknown packet ID: 0x{0:02X}")]
    UnknownPacket(i32),

    /// Invalid packet data
    #[error("Invalid packet: {0}")]
    InvalidPacket(String),
}

/// A packet that ends too early
impl From<bytes::TryGetError> for JavaProtocolError {
    fn from(error: bytes::TryGetError) -> Self {
        Self::Decoding(error.to_string())
    }
}

impl From<crate::nesting::TooDeep> for JavaProtocolError {
    fn from(error: crate::nesting::TooDeep) -> Self {
        Self::Decoding(error.to_string())
    }
}

impl From<crate::memory::TooLarge> for JavaProtocolError {
    fn from(error: crate::memory::TooLarge) -> Self {
        Self::Decoding(error.to_string())
    }
}

/// Result type for Java protocol operations
pub type Result<T> = std::result::Result<T, JavaProtocolError>;
