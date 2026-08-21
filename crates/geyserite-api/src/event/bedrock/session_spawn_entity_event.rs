//! Shared base behavior for Bedrock-visible entity spawn events.
//!
//! Ported from: org/geysermc/geyser/api/event/bedrock/SessionSpawnEntityEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/8f6a9d20b/api/src/main/java/org/geysermc/geyser/api/event/bedrock/SessionSpawnEntityEvent.java

use std::sync::Arc;

use crate::{GeyserEntity, GeyserEntityDefinition};

/// Mutable spawn selection shared by Java-server entity events.
pub struct SessionSpawnEntityEvent {
    definition: Option<Arc<dyn GeyserEntityDefinition>>,
    pre_spawn_consumers: Vec<Arc<dyn Fn(&dyn GeyserEntity) + Send + Sync>>,
}

impl SessionSpawnEntityEvent {
    pub fn new(definition: Arc<dyn GeyserEntityDefinition>) -> Self {
        Self { definition: Some(definition), pre_spawn_consumers: Vec::new() }
    }

    pub fn definition(&self) -> Option<&Arc<dyn GeyserEntityDefinition>> {
        self.definition.as_ref()
    }

    /// Replaces the representation. An unregistered definition cannot be sent
    /// to Bedrock; `None` suppresses this spawn.
    pub fn set_definition(&mut self, definition: Option<Arc<dyn GeyserEntityDefinition>>) {
        if let Some(definition) = &definition {
            assert!(definition.registered(), "entity spawn selected an unregistered definition: {}", definition.identifier());
        }
        self.definition = definition;
    }

    pub fn is_cancelled(&self) -> bool {
        self.definition.is_none()
    }

    /// Schedules a callback after the core creates the entity and before it is
    /// cached or its Bedrock spawn packet is emitted.
    pub fn pre_spawn_consumer<F>(&mut self, consumer: F)
    where
        F: Fn(&dyn GeyserEntity) + Send + Sync + 'static,
    {
        self.pre_spawn_consumers.push(Arc::new(consumer));
    }

    pub fn invoke_pre_spawn_consumers(&self, entity: &dyn GeyserEntity) {
        for consumer in &self.pre_spawn_consumers {
            consumer(entity);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::*;
    use crate::{EntityPropertyValue, Identifier, Vector3f};

    struct Definition(Identifier);

    impl GeyserEntityDefinition for Definition {
        fn identifier(&self) -> &Identifier { &self.0 }
        fn properties(&self) -> Vec<crate::EntityPropertyDescriptor> { Vec::new() }
        fn vanilla(&self) -> bool { false }
        fn registered(&self) -> bool { true }
    }

    struct Entity(Arc<dyn GeyserEntityDefinition>);

    impl GeyserEntity for Entity {
        fn java_id(&self) -> i32 { 1 }
        fn geyser_id(&self) -> u64 { 2 }
        fn uuid(&self) -> uuid::Uuid { uuid::Uuid::nil() }
        fn definition(&self) -> Arc<dyn GeyserEntityDefinition> { self.0.clone() }
        fn position(&self) -> Vector3f { Vector3f::ZERO }
        fn update_property(
            &self,
            _: &Identifier,
            _: Option<EntityPropertyValue>,
        ) -> Result<(), String> { Ok(()) }
    }

    #[test]
    fn callbacks_run_before_the_core_emits_the_spawn() {
        let definition: Arc<dyn GeyserEntityDefinition> =
            Arc::new(Definition(Identifier::parse("test:spawn").unwrap()));
        let mut event = SessionSpawnEntityEvent::new(definition.clone());
        let invoked = Arc::new(AtomicBool::new(false));
        let observed = invoked.clone();
        event.pre_spawn_consumer(move |entity| {
            assert_eq!(entity.definition().identifier().as_string(), "test:spawn");
            observed.store(true, Ordering::Release);
        });
        event.invoke_pre_spawn_consumers(&Entity(definition));
        assert!(invoked.load(Ordering::Acquire));
    }
}
