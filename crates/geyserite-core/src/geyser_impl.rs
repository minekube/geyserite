//! GeyserImpl - Main implementation singleton
//!
//! Ported from: org/geysermc/geyser/GeyserImpl.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/GeyserImpl.java
//!
//! This module provides a unified API surface for accessing Geyser subsystems.
//! It delegates to `Geyser` for the actual implementations when available.

use once_cell::sync::Lazy;
use std::sync::Arc;
use crate::geyser_logger::GeyserLogger;
use crate::geyser::Geyser;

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
    ///
    /// Delegates to Geyser::instance().session_manager()
    pub fn session_manager(&self) -> &crate::session::SessionManager {
        // Delegate to Geyser - panics if Geyser not initialized
        Geyser::instance().session_manager()
    }

    /// Get the event bus
    ///
    /// Delegates to Geyser::instance().event_bus()
    pub fn event_bus(&self) -> &crate::event::GeyserEventBus {
        // Delegate to Geyser - panics if Geyser not initialized
        Geyser::instance().event_bus()
    }

    /// Get the bootstrap implementation
    ///
    /// Returns the bootstrap that was used to initialize Geyser.
    /// Note: Currently returns self as GeyserBootstrap since standalone uses Geyser::init()
    pub fn bootstrap(&self) -> &dyn geyserite_api::GeyserBootstrap {
        // Return the minimal bootstrap - standalone uses Geyser::init() directly
        &*STUB_BOOTSTRAP
    }

    /// Get the configuration
    ///
    /// Note: Returns a wrapper around the actual config from Geyser
    pub fn config(&self) -> GeyserConfigWrapper {
        GeyserConfigWrapper
    }
}

/// Wrapper type to provide GeyserConfiguration-like interface
///
/// Provides access to config through Geyser::instance()
pub struct GeyserConfigWrapper;

impl GeyserConfigWrapper {
    /// Get gameplay configuration
    pub fn gameplay(&self) -> GameplayConfigWrapper {
        GameplayConfigWrapper
    }

    /// Check if debug mode is enabled
    pub fn debug_mode(&self) -> bool {
        Geyser::try_instance()
            .map(|g| g.config().debug_mode)
            .unwrap_or(false)
    }

    /// Get advanced configuration
    pub fn advanced(&self) -> AdvancedConfigWrapper {
        AdvancedConfigWrapper
    }
}

/// Advanced configuration wrapper
pub struct AdvancedConfigWrapper;

impl AdvancedConfigWrapper {
    /// Get the resource pack URLs
    pub fn resource_pack_urls(&self) -> Vec<String> {
        Geyser::try_instance()
            .map(|g| g.config().advanced.resource_pack_urls.clone())
            .unwrap_or_default()
    }
}

/// Gameplay configuration wrapper
pub struct GameplayConfigWrapper;

impl GameplayConfigWrapper {
    /// Whether the integrated pack is enabled
    ///
    /// Reads from the actual config through Geyser::instance().
    /// Defaults to true if Geyser is not yet initialized.
    pub fn enable_integrated_pack(&self) -> bool {
        Geyser::try_instance()
            .map(|g| g.config().gameplay.enable_integrated_pack)
            .unwrap_or(true)
    }

    /// Whether custom content (items/blocks not in Bedrock) is enabled
    pub fn enable_custom_content(&self) -> bool {
        Geyser::try_instance()
            .map(|g| g.config().gameplay.enable_custom_content)
            .unwrap_or(true)
    }

    /// Whether to force resource packs on clients
    pub fn force_resource_packs(&self) -> bool {
        Geyser::try_instance()
            .map(|g| g.config().gameplay.force_resource_packs)
            .unwrap_or(true)
    }

    /// Get the server name displayed to clients
    pub fn server_name(&self) -> String {
        Geyser::try_instance()
            .map(|g| g.config().gameplay.server_name.clone())
            .unwrap_or_else(|| "Geyser".to_string())
    }
}

static CONFIG_FOLDER: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

/// Sets the folder that the caches, packs and mappings are in.
pub fn set_config_folder(folder: std::path::PathBuf) {
    let _ = CONFIG_FOLDER.set(folder);
}

/// Stub bootstrap for when full bootstrap is not yet initialized
static STUB_BOOTSTRAP: Lazy<StubBootstrap> = Lazy::new(|| StubBootstrap);

struct StubBootstrap;

impl geyserite_api::GeyserBootstrap for StubBootstrap {
    fn platform_type(&self) -> geyserite_api::PlatformType {
        geyserite_api::PlatformType::Standalone
    }

    fn data_folder(&self) -> std::path::PathBuf {
        std::path::PathBuf::from(".")
    }

    fn config_folder(&self) -> std::path::PathBuf {
        CONFIG_FOLDER.get().cloned().unwrap_or_else(|| std::path::PathBuf::from("."))
    }

    fn get_resource(&self, name: &str) -> Result<Vec<u8>, String> {
        match name {
            "GeyserIntegratedPack.mcpack" => {
                Ok(include_bytes!("../../../resources/GeyserIntegratedPack.mcpack").to_vec())
            }
            _ => Err(format!("There is no resource {name}")),
        }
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

    fn set_debug(&mut self, _: bool) {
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

    /// Matches Java: `GeyserLogger.hasPermission()` default always returns true -
    /// the console command source has all permissions.
    fn has_permission(&self, _permission: &str) -> bool {
        true
    }
}

impl crate::command::GeyserCommandSource for StubLogger {
    fn connection(&self) -> Option<std::sync::Arc<crate::session::GeyserSession>> {
        None
    }
}
