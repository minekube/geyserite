//! Camel husk entity with special food tag
//!
//! Ported from: org/geysermc/geyser/entity/type/living/animal/horse/CamelHuskEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/animal/horse/CamelHuskEntity.java

use crate::entity::r#type::living::animal::horse::CamelEntity;
use crate::entity::EntityDefinition;
use crate::item::r#type::Item;
use crate::session::cache::tags::{ItemTag, Tag};
use crate::session::GeyserSession;
use bedrockrs_proto_core::types::Vec3;
use uuid::Uuid;

/// Camel husk entity (uses different food tag than regular camel)
pub struct CamelHuskEntity {
    base: CamelEntity,
}

impl CamelHuskEntity {
    /// Creates a new camel husk entity
    pub fn new(
        session: &GeyserSession,
        entity_id: i32,
        geyser_id: i64,
        uuid: Uuid,
        definition: EntityDefinition,
        position: Vec3<f32>,
        motion: Vec3<f32>,
        yaw: f32,
        pitch: f32,
        head_yaw: f32,
    ) -> Self {
        Self {
            base: CamelEntity::new(
                session,
                entity_id,
                geyser_id,
                uuid,
                definition,
                position,
                motion,
                yaw,
                pitch,
                head_yaw,
            ),
        }
    }

    /// Gets the food tag for camel husk (different from regular camel)
    pub fn get_food_tag(&self) -> Option<Tag<Item>> {
        Some(ItemTag::CAMEL_HUSK_FOOD)
    }
}
