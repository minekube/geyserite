//! Avatar entity (extended player entity)
//!
//! Ported from: org/geysermc/geyser/entity/type/player/AvatarEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/player/AvatarEntity.java
//!
//! AvatarEntity extends LivingEntity and is the base for player-like entities.
//! Per upstream 192c7551f, it overrides moveAbsolute and moveRelative to bypass
//! LivingEntity's lerping - player movement is sent directly via MovePlayerPacket.

use crate::entity::base::{Entity, EntityBase, Vec3f};
use crate::session::GeyserSession;

/// Avatar entity - base for player-like entities
///
/// Bypasses lerping by overriding move methods to send MovePlayerPacket directly.
pub struct AvatarEntity {
    /// Base entity data
    base: EntityBase,
    /// Player username
    username: String,
}

impl AvatarEntity {
    /// Create a new avatar entity
    pub fn new(geyser_id: u64, username: impl Into<String>) -> Self {
        Self {
            base: EntityBase::new(geyser_id),
            username: username.into(),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, username: impl Into<String>, position: Vec3f) -> Self {
        let entity = Self::new(geyser_id, username);
        entity.base.set_position(position);
        entity
    }

    /// Get the username
    pub fn username(&self) -> &str {
        &self.username
    }

    /// Send MovePlayerPacket for this entity
    ///
    /// Based on Java's AvatarEntity.moveAbsolute/moveRelative.
    /// Uses MovePlayerPacket instead of MoveEntityAbsolute for player entities.
    fn send_move_player_packet(&self, session: &GeyserSession, teleport: bool) {
        use bedrock_protocol_rs::packet::MovePlayerPacket;
        use bedrock_protocol_rs::types::MovePlayerMode;

        let mode = if teleport {
            MovePlayerMode::Teleport
        } else {
            MovePlayerMode::Normal
        };

        let packet = MovePlayerPacket {
            runtime_entity_id: self.base.geyser_id(),
            position: self.base.position().to_vek(),
            rotation: vek::Vec3::new(self.base.pitch(), self.base.yaw(), self.base.head_yaw()),
            mode,
            on_ground: self.base.is_on_ground(),
            ridden_runtime_entity_id: 0,
            teleportation_cause: if teleport {
                bedrock_protocol_rs::types::TeleportationCause::Behavior
            } else {
                bedrock_protocol_rs::types::TeleportationCause::Unknown
            },
            source_entity_type: 0,
            tick: 0,
        };

        session.send_packet(&packet);
    }
}

impl Entity for AvatarEntity {
    fn base(&self) -> &EntityBase {
        &self.base
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:player"
    }

    /// The player entity already lerps client-sided on Bedrock
    ///
    /// Based on Java's AvatarEntity.shouldLerp() from upstream commit 9aa51fbf9.
    fn should_lerp(&self) -> bool {
        false
    }

    /// Override move_absolute to bypass lerping
    ///
    /// Per upstream 192c7551f, AvatarEntity sends MovePlayerPacket directly
    /// instead of using LivingEntity's lerping logic.
    fn move_absolute(
        &self,
        position: Vec3f,
        yaw: f32,
        pitch: f32,
        head_yaw: f32,
        on_ground: bool,
        teleported: bool,
        session: &GeyserSession,
    ) {
        self.base.set_position(position);
        self.base.set_yaw(yaw);
        self.base.set_pitch(pitch);
        self.base.set_head_yaw(head_yaw);
        self.base.set_on_ground(on_ground);

        self.send_move_player_packet(session, teleported);

        if teleported {
            // As of 1.19.0, head yaw seems to be ignored during teleports
            self.base.update_head_look_rotation(head_yaw);
        }
    }

    /// Override move_relative to bypass lerping
    ///
    /// Per upstream 192c7551f, AvatarEntity sends MovePlayerPacket directly.
    fn move_relative(
        &self,
        delta_x: f64,
        delta_y: f64,
        delta_z: f64,
        yaw: f32,
        pitch: f32,
        head_yaw: f32,
        on_ground: bool,
        session: &GeyserSession,
    ) {
        self.base.set_yaw(yaw);
        self.base.set_pitch(pitch);
        self.base.set_head_yaw(head_yaw);

        let current = self.base.position();
        let new_pos = Vec3f::new(
            current.x + delta_x as f32,
            current.y + delta_y as f32,
            current.z + delta_z as f32,
        );
        self.base.set_position(new_pos);
        self.base.set_on_ground(on_ground);

        // Use normal mode for relative moves (not teleport)
        self.send_move_player_packet(session, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_avatar_entity_creation() {
        let avatar = AvatarEntity::new(123, "TestPlayer");
        assert_eq!(avatar.geyser_id(), 123);
        assert_eq!(avatar.username(), "TestPlayer");
        assert_eq!(avatar.bedrock_entity_type(), "minecraft:player");
    }

    #[test]
    fn test_avatar_entity_with_position() {
        let pos = Vec3f::new(10.0, 64.0, -20.0);
        let avatar = AvatarEntity::with_position(456, "Player2", pos);
        assert_eq!(avatar.position().x, 10.0);
        assert_eq!(avatar.position().y, 64.0);
        assert_eq!(avatar.position().z, -20.0);
    }
}
