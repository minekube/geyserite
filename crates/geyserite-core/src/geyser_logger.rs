//! Geyser logger trait
//!
//! Ported from: org/geysermc/geyser/GeyserLogger.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/GeyserLogger.java

use crate::command::{source::CommandSource, GeyserCommandSource};
use uuid::Uuid;

/// Logger interface for Geyser
///
/// Provides structured logging with different severity levels (severe, error, warning, info, debug).
/// Also implements GeyserCommandSource so the console can execute commands.
pub trait GeyserLogger: GeyserCommandSource + Send + Sync {
    /// Logs a severe message to console
    ///
    /// # Arguments
    /// * `message` - The message to log
    fn severe(&self, message: &str);

    /// Logs a severe message and an exception to console
    ///
    /// # Arguments
    /// * `message` - The message to log
    /// * `error` - The error to log
    fn severe_with_error(&self, message: &str, error: &dyn std::error::Error);

    /// Logs an error message to console
    ///
    /// # Arguments
    /// * `message` - The message to log
    fn error(&self, message: &str);

    /// Logs an error message and an exception to console
    ///
    /// # Arguments
    /// * `message` - The message to log
    /// * `error` - The error to log
    fn error_with_error(&self, message: &str, error: &dyn std::error::Error);

    /// Logs a warning message to console
    ///
    /// # Arguments
    /// * `message` - The message to log
    fn warning(&self, message: &str);

    /// Logs an info message to console
    ///
    /// # Arguments
    /// * `message` - The message to log
    fn info(&self, message: &str);

    /// Logs a debug message to console
    ///
    /// # Arguments
    /// * `message` - The message to log
    fn debug(&self, message: &str);

    /// Logs a formatted debug message to console if debug mode is enabled
    ///
    /// # Arguments
    /// * `message` - The format string
    /// * `arguments` - Format arguments
    fn debug_fmt(&self, message: &str, arguments: &[&dyn std::fmt::Debug]) {
        if self.is_debug() {
            // Format the message with arguments
            let formatted = format!("{} {:?}", message, arguments);
            self.debug(&formatted);
        }
    }

    /// Logs debug information specific to a session
    ///
    /// # Arguments
    /// * `session` - The Geyser session
    /// * `message` - The message to log
    fn debug_session(&self, session: &crate::session::GeyserSession, message: &str) {
        if self.is_debug() {
            let prefixed = format!(
                "({}) {}",
                crate::privacy::runtime_detail(&session.bedrock_username()),
                message
            );
            self.debug(&prefixed);
        }
    }

    /// Sets if the logger should print debug messages
    ///
    /// # Arguments
    /// * `debug` - `true` to enable debug logging
    fn set_debug(&mut self, debug: bool);

    /// Checks if debug mode is enabled for this logger
    ///
    /// # Returns
    /// `true` if debug logging is enabled
    fn is_debug(&self) -> bool;
}

/// Default implementation of CommandSource for GeyserLogger
impl<T: GeyserLogger + ?Sized> CommandSource for Box<T> {
    fn name(&self) -> String {
        "CONSOLE".to_string()
    }

    fn send_message(&self, message: &str) {
        self.as_ref().info(message);
    }

    /// Matches Java: `GeyserLogger.hasPermission()` default always returns true -
    /// the console/logger command source has all permissions.
    fn has_permission(&self, _permission: &str) -> bool {
        true
    }

    fn is_console(&self) -> bool {
        true
    }

    fn player_uuid(&self) -> Option<Uuid> {
        None
    }
}

/// Default implementation of GeyserCommandSource for GeyserLogger
impl<T: GeyserLogger + ?Sized> GeyserCommandSource for Box<T> {
    fn connection(&self) -> Option<std::sync::Arc<crate::session::GeyserSession>> {
        None
    }
}

/// A simple console logger implementation
pub struct ConsoleLogger {
    debug: bool,
}

impl ConsoleLogger {
    /// Creates a new console logger
    ///
    /// # Arguments
    /// * `debug` - Whether to enable debug logging
    pub fn new(debug: bool) -> Self {
        Self { debug }
    }
}

impl GeyserLogger for ConsoleLogger {
    fn severe(&self, message: &str) {
        eprintln!("[SEVERE] {}", message);
    }

    fn severe_with_error(&self, message: &str, error: &dyn std::error::Error) {
        eprintln!("[SEVERE] {}: {}", message, error);
    }

    fn error(&self, message: &str) {
        eprintln!("[ERROR] {}", message);
    }

    fn error_with_error(&self, message: &str, error: &dyn std::error::Error) {
        eprintln!("[ERROR] {}: {}", message, error);
    }

    fn warning(&self, message: &str) {
        println!("[WARNING] {}", message);
    }

    fn info(&self, message: &str) {
        println!("[INFO] {}", message);
    }

    fn debug(&self, message: &str) {
        if self.debug {
            println!("[DEBUG] {}", message);
        }
    }

    fn set_debug(&mut self, debug: bool) {
        self.debug = debug;
    }

    fn is_debug(&self) -> bool {
        self.debug
    }
}

impl CommandSource for ConsoleLogger {
    fn name(&self) -> String {
        "CONSOLE".to_string()
    }

    fn send_message(&self, message: &str) {
        self.info(message);
    }

    fn is_console(&self) -> bool {
        true
    }

    fn player_uuid(&self) -> Option<Uuid> {
        None
    }

    /// Matches Java: `GeyserLogger.hasPermission()` default always returns true -
    /// the console/logger command source has all permissions.
    fn has_permission(&self, _permission: &str) -> bool {
        true
    }
}

impl GeyserCommandSource for ConsoleLogger {
    fn connection(&self) -> Option<std::sync::Arc<crate::session::GeyserSession>> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_console_logger() {
        let logger = ConsoleLogger::new(false);
        assert!(!logger.is_debug());
        assert!(logger.is_console());
        assert_eq!(logger.name(), "CONSOLE");
        assert_eq!(logger.player_uuid(), None);
        assert!(logger.has_permission("any.permission"));
    }

    #[test]
    fn test_debug_mode() {
        let mut logger = ConsoleLogger::new(false);
        assert!(!logger.is_debug());

        logger.set_debug(true);
        assert!(logger.is_debug());
    }
}
