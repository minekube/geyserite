//! Extension system types
//!
//! Ported from:
//! - org/geysermc/geyser/api/extension/exception/InvalidDescriptionException.java
//! - org/geysermc/geyser/api/extension/exception/InvalidExtensionException.java
//!
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/extension

use std::error::Error;
use std::fmt;

/// Thrown when an extension's description is invalid
///
/// Ported from: org/geysermc/geyser/api/extension/exception/InvalidDescriptionException.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/extension/exception/InvalidDescriptionException.java
#[derive(Debug, Clone)]
pub struct InvalidDescriptionException {
    message: String,
    source: Option<Box<InvalidDescriptionException>>,
}

impl InvalidDescriptionException {
    /// Create a new exception with a message
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            source: None,
        }
    }

    /// Create a new exception with a message and cause
    pub fn with_cause(message: impl Into<String>, cause: InvalidDescriptionException) -> Self {
        Self {
            message: message.into(),
            source: Some(Box::new(cause)),
        }
    }
}

impl fmt::Display for InvalidDescriptionException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl Error for InvalidDescriptionException {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.source.as_ref().map(|e| e.as_ref() as &(dyn Error + 'static))
    }
}

/// Thrown when an extension is invalid
///
/// Ported from: org/geysermc/geyser/api/extension/exception/InvalidExtensionException.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/extension/exception/InvalidExtensionException.java
#[derive(Debug, Clone)]
pub struct InvalidExtensionException {
    message: String,
    source: Option<Box<InvalidExtensionException>>,
}

impl InvalidExtensionException {
    /// Create a new exception with a message
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            source: None,
        }
    }

    /// Create a new exception with a message and cause
    pub fn with_cause(message: impl Into<String>, cause: InvalidExtensionException) -> Self {
        Self {
            message: message.into(),
            source: Some(Box::new(cause)),
        }
    }
}

impl fmt::Display for InvalidExtensionException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl Error for InvalidExtensionException {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.source.as_ref().map(|e| e.as_ref() as &(dyn Error + 'static))
    }
}
