//! Invalid format exception
//!
//! Ported from: org/geysermc/geyser/util/InvalidFormatException.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/InvalidFormatException.java

use std::fmt;

/// Invalid format exception
///
/// Ported from: org/geysermc/geyser/util/InvalidFormatException.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/InvalidFormatException.java
#[derive(Debug, Clone)]
pub struct InvalidFormatException {
    message: String,
}

impl InvalidFormatException {
    pub fn new(message: String) -> Self {
        Self { message }
    }
}

impl fmt::Display for InvalidFormatException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for InvalidFormatException {}
