//! Teleport position confirmation cache
//!
//! Ported from: org/geysermc/geyser/session/cache/TeleportCache.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/TeleportCache.java

use bedrock_protocol_rs::types::Vec3;

/// Represents a teleport ID and corresponding coordinates that need to be confirmed.
///
/// The vanilla Java client, after getting a ClientboundPlayerPositionPacket,
/// adjusts the player's positions and immediately sends a teleport back. However, we want
/// to acknowledge that the Bedrock player actually moves close to that point, so we store
/// the teleport until we get a movement packet from Bedrock that the teleport was successful.
#[derive(Debug, Clone)]
pub struct TeleportCache {
    position: Vec3,  // Vec3 is already Vector3f (f32)
    velocity: Vec3,  // Vec3 is already Vector3f (f32)
    pitch: f32,
    yaw: f32,
    teleport_confirm_id: i32,
    teleport_type: TeleportType,
    unconfirmed_for: i32,
}

impl TeleportCache {
    /// Error margin for X and Z coordinates
    const ERROR_X_AND_Z: f32 = 0.1;
    /// Error margin for Y coordinate
    const ERROR_Y: f32 = 0.1;
    /// How many move packets the teleport can be unconfirmed for before it gets resent to the client
    /// Make it one full second with auth input
    const RESEND_THRESHOLD: i32 = 20;

    /// Creates a new teleport cache with normal type
    pub fn new(position: Vec3<f32>, pitch: f32, yaw: f32, teleport_confirm_id: i32) -> Self {
        Self {
            position,
            velocity: Vec3::new(0.0, 0.0, 0.0),
            pitch,
            yaw,
            teleport_confirm_id,
            teleport_type: TeleportType::Normal,
            unconfirmed_for: 0,
        }
    }

    /// Creates a new teleport cache with full parameters
    pub fn with_velocity(
        position: Vec3<f32>,
        velocity: Vec3<f32>,
        pitch: f32,
        yaw: f32,
        teleport_confirm_id: i32,
        teleport_type: TeleportType,
    ) -> Self {
        Self {
            position,
            velocity,
            pitch,
            yaw,
            teleport_confirm_id,
            teleport_type,
            unconfirmed_for: 0,
        }
    }

    /// Checks if the given position confirms this teleport
    pub fn can_confirm(&self, position: Vec3<f32>) -> bool {
        let distance_x = (self.position.x - position.x).abs();
        let distance_y = (self.position.y - position.y).abs();
        let distance_z = (self.position.z - position.z).abs();

        distance_x < Self::ERROR_X_AND_Z
            && distance_y < Self::ERROR_Y
            && distance_z < Self::ERROR_X_AND_Z
    }

    /// Increments the unconfirmed counter
    pub fn increment_unconfirmed_for(&mut self) {
        self.unconfirmed_for += 1;
    }

    /// Resets the unconfirmed counter
    pub fn reset_unconfirmed_for(&mut self) {
        self.unconfirmed_for = 0;
    }

    /// Checks if this teleport should be resent to the client
    pub fn should_resend(&self) -> bool {
        self.unconfirmed_for >= Self::RESEND_THRESHOLD
    }

    /// Gets the position
    pub fn position(&self) -> Vec3<f32> {
        self.position
    }

    /// Gets the velocity
    pub fn velocity(&self) -> Vec3<f32> {
        self.velocity
    }

    /// Gets the pitch
    pub fn pitch(&self) -> f32 {
        self.pitch
    }

    /// Gets the yaw
    pub fn yaw(&self) -> f32 {
        self.yaw
    }

    /// Gets the teleport confirm ID
    pub fn teleport_confirm_id(&self) -> i32 {
        self.teleport_confirm_id
    }

    /// Gets the teleport type
    pub fn teleport_type(&self) -> TeleportType {
        self.teleport_type
    }

    /// Gets how many packets this has been unconfirmed for
    pub fn unconfirmed_for(&self) -> i32 {
        self.unconfirmed_for
    }
}

/// Type of teleport
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TeleportType {
    /// Normal teleport (resets velocity)
    Normal,
    /// Keep velocity after teleport
    KeepVelocity,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_can_confirm() {
        let cache = TeleportCache::new(Vec3::new(100.0, 64.0, 200.0), 0.0, 0.0, 1);

        // Within error margin
        assert!(cache.can_confirm(Vec3::new(100.05, 64.05, 200.05)));

        // Outside error margin
        assert!(!cache.can_confirm(Vec3::new(100.2, 64.0, 200.0)));
        assert!(!cache.can_confirm(Vec3::new(100.0, 64.2, 200.0)));
        assert!(!cache.can_confirm(Vec3::new(100.0, 64.0, 200.2)));
    }

    #[test]
    fn test_should_resend() {
        let mut cache = TeleportCache::new(Vec3::new(0.0, 0.0, 0.0), 0.0, 0.0, 1);

        assert!(!cache.should_resend());

        for _ in 0..19 {
            cache.increment_unconfirmed_for();
            assert!(!cache.should_resend());
        }

        cache.increment_unconfirmed_for();
        assert!(cache.should_resend());

        cache.reset_unconfirmed_for();
        assert!(!cache.should_resend());
    }

    #[test]
    fn test_teleport_type() {
        let normal = TeleportCache::new(Vec3::new(0.0, 0.0, 0.0), 0.0, 0.0, 1);
        assert_eq!(normal.teleport_type(), TeleportType::Normal);

        let keep_velocity = TeleportCache::with_velocity(
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(1.0, 2.0, 3.0),
            0.0,
            0.0,
            1,
            TeleportType::KeepVelocity,
        );
        assert_eq!(keep_velocity.teleport_type(), TeleportType::KeepVelocity);
        assert_eq!(keep_velocity.velocity(), Vec3::new(1.0, 2.0, 3.0));
    }
}
