//! Error types for packet capture

use thiserror::Error;

#[derive(Debug, Error)]
pub enum CaptureError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("Capture disabled")]
    Disabled,

    #[error("Channel send error")]
    ChannelSend,

    #[error("Invalid configuration: {0}")]
    InvalidConfig(String),

    #[error("unsafe packet data rejected by trace-v2 persistence policy")]
    UnsafePacketData,

    #[error("unsafe trace metadata rejected by trace-v2 persistence policy")]
    UnsafeMetadata,

    #[error("secret-shaped value rejected by trace-v2 scanner ({kind})")]
    SecretDetected { kind: &'static str },
}

pub type CaptureResult<T> = Result<T, CaptureError>;
