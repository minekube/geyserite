//! Fireball entity
//!
//! Ported from: org/geysermc/geyser/entity/type/FireballEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/FireballEntity.java
//!
//! Base class for fireball projectiles (ghast fireballs, blaze fireballs, etc.)

use parking_lot::RwLock;

use super::base::{Entity, EntityBase, Vec3f};
use super::definitions::JavaEntityType;
use super::throwable::Tickable;
use crate::session::GeyserSession;

/// Fireball entity
///
/// Fireballs have their own acceleration and movement behavior separate
/// from regular throwable entities. They advance movement by a few ticks
/// before sending position to Bedrock for smoother display.
pub struct FireballEntity {
    /// Base entity data
    base: EntityBase,

    /// Entity type for identification
    entity_type: JavaEntityType,

    /// Motion vector (velocity)
    motion: RwLock<Vec3f>,

    /// Acceleration vector (derived from initial motion)
    acceleration: Vec3f,

    /// Number of ticks to advance movement before sending to Bedrock
    future_ticks: i32,
}

impl FireballEntity {
    /// Create a new fireball entity
    ///
    /// The acceleration is calculated from the initial motion by normalizing
    /// and scaling by 0.1.
    pub fn new(geyser_id: u64, entity_type: JavaEntityType, motion: Vec3f) -> Self {
        let magnitude = (motion.x * motion.x + motion.y * motion.y + motion.z * motion.z).sqrt();
        let acceleration = if magnitude != 0.0 {
            Vec3f::new(
                motion.x / magnitude * 0.1,
                motion.y / magnitude * 0.1,
                motion.z / magnitude * 0.1,
            )
        } else {
            Vec3f::zero()
        };

        Self {
            base: EntityBase::new(geyser_id),
            entity_type,
            motion: RwLock::new(Vec3f::zero()), // Fireball sets motion to ZERO initially
            acceleration,
            future_ticks: 3,
        }
    }

    /// Create with position
    pub fn with_position(
        geyser_id: u64,
        entity_type: JavaEntityType,
        position: Vec3f,
        motion: Vec3f,
    ) -> Self {
        let entity = Self::new(geyser_id, entity_type, motion);
        entity.base.set_position(position);
        entity
    }

    /// Get entity type
    pub fn entity_type(&self) -> JavaEntityType {
        self.entity_type
    }

    /// Get current motion
    pub fn motion(&self) -> Vec3f {
        *self.motion.read()
    }

    /// Get acceleration
    pub fn acceleration(&self) -> Vec3f {
        self.acceleration
    }

    /// Get future ticks setting
    pub fn future_ticks(&self) -> i32 {
        self.future_ticks
    }

    /// Set future ticks (for derived types like WitherSkullEntity)
    pub fn set_future_ticks(&mut self, ticks: i32) {
        self.future_ticks = ticks;
    }

    /// Get drag multiplier
    ///
    /// Override in subclasses for different drag behavior.
    pub fn get_drag(&self) -> f32 {
        0.95
    }

    /// Perform one tick of movement calculation
    fn tick_movement(&self, position: Vec3f) -> Vec3f {
        let mut motion = *self.motion.read();
        let new_position = Vec3f::new(
            position.x + motion.x,
            position.y + motion.y,
            position.z + motion.z,
        );

        // Apply acceleration and drag
        let drag = self.get_drag();
        motion = Vec3f::new(
            (motion.x + self.acceleration.x) * drag,
            (motion.y + self.acceleration.y) * drag,
            (motion.z + self.acceleration.z) * drag,
        );
        *self.motion.write() = motion;

        new_position
    }

