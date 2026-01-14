//! Entity factory trait
//!
//! Ported from: org/geysermc/geyser/entity/factory/EntityFactory.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/factory/EntityFactory.java

use crate::entity::{Entity, EntityDefinition};
use crate::session::GeyserSession;
use uuid::Uuid;

/// Represents a constructor to create an entity
pub trait EntityFactory<T: Entity>: Send + Sync {
    fn create(
        &self,
        session: &mut GeyserSession,
        java_id: i32,
        bedrock_id: i64,
        uuid: Uuid,
        definition: &EntityDefinition,
        position: (f32, f32, f32),
        motion: (f32, f32, f32),
        yaw: f32,
        pitch: f32,
        head_yaw: f32,
    ) -> T;
}
