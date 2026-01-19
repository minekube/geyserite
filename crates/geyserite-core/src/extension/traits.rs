//! Extension trait definition
//!
//! Ported from: org/geysermc/geyser/api/extension/Extension.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/extension/Extension.java

use std::path::PathBuf;
use std::sync::Arc;

use super::{ExtensionDescription, ExtensionEventBus, ExtensionLoader, ExtensionLogger};

/// Represents an extension within Geyser
///
/// Ported from: org/geysermc/geyser/api/extension/Extension.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/extension/Extension.java
pub trait Extension: Send + Sync {
    /// Gets if the extension is enabled
    fn is_enabled(&self) -> bool;

    /// Enables or disables the extension
    fn set_enabled(&mut self, enabled: bool);

    /// Gets the extension's data folder
    fn data_folder(&self) -> PathBuf;

    /// Gets the extension's event bus
    fn event_bus(&self) -> Arc<ExtensionEventBus>;

    /// Gets the extension manager
    fn extension_manager(&self) -> Arc<dyn ExtensionManagerRef>;

    /// Gets the extension's name
    fn name(&self) -> &str {
        self.description().name()
    }

    /// Gets this extension's description
    fn description(&self) -> &ExtensionDescription;

    /// Gets the root command that all of this extension's commands will stem from
    fn root_command(&self) -> &str {
        self.description().id()
    }

    /// Gets the extension's logger
    fn logger(&self) -> &ExtensionLogger;

    /// Disable the extension
    fn disable(&mut self) {
        self.set_enabled(false);
        self.event_bus().unregister_all();
    }
}

/// Trait for accessing extension manager from extension
pub trait ExtensionManagerRef: Send + Sync {
    /// Gets the extension loader
    fn extension_loader(&self) -> Option<Arc<dyn ExtensionLoader>>;
}

/// Basic extension implementation
pub struct BasicExtension {
    enabled: bool,
    data_folder: PathBuf,
    description: ExtensionDescription,
    logger: ExtensionLogger,
    event_bus: Arc<ExtensionEventBus>,
}

impl BasicExtension {
    /// Create a new basic extension
    pub fn new(
        data_folder: PathBuf,
        description: ExtensionDescription,
        logger: ExtensionLogger,
    ) -> Self {
        Self {
            enabled: false,
            data_folder,
            description,
            logger,
            event_bus: Arc::new(ExtensionEventBus::new()),
        }
    }

    /// Check if the extension is enabled
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Set the enabled state
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// Get the data folder path
    pub fn data_folder(&self) -> &PathBuf {
        &self.data_folder
    }

    /// Get the extension description
    pub fn description(&self) -> &ExtensionDescription {
        &self.description
    }

    /// Get the logger
    pub fn logger(&self) -> &ExtensionLogger {
        &self.logger
    }

    /// Get the event bus
    pub fn event_bus(&self) -> &Arc<ExtensionEventBus> {
        &self.event_bus
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extension_description() {
        let desc = ExtensionDescription::new("test", "1.0.0", "Test Extension");
        assert_eq!(desc.name(), "Test Extension");
        assert_eq!(desc.id(), "test");
        assert_eq!(desc.version(), "1.0.0");
    }
}
