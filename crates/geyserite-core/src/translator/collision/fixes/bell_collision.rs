//! Bell collision fix
//!
//! Ported from: org/geysermc/geyser/translator/collision/fixes/BellCollision.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/collision/fixes/BellCollision.java
//!
//! Bell on Java is 0.1875 blocks higher than Bedrock when floor-standing.

use crate::level::physics::{BoundingBox, Direction};
use crate::session::GeyserSession;
use crate::translator::collision::block_collision::COLLISION_TOLERANCE;
use crate::translator::collision::BlockCollision;

/// Maximum push distance for bell collision fix
const MAX_PUSH_DISTANCE: f64 = 0.1875 + COLLISION_TOLERANCE * 1.01;

/// Bell collision fix
///
/// Pushes player up when standing on a floor-mounted bell, because the bell
/// is 0.1875 blocks higher on Java than Bedrock.
#[derive(Debug, Clone)]
pub struct BellCollision {
    collision: BlockCollision,
    /// Whether the bell is floor-standing (attachment = "floor")
    standing: bool,
}

impl BellCollision {
    /// Create a new bell collision
    ///
    /// `standing` should be true if the bell attachment is "floor"
    pub fn new(boxes: Vec<BoundingBox>, standing: bool) -> Self {
        Self {
            collision: BlockCollision::new(boxes),
            standing,
        }
    }

    /// Correct player position for bell collision
    pub fn correct_position(
        &self,
        session: &GeyserSession,
        x: i32,
        y: i32,
        z: i32,
        player_collision: &mut BoundingBox,
    ) {
        // Use the base class correction first (handles the push-out logic)
        self.collision
            .correct_position(session, x, y, z, player_collision);
    }

    /// Block-specific correction: push up for floor-standing bells
    pub fn correct_position_with_block(
        &self,
        block_collision: &BoundingBox,
        player_collision: &mut BoundingBox,
    ) {
        if !self.standing {
            return;
        }

        // Check for bell collision bug (bell on Java is 0.1875 block higher than Bedrock)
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
