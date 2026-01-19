//! Extension event subscriber
//!
//! This module provides event subscription functionality for extensions.
//! In Java, event subscription is handled by GeyserEventSubscriber which extends
//! OwnedSubscriberImpl from the Events library. The subscriber tracks the owner
//! (extension), event class, handler, and post-order priority.
//!
//! See also: GeyserExtensionEventBus which wraps the main event bus for extensions.
//!
//! Ported from: org/geysermc/geyser/event/GeyserEventSubscriber.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/event/GeyserEventSubscriber.java

use std::sync::Arc;

/// Event subscriber trait for handling events
///
/// This trait defines the callback interface for event handlers.
pub trait EventSubscriber<T: Send + Sync>: Send + Sync {
    /// Called when an event is fired
    fn on_event(&self, event: &T);
}

/// Extension event subscriber that tracks the owning extension
///
/// Wraps an event subscriber with a reference to the extension that registered it.
/// This enables bulk unregistration when an extension is disabled.
pub struct ExtensionEventSubscriber<T: Send + Sync> {
    /// The extension that owns this subscription
    pub extension: Arc<dyn std::any::Any + Send + Sync>,
    /// The actual event handler
    pub subscriber: Box<dyn EventSubscriber<T>>,
}

impl<T: Send + Sync> ExtensionEventSubscriber<T> {
    /// Create a new extension event subscriber
    pub fn new(
        extension: Arc<dyn std::any::Any + Send + Sync>,
        subscriber: Box<dyn EventSubscriber<T>>,
    ) -> Self {
        Self {
            extension,
            subscriber,
        }
    }

    /// Call the subscriber's event handler
    pub fn handle(&self, event: &T) {
        self.subscriber.on_event(event);
    }
}
