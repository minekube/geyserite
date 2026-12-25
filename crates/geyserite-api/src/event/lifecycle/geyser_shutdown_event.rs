//! Geyser shutdown event
//!
//! Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserShutdownEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/lifecycle/GeyserShutdownEvent.java

use crate::Event;

/// Geyser shutdown event
///
/// Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserShutdownEvent.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/lifecycle/GeyserShutdownEvent.java
#[derive(Debug, Clone)]
pub struct GeyserShutdownEvent;

impl GeyserShutdownEvent {
    pub fn new() -> Self {
        Self
    }
}

impl Default for GeyserShutdownEvent {
    fn default() -> Self {
        Self::new()
    }
}

impl Event for GeyserShutdownEvent {}
