//! Extension manager implementation
//!
//! Ported from: org/geysermc/geyser/api/extension/ExtensionManager.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/extension/ExtensionManager.java

use std::collections::HashMap;
use std::sync::Arc;

use parking_lot::RwLock;

use super::loader::ExtensionLoader;
use super::traits::Extension;

/// Manages Geyser extensions
///
/// Ported from: org/geysermc/geyser/api/extension/ExtensionManager.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/extension/ExtensionManager.java
pub struct ExtensionManager {
    /// Loaded extensions by ID
    extensions: RwLock<HashMap<String, Arc<RwLock<dyn Extension>>>>,
    /// The extension loader
    loader: Option<Arc<dyn ExtensionLoader>>,
}

impl ExtensionManager {
    /// Create a new extension manager
    pub fn new() -> Self {
        Self {
            extensions: RwLock::new(HashMap::new()),
            loader: None,
        }
    }

    /// Create a new extension manager with a loader
    pub fn with_loader(loader: Arc<dyn ExtensionLoader>) -> Self {
        Self {
            extensions: RwLock::new(HashMap::new()),
            loader: Some(loader),
        }
    }

    /// Gets an extension by the given ID
    pub fn extension(&self, id: &str) -> Option<Arc<RwLock<dyn Extension>>> {
        self.extensions.read().get(id).cloned()
    }

    /// Enables the given extension
    pub fn enable(&self, id: &str) {
        if let Some(ext) = self.extension(id) {
            ext.write().set_enabled(true);
        }
    }

    /// Disables the given extension
    pub fn disable(&self, id: &str) {
        if let Some(ext) = self.extension(id) {
            ext.write().set_enabled(false);
        }
    }

    /// Gets all the extensions currently loaded
    pub fn extensions(&self) -> Vec<Arc<RwLock<dyn Extension>>> {
        self.extensions.read().values().cloned().collect()
    }

    /// Gets the extension loader
    pub fn extension_loader(&self) -> Option<Arc<dyn ExtensionLoader>> {
        self.loader.clone()
    }

    /// Registers an extension
    pub fn register(&self, id: impl Into<String>, extension: Arc<RwLock<dyn Extension>>) {
        self.extensions.write().insert(id.into(), extension);
    }

    /// Unregisters an extension
    pub fn unregister(&self, id: &str) -> Option<Arc<RwLock<dyn Extension>>> {
        self.extensions.write().remove(id)
    }

    /// Get the number of loaded extensions
    pub fn extension_count(&self) -> usize {
        self.extensions.read().len()
    }

    /// Load all extensions from the loader
    pub fn load_all_extensions(&self) {
        if let Some(loader) = &self.loader {
            loader.load_all_extensions(self);
        }
    }
}

impl Default for ExtensionManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extension_manager() {
        let manager = ExtensionManager::new();
        assert_eq!(manager.extension_count(), 0);
    }
}
