//! A teleport the Bedrock client did not confirm yet
//!
//! Ported from: org/geysermc/geyser/session/cache/TeleportCache.java

use crate::entity::Vec3f;
use crate::level::physics::CollisionManager;
use crate::session::GeyserSession;

/// Java accepts a teleport at once. Bedrock needs a moment, so its movement is ignored until it
/// arrives at the target.
#[derive(Debug, Clone)]
pub struct TeleportCache {
    /// Where the Java server teleported the player to, at the feet
    pub position: Vec3f,
    /// Where the Bedrock client ends up, which is higher on blocks that are taller there
    pub adjusted_position: Vec3f,
    pub velocity: Vec3f,
    pub pitch: f32,
    pub yaw: f32,
    pub teleport_confirm_id: i32,
    pub teleport_type: TeleportType,
    unconfirmed_for: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TeleportType {
    Normal,
    /// The client loses its velocity in a teleport, so it needs to be sent again
    KeepVelocity,
}

impl TeleportCache {
    const MAX_DISTANCE: f32 = 0.1;
    /// How many inputs of the client to wait before the teleport is sent again, one second
    const RESEND_THRESHOLD: u32 = 20;

    pub fn new(
        session: &GeyserSession,
        position: Vec3f,
        velocity: Vec3f,
        pitch: f32,
        yaw: f32,
        teleport_confirm_id: i32,
        teleport_type: TeleportType,
    ) -> Self {
        Self {
            position,
            adjusted_position: CollisionManager::adjust_position_for_bedrock(session, position),
            velocity,
            pitch,
            yaw,
            teleport_confirm_id,
            teleport_type,
            unconfirmed_for: 0,
        }
    }

    pub fn can_confirm(&self, position: Vec3f) -> bool {
        let distance = self.adjusted_position.sub(position);
        [distance.x, distance.y, distance.z].iter().all(|it| it.abs() < Self::MAX_DISTANCE)
    }

    /// Counts an input which did not confirm the teleport. Returns whether to send it again.
    pub fn should_resend(&mut self) -> bool {
        self.unconfirmed_for += 1;
        if self.unconfirmed_for < Self::RESEND_THRESHOLD {
            return false;
        }
        self.unconfirmed_for = 0;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn teleport_to(x: f32, y: f32, z: f32) -> TeleportCache {
        let session = GeyserSession::for_test().await;
        let position = Vec3f::new(x, y, z);
        TeleportCache::new(&session, position, Vec3f::zero(), 0.0, 0.0, 1, TeleportType::Normal)
    }

    #[tokio::test]
    async fn only_a_position_close_to_the_target_confirms() {
        let teleport = teleport_to(100.0, 64.0, 200.0).await;
        assert!(teleport.can_confirm(Vec3f::new(100.05, 63.95, 200.05)));
        assert!(!teleport.can_confirm(Vec3f::new(100.2, 64.0, 200.0)));
        assert!(!teleport.can_confirm(Vec3f::new(100.0, 64.2, 200.0)));
        assert!(!teleport.can_confirm(Vec3f::new(100.0, 64.0, 200.2)));
    }

    #[tokio::test]
    async fn a_teleport_is_sent_again_every_second() {
        let mut teleport = teleport_to(0.0, 0.0, 0.0).await;
        let resent = (1..=60).filter(|_| teleport.should_resend()).count();
        assert_eq!(resent, 3);
    }
}
