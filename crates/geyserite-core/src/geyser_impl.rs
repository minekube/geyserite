//! GeyserImpl - Main implementation singleton (STUB)
//!
//! Ported from: org/geysermc/geyser/GeyserImpl.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/GeyserImpl.java
//!
//! NOTE: This is a minimal stub to allow compilation. Full implementation pending.

use once_cell::sync::Lazy;
use std::sync::Arc;
use crate::geyser_logger::GeyserLogger;

/// Main Geyser implementation singleton
pub struct GeyserImpl {
    logger: Arc<dyn GeyserLogger>,
}

impl GeyserImpl {
    /// Get the singleton instance
    pub fn instance() -> &'static GeyserImpl {
        &INSTANCE
    }

    /// Get the logger instance
    pub fn logger(&self) -> &dyn GeyserLogger {
        &*self.logger
    }

    /// Get the session manager
    pub fn session_manager(&self) -> &crate::session::SessionManager {
        todo!("SessionManager not implemented")
    }

    /// Get the event bus
    pub fn event_bus(&self) -> &crate::event::GeyserEventBus {
        todo!("EventBus not implemented")
    }

    /// Get the bootstrap implementation
    pub fn bootstrap(&self) -> &dyn geyserite_api::GeyserBootstrap {
        todo!("Bootstrap not implemented")
    }

    /// Get the configuration
    pub fn config(&self) -> &crate::configuration::GeyserConfiguration {
        todo!("Configuration not implemented")
    }
}

/// Global singleton instance
static INSTANCE: Lazy<GeyserImpl> = Lazy::new(|| {
    GeyserImpl {
        logger: Arc::new(StubLogger),
    }
});

/// Stub logger implementation for compilation
struct StubLogger;

impl GeyserLogger for StubLogger {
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
        eprintln!("[WARNING] {}", message);
    }

    fn info(&self, message: &str) {
        println!("[INFO] {}", message);
    }

    fn debug(&self, message: &str) {
        println!("[DEBUG] {}", message);
    }

    fn set_debug(&mut self, _debug: bool) {
        // No-op for stub
    }

    fn is_debug(&self) -> bool {
        false
    }
}

impl crate::command::source::CommandSource for StubLogger {
    fn name(&self) -> String {
        "CONSOLE".to_string()
    }

    fn send_message(&self, message: &str) {
        println!("{}", message);
    }

    fn is_console(&self) -> bool {
        true
    }

    fn locale(&self) -> String {
        "en_us".to_string()
    }

    fn player_uuid(&self) -> Option<uuid::Uuid> {
        None
    }

    fn has_permission(&self, _permission: &str) -> bool {
        true
    }
}

impl crate::command::GeyserCommandSource for StubLogger {
    fn connection(&self) -> Option<std::sync::Arc<crate::session::GeyserSession>> {
        None
    }
}
