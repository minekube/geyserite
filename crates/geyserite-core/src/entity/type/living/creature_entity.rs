//! Creature entity type
//!
//! Ported from: org/geysermc/geyser/entity/type/living/CreatureEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/CreatureEntity.java

use super::mob_entity::MobEntity;
use crate::entity::definition::EntityDefinition;
use crate::session::GeyserSession;
use bedrockrs_shared::world::vector::Vector3;
use uuid::Uuid;

/// Creature entity type
///
/// Ported from: org/geysermc/geyser/entity/type/living/CreatureEntity.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/CreatureEntity.java
pub struct CreatureEntity {
    mob: MobEntity,
}

impl CreatureEntity {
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
            mob: MobEntity::new(
                session, entity_id, geyser_id, uuid, definition, position, motion, yaw, pitch,
                head_yaw,
            ),
        }
    }
}
