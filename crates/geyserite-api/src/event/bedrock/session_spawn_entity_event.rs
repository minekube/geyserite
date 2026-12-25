//! Shared base behavior for Bedrock-visible entity spawn events.
//!
//! Ported from: org/geysermc/geyser/api/event/bedrock/SessionSpawnEntityEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/8f6a9d20b/api/src/main/java/org/geysermc/geyser/api/event/bedrock/SessionSpawnEntityEvent.java

use std::sync::Arc;

use crate::{GeyserConnection, GeyserEntity, GeyserEntityDefinition};

type PreSpawnConsumer = Box<dyn Fn(&Arc<dyn GeyserEntity>) + Send + Sync>;

/// What the events that spawn an entity have in common
pub struct SessionSpawnEntityEvent {
    connection: Box<dyn GeyserConnection>,
    definition: Option<Arc<dyn GeyserEntityDefinition>>,
    cancelled: bool,
    pre_spawn_consumers: Vec<PreSpawnConsumer>,
}

impl SessionSpawnEntityEvent {
    pub fn new(connection: Box<dyn GeyserConnection>, definition: Arc<dyn GeyserEntityDefinition>) -> Self {
        Self { connection, definition: Some(definition), cancelled: false, pre_spawn_consumers: Vec::new() }
    }

    /// The player who will see the entity
    pub fn connection(&self) -> &dyn GeyserConnection {
        &*self.connection
    }

    /// The entity of Bedrock that the client gets
    pub fn definition(&self) -> Option<&Arc<dyn GeyserEntityDefinition>> {
        self.definition.as_ref()
    }

    /// Shows the player another entity, or none at all.
    ///
    /// # Panics
    /// If the definition wasn't registered in the
    /// [`GeyserDefineEntitiesEvent`](crate::GeyserDefineEntitiesEvent), as the client doesn't know it.
    pub fn set_definition(&mut self, definition: Option<Arc<dyn GeyserEntityDefinition>>) {
        if let Some(definition) = &definition {
            assert!(definition.registered(), "{} is not registered!", definition.identifier());
        }
        self.definition = definition;
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled || self.definition.is_none()
    }

    pub fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }

    /// Gets the entity right before it is spawned, to set the values it is spawned with.
    /// [`EntityData`](crate::EntityData) doesn't find it yet. It isn't called for a cancelled event.
    pub fn pre_spawn_consumer(&mut self, consumer: impl Fn(&Arc<dyn GeyserEntity>) + Send + Sync + 'static) {
        self.pre_spawn_consumers.push(Box::new(consumer));
    }

    /// For Geyser, which has made the entity
    pub fn invoke_pre_spawn_consumers(&self, entity: &Arc<dyn GeyserEntity>) {
        for consumer in &self.pre_spawn_consumers {
            consumer(entity);
        }
    }
}

/// An event of its own has everything of [`SessionSpawnEntityEvent`], like a subclass in Java.
macro_rules! spawn_event {
    ($name:ident) => {
        impl std::ops::Deref for $name {
            type Target = $crate::SessionSpawnEntityEvent;

            fn deref(&self) -> &Self::Target {
                &self.spawn
            }
        }

        impl std::ops::DerefMut for $name {
            fn deref_mut(&mut self) -> &mut Self::Target {
                &mut self.spawn
            }
        }

        impl $crate::Event for $name {
            fn is_cancelled(&self) -> bool {
                self.spawn.is_cancelled()
            }
        }
    };
}
pub(crate) use spawn_event;

#[cfg(test)]
mod tests {
    use parking_lot::Mutex;

    use super::*;
    use crate::test_support::{MockConnection, MockDefinition, MockEntity};

    #[test]
    fn consumers_can_keep_the_entity() {
        let definition = MockDefinition::shared("test:spawn");
        let mut event = SessionSpawnEntityEvent::new(Box::new(MockConnection), definition.clone());
        let kept = Arc::new(Mutex::new(None));
        let keep = kept.clone();
        event.pre_spawn_consumer(move |entity| *keep.lock() = Some(entity.clone()));

        let entity: Arc<dyn GeyserEntity> =
            Arc::new(MockEntity { definition: Some(definition), ..Default::default() });
        event.invoke_pre_spawn_consumers(&entity);
        let kept = kept.lock().take().expect("the consumer wasn't called");
        assert_eq!(kept.definition().identifier().to_string(), "test:spawn");
    }

    #[test]
    fn without_a_definition_nothing_is_spawned() {
        let definition = MockDefinition::shared("test:spawn");
        let mut event = SessionSpawnEntityEvent::new(Box::new(MockConnection), definition.clone());
        event.set_definition(None);
        assert!(event.is_cancelled());
        event.set_definition(Some(definition));
        assert!(!event.is_cancelled());
        event.set_cancelled(true);
        assert!(event.is_cancelled());
    }
}
