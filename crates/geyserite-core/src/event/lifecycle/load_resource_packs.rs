//! Geyser load resource packs event (deprecated)
//!
//! Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserLoadResourcePacksEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/lifecycle/GeyserLoadResourcePacksEvent.java

use geyserite_api::event::Event;
use std::path::PathBuf;

/// Called on Geyser's startup when looking for resource packs
///
/// **Deprecated:** Use GeyserDefineResourcePacksEvent instead
#[deprecated(note = "Use GeyserDefineResourcePacksEvent instead")]
#[derive(Debug, Clone)]
pub struct GeyserLoadResourcePacksEvent {
    /// List of resource pack paths
    #[deprecated(note = "Use GeyserDefineResourcePacksEvent instead")]
    pub resource_packs: Vec<PathBuf>,
}

#[allow(deprecated)]
impl GeyserLoadResourcePacksEvent {
    /// Create a new load resource packs event
    pub fn new(resource_packs: Vec<PathBuf>) -> Self {
        Self { resource_packs }
    }
}

#[allow(deprecated)]
impl Event for GeyserLoadResourcePacksEvent {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(deprecated)]
    fn test_load_resource_packs_event() {
        let packs = vec![
            PathBuf::from("/path/to/pack1.zip"),
            PathBuf::from("/path/to/pack2.zip"),
        ];
        let event = GeyserLoadResourcePacksEvent::new(packs.clone());

        assert_eq!(event.resource_packs.len(), 2);
        assert_eq!(event.resource_packs[0], PathBuf::from("/path/to/pack1.zip"));
        assert_eq!(event.resource_packs[1], PathBuf::from("/path/to/pack2.zip"));
    }

    #[test]
    #[allow(deprecated)]
    fn test_empty_resource_packs() {
        let event = GeyserLoadResourcePacksEvent::new(vec![]);
        assert!(event.resource_packs.is_empty());
    }
}
