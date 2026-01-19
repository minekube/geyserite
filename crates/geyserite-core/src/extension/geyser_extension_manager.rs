//! Geyser extension manager implementation
//!
//! Ported from: org/geysermc/geyser/extension/GeyserExtensionManager.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/extension/GeyserExtensionManager.java

use std::collections::HashMap;
use std::path::Path;

use super::description::ExtensionDescription;
use super::geyser_extension_loader::GeyserExtensionLoader;
use super::manager::ExtensionManager;

/// Manages Geyser extensions - loading, enabling, and disabling
///
/// Ported from: org/geysermc/geyser/extension/GeyserExtensionManager.java
pub struct GeyserExtensionManager {
    /// The extension loader
    extension_loader: GeyserExtensionLoader,
    /// Registered extension descriptions by ID
    extensions: HashMap<String, ExtensionDescription>,
    /// Enabled state by extension ID
    enabled_state: HashMap<String, bool>,
}

impl GeyserExtensionManager {
    /// Create a new extension manager with the given config folder
    pub fn new(config_folder: &Path) -> Self {
        Self {
            extension_loader: GeyserExtensionLoader::with_config_folder(config_folder),
            extensions: HashMap::new(),
            enabled_state: HashMap::new(),
        }
    }

    /// Create a new extension manager with the default extensions directory
    pub fn with_default_directory() -> Self {
        Self {
            extension_loader: GeyserExtensionLoader::default(),
            extensions: HashMap::new(),
            enabled_state: HashMap::new(),
        }
    }

    /// Initializes the extension system - loads and enables all extensions
    pub fn init(&mut self) {
        tracing::info!("Loading extensions...");

        // Load all extensions using the loader
        let (loaded, errors) = self.extension_loader.load_all_extensions();

        if !errors.is_empty() {
            for error in &errors {
                tracing::error!("Extension loading error: {}", error);
            }
        }

        // Register all loaded extensions
        for (id, description) in loaded {
            self.register_extension(id, description);
        }

        // Enable all loaded extensions
        self.enable_extensions();

        tracing::info!("Loaded {} extensions", self.extensions.len());
    }

    /// Enables an extension by ID
    pub fn enable_extension(&mut self, extension_id: &str) {
        if self.enabled_state.get(extension_id).copied().unwrap_or(false) {
            return; // Already enabled
        }

        if let Some(description) = self.extensions.get(extension_id) {
            self.enabled_state.insert(extension_id.to_string(), true);
            self.extension_loader.set_enabled(extension_id, true);
            tracing::info!("Enabled extension: {}", description.name());
        }
    }

    /// Enables all loaded extensions
    pub fn enable_extensions(&mut self) {
        let extension_ids: Vec<String> = self.extensions.keys().cloned().collect();
        for id in extension_ids {
            self.enable_extension(&id);
        }
    }

    /// Disables an extension by ID
    pub fn disable_extension(&mut self, extension_id: &str) {
        if !self.enabled_state.get(extension_id).copied().unwrap_or(false) {
            return; // Already disabled
        }

        if let Some(description) = self.extensions.get(extension_id) {
            self.enabled_state.insert(extension_id.to_string(), false);
            self.extension_loader.set_enabled(extension_id, false);
            tracing::info!("Disabled extension: {}", description.name());
        }
    }

    /// Disables all extensions
    pub fn disable_extensions(&mut self) {
        let extension_ids: Vec<String> = self.extensions.keys().cloned().collect();
        for id in extension_ids {
            self.disable_extension(&id);
        }
    }

    /// Returns the extension loader
    pub fn extension_loader(&self) -> &GeyserExtensionLoader {
        &self.extension_loader
    }

    /// Check if an extension is enabled
    pub fn is_enabled(&self, extension_id: &str) -> bool {
        self.enabled_state.get(extension_id).copied().unwrap_or(false)
    }
}

impl ExtensionManager for GeyserExtensionManager {
    fn extension(&self, id: &str) -> Option<&ExtensionDescription> {
        self.extensions.get(id)
    }

    fn enable(&mut self, id: &str) {
        self.enable_extension(id);
    }

    fn disable(&mut self, id: &str) {
        self.disable_extension(id);
    }

    fn extensions(&self) -> Vec<&ExtensionDescription> {
        self.extensions.values().collect()
    }

    fn register_extension(&mut self, id: String, description: ExtensionDescription) {
        tracing::debug!("Registered extension: {} ({})", description.name(), id);
        self.extensions.insert(id.clone(), description);
        self.enabled_state.insert(id, false);
    }

    fn unregister_extension(&mut self, id: &str) -> Option<ExtensionDescription> {
        self.enabled_state.remove(id);
        self.extensions.remove(id)
    }

    fn extension_count(&self) -> usize {
        self.extensions.len()
    }
}

impl Default for GeyserExtensionManager {
    fn default() -> Self {
        Self::with_default_directory()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_extension_manager_new() {
        let dir = tempdir().unwrap();
        let manager = GeyserExtensionManager::new(dir.path());
        assert_eq!(manager.extension_count(), 0);
    }

    #[test]
    fn test_register_extension() {
        let mut manager = GeyserExtensionManager::with_default_directory();
        let desc = ExtensionDescription::new("test-ext", "1.0.0", "Test-Extension");

        manager.register_extension("test-ext".to_string(), desc);
        assert_eq!(manager.extension_count(), 1);
        assert!(manager.extension("test-ext").is_some());
    }

    #[test]
    fn test_enable_disable() {
        let mut manager = GeyserExtensionManager::with_default_directory();
        let desc = ExtensionDescription::new("test-ext", "1.0.0", "Test-Extension");

        manager.register_extension("test-ext".to_string(), desc);

        assert!(!manager.is_enabled("test-ext"));

        manager.enable("test-ext");
        assert!(manager.is_enabled("test-ext"));

        manager.disable("test-ext");
        assert!(!manager.is_enabled("test-ext"));
    }
}
