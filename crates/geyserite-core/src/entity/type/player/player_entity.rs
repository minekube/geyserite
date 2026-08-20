//! Player entity
//!
//! Ported from: org/geysermc/geyser/entity/type/player/PlayerEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/player/PlayerEntity.java
//!
//! PlayerEntity extends AvatarEntity in Java.
//! Per upstream 192c7551f, it inherits AvatarEntity's move methods which bypass lerping.

use crate::entity::base::{Entity, EntityBase, Vec3f};
use crate::session::GeyserSession;
use super::avatar_entity::AvatarEntity;

/// Represents a player entity in the world
///
/// Extends AvatarEntity and inherits lerping bypass.
pub struct PlayerEntity {
    /// The avatar entity this player wraps
    avatar: AvatarEntity,
    /// Whether this player is currently listed in the player list
    listed: bool,
}

impl PlayerEntity {
    /// Create a new player entity
    pub fn new(geyser_id: u64, username: impl Into<String>) -> Self {
        Self {
            avatar: AvatarEntity::new(geyser_id, username),
            listed: false,
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, username: impl Into<String>, position: Vec3f) -> Self {
        Self {
            avatar: AvatarEntity::with_position(geyser_id, username, position),
            listed: false,
        }
    }

    /// Get the username
    pub fn username(&self) -> &str {
        self.avatar.username()
    }

    /// Check if this player is listed in the player list
    pub fn is_listed(&self) -> bool {
        self.listed
    }

    /// Set whether this player is listed
    pub fn set_listed(&mut self, listed: bool) {
        self.listed = listed;
    }

    /// Get access to the underlying avatar
    pub fn avatar(&self) -> &AvatarEntity {
        &self.avatar
    }
}

impl Entity for PlayerEntity {
    fn base(&self) -> &EntityBase {
        self.avatar.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:player"
    }

    /// Delegate to AvatarEntity's move_absolute (bypasses lerping)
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
        self.avatar.move_absolute(position, yaw, pitch, head_yaw, on_ground, teleported, session);
    }

    /// Delegate to AvatarEntity's move_relative (bypasses lerping)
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
        self.avatar.move_relative(delta_x, delta_y, delta_z, yaw, pitch, head_yaw, on_ground, session);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_player_entity_creation() {
        let player = PlayerEntity::new(123, "TestPlayer");
        assert_eq!(player.geyser_id(), 123);
        assert_eq!(player.username(), "TestPlayer");
        assert_eq!(player.bedrock_entity_type(), "minecraft:player");
        assert!(!player.is_listed());
    }

    #[test]
    fn test_player_entity_listed() {
        let mut player = PlayerEntity::new(123, "TestPlayer");
        assert!(!player.is_listed());
        player.set_listed(true);
        assert!(player.is_listed());
    }

    #[test]
    fn test_player_entity_with_position() {
        let pos = Vec3f::new(10.0, 64.0, -20.0);
        let player = PlayerEntity::with_position(456, "Player2", pos);
        assert_eq!(player.position().x, 10.0);
        assert_eq!(player.position().y, 64.0);
        assert_eq!(player.position().z, -20.0);
    }
}
