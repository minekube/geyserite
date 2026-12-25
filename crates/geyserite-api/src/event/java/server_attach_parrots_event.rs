//! Event fired when a parrot sits down on the shoulder of a player
//!
//! Ported from: org/geysermc/geyser/api/event/java/ServerAttachParrotsEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/8f6a9d20b/api/src/main/java/org/geysermc/geyser/api/event/java/ServerAttachParrotsEvent.java

use std::sync::Arc;

use crate::event::bedrock::session_spawn_entity_event::spawn_event;
use crate::{GeyserConnection, GeyserEntityDefinition, GeyserPlayerEntity, SessionSpawnEntityEvent};

/// On Java the parrot is a part of the player, on Bedrock an entity that is spawned.
pub struct ServerAttachParrotsEvent {
    player: Arc<dyn GeyserPlayerEntity>,
    variant: i32,
    right: bool,
    spawn: SessionSpawnEntityEvent,
}

impl ServerAttachParrotsEvent {
    pub fn new(
        connection: Box<dyn GeyserConnection>,
        player: Arc<dyn GeyserPlayerEntity>,
        variant: i32,
        right: bool,
        definition: Arc<dyn GeyserEntityDefinition>,
    ) -> Self {
        Self { player, variant, right, spawn: SessionSpawnEntityEvent::new(connection, definition) }
    }

    /// The player the parrot sits on
    pub fn player(&self) -> &Arc<dyn GeyserPlayerEntity> {
        &self.player
    }

    /// The color of the parrot
    pub fn variant(&self) -> i32 {
        self.variant
    }

    /// Whether it is the right shoulder, and not the left one
    pub fn right(&self) -> bool {
        self.right
    }
}

spawn_event!(ServerAttachParrotsEvent);
