//! Nautilus entity
//!
//! Ported from: org/geysermc/geyser/entity/type/living/animal/nautilus/NautilusEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/animal/nautilus/NautilusEntity.java

use crate::entity::definition::EntityDefinition;
use crate::entity::r#type::living::animal::AnimalEntity;
use crate::session::GeyserSession;
use bedrockrs_shared::world::vector::Vector3;
use uuid::Uuid;

/// Nautilus entity
///
/// Ported from: org/geysermc/geyser/entity/type/living/animal/nautilus/NautilusEntity.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/animal/nautilus/NautilusEntity.java
pub struct NautilusEntity {
    animal: AnimalEntity,
}

impl NautilusEntity {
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
            animal: AnimalEntity::new(
                session, entity_id, geyser_id, uuid, definition, position, motion, yaw, pitch,
                head_yaw,
            ),
        }
    }
}
