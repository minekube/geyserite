//! Error types for the test harness

use thiserror::Error;

/// Result type for harness operations
pub type HarnessResult<T> = Result<T, HarnessError>;

/// Errors that can occur in the test harness
#[derive(Debug, Error)]
pub enum HarnessError {
    /// Failed to load capture file
    #[error("Failed to load capture file: {0}")]
    CaptureLoad(String),

    /// Failed to parse capture entry
    #[error("Failed to parse capture entry at line {line}: {message}")]
    CaptureParseError { line: usize, message: String },

    /// IO error
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    /// JSON parsing error
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    /// Network connection failed
    #[error("Connection failed: {0}")]
    ConnectionFailed(String),

    /// Timeout waiting for response
    #[error("Timeout waiting for {operation}")]
    Timeout { operation: String },

    /// Packet mismatch during replay
    #[error("Packet mismatch: expected {expected}, got {actual}")]
    PacketMismatch { expected: String, actual: String },

    /// Mock server error
    #[error("Mock server error: {0}")]
    MockServerError(String),

    /// Harness not properly configured
    #[error("Harness configuration error: {0}")]
    ConfigError(String),

    /// Base64 decode error
    #[error("Base64 decode error: {0}")]
    Base64Decode(#[from] base64::DecodeError),

    /// Capture file is empty
    #[error("Capture file is empty")]
    EmptyCapture,

    /// Missing required packets in capture
    #[error("Missing required packets in capture: {0}")]
    MissingPackets(String),

    /// Failed to start a process
    #[error("Failed to start process: {0}")]
    ProcessStart(String),

    /// Failed to stop a process
    #[error("Failed to stop process: {0}")]
    ProcessStop(String),

    /// Recording failed
    #[error("Recording failed: {0}")]
    RecordingFailed(String),

    /// Validation failed
    #[error("Validation failed: {0}")]
    ValidationFailed(String),
}
