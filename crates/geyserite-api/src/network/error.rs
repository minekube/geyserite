//! What can go wrong with the network API
//!
//! Ported from: org/geysermc/geyser/api/network/NetworkApiException.java
//! Ported from: org/geysermc/geyser/api/network/NetworkDispatchException.java
//! Ported from: org/geysermc/geyser/api/network/NetworkRegistrationException.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/network/NetworkApiException.java

use std::error::Error;
use std::fmt;

/// Whatever a handler, a message or a factory of an extension fails with
pub type BoxError = Box<dyn Error + Send + Sync>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetworkApiErrorKind {
    /// A channel or handler can't be registered, because the extension used the builder wrongly
    Registration,
    /// A handler or message failed while a message was on its way
    Dispatch,
}

/// A failure of the network API. Its text is written for server administrators, so that they know
/// which extension is at fault.
#[derive(Debug)]
pub struct NetworkApiError {
    kind: NetworkApiErrorKind,
    source: Option<String>,
    message: String,
    cause: Option<BoxError>,
}

impl NetworkApiError {
    pub fn registration(source: Option<&str>, message: impl Into<String>) -> Self {
        Self::new(NetworkApiErrorKind::Registration, source, message.into(), None)
    }

    pub fn dispatch(source: Option<&str>, message: impl Into<String>) -> Self {
        Self::new(NetworkApiErrorKind::Dispatch, source, message.into(), None)
    }

    /// Blames an extension for what it failed with. An error that blames somebody already stays as
    /// it is.
    pub fn caused_by(source: Option<&str>, message: impl Into<String>, cause: BoxError) -> Self {
        match cause.downcast::<Self>() {
            Ok(error) => *error,
            Err(cause) => Self::new(NetworkApiErrorKind::Dispatch, source, message.into(), Some(cause)),
        }
    }

    fn new(kind: NetworkApiErrorKind, source: Option<&str>, message: String, cause: Option<BoxError>) -> Self {
        Self { kind, source: source.map(str::to_owned), message, cause }
    }

    pub fn kind(&self) -> NetworkApiErrorKind {
        self.kind
    }

    /// Who is responsible. The id of the extension that registered or sent something, or else the
    /// namespace of the channel. `None` if nobody knows.
    pub fn responsible(&self) -> Option<&str> {
        self.source.as_deref()
    }
}

impl fmt::Display for NetworkApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[Geyser Network API] {}", self.message)?;
        match &self.source {
            Some(source) if !source.trim().is_empty() => write!(f, " (source: '{source}')"),
            _ => Ok(()),
        }
    }
}

impl Error for NetworkApiError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.cause.as_ref().map(|cause| cause.as_ref() as _)
    }
}
