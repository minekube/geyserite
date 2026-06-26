//! Lantern collision fix
//!
//! Ported from: org/geysermc/geyser/translator/collision/fixes/LanternCollision.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/collision/fixes/LanternCollision.java
//!
//! Lantern is 0.0625 blocks higher on Java. Hanging lanterns push down, non-hanging push up.

use crate::level::physics::{BoundingBox, Direction};
use crate::session::GeyserSession;
use crate::translator::collision::block_collision::COLLISION_TOLERANCE;
use crate::translator::collision::BlockCollision;

/// Maximum push distance for lantern collision fix
const MAX_PUSH_DISTANCE: f64 = 0.0625 + COLLISION_TOLERANCE * 1.01;

/// Lantern collision fix
///
/// Lanterns are 0.0625 blocks higher on Java. Hanging lanterns push down,
/// non-hanging lanterns push up.
#[derive(Debug, Clone)]
pub struct LanternCollision {
    collision: BlockCollision,
    /// Whether the lantern is hanging
    hanging: bool,
}

impl LanternCollision {
    /// Create a new lantern collision
    ///
    /// `hanging` should be true if the lantern is in a hanging state
    pub fn new(boxes: Vec<BoundingBox>, hanging: bool) -> Self {
        Self {
            collision: BlockCollision::new(boxes),
            hanging,
        }
    }

    /// Correct player position for lantern collision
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

    /// Block-specific correction: push down for hanging, up for non-hanging
    pub fn correct_position_with_block(
        &self,
        block_collision: &BoundingBox,
        player_collision: &mut BoundingBox,
    ) {
        if self.hanging {
            block_collision.push_out_of_bounding_box(
                player_collision,
                Direction::Down,
                MAX_PUSH_DISTANCE,
            );
        } else {
            block_collision.push_out_of_bounding_box(
                player_collision,
                Direction::Up,
                MAX_PUSH_DISTANCE,
            );
        }
    }

    /// Get the underlying block collision
    pub fn block_collision(&self) -> &BlockCollision {
        &self.collision
    }
}
