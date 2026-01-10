//! Geyser initialization events
//!
//! Ported from:
//! - org/geysermc/geyser/api/event/lifecycle/GeyserPreInitializeEvent.java
//! - org/geysermc/geyser/api/event/lifecycle/GeyserPostInitializeEvent.java
//!
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/event/lifecycle

use geyserite_api::event::Event;
use std::sync::Arc;

/// Called when Geyser is starting to initialize
#[derive(Debug, Clone)]
pub struct GeyserPreInitializeEvent {
    /// Extension manager reference
    pub extension_manager: Arc<dyn std::any::Any + Send + Sync>,
    /// Event bus reference
    pub event_bus: Arc<dyn std::any::Any + Send + Sync>,
}

impl GeyserPreInitializeEvent {
    /// Create a new pre-initialize event
    pub fn new(
        extension_manager: Arc<dyn std::any::Any + Send + Sync>,
        event_bus: Arc<dyn std::any::Any + Send + Sync>,
    ) -> Self {
        Self {
            extension_manager,
            event_bus,
        }
    }
}

impl Event for GeyserPreInitializeEvent {}

/// Called when Geyser has completed initializing
#[derive(Debug, Clone)]
pub struct GeyserPostInitializeEvent {
    /// Extension manager reference
    pub extension_manager: Arc<dyn std::any::Any + Send + Sync>,
    /// Event bus reference
    pub event_bus: Arc<dyn std::any::Any + Send + Sync>,
}

impl GeyserPostInitializeEvent {
    /// Create a new post-initialize event
    pub fn new(
        extension_manager: Arc<dyn std::any::Any + Send + Sync>,
        event_bus: Arc<dyn std::any::Any + Send + Sync>,
    ) -> Self {
        Self {
            extension_manager,
            event_bus,
        }
    }
}

impl Event for GeyserPostInitializeEvent {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pre_initialize_event() {
        let ext_mgr = Arc::new("extension_manager".to_string());
        let evt_bus = Arc::new("event_bus".to_string());
        let event = GeyserPreInitializeEvent::new(ext_mgr.clone(), evt_bus.clone());

        assert!(event.extension_manager.is::<String>());
        assert!(event.event_bus.is::<String>());
    }

    #[test]
    fn test_post_initialize_event() {
        let ext_mgr = Arc::new("extension_manager".to_string());
        let evt_bus = Arc::new("event_bus".to_string());
        let event = GeyserPostInitializeEvent::new(ext_mgr.clone(), evt_bus.clone());

        assert!(event.extension_manager.is::<String>());
        assert!(event.event_bus.is::<String>());
    }
}
