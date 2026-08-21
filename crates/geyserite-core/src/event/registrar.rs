//! Event registrar implementation
//!
//! Ported from: org/geysermc/geyser/event/GeyserEventRegistrar.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/event/GeyserEventRegistrar.java
//!
//! In Java, GeyserEventRegistrar is a simple record that holds an owner object.
//! The actual subscription logic happens through the GeyserEventBus.
//! In Rust, this pattern is implemented by having the registrar hold a reference
//! to the event bus and delegating subscription calls to it.

use super::GeyserEventBus;
use geyserite_api::event::{Event, EventRegistrar};
use std::fmt;
use std::sync::Arc;

/// Event registrar for Geyser
///
/// Wraps an owner object and provides event registration capabilities.
/// The owner is used to track which component registered which event handlers,
/// enabling bulk unregistration when the owner is disabled.
///
/// Ported from Java record: `GeyserEventRegistrar(Object owner)`
#[derive(Clone)]
pub struct GeyserEventRegistrar {
    /// The owner of this registrar (typically an extension or Geyser itself)
    owner: Arc<dyn std::any::Any + Send + Sync>,
    /// Reference to the event bus for subscribing to events
    event_bus: Arc<GeyserEventBus>,
}

impl GeyserEventRegistrar {
    /// Create a new event registrar with the given owner and event bus
    pub fn new<T: std::any::Any + Send + Sync + 'static>(
        owner: T,
        event_bus: Arc<GeyserEventBus>,
    ) -> Self {
        Self {
            owner: Arc::new(owner),
            event_bus,
        }
    }

    /// Get the owner of this registrar
    pub fn owner(&self) -> &Arc<dyn std::any::Any + Send + Sync> {
        &self.owner
    }

    /// Get a reference to the event bus
    pub fn event_bus(&self) -> &Arc<GeyserEventBus> {
        &self.event_bus
    }
}

impl EventRegistrar for GeyserEventRegistrar {
    fn subscribe<E: Event, F>(&self, handler: F)
    where
        F: Fn(&mut E) + Send + Sync + 'static,
    {
        // Delegate to the event bus for actual subscription
        self.event_bus.subscribe(handler);
    }
}

impl fmt::Debug for GeyserEventRegistrar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GeyserEventRegistrar")
            .field("owner", &"<owner>")
            .finish()
    }
}

impl fmt::Display for GeyserEventRegistrar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "GeyserEventRegistrar{{owner=<owner>}}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_geyser_event_registrar() {
        let owner = "test_owner".to_string();
        let event_bus = Arc::new(GeyserEventBus::new());
        let registrar = GeyserEventRegistrar::new(owner.clone(), event_bus);

        // Verify that the registrar was created
        assert!(registrar.owner().is::<String>());

        // Test display
        let display = format!("{}", registrar);
        assert!(display.contains("GeyserEventRegistrar"));
    }

    #[test]
    fn test_debug_format() {
        let event_bus = Arc::new(GeyserEventBus::new());
        let registrar = GeyserEventRegistrar::new("test", event_bus);
        let debug = format!("{:?}", registrar);
        assert!(debug.contains("GeyserEventRegistrar"));
    }
}
