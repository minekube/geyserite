//! Beacon container
//!
//! Ported from: org/geysermc/geyser/inventory/BeaconContainer.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/BeaconContainer.java

use super::Container;
use crate::session::GeyserSession;
use geyserite_protocol_java::types::ContainerType;

/// Beacon container
///
/// Ported from: org/geysermc/geyser/inventory/BeaconContainer.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/BeaconContainer.java
pub struct BeaconContainer {
    container: Container,
}

impl BeaconContainer {
    pub fn new(
        session: &GeyserSession,
        title: String,
        id: i32,
        size: usize,
        container_type: ContainerType,
    ) -> Self {
        Self {
            container: Container::new(session, title, id, size, container_type),
        }
    }

    pub fn container(&self) -> &Container {
        &self.container
    }

    pub fn container_mut(&mut self) -> &mut Container {
        &mut self.container
    }
}
