//! Geyser shutdown event
//!
//! Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserShutdownEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/lifecycle/GeyserShutdownEvent.java

use geyserite_api::event::Event;
use std::sync::Arc;

/// Called when Geyser is shutting down
#[derive(Debug, Clone)]
pub struct GeyserShutdownEvent {
    /// Extension manager reference
    pub extension_manager: Arc<dyn std::any::Any + Send + Sync>,
    /// Event bus reference
    pub event_bus: Arc<dyn std::any::Any + Send + Sync>,
}

impl GeyserShutdownEvent {
    /// Create a new shutdown event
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

impl Event for GeyserShutdownEvent {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_shutdown_event() {
        let ext_mgr = Arc::new("extension_manager".to_string());
        let evt_bus = Arc::new("event_bus".to_string());
        let event = GeyserShutdownEvent::new(ext_mgr.clone(), evt_bus.clone());

        assert!(event.extension_manager.is::<String>());
        assert!(event.event_bus.is::<String>());
    }
}
