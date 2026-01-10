//! Geyser logger trait
//!
//! Ported from: org/geysermc/geyser/GeyserLogger.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/GeyserLogger.java

use crate::command::source::GeyserCommandSource;
use crate::session::GeyserSession;
use uuid::Uuid;

/// Logger interface for Geyser implementations
///
/// Extends GeyserCommandSource to allow loggers to receive command output.
pub trait GeyserLogger: GeyserCommandSource {
    /// Logs a severe message to console
    fn severe(&self, message: &str);

    /// Logs a severe message and an exception to console
    fn severe_error(&self, message: &str, error: &dyn std::error::Error);

    /// Logs an error message to console
    fn error(&self, message: &str);

    /// Logs an error message and an exception to console
    fn error_with(&self, message: &str, error: &dyn std::error::Error);

    /// Logs a warning message to console
    fn warning(&self, message: &str);

    /// Logs an info message to console
    fn info(&self, message: &str);

    /// Logs a debug message to console
    fn debug(&self, message: &str);

    /// Logs an object to console if debug mode is enabled
    fn debug_object(&self, object: &dyn std::fmt::Debug) {
        if self.is_debug() {
            // Don't create String object by default
            self.info(&format!("{:?}", object));
        }
    }

    /// Logs and formats a message to console if debug mode is enabled
    fn debug_fmt(&self, message: &str, args: &[&dyn std::fmt::Display]);

    /// Sets if the logger should print debug messages
    fn set_debug(&mut self, debug: bool);

    /// A method to debug information specific to a session
    fn debug_session(&self, session: &GeyserSession, message: &str, args: &[&dyn std::fmt::Display]) {
        if self.is_debug() {
            let formatted = format!("({}) {}", session.bedrock_username(), message);
            self.debug_fmt(&formatted, args);
        }
    }

    /// If debug is enabled for this logger
    fn is_debug(&self) -> bool;

    /// Get the name of this command source (always "CONSOLE" for loggers)
    fn logger_name(&self) -> &str {
        "CONSOLE"
    }

    /// Send a message to this command source (delegates to info)
    fn send_message_logger(&self, message: &str) {
        self.info(message);
    }

    /// Check if this source is the console (always true for loggers)
    fn is_console_logger(&self) -> bool {
        true
    }

    /// Get the player UUID (always None for loggers)
    fn player_uuid_logger(&self) -> Option<Uuid> {
        None
    }

    /// Check if this source has a permission (always true for loggers)
    fn has_permission_logger(&self, _permission: &str) -> bool {
        true
    }
}
