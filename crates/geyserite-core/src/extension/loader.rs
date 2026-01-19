//! Extension loader trait
//!
//! Ported from: org/geysermc/geyser/api/extension/ExtensionLoader.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/extension/ExtensionLoader.java

use std::path::PathBuf;
use std::sync::Arc;

use super::description::ExtensionDescription;
use super::event_bus::ExtensionEventBus;
use super::logger::ExtensionLogger;
use super::manager::ExtensionManager;
use super::traits::Extension;

/// Loads extensions from the filesystem
///
/// Ported from: org/geysermc/geyser/api/extension/ExtensionLoader.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/extension/ExtensionLoader.java
pub trait ExtensionLoader: Send + Sync {
    /// Check if an extension is enabled
    fn is_enabled(&self, extension: &dyn Extension) -> bool;

    /// Enable or disable an extension
    fn set_enabled(&self, extension: &mut dyn Extension, enabled: bool);

    /// Get the data folder for an extension
    fn data_folder(&self, extension: &dyn Extension) -> PathBuf;

    /// Get the description for an extension
    fn description(&self, extension: &dyn Extension) -> &ExtensionDescription;

    /// Get the event bus for an extension
    fn event_bus(&self, extension: &dyn Extension) -> Arc<ExtensionEventBus>;

    /// Get the logger for an extension
    fn logger(&self, extension: &dyn Extension) -> &ExtensionLogger;

    /// Load all extensions
    fn load_all_extensions(&self, manager: &dyn ExtensionManager);
}

/// Simple extension loader that loads extensions from a directory
pub struct DirectoryExtensionLoader {
    /// The directory to load extensions from
    extensions_dir: PathBuf,
}

impl DirectoryExtensionLoader {
    /// Create a new directory extension loader
    pub fn new(extensions_dir: PathBuf) -> Self {
        Self { extensions_dir }
    }

    /// Get the extensions directory
    pub fn extensions_dir(&self) -> &PathBuf {
        &self.extensions_dir
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn test_directory_loader() {
        let loader = DirectoryExtensionLoader::new(PathBuf::from("/tmp/extensions"));
        assert_eq!(loader.extensions_dir(), Path::new("/tmp/extensions"));
    }
}
