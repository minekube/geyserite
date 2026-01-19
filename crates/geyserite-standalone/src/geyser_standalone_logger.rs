//! Standalone logger implementation
//!
//! Ported from: org/geysermc/geyser/platform/standalone/GeyserStandaloneLogger.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/bootstrap/standalone/src/main/java/org/geysermc/geyser/platform/standalone/GeyserStandaloneLogger.java

use geyserite_core::command::{CommandSource, GeyserCommandSource};
use geyserite_core::GeyserLogger;
use geyserite_core::session::GeyserSession;
use std::sync::Arc;
use tracing::{debug, error, info, warn};

/// Logger implementation for standalone Geyser
///
/// This logger uses the `tracing` crate for output and implements both
/// GeyserLogger and GeyserCommandSource traits.
///
/// Note: The Java version extends SimpleTerminalConsole for interactive console
/// with tab completion. That functionality is deferred for now and can be
/// added when the command system is fully ported.
pub struct GeyserStandaloneLogger {
    debug_enabled: bool,
}

impl GeyserStandaloneLogger {
    /// Creates a new standalone logger
    /// TODO: Wire up in main.rs when logger initialization is complete
    #[allow(dead_code)]
    pub fn new(debug_enabled: bool) -> Self {
        Self { debug_enabled }
    }
}

impl GeyserLogger for GeyserStandaloneLogger {
    fn severe(&self, message: &str) {
        error!("SEVERE: {}", message);
    }

    fn severe_with_error(&self, message: &str, error: &dyn std::error::Error) {
        error!("SEVERE: {} - {:?}", message, error);
    }

    fn error(&self, message: &str) {
        error!("{}", message);
    }

    fn error_with_error(&self, message: &str, error: &dyn std::error::Error) {
        error!("{} - {:?}", message, error);
    }

    fn warning(&self, message: &str) {
        warn!("{}", message);
    }

    fn info(&self, message: &str) {
        info!("{}", message);
    }

    fn debug(&self, message: &str) {
        debug!("{}", message);
    }

    fn set_debug(&mut self, debug: bool) {
        self.debug_enabled = debug;
        // Note: In Java, this uses Configurator.setLevel to dynamically change log level.
        // With tracing, log level is set at subscriber initialization time.
        // Changing it dynamically requires more complex setup with EnvFilter.
        // For now, we just track the flag but can't change tracing's level at runtime.
    }

    fn is_debug(&self) -> bool {
        self.debug_enabled
    }
}

impl CommandSource for GeyserStandaloneLogger {
    fn name(&self) -> String {
        "CONSOLE".to_string()
    }

    fn send_message(&self, message: &str) {
        info!("{}", message);
    }

    fn is_console(&self) -> bool {
        true
    }

    fn locale(&self) -> String {
        // Console uses default locale (en_us)
        "en_us".to_string()
    }

    fn has_permission(&self, _permission: &str) -> bool {
        // Console has all permissions
        true
    }
}

impl GeyserCommandSource for GeyserStandaloneLogger {
    fn connection(&self) -> Option<Arc<GeyserSession>> {
        // Console has no connection
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_logger_creation() {
        let logger = GeyserStandaloneLogger::new(false);
        assert!(!logger.is_debug());
        assert!(logger.is_console());
        assert_eq!(logger.name(), "CONSOLE");
    }

    #[test]
    fn test_debug_toggle() {
        let mut logger = GeyserStandaloneLogger::new(false);
        assert!(!logger.is_debug());

        logger.set_debug(true);
        assert!(logger.is_debug());

        logger.set_debug(false);
        assert!(!logger.is_debug());
    }

    #[test]
    fn test_console_permissions() {
        let logger = GeyserStandaloneLogger::new(false);
        assert!(logger.has_permission("any.permission"));
        assert!(logger.has_permission("geyser.command.help"));
    }
}
