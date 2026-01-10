//! Event registrar implementation
//!
//! Ported from: org/geysermc/geyser/event/GeyserEventRegistrar.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/event/GeyserEventRegistrar.java

use std::fmt;
use std::sync::Arc;
use geyserite_api::event::{Event, EventRegistrar};

/// Event registrar for Geyser
///
/// Wraps an owner object and implements the EventRegistrar trait.
#[derive(Clone)]
pub struct GeyserEventRegistrar {
    /// The owner of this registrar
    owner: Arc<dyn std::any::Any + Send + Sync>,
}

impl GeyserEventRegistrar {
    /// Create a new event registrar with the given owner
    pub fn new<T: std::any::Any + Send + Sync + 'static>(owner: T) -> Self {
        Self {
            owner: Arc::new(owner),
        }
    }

    /// Get the owner of this registrar
    pub fn owner(&self) -> &Arc<dyn std::any::Any + Send + Sync> {
        &self.owner
    }
}

impl EventRegistrar for GeyserEventRegistrar {
    fn subscribe<E: Event, F>(&self, _handler: F)
    where
        F: Fn(&E) + Send + Sync + 'static,
    {
        // TODO: Implement event subscription when EventBus is implemented
        // For now, this is a stub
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
        let registrar = GeyserEventRegistrar::new(owner.clone());

        // Verify that the registrar was created
        assert!(registrar.owner().is::<String>());

        // Test display
        let display = format!("{}", registrar);
        assert!(display.contains("GeyserEventRegistrar"));
    }

    #[test]
    fn test_debug_format() {
        let registrar = GeyserEventRegistrar::new("test");
        let debug = format!("{:?}", registrar);
        assert!(debug.contains("GeyserEventRegistrar"));
    }
}
