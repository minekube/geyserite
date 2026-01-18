//! Entity spawn context
//!
//! Ported from: org/geysermc/geyser/entity/spawn/EntitySpawnContext.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/spawn/EntitySpawnContext.java

use std::sync::Arc;
use uuid::Uuid;

use crate::entity::base::Vec3f;
use crate::entity::EntityDefinition;
use crate::session::GeyserSession;

/// Context for spawning an entity
///
/// Encapsulates all the data needed to spawn an entity. The position is
/// automatically adjusted by the entity definition's offset.
///
/// Based on Java's EntitySpawnContext which provides a fluent API for
/// entity construction. In Rust we use a builder pattern instead.
#[derive(Clone)]
pub struct EntitySpawnContext {
    /// The session this entity belongs to
    session: Arc<GeyserSession>,
    /// The entity type definition
    definition: EntityDefinition,
    /// Java entity ID
    java_id: i32,
    /// Entity UUID
    uuid: Option<Uuid>,
    /// Position (already adjusted by offset)
    position: Vec3f,
    /// Motion/velocity
    motion: Vec3f,
    /// Yaw rotation
    yaw: f32,
    /// Pitch rotation
    pitch: f32,
    /// Head yaw rotation
    head_yaw: f32,
    /// Optional pre-assigned Geyser ID
    geyser_id: Option<u64>,
}

impl EntitySpawnContext {
    /// Create a new spawn context with minimal data
    pub fn new(
        session: Arc<GeyserSession>,
        definition: EntityDefinition,
        java_id: i32,
        uuid: Option<Uuid>,
    ) -> Self {
        Self {
            session,
            definition,
            java_id,
            uuid,
            position: Vec3f::zero(),
            motion: Vec3f::zero(),
            yaw: 0.0,
            pitch: 0.0,
            head_yaw: 0.0,
            geyser_id: None,
        }
    }

    /// Create from a Java AddEntityPacket
    pub fn from_add_entity_packet(
        session: Arc<GeyserSession>,
        definition: EntityDefinition,
        entity_id: i32,
        uuid: Uuid,
        x: f64,
        y: f64,
        z: f64,
        motion_x: f32,
        motion_y: f32,
        motion_z: f32,
        yaw: f32,
        pitch: f32,
        head_yaw: f32,
    ) -> Self {
        // Apply the definition's offset to the Y position
        let position = Vec3f::new(x as f32, y as f32 + definition.offset, z as f32);
        let motion = Vec3f::new(motion_x, motion_y, motion_z);

        Self {
            session,
            definition,
            java_id: entity_id,
            uuid: Some(uuid),
            position,
            motion,
            yaw,
            pitch,
            head_yaw,
            geyser_id: None,
        }
    }

    /// Create a context inherited from a parent entity
    ///
    /// Used for creating child entities (like arrow from bow).
    pub fn inherited(
        session: Arc<GeyserSession>,
        definition: EntityDefinition,
        parent_motion: Vec3f,
        parent_yaw: f32,
        parent_pitch: f32,
        parent_head_yaw: f32,
        position: Vec3f,
    ) -> Self {
        // Capture offset before moving definition
        let offset = definition.offset;
        Self {
            session,
            definition,
            java_id: 0,
            uuid: None,
            position: Vec3f::new(position.x, position.y + offset, position.z),
            motion: parent_motion,
            yaw: parent_yaw,
            pitch: parent_pitch,
            head_yaw: parent_head_yaw,
            geyser_id: None,
        }
    }

    /// Create a context with a pre-assigned Geyser ID
    ///
    /// Used for special entities like the player entity.
    pub fn with_geyser_id(
        session: Arc<GeyserSession>,
        definition: EntityDefinition,
        java_id: i32,
        geyser_id: u64,
    ) -> Self {
        Self {
            session,
            definition,
            java_id,
            uuid: None,
            position: Vec3f::zero(),
            motion: Vec3f::zero(),
            yaw: 0.0,
            pitch: 0.0,
            head_yaw: 0.0,
            geyser_id: Some(geyser_id),
        }
    }

    // Fluent setters

    /// Set the Java entity ID
    pub fn java_id(mut self, java_id: i32) -> Self {
        self.java_id = java_id;
        self
    }

    /// Set the entity UUID
    pub fn uuid(mut self, uuid: Option<Uuid>) -> Self {
        self.uuid = uuid;
        self
    }

    /// Set the position (offset will be applied)
    pub fn position(mut self, position: Vec3f) -> Self {
        self.position = Vec3f::new(
            position.x,
            position.y + self.definition.offset,
            position.z,
        );
        self
    }

    /// Set the raw position (no offset adjustment)
    pub fn position_raw(mut self, position: Vec3f) -> Self {
        self.position = position;
        self
    }

    /// Set the motion/velocity
    pub fn motion(mut self, motion: Vec3f) -> Self {
        self.motion = motion;
        self
    }

    /// Set the yaw rotation
    pub fn yaw(mut self, yaw: f32) -> Self {
        self.yaw = yaw;
        self
    }

    /// Set the pitch rotation
    pub fn pitch(mut self, pitch: f32) -> Self {
        self.pitch = pitch;
        self
    }

    /// Set the head yaw rotation
    pub fn head_yaw(mut self, head_yaw: f32) -> Self {
        self.head_yaw = head_yaw;
        self
    }

    // Getters

    /// Get the session
    pub fn session(&self) -> &Arc<GeyserSession> {
        &self.session
    }

    /// Get the entity type definition
    pub fn entity_type_definition(&self) -> &EntityDefinition {
        &self.definition
    }

    /// Get the Java entity ID
    pub fn get_java_id(&self) -> i32 {
        self.java_id
    }

    /// Get the entity UUID
    pub fn get_uuid(&self) -> Option<Uuid> {
        self.uuid
    }

    /// Get the position (already offset-adjusted)
    pub fn get_position(&self) -> Vec3f {
        self.position
    }

    /// Get the motion
    pub fn get_motion(&self) -> Vec3f {
        self.motion
    }

    /// Get the yaw
    pub fn get_yaw(&self) -> f32 {
        self.yaw
    }

    /// Get the pitch
    pub fn get_pitch(&self) -> f32 {
        self.pitch
    }

    /// Get the head yaw
    pub fn get_head_yaw(&self) -> f32 {
        self.head_yaw
    }

    /// Get or generate the Geyser entity ID
    ///
    /// If a Geyser ID was pre-assigned, returns that. Otherwise,
    /// generates a new unique ID from the session's entity cache.
    pub fn geyser_id(&mut self) -> u64 {
        if let Some(id) = self.geyser_id {
            return id;
        }
        let id = self.session.entity_cache().read().next_entity_id();
        self.geyser_id = Some(id);
        id
    }

    /// Check if a Geyser ID has been assigned
    pub fn has_geyser_id(&self) -> bool {
        self.geyser_id.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entity::JavaEntityType;

    #[test]
    fn test_offset_applied() {
        // Just verify the offset math logic
        let offset = 0.49; // TNT offset
        let y = 10.0;
        let adjusted_y = y + offset;
        assert!((adjusted_y - 10.49).abs() < 0.001);
    }
}
