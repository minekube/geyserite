//! Event fired when the Java server spawns an entity that is not a player
//!
//! Ported from: org/geysermc/geyser/api/event/java/ServerSpawnEntityEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/8f6a9d20b/api/src/main/java/org/geysermc/geyser/api/event/java/ServerSpawnEntityEvent.java

use std::sync::Arc;

use uuid::Uuid;

use crate::event::bedrock::session_spawn_entity_event::spawn_event;
use crate::{GeyserConnection, GeyserEntityDefinition, JavaEntityType, SessionSpawnEntityEvent};

/// Fired before the client knows the entity. It can be shown as another one, or not at all.
pub struct ServerSpawnEntityEvent {
    entity_id: i32,
    uuid: Uuid,
    entity_type: &'static dyn JavaEntityType,
    spawn: SessionSpawnEntityEvent,
}

impl ServerSpawnEntityEvent {
    pub fn new(
        connection: Box<dyn GeyserConnection>,
        entity_id: i32,
        uuid: Uuid,
        entity_type: &'static dyn JavaEntityType,
        definition: Arc<dyn GeyserEntityDefinition>,
    ) -> Self {
        Self { entity_id, uuid, entity_type, spawn: SessionSpawnEntityEvent::new(connection, definition) }
    }

    /// The id on the Java server, which [`EntityData::by_java_id`](crate::EntityData::by_java_id) finds
    pub fn entity_id(&self) -> i32 {
        self.entity_id
    }

    pub fn uuid(&self) -> Uuid {
        self.uuid
    }

    /// What the entity is on the Java server
    pub fn entity_type(&self) -> &'static dyn JavaEntityType {
        self.entity_type
    }

    /// See [`SessionSpawnEntityEvent::set_definition`]. After `None`, another definition alone
    /// doesn't bring the entity back.
    pub fn set_definition(&mut self, definition: Option<Arc<dyn GeyserEntityDefinition>>) {
        if definition.is_none() {
            self.spawn.set_cancelled(true);
        }
        self.spawn.set_definition(definition);
    }
}

spawn_event!(ServerSpawnEntityEvent);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{MockConnection, MockDefinition};
    use crate::Identifier;

    struct Pig(Identifier);

    impl JavaEntityType for Pig {
        fn identifier(&self) -> &Identifier {
            &self.0
        }
        fn vanilla(&self) -> bool {
            true
        }
        fn width(&self) -> f32 {
            0.9
        }
        fn height(&self) -> f32 {
            0.9
        }
        fn default_bedrock_definition(&self) -> Option<Arc<dyn GeyserEntityDefinition>> {
            None
        }
    }

    #[test]
    fn no_definition_cancels_the_event_for_good() {
        let pig = Box::leak(Box::new(Pig(Identifier::parse("minecraft:pig").unwrap())));
        let definition = MockDefinition::shared("test:pig");
        let mut event =
            ServerSpawnEntityEvent::new(Box::new(MockConnection), 5, Uuid::nil(), pig, definition.clone());
        assert_eq!(event.entity_type().identifier().to_string(), "minecraft:pig");
        assert_eq!(event.connection().name(), "test_player");
        assert!(!event.is_cancelled());

        event.set_definition(None);
        event.set_definition(Some(definition));
        assert!(event.is_cancelled());
        event.set_cancelled(false);
        assert!(!event.is_cancelled());
    }
}
