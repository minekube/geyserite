//! End portal frame collision fix
//!
//! Ported from: org/geysermc/geyser/translator/collision/fixes/EndPortalCollision.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/collision/fixes/EndPortalCollision.java
//!
//! Bedrock doesn't have the eye collision when the end portal frame contains an eye, unlike Java.

use crate::level::physics::{BoundingBox, Direction};
use crate::session::GeyserSession;
use crate::translator::collision::block_collision::COLLISION_TOLERANCE;
use crate::translator::collision::BlockCollision;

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
    pub fn correct_position(
        &self,
        session: &GeyserSession,
        x: i32,
        y: i32,
        z: i32,
        player_collision: &mut BoundingBox,
    ) {
        self.collision
            .correct_position(session, x, y, z, player_collision);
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
}
