//! Item-related exceptions
//!
//! Ported from: org/geysermc/geyser/item/exception/InvalidCustomMappingsFileException.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/item/exception

use std::fmt;

/// Exception thrown when a custom mappings file is invalid
///
/// Ported from: org/geysermc/geyser/item/exception/InvalidCustomMappingsFileException.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/exception/InvalidCustomMappingsFileException.java
#[derive(Debug, Clone)]
pub struct InvalidCustomMappingsFileException {
    /// Error message
    pub message: String,
}

impl InvalidCustomMappingsFileException {
    /// Create a new exception with the given message
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }

    /// Create a new exception that says where in the file it is, the innermost context first
    pub fn in_context(task: &str, error: &str, context: &[&str]) -> Self {
        Self::new(format!("While {task} in {}: {error}", context.join(" in ")))
    }
}

impl fmt::Display for InvalidCustomMappingsFileException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for InvalidCustomMappingsFileException {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_exception_creation() {
        let err = InvalidCustomMappingsFileException::new("Invalid file format");
        assert_eq!(err.message, "Invalid file format");
    }

    #[test]
    fn test_exception_display() {
        let err = InvalidCustomMappingsFileException::new("Test error");
        let display = format!("{}", err);
        assert_eq!(display, "Test error");
    }

    #[test]
    fn says_where_in_the_file_it_is() {
        let error = InvalidCustomMappingsFileException::in_context("reading", "no icon", &["definition 2", "item stick"]);
        assert_eq!(error.to_string(), "While reading in definition 2 in item stick: no icon");
    }
}
