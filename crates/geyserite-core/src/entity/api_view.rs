//! Safe public entity views for events whose entities are session-owned.
//!
//! Ported from: org/geysermc/geyser/api/entity/type/GeyserEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/8f6a9d20b/api/src/main/java/org/geysermc/geyser/api/entity/type/GeyserEntity.java

use std::sync::Arc;

use geyserite_api::{
    EntityPropertyValue, GeyserEntity, GeyserEntityDefinition, Identifier, Vector3f,
};
use uuid::Uuid;

use crate::entity::Entity;
use crate::session::EntityRef;

/// An owned, thread-safe public view of an entity.
///
/// The player of the session belongs to the session, so a view of them has their values from when
/// it was made and can't change their properties.
pub struct EntityApiView {
    java_id: i32,
    geyser_id: u64,
    uuid: Uuid,
    definition: Arc<dyn GeyserEntityDefinition>,
    position: Vector3f,
    /// `None` for the player of the session
    entity: Option<Arc<dyn Entity>>,
}

impl EntityApiView {
    pub fn new(entity: &EntityRef<'_>) -> Self {
        let definition = entity.bedrock_definition();
        let position = entity.base().position();
        Self {
            java_id: entity.entity_id(),
            geyser_id: entity.geyser_id(),
            uuid: entity.base().uuid(),
            definition,
            position: Vector3f::new(position.x, position.y, position.z),
            entity: entity.as_cached().cloned(),
        }
    }

    pub(crate) fn entity(&self) -> Option<&Arc<dyn Entity>> {
        self.entity.as_ref()
    }
}

impl GeyserEntity for EntityApiView {
    fn java_id(&self) -> i32 { self.java_id }

    /// It changes when the entity spawns again
    fn geyser_id(&self) -> u64 {
        self.entity.as_ref().map_or(self.geyser_id, |entity| entity.geyser_id())
    }

    fn uuid(&self) -> Uuid { self.uuid }
    fn definition(&self) -> Arc<dyn GeyserEntityDefinition> { self.definition.clone() }

    fn position(&self) -> Vector3f {
        self.entity.as_ref().map_or(self.position, |entity| {
            let position = entity.position();
            Vector3f::new(position.x, position.y, position.z)
        })
    }

    fn update_property(
        &self,
        identifier: &Identifier,
        value: Option<EntityPropertyValue>,
    ) -> Result<(), String> {
        let entity = self.entity.as_ref().ok_or("the properties of the session player can't be changed here")?;
        entity.base().update_entity_property(identifier, value).map_err(|error| error.to_string())
    }
}
