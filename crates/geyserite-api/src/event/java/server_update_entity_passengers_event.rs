//! Events fired when Java updates a vehicle's passenger list.
//!
//! Ported from: org/geysermc/geyser/api/event/java/ServerUpdateEntityPassengersEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/8f6a9d20b/api/src/main/java/org/geysermc/geyser/api/event/java/ServerUpdateEntityPassengersEvent.java

use std::sync::Arc;

use crate::{Event, GeyserConnection, GeyserEntity};

/// Common vehicle view for a passenger-list update.
pub trait ServerUpdateEntityPassengersEvent: Event {
    /// The player who sees both entities
    fn connection(&self) -> &dyn GeyserConnection;

    fn vehicle(&self) -> &Arc<dyn GeyserEntity>;
}

/// Fired after a passenger is mounted to a vehicle.
pub struct ServerMountEntityEvent {
    connection: Box<dyn GeyserConnection>,
    vehicle: Arc<dyn GeyserEntity>,
    added_passenger: Arc<dyn GeyserEntity>,
}

impl ServerMountEntityEvent {
    pub fn new(
        connection: Box<dyn GeyserConnection>,
        vehicle: Arc<dyn GeyserEntity>,
        added_passenger: Arc<dyn GeyserEntity>,
    ) -> Self {
        Self { connection, vehicle, added_passenger }
    }

    pub fn added_passenger(&self) -> &Arc<dyn GeyserEntity> {
        &self.added_passenger
    }
}

impl Event for ServerMountEntityEvent {}
impl ServerUpdateEntityPassengersEvent for ServerMountEntityEvent {
    fn connection(&self) -> &dyn GeyserConnection {
        &*self.connection
    }

    fn vehicle(&self) -> &Arc<dyn GeyserEntity> {
        &self.vehicle
    }
}

/// Fired after a passenger is dismounted from a vehicle.
pub struct ServerDismountEntityEvent {
    connection: Box<dyn GeyserConnection>,
    vehicle: Arc<dyn GeyserEntity>,
    removed_passenger: Arc<dyn GeyserEntity>,
}

impl ServerDismountEntityEvent {
    pub fn new(
        connection: Box<dyn GeyserConnection>,
        vehicle: Arc<dyn GeyserEntity>,
        removed_passenger: Arc<dyn GeyserEntity>,
    ) -> Self {
        Self { connection, vehicle, removed_passenger }
    }

    pub fn removed_passenger(&self) -> &Arc<dyn GeyserEntity> {
        &self.removed_passenger
    }
}

impl Event for ServerDismountEntityEvent {}
impl ServerUpdateEntityPassengersEvent for ServerDismountEntityEvent {
    fn connection(&self) -> &dyn GeyserConnection {
        &*self.connection
    }

    fn vehicle(&self) -> &Arc<dyn GeyserEntity> {
        &self.vehicle
    }
}
