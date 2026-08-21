//! Safe public entity views for events whose entities are session-owned.
//!
//! Ported from: org/geysermc/geyser/api/entity/type/GeyserEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/8f6a9d20b/api/src/main/java/org/geysermc/geyser/api/entity/type/GeyserEntity.java

use std::sync::Arc;

use geyserite_api::{
    EntityPropertyValue, GeyserEntity, GeyserEntityDefinition, Identifier, Vector3f,
};
use uuid::Uuid;

use crate::session::EntityRef;

type PropertyUpdater = dyn Fn(&Identifier, Option<EntityPropertyValue>) -> Result<(), String> + Send + Sync;

/// An owned, thread-safe public view. It captures immutable identity/location
/// data at event time while preserving property mutation for cached entities.
/// Session-player views intentionally cannot expose a long-lived mutable core
/// borrow, so their `update_property` call returns an explicit error.
pub struct EntityApiView {
    java_id: i32,
    geyser_id: u64,
    uuid: Uuid,
    definition: Arc<dyn GeyserEntityDefinition>,
    position: Vector3f,
    property_updater: Option<Arc<PropertyUpdater>>,
}

impl EntityApiView {
    pub fn from_entity_ref(entity: &EntityRef<'_>) -> Option<Self> {
        let definition = entity.definition()?;
        let position = entity.base().position();
        let mut view = Self {
            java_id: entity.entity_id(),
            geyser_id: entity.geyser_id(),
            uuid: entity.base().uuid(),
            definition,
            position: Vector3f::new(position.x, position.y, position.z),
            property_updater: None,
        };
        if let Some(cached) = entity.as_cached() {
            let cached = cached.clone();
            view.property_updater = Some(Arc::new(move |identifier, value| {
                cached
                    .base()
                    .update_entity_property(identifier, value)
                    .map_err(|error| error.to_string())
            }));
        }
        Some(view)
    }
}

impl GeyserEntity for EntityApiView {
    fn java_id(&self) -> i32 { self.java_id }
    fn geyser_id(&self) -> u64 { self.geyser_id }
    fn uuid(&self) -> Uuid { self.uuid }
    fn definition(&self) -> Arc<dyn GeyserEntityDefinition> { self.definition.clone() }
    fn position(&self) -> Vector3f { self.position }

    fn update_property(
        &self,
        identifier: &Identifier,
        value: Option<EntityPropertyValue>,
    ) -> Result<(), String> {
        self.property_updater
            .as_ref()
            .ok_or_else(|| "session-player event view cannot retain a mutable core entity borrow".to_owned())?
            (identifier, value)
    }
}
