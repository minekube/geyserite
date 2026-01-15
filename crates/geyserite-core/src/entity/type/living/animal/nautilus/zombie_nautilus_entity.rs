//! Zombie nautilus entity
//!
//! Ported from: org/geysermc/geyser/entity/type/living/animal/nautilus/ZombieNautilusEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/animal/nautilus/ZombieNautilusEntity.java

use crate::entity::definition::EntityDefinition;
use crate::entity::r#type::living::animal::nautilus::abstract_nautilus_entity::AbstractNautilusEntity;
use crate::session::GeyserSession;
use bedrockrs_shared::world::vector::Vector3;
use uuid::Uuid;

/// Zombie nautilus entity with temperature variants
pub struct ZombieNautilusEntity {
    nautilus: AbstractNautilusEntity,
}

impl ZombieNautilusEntity {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        session: &GeyserSession,
        entity_id: i32,
        geyser_id: i64,
        uuid: Uuid,
        definition: EntityDefinition,
        position: Vector3<f32>,
        motion: Vector3<f32>,
        yaw: f32,
        pitch: f32,
        head_yaw: f32,
    ) -> Self {
        Self {
            nautilus: AbstractNautilusEntity::new(
                session, entity_id, geyser_id, uuid, definition, position, motion, yaw, pitch,
                head_yaw, 1.1,
            ),
        }
    }

    /// Sets the bedrock variant for this zombie nautilus
    pub fn set_bedrock_variant(&mut self, _variant: i32) {
        // TODO: Implement variant property setting
        // TemperatureVariantAnimal.TEMPERATE_VARIANT_PROPERTY.apply(propertyManager, variant);
        // updateBedrockEntityProperties();
    }
}
