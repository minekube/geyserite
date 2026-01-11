//! Glow squid entity
//!
//! Ported from: org/geysermc/geyser/entity/type/living/GlowSquidEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/GlowSquidEntity.java

use super::water_entity::WaterEntity;
use crate::entity::definition::EntityDefinition;
use crate::session::GeyserSession;
use bedrockrs_shared::world::vector::Vector3;
use uuid::Uuid;

/// Glow squid entity
///
/// Ported from: org/geysermc/geyser/entity/type/living/GlowSquidEntity.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/GlowSquidEntity.java
pub struct GlowSquidEntity {
    water: WaterEntity,
}

impl GlowSquidEntity {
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
            water: WaterEntity::new(
                session, entity_id, geyser_id, uuid, definition, position, motion, yaw, pitch,
                head_yaw,
            ),
        }
    }
}
