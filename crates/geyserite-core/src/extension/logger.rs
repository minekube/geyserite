//! Extension logger
//!
//! Ported from: org/geysermc/geyser/api/extension/ExtensionLogger.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/extension/ExtensionLogger.java

/// Logger for extensions
///
/// Ported from: org/geysermc/geyser/api/extension/ExtensionLogger.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/extension/ExtensionLogger.java
#[derive(Debug, Clone)]
pub struct ExtensionLogger {
    /// The name/prefix for log messages
    name: String,
    /// Whether debug logging is enabled
    debug_enabled: bool,
}

impl ExtensionLogger {
    /// Create a new extension logger
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            debug_enabled: false,
        }
    }

    /// Create a new extension logger with debug enabled
    pub fn with_debug(name: impl Into<String>, debug_enabled: bool) -> Self {
        Self {
            name: name.into(),
            debug_enabled,
        }
    }

    /// Get the logger name
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Check if debug logging is enabled
    pub fn is_debug(&self) -> bool {
        self.debug_enabled
    }

    /// Set debug logging enabled
    pub fn set_debug(&mut self, enabled: bool) {
        self.debug_enabled = enabled;
    }

    /// Log a debug message
    pub fn debug(&self, message: &str) {
        if self.debug_enabled {
            tracing::debug!(target: "extension", "[{}] {}", self.name, message);
        }
    }

    /// Log an info message
    pub fn info(&self, message: &str) {
        tracing::info!(target: "extension", "[{}] {}", self.name, message);
    }

    /// Log a warning message
    pub fn warning(&self, message: &str) {
        tracing::warn!(target: "extension", "[{}] {}", self.name, message);
    }

    /// Log an error message
    pub fn error(&self, message: &str) {
        tracing::error!(target: "extension", "[{}] {}", self.name, message);
    }

    /// Log a severe/critical message
    pub fn severe(&self, message: &str) {
        tracing::error!(target: "extension", "[{}] SEVERE: {}", self.name, message);
    }
}

impl Default for ExtensionLogger {
    fn default() -> Self {
        Self::new("Extension")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_logger() {
        let logger = ExtensionLogger::new("TestExt");
        assert_eq!(logger.name(), "TestExt");
        assert!(!logger.is_debug());
    }

    #[test]
    fn test_logger_with_debug() {
        let logger = ExtensionLogger::with_debug("DebugExt", true);
        assert!(logger.is_debug());
    }
}
