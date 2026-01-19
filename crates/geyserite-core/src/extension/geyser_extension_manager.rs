//! Geyser extension manager
//!
//! Ported from: org/geysermc/geyser/extension/GeyserExtensionManager.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/extension/GeyserExtensionManager.java

use crate::extension::GeyserExtensionLoader;
use std::collections::HashMap;

/// Manages Geyser extensions - loading, enabling, and disabling
pub struct GeyserExtensionManager {
    extension_loader: GeyserExtensionLoader,
    extensions: HashMap<String, Box<dyn std::any::Any>>, // TODO: Use proper Extension trait
}

impl GeyserExtensionManager {
    pub fn new() -> Self {
        Self {
            extension_loader: GeyserExtensionLoader::new(),
            extensions: HashMap::new(),
        }
    }

    /// Initializes the extension system - loads and enables all extensions
    pub fn init(&mut self) {
        tracing::info!("Loading extensions...");

        // TODO: Implement extension loading
        // - Load all extensions using extensionLoader
        // - Enable all loaded extensions

        self.load_all_extensions();
        self.enable_extensions();

        tracing::info!("Loaded {} extensions", self.extensions.len());
    }

    /// Gets an extension by its ID
    pub fn extension(&self, id: &str) -> Option<&Box<dyn std::any::Any>> {
        self.extensions.get(id)
    }

    /// Enables an extension
    pub fn enable(&mut self, extension_id: &str) {
        // TODO: Implement extension enabling
        // - Check if extension is already enabled
        // - Call enableExtension
        // - Register with event bus
        tracing::debug!("Enabling extension: {}", extension_id);
    }

    /// Disables an extension
    pub fn disable(&mut self, extension_id: &str) {
        // TODO: Implement extension disabling
        // - Check if extension is enabled
        // - Unregister from event bus
        // - Call disableExtension
        tracing::debug!("Disabling extension: {}", extension_id);
    }

    /// Enables a specific extension
    /// TODO: Call from enable_extensions when extension system is complete
    #[allow(dead_code)]
    fn enable_extension(&mut self, _extension: &mut Box<dyn std::any::Any>) {
        // TODO: Implement
        // - Set enabled flag
        // - Register with event bus
    }

    /// Enables all loaded extensions
    pub fn enable_extensions(&mut self) {
        // TODO: Iterate through extensions and enable each one
        tracing::debug!("Enabling all extensions");
    }

    /// Disables a specific extension
    /// TODO: Call from disable_extensions when extension system is complete
    #[allow(dead_code)]
    fn disable_extension(&mut self, _extension: &mut Box<dyn std::any::Any>) {
        // TODO: Implement
        // - Unregister from event bus
        // - Set enabled flag to false
    }

    /// Disables all extensions
    pub fn disable_extensions(&mut self) {
        // TODO: Iterate through extensions and disable each one
        tracing::debug!("Disabling all extensions");
    }

    /// Returns all loaded extensions
    pub fn extensions(&self) -> Vec<&Box<dyn std::any::Any>> {
        self.extensions.values().collect()
    }

    /// Returns the extension loader
    pub fn extension_loader(&self) -> &GeyserExtensionLoader {
        &self.extension_loader
    }

    /// Registers an extension
    pub fn register(&mut self, id: String, extension: Box<dyn std::any::Any>) {
        self.extensions.insert(id, extension);
    }

    /// Loads all extensions from the extensions directory
    fn load_all_extensions(&mut self) {
        // TODO: Use extension_loader to discover and load extensions
        tracing::debug!("Loading all extensions from directory");
    }
}

impl Default for GeyserExtensionManager {
    fn default() -> Self {
        Self::new()
    }
}
