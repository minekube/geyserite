//! Event fired when the Java server spawns a non-player entity.
//!
//! Ported from: org/geysermc/geyser/api/event/java/ServerSpawnEntityEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/8f6a9d20b/api/src/main/java/org/geysermc/geyser/api/event/java/ServerSpawnEntityEvent.java

use std::sync::Arc;

use uuid::Uuid;

use crate::{Event, GeyserEntityDefinition, SessionSpawnEntityEvent};

/// A mutable entity-spawn selection made before a Bedrock spawn packet exists.
pub struct ServerSpawnEntityEvent {
    entity_id: i32,
    uuid: Uuid,
    java_entity_type: i32,
    spawn: SessionSpawnEntityEvent,
}

impl ServerSpawnEntityEvent {
    pub fn new(
        entity_id: i32,
        uuid: Uuid,
        java_entity_type: i32,
        definition: Arc<dyn GeyserEntityDefinition>,
    ) -> Self {
        Self {
            entity_id,
            uuid,
            java_entity_type,
            spawn: SessionSpawnEntityEvent::new(definition),
        }
    }

    pub fn entity_id(&self) -> i32 {
        self.entity_id
    }
    pub fn uuid(&self) -> Uuid {
        self.uuid
    }
    pub fn java_entity_type(&self) -> i32 {
        self.java_entity_type
    }
    pub fn definition(&self) -> Option<&Arc<dyn GeyserEntityDefinition>> {
        self.spawn.definition()
    }

    /// Replaces the Bedrock definition. The core rejects unregistered values
    /// before this event is constructed, and a `None` definition cancels spawn.
    pub fn set_definition(&mut self, definition: Option<Arc<dyn GeyserEntityDefinition>>) {
        self.spawn.set_definition(definition);
    }

    pub fn cancel(&mut self) {
        self.spawn.set_definition(None);
    }
    pub fn is_cancelled(&self) -> bool {
        self.spawn.is_cancelled()
    }

    pub fn pre_spawn_consumer<F>(&mut self, consumer: F)
    where
        F: Fn(&dyn crate::GeyserEntity) + Send + Sync + 'static,
    {
        self.spawn.pre_spawn_consumer(consumer);
    }

    /// Invoked by the standalone core after construction and before caching.
    pub fn invoke_pre_spawn_consumers(&self, entity: &dyn crate::GeyserEntity) {
        self.spawn.invoke_pre_spawn_consumers(entity);
    }
}

impl Event for ServerSpawnEntityEvent {
    fn is_cancelled(&self) -> bool {
        self.spawn.is_cancelled()
    }
}
