//! Conduit collision fix
//!
//! Ported from: org/geysermc/geyser/translator/collision/fixes/ConduitCollision.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/collision/fixes/ConduitCollision.java
//!
//! Conduit is lifted from the ground on Java unlike Bedrock where it's placed on the ground.

use crate::level::physics::{BoundingBox, Direction};
use crate::session::GeyserSession;
use crate::translator::collision::block_collision::COLLISION_TOLERANCE;
use crate::translator::collision::BlockCollision;

/// Maximum push distance for conduit collision fix
const MAX_PUSH_DISTANCE: f64 = 0.1875 + COLLISION_TOLERANCE * 1.01;

/// Conduit collision fix
///
/// Pushes player up because the conduit is lifted from the ground on Java
/// unlike Bedrock where it sits on the ground.
#[derive(Debug, Clone)]
pub struct ConduitCollision {
    collision: BlockCollision,
}

impl ConduitCollision {
    /// Create a new conduit collision
    pub fn new(boxes: Vec<BoundingBox>) -> Self {
        Self {
            collision: BlockCollision::new(boxes),
        }
    }

    /// Correct player position for conduit collision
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

    /// Block-specific correction: push up for conduit height difference
    pub fn correct_position_with_block(
        &self,
        block_collision: &BoundingBox,
        player_collision: &mut BoundingBox,
    ) {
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
