//! Sea pickle collision fix
//!
//! Ported from: org/geysermc/geyser/translator/collision/fixes/SeaPickleCollision.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/collision/fixes/SeaPickleCollision.java
//!
//! Sea pickles have no collision on Bedrock but do on Java.

use crate::level::physics::{BoundingBox, Direction};
use crate::session::GeyserSession;
use crate::translator::collision::block_collision::COLLISION_TOLERANCE;
use crate::translator::collision::BlockCollision;

/// Sea pickle collision fix
///
/// Sea pickles have no collision on Bedrock but do on Java.
/// Push player up by the full collision height.
#[derive(Debug, Clone)]
pub struct SeaPickleCollision {
    collision: BlockCollision,
}

impl SeaPickleCollision {
    /// Create a new sea pickle collision
    pub fn new(boxes: Vec<BoundingBox>) -> Self {
        Self {
            collision: BlockCollision::new(boxes),
        }
    }

    /// Correct player position for sea pickle collision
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

    /// Block-specific correction: push up by full collision height
    pub fn correct_position_with_block(
        &self,
        y: i32,
        block_collision: &BoundingBox,
        player_collision: &mut BoundingBox,
    ) {
        // Sea pickles have no collision on Bedrock but do on Java
        let max_y = block_collision.max_y() - y as f64;
        block_collision.push_out_of_bounding_box(
            player_collision,
            Direction::Up,
            max_y + COLLISION_TOLERANCE * 1.01,
        );
    }

    /// Get the underlying block collision
    pub fn block_collision(&self) -> &BlockCollision {
        &self.collision
    }
}
