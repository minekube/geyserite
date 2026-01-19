//! Reload lifecycle events
//!
//! Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserPreReloadEvent.java
//!              org/geysermc/geyser/api/event/lifecycle/GeyserPostReloadEvent.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/event/lifecycle

use geyserite_api::event::Event;
use std::sync::Arc;

/// Pre-reload event
///
/// Called when Geyser is about to reload. Primarily aimed at extensions,
/// so they can decide on their own what to reload.
///
/// Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserPreReloadEvent.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/lifecycle/GeyserPreReloadEvent.java
#[derive(Debug, Clone)]
pub struct GeyserPreReloadEvent {
    /// Extension manager reference
    pub extension_manager: Arc<dyn std::any::Any + Send + Sync>,
    /// Event bus reference
    pub event_bus: Arc<dyn std::any::Any + Send + Sync>,
}

impl GeyserPreReloadEvent {
    /// Create a new pre-reload event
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

impl Event for GeyserPreReloadEvent {}

/// Post-reload event
///
/// Called when Geyser finished reloading and is accepting Bedrock connections again.
///
/// Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserPostReloadEvent.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/lifecycle/GeyserPostReloadEvent.java
#[derive(Debug, Clone)]
pub struct GeyserPostReloadEvent {
    /// Extension manager reference
    pub extension_manager: Arc<dyn std::any::Any + Send + Sync>,
    /// Event bus reference
    pub event_bus: Arc<dyn std::any::Any + Send + Sync>,
}

impl GeyserPostReloadEvent {
    /// Create a new post-reload event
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

impl Event for GeyserPostReloadEvent {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pre_reload_event() {
        let ext_mgr = Arc::new("extension_manager".to_string());
        let evt_bus = Arc::new("event_bus".to_string());
        let event = GeyserPreReloadEvent::new(ext_mgr.clone(), evt_bus.clone());

        assert!(event.extension_manager.is::<String>());
        assert!(event.event_bus.is::<String>());
    }

    #[test]
    fn test_post_reload_event() {
        let ext_mgr = Arc::new("extension_manager".to_string());
        let evt_bus = Arc::new("event_bus".to_string());
        let event = GeyserPostReloadEvent::new(ext_mgr.clone(), evt_bus.clone());

        assert!(event.extension_manager.is::<String>());
        assert!(event.event_bus.is::<String>());
    }
}
