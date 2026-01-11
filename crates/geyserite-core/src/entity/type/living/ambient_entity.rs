//! Ambient entity type
//!
//! Ported from: org/geysermc/geyser/entity/type/living/AmbientEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/AmbientEntity.java

use super::mob_entity::MobEntity;
use crate::entity::definition::EntityDefinition;
use crate::entity::r#type::Leashable;
use crate::session::GeyserSession;
use bedrockrs_shared::world::vector::Vector3;
use uuid::Uuid;

/// Ambient entity type (bats)
///
/// Ported from: org/geysermc/geyser/entity/type/living/AmbientEntity.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/AmbientEntity.java
pub struct AmbientEntity {
    mob: MobEntity,
}

impl AmbientEntity {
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

impl Leashable for AmbientEntity {
    fn set_leash_holder_bedrock_id(&mut self, bedrock_id: i64) {
        self.mob.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.mob.leash_holder_bedrock_id()
    }

    fn can_be_leashed(&self) -> bool {
        false
    }
}
