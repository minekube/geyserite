//! Geyser load resource packs event (deprecated - use GeyserDefineResourcePacksEvent)
//!
//! Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserLoadResourcePacksEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/lifecycle/GeyserLoadResourcePacksEvent.java

use std::path::PathBuf;

/// Geyser load resource packs event (deprecated)
///
/// Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserLoadResourcePacksEvent.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/lifecycle/GeyserLoadResourcePacksEvent.java
#[deprecated(note = "Use GeyserDefineResourcePacksEvent instead")]
#[derive(Debug, Clone)]
pub struct GeyserLoadResourcePacksEvent {
    #[deprecated(note = "Use GeyserDefineResourcePacksEvent instead")]
    pub resource_packs: Vec<PathBuf>,
}

#[allow(deprecated)]
impl GeyserLoadResourcePacksEvent {
    pub fn new(resource_packs: Vec<PathBuf>) -> Self {
        Self { resource_packs }
    }

    pub fn resource_packs(&self) -> &[PathBuf] {
        &self.resource_packs
    }

    pub fn resource_packs_mut(&mut self) -> &mut Vec<PathBuf> {
        &mut self.resource_packs
    }
}

#[allow(deprecated)]
impl crate::event::Event for GeyserLoadResourcePacksEvent {}
