//! Lets extensions choose how waypoints look on the locator bar of a player
//!
//! Ported from: org/geysermc/geyser/api/event/connection/SessionDefineCustomWaypointsEvent.java
//! Ported from: org/geysermc/geyser/api/waypoint/CustomWaypointStyleRegisterException.java

use std::collections::hash_map::Entry;
use std::collections::HashMap;
use std::sync::Arc;

use thiserror::Error;

use crate::connection::GeyserConnection;
use crate::event::connection::ConnectionEvent;
use crate::event::Event;
use crate::{CustomWaypointStyle, Identifier};

/// Called once for each connection, before the player logs in
pub struct SessionDefineCustomWaypointsEvent {
    connection_event: ConnectionEvent,
    styles: HashMap<Identifier, Arc<dyn CustomWaypointStyle>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("Not registering waypoint style with identifier {0} as it was already registered")]
pub struct CustomWaypointStyleRegisterError(pub Identifier);

impl SessionDefineCustomWaypointsEvent {
    /// `styles` are the ones that all players have
    pub fn new(
        connection: Box<dyn GeyserConnection>,
        styles: HashMap<Identifier, Arc<dyn CustomWaypointStyle>>,
    ) -> Self {
        Self { connection_event: ConnectionEvent::new(connection), styles }
    }

    pub fn connection(&self) -> &dyn GeyserConnection {
        self.connection_event.connection()
    }

    /// The styles that are registered already
    pub fn custom_waypoint_styles(&self) -> &HashMap<Identifier, Arc<dyn CustomWaypointStyle>> {
        &self.styles
    }

    /// Uses a style for all waypoints that have this style on Java. Those of vanilla, like
    /// `minecraft:default`, can be replaced too.
    pub fn register(
        &mut self,
        identifier: Identifier,
        style: Arc<dyn CustomWaypointStyle>,
    ) -> Result<(), CustomWaypointStyleRegisterError> {
        match self.styles.entry(identifier) {
            Entry::Occupied(entry) => Err(CustomWaypointStyleRegisterError(entry.key().clone())),
            Entry::Vacant(entry) => {
                entry.insert(style);
                Ok(())
            }
        }
    }

    pub fn into_styles(self) -> HashMap<Identifier, Arc<dyn CustomWaypointStyle>> {
        self.styles
    }
}

impl Event for SessionDefineCustomWaypointsEvent {}
