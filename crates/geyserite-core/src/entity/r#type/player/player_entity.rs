//! Player entity
//!
//! Ported from: org/geysermc/geyser/entity/type/player/PlayerEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/player/PlayerEntity.java

use crate::entity::definition::EntityDefinition;
use crate::entity::r#type::living::LivingEntity;
use crate::session::GeyserSession;
use bedrockrs_shared::world::vector::Vector3;
use uuid::Uuid;

/// Represents a player entity in the world
pub struct PlayerEntity {
    living: LivingEntity,
    username: String,
}

impl PlayerEntity {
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
        username: impl Into<String>,
    ) -> Self {
        Self {
            living: LivingEntity::new(
                session, entity_id, geyser_id, uuid, definition, position, motion, yaw, pitch,
                head_yaw,
            ),
            username: username.into(),
        }
    }

    pub fn get_username(&self) -> &str {
        &self.username
    }

    pub fn set_username(&mut self, username: impl Into<String>) {
        self.username = username.into();
    }
}
