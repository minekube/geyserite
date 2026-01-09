//! Erosion error types
//!
//! Ported from: org/geysermc/geyser/erosion/ErosionCancellationException.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/erosion/ErosionCancellationException.java

use std::error::Error;
use std::fmt;

/// Exception thrown when an erosion operation is cancelled
///
/// Ported from: org/geysermc/geyser/erosion/ErosionCancellationException.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/erosion/ErosionCancellationException.java
#[derive(Debug, Clone)]
pub struct ErosionCancellationError;

impl fmt::Display for ErosionCancellationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Erosion operation was cancelled")
    }
}

impl Error for ErosionCancellationError {}

impl Default for ErosionCancellationError {
    fn default() -> Self {
        Self::new()
    }
}

impl ErosionCancellationError {
    /// Create a new cancellation error
    pub fn new() -> Self {
        Self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_erosion_error() {
        let err = ErosionCancellationError::new();
        assert_eq!(err.to_string(), "Erosion operation was cancelled");
    }
}
