//! Event fired when Java shoulder-parrot metadata creates a Bedrock entity.
//!
//! Ported from: org/geysermc/geyser/api/event/java/ServerAttachParrotsEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/8f6a9d20b/api/src/main/java/org/geysermc/geyser/api/event/java/ServerAttachParrotsEvent.java

use std::sync::Arc;

use crate::{Event, GeyserEntity, GeyserEntityDefinition, SessionSpawnEntityEvent};

/// The standalone-safe form of Java's shoulder-parrot event. The session
/// player remains session-owned, so it is identified by stable Java/Geyser IDs;
/// the spawned parrot itself is exposed through pre-spawn consumers.
pub struct ServerAttachParrotsEvent {
    player_java_id: i32,
    player_geyser_id: u64,
    variant: i32,
    right: bool,
    spawn: SessionSpawnEntityEvent,
}

impl ServerAttachParrotsEvent {
    pub fn new(
        player_java_id: i32,
        player_geyser_id: u64,
        variant: i32,
        right: bool,
        definition: Arc<dyn GeyserEntityDefinition>,
    ) -> Self {
        Self { player_java_id, player_geyser_id, variant, right, spawn: SessionSpawnEntityEvent::new(definition) }
    }
    pub fn player_java_id(&self) -> i32 { self.player_java_id }
    pub fn player_geyser_id(&self) -> u64 { self.player_geyser_id }
    pub fn variant(&self) -> i32 { self.variant }
    pub fn right(&self) -> bool { self.right }
    pub fn definition(&self) -> Option<&Arc<dyn GeyserEntityDefinition>> { self.spawn.definition() }
    pub fn set_definition(&mut self, definition: Option<Arc<dyn GeyserEntityDefinition>>) { self.spawn.set_definition(definition) }
    pub fn cancel(&mut self) { self.spawn.set_definition(None) }
    pub fn is_cancelled(&self) -> bool { self.spawn.is_cancelled() }
    pub fn pre_spawn_consumer<F>(&mut self, consumer: F)
    where F: Fn(&dyn GeyserEntity) + Send + Sync + 'static {
        self.spawn.pre_spawn_consumer(consumer);
    }
    pub fn invoke_pre_spawn_consumers(&self, entity: &dyn GeyserEntity) {
        self.spawn.invoke_pre_spawn_consumers(entity);
    }
}

impl Event for ServerAttachParrotsEvent {
    fn is_cancelled(&self) -> bool {
        self.spawn.is_cancelled()
    }
}
