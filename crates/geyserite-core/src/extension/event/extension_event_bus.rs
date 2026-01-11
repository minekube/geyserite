//! Extension event bus
//!
//! Ported from: org/geysermc/geyser/extension/event/ExtensionEventBus.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/extension/event/ExtensionEventBus.java

use std::sync::Arc;

/// Extension event bus
///
/// Ported from: org/geysermc/geyser/extension/event/ExtensionEventBus.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/extension/event/ExtensionEventBus.java
pub trait ExtensionEventBus {
    fn fire<T>(&self, event: T) where T: 'static;
    
    fn subscribe<T, F>(&self, extension: Arc<dyn std::any::Any + Send + Sync>, listener: F)
    where
        T: 'static,
        F: Fn(&T) + Send + Sync + 'static;
}
