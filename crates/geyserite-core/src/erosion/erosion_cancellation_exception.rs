//! Erosion cancellation exception
//!
//! Ported from: org/geysermc/geyser/erosion/ErosionCancellationException.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/erosion/ErosionCancellationException.java

use std::fmt;

/// Exception thrown when an Erosion operation is cancelled
///
/// Ported from: org/geysermc/geyser/erosion/ErosionCancellationException.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/erosion/ErosionCancellationException.java
#[derive(Debug, Clone)]
pub struct ErosionCancellationException;

impl fmt::Display for ErosionCancellationException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Erosion operation was cancelled")
    }
}

impl std::error::Error for ErosionCancellationException {}
