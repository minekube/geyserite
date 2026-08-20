//! End portal frame collision fix
//!
//! Ported from: org/geysermc/geyser/translator/collision/fixes/EndPortalCollision.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/collision/fixes/EndPortalCollision.java
//!
//! Bedrock doesn't have the eye collision when the end portal frame contains an eye, unlike Java.

use crate::level::physics::{BoundingBox, Direction};
use crate::session::GeyserSession;
use crate::translator::collision::block_collision::COLLISION_TOLERANCE;
use crate::translator::collision::{BlockCollision, CollisionRemapperConfig};

/// Maximum push distance for end portal collision fix
const MAX_PUSH_DISTANCE: f64 = 0.1875 + COLLISION_TOLERANCE * 1.01;

/// End portal frame collision fix
///
/// Pushes player up when standing on an end portal frame that has an eye,
/// because Bedrock doesn't have the eye collision unlike Java.
#[derive(Debug, Clone)]
pub struct EndPortalCollision {
    collision: BlockCollision,
    /// Whether the end portal frame has an eye
    eye: bool,
}

impl EndPortalCollision {
    /// Create a new end portal collision
    ///
    /// `eye` should be true if the portal frame has an eye of ender
    pub fn new(boxes: Vec<BoundingBox>, eye: bool) -> Self {
        Self {
            collision: BlockCollision::new(boxes),
            eye,
        }
    }

    /// Correct player position for end portal collision
    ///
    /// Routes through `correct_position_with_fix` so `correct_position_with_block` below is
    /// actually invoked for each intersecting box - see `block_collision.rs`'s doc comment on
    /// `correct_position_with_fix`.
    pub fn correct_position(
        &self,
        session: &GeyserSession,
        x: i32,
        y: i32,
        z: i32,
        player_collision: &mut BoundingBox,
    ) {
        self.collision.correct_position_with_fix(
            session,
            x,
            y,
            z,
            player_collision,
            |block_collision, player_collision, _ulp_x, _ulp_z| {
                self.correct_position_with_block(block_collision, player_collision);
            },
        );
    }

    /// Block-specific correction: push up when eye is present
    pub fn correct_position_with_block(
        &self,
        block_collision: &BoundingBox,
        player_collision: &mut BoundingBox,
    ) {
        if !self.eye {
            return;
        }

        block_collision.push_out_of_bounding_box(
            player_collision,
            Direction::Up,
            MAX_PUSH_DISTANCE,
        );
    }

    /// Get the underlying block collision
    pub fn block_collision(&self) -> &BlockCollision {
        &self.collision
    }

    /// Collision remapper metadata, mirroring Java's `@CollisionRemapper(regex =
    /// "^end_portal_frame$", passDefaultBoxes = true)` annotation on `EndPortalCollision.java`.
    /// Not yet wired to a live registry loader - see `lantern_collision.rs`'s module doc comment
    /// for what remains.
    pub fn collision_remapper() -> CollisionRemapperConfig {
        CollisionRemapperConfig::new("^end_portal_frame$").with_default_boxes(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_frame_with_eye_pushes_up() {
        let frame = EndPortalCollision::new(vec![BoundingBox::new(0.5, 0.5, 0.5, 1.0, 1.0, 1.0)], true);
        let block_box = BoundingBox::new(0.5, 0.5, 0.5, 1.0, 1.0, 1.0);
        let mut player = BoundingBox::new(0.0, 0.95, 0.0, 0.6, 0.1, 0.6); // spans [0.9, 1.0]
        frame.correct_position_with_block(&block_box, &mut player);
        assert!(
            player.min_y() >= 1.0 - 1e-9,
            "frame with eye should push player up above the block, got min_y={}",
            player.min_y()
        );
    }

    #[test]
    fn test_frame_without_eye_does_not_push() {
        let frame = EndPortalCollision::new(vec![BoundingBox::new(0.5, 0.5, 0.5, 1.0, 1.0, 1.0)], false);
        let block_box = BoundingBox::new(0.5, 0.5, 0.5, 1.0, 1.0, 1.0);
        let mut player = BoundingBox::new(0.0, 0.95, 0.0, 0.6, 0.1, 0.6);
        let original = player;
        frame.correct_position_with_block(&block_box, &mut player);
        assert_eq!(player, original, "frame without eye must not push the player");
    }

    #[test]
    fn test_collision_remapper() {
        let config = EndPortalCollision::collision_remapper();
        let re = regex::Regex::new(&config.regex).unwrap();
        assert!(config.pass_default_boxes);
        assert!(re.is_match("end_portal_frame"));
        assert!(!re.is_match("end_portal"));
    }
}
