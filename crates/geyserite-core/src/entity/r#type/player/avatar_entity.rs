//! Avatar entity (extended player entity)
//!
//! Ported from: org/geysermc/geyser/entity/type/player/AvatarEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/player/AvatarEntity.java

use crate::entity::definition::EntityDefinition;
use crate::session::GeyserSession;
use bedrockrs_shared::world::vector::Vector3;
use uuid::Uuid;

/// Avatar entity - represents a player entity with extended features
pub struct AvatarEntity {
    entity_id: i32,
    geyser_id: i64,
    uuid: Uuid,
    position: Vector3<f32>,
}

impl AvatarEntity {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        _session: &GeyserSession,
        entity_id: i32,
        geyser_id: i64,
        uuid: Uuid,
        _definition: EntityDefinition,
        position: Vector3<f32>,
        _motion: Vector3<f32>,
        _yaw: f32,
        _pitch: f32,
        _head_yaw: f32,
    ) -> Self {
        Self {
            entity_id,
            geyser_id,
            uuid,
            position,
        }
    }

    pub fn get_entity_id(&self) -> i32 {
        self.entity_id
    }

    pub fn get_geyser_id(&self) -> i64 {
        self.geyser_id
    }

    pub fn get_uuid(&self) -> Uuid {
        self.uuid
    }

    pub fn get_position(&self) -> &Vector3<f32> {
        &self.position
    }

    pub fn set_position(&mut self, position: Vector3<f32>) {
        self.position = position;
    }
}
