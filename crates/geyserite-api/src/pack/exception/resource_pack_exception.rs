//! Resource pack exception
//!
//! Ported from: org/geysermc/geyser/api/pack/exception/ResourcePackException.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/pack/exception/ResourcePackException.java

use std::fmt;

/// Exception used to indicate an error that occurred while handling resource pack registration
/// or during resource pack option validation
///
/// Ported from: org/geysermc/geyser/api/pack/exception/ResourcePackException.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/pack/exception/ResourcePackException.java
#[derive(Debug, Clone)]
pub struct ResourcePackException {
    cause: Cause,
    message: Option<String>,
}

impl ResourcePackException {
    /// Create a new ResourcePackException with the given cause and message
    pub fn new(cause: Cause, message: String) -> Self {
        Self {
            cause,
            message: Some(message),
        }
    }

    /// Create a new ResourcePackException with just a cause
    pub fn from_cause(cause: Cause) -> Self {
        Self {
            cause,
            message: None,
        }
    }

    /// Create a new ResourcePackException with a cause and additional message
    #[deprecated(note = "Use new() instead")]
    pub fn with_message(cause: Cause, message: String) -> Self {
        Self::new(cause, message)
    }

    /// Get the cause of this exception
    pub fn cause(&self) -> Cause {
        self.cause
    }
}

impl fmt::Display for ResourcePackException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(msg) = &self.message {
            write!(f, "{msg}")
        } else {
            write!(f, "{}", self.cause.message())
        }
    }
}

impl std::error::Error for ResourcePackException {}

/// Represents different causes with explanatory messages stating which issue occurred
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    /// A resource pack with this UUID was already registered
    Duplicate,
    /// This resource pack is not a valid Bedrock edition resource pack
    InvalidPack,
    /// Attempted to register an invalid resource pack option
    InvalidPackOption,
    /// No resource pack was found
    PackNotFound,
    /// Use the resource pack codecs to create resource packs
    UnknownImplementation,
}

impl Cause {
    /// Get the message for this cause
    pub fn message(&self) -> &'static str {
        match self {
            Cause::Duplicate => "A resource pack with this UUID was already registered!",
            Cause::InvalidPack => "This resource pack is not a valid Bedrock edition resource pack!",
            Cause::InvalidPackOption => "Attempted to register an invalid resource pack option!",
            Cause::PackNotFound => "No resource pack was found!",
            Cause::UnknownImplementation => "Use the resource pack codecs to create resource packs.",
        }
    }
}

impl fmt::Display for Cause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message())
    }
}

/// Type alias for compatibility
pub type ResourcePackExceptionCause = Cause;