    /// Move to position, advancing by future_ticks before sending to Bedrock
    pub fn move_absolute_immediate(&self, position: Vec3f, session: &GeyserSession) {
        use bedrock_protocol_rs::packet::MoveEntityAbsolutePacket;
        use bedrock_protocol_rs::types::Vector3f as BedrockVec3f;

        // Save current motion state
        let last_motion = *self.motion.read();

        // Advance position by future_ticks
        let mut new_position = position;
        for _ in 0..self.future_ticks {
            new_position = self.tick_movement(new_position);
        }

        // Send the advanced position to Bedrock
        let packet = MoveEntityAbsolutePacket {
            runtime_entity_id: self.base.geyser_id(),
            position: BedrockVec3f::new(new_position.x, new_position.y, new_position.z),
            rotation: BedrockVec3f::new(0.0, 0.0, 0.0),
            on_ground: false,
            teleported: false,
            force_move: false,
        };
        session.send_packet(&packet);

        // Restore actual position and motion for internal tracking
        self.base.set_position(position);
        *self.motion.write() = last_motion;
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.base.build_entity_data()
    }
}

impl Tickable for FireballEntity {
    fn tick(&self, session: &GeyserSession) {
        // Check if removed in void or riding a vehicle
        if self.base.position().y < -64.0 || self.base.vehicle().is_some() {
            return;
        }

        let position = self.base.position();
        let new_position = self.tick_movement(position);
        self.move_absolute_immediate(new_position, session);
    }
}

impl Entity for FireballEntity {
    fn base(&self) -> &EntityBase {
        &self.base
    }

    fn bedrock_entity_type(&self) -> &'static str {
        match self.entity_type {
            JavaEntityType::Fireball => "minecraft:fireball",
            JavaEntityType::SmallFireball => "minecraft:small_fireball",
            JavaEntityType::DragonFireball => "minecraft:dragon_fireball",
            _ => "minecraft:fireball",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fireball_creation() {
        let motion = Vec3f::new(1.0, 0.0, 0.0);
        let fireball = FireballEntity::new(123, JavaEntityType::Fireball, motion);
        assert_eq!(fireball.geyser_id(), 123);
        assert_eq!(fireball.bedrock_entity_type(), "minecraft:fireball");
        assert_eq!(fireball.future_ticks(), 3);
    }

    #[test]
    fn test_fireball_with_position() {
        let pos = Vec3f::new(100.0, 64.0, -50.0);
        let motion = Vec3f::new(0.0, 1.0, 0.0);
        let fireball =
            FireballEntity::with_position(456, JavaEntityType::SmallFireball, pos, motion);
        assert_eq!(fireball.position().x, 100.0);
        assert_eq!(fireball.position().y, 64.0);
        assert_eq!(fireball.position().z, -50.0);
        assert_eq!(fireball.bedrock_entity_type(), "minecraft:small_fireball");
    }

    #[test]
    fn test_acceleration_calculation() {
        // Motion vector (3, 4, 0) has magnitude 5
        // Normalized: (0.6, 0.8, 0) * 0.1 = (0.06, 0.08, 0)
        let motion = Vec3f::new(3.0, 4.0, 0.0);
        let fireball = FireballEntity::new(1, JavaEntityType::Fireball, motion);

        let acc = fireball.acceleration();
        assert!((acc.x - 0.06).abs() < 0.001);
        assert!((acc.y - 0.08).abs() < 0.001);
        assert!((acc.z).abs() < 0.001);
    }

    #[test]
    fn test_zero_motion_gives_zero_acceleration() {
        let motion = Vec3f::zero();
        let fireball = FireballEntity::new(1, JavaEntityType::Fireball, motion);

        let acc = fireball.acceleration();
        assert!((acc.x).abs() < 0.001);
        assert!((acc.y).abs() < 0.001);
        assert!((acc.z).abs() < 0.001);
    }

    #[test]
    fn test_dragon_fireball_type() {
        let motion = Vec3f::new(1.0, 0.0, 0.0);
        let fireball = FireballEntity::new(1, JavaEntityType::DragonFireball, motion);
        assert_eq!(fireball.bedrock_entity_type(), "minecraft:dragon_fireball");
    }
}
