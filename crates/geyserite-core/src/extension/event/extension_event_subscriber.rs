//! Extension event subscriber
//!
//! Ported from: org/geysermc/geyser/extension/event/ExtensionEventSubscriber.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/extension/event/ExtensionEventSubscriber.java

use crate::event::subscribe::EventSubscriber;
use std::sync::Arc;

/// Extension event subscriber
///
/// Ported from: org/geysermc/geyser/extension/event/ExtensionEventSubscriber.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/extension/event/ExtensionEventSubscriber.java
pub struct ExtensionEventSubscriber<T> {
    pub extension: Arc<dyn std::any::Any + Send + Sync>,
    pub subscriber: Box<dyn EventSubscriber<T> + Send + Sync>,
}

impl<T> ExtensionEventSubscriber<T> {
    pub fn new(
        extension: Arc<dyn std::any::Any + Send + Sync>,
        subscriber: Box<dyn EventSubscriber<T> + Send + Sync>,
    ) -> Self {
        Self {
            extension,
            subscriber,
        }
    }
}
