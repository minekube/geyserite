//! Extension container that wraps extension instances with their metadata
//!
//! Ported from: org/geysermc/geyser/extension/GeyserExtensionContainer.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/extension/GeyserExtensionContainer.java

use std::path::PathBuf;
use std::sync::Arc;

use super::description::ExtensionDescription;
use super::event_bus::ExtensionEventBus;
use super::logger::ExtensionLogger;
use super::traits::Extension;

/// Container that wraps an extension with its metadata and runtime state
///
/// Ported from: org/geysermc/geyser/extension/GeyserExtensionContainer.java
pub struct GeyserExtensionContainer {
    /// The extension instance
    extension: Box<dyn Extension>,
    /// The extension's data folder
    data_folder: PathBuf,
    /// The extension description
    description: ExtensionDescription,
    /// The extension logger
    logger: ExtensionLogger,
    /// The extension event bus
    event_bus: Arc<ExtensionEventBus>,
    /// Whether the extension is enabled
    pub enabled: bool,
}

impl GeyserExtensionContainer {
    /// Create a new extension container
    pub fn new(
        extension: Box<dyn Extension>,
        data_folder: PathBuf,
        description: ExtensionDescription,
        logger: ExtensionLogger,
        event_bus: Arc<ExtensionEventBus>,
    ) -> Self {
        Self {
            extension,
            data_folder,
            description,
            logger,
            event_bus,
            enabled: false,
        }
    }

    /// Get the extension instance
    pub fn extension(&self) -> &dyn Extension {
        self.extension.as_ref()
    }

    /// Get a mutable reference to the extension instance
    pub fn extension_mut(&mut self) -> &mut dyn Extension {
        self.extension.as_mut()
    }

    /// Get the data folder
    pub fn data_folder(&self) -> &PathBuf {
        &self.data_folder
    }

    /// Get the extension description
    pub fn description(&self) -> &ExtensionDescription {
        &self.description
    }

    /// Get the extension logger
    pub fn logger(&self) -> &ExtensionLogger {
        &self.logger
    }

    /// Get the extension event bus
    pub fn event_bus(&self) -> &Arc<ExtensionEventBus> {
        &self.event_bus
    }

    /// Check if the extension is enabled
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Set the extension enabled state
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extension::traits::ExtensionManagerRef;

    struct TestExtension {
        enabled: bool,
        data_folder: PathBuf,
        description: ExtensionDescription,
        logger: ExtensionLogger,
        event_bus: Arc<ExtensionEventBus>,
    }

    impl Extension for TestExtension {
        fn is_enabled(&self) -> bool {
            self.enabled
        }

        fn set_enabled(&mut self, enabled: bool) {
            self.enabled = enabled;
        }

        fn data_folder(&self) -> PathBuf {
            self.data_folder.clone()
        }

        fn event_bus(&self) -> Arc<ExtensionEventBus> {
            self.event_bus.clone()
        }

        fn extension_manager(&self) -> Arc<dyn ExtensionManagerRef> {
            struct DummyManager;
            impl ExtensionManagerRef for DummyManager {
                fn extension_loader(
                    &self,
                ) -> Option<Arc<dyn crate::extension::loader::ExtensionLoader>> {
                    None
                }
            }
            Arc::new(DummyManager)
        }

        fn description(&self) -> &ExtensionDescription {
            &self.description
        }

        fn logger(&self) -> &ExtensionLogger {
            &self.logger
        }
    }

    #[test]
    fn test_container() {
        let desc = ExtensionDescription::new("test", "1.0.0", "Test");
        let logger = ExtensionLogger::new("test");
        let event_bus = Arc::new(ExtensionEventBus::new());
        let data_folder = PathBuf::from("/tmp/test");

        let ext = TestExtension {
            enabled: false,
            data_folder: data_folder.clone(),
            description: desc.clone(),
            logger: logger.clone(),
            event_bus: event_bus.clone(),
        };

        let container = GeyserExtensionContainer::new(
            Box::new(ext),
            data_folder.clone(),
            desc,
            logger,
            event_bus,
        );

        assert!(!container.is_enabled());
        assert_eq!(container.data_folder(), &data_folder);
        assert_eq!(container.description().id(), "test");
    }
}
