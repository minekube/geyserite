//! Abstract base for nautilus entities
//!
//! Ported from: org/geysermc/geyser/entity/type/living/animal/nautilus/AbstractNautilusEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/animal/nautilus/AbstractNautilusEntity.java

use crate::entity::definition::EntityDefinition;
use crate::entity::r#type::living::animal::AnimalEntity;
use crate::session::GeyserSession;
use bedrockrs_shared::world::vector::Vector3;
use uuid::Uuid;

/// Abstract base class for nautilus entities
pub struct AbstractNautilusEntity {
    animal: AnimalEntity,
    speed_multiplier: f32,
}

impl AbstractNautilusEntity {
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
        speed_multiplier: f32,
    ) -> Self {
        Self {
            animal: AnimalEntity::new(
                session, entity_id, geyser_id, uuid, definition, position, motion, yaw, pitch,
                head_yaw,
            ),
            speed_multiplier,
        }
    }

    pub fn get_vehicle_speed(&self) -> f32 {
        self.speed_multiplier
    }
}
