//! Trapdoor collision fix
//!
//! Ported from: org/geysermc/geyser/translator/collision/fixes/TrapdoorCollision.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/collision/fixes/TrapdoorCollision.java
//!
//! Trapdoors are 0.1875 blocks thick on Java but 0.1825 blocks thick on Bedrock.

use crate::level::physics::{BoundingBox, Direction};
use crate::session::GeyserSession;
use crate::translator::collision::BlockCollision;

/// Trapdoor collision fix
///
/// Pushes player in the appropriate direction because trapdoors are 0.1875 blocks thick
/// on Java but 0.1825 blocks thick on Bedrock.
#[derive(Debug, Clone)]
pub struct TrapdoorCollision {
    collision: BlockCollision,
    /// The direction to push the player
    facing: Direction,
}

impl TrapdoorCollision {
    /// Create a new trapdoor collision
    ///
    /// `horizontal_facing` is the trapdoor's facing when open.
    /// `open` indicates if the trapdoor is open.
    /// `half` is "bottom" or "top" for closed trapdoors.
    pub fn new(
        boxes: Vec<BoundingBox>,
        horizontal_facing: Direction,
        open: bool,
        half_is_bottom: bool,
    ) -> Self {
        let facing = if open {
            horizontal_facing
        } else if half_is_bottom {
            Direction::Up
        } else {
            Direction::Down
        };

        Self {
            collision: BlockCollision::new(boxes),
            facing,
        }
    }

    /// Correct player position for trapdoor collision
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

    /// Block-specific correction: push in facing direction
    ///
    /// Uses ULP-aware push distances (0.005 + ulp) for scale-aware collision.
    /// Ported from: TrapdoorCollision.correctPosition() updated in be91861ca
    pub fn correct_position_with_block(
        &self,
        block_collision: &BoundingBox,
        player_collision: &mut BoundingBox,
        ulp_x: f64,
        ulp_z: f64,
    ) {
        let max_push_distance = 0.005
            + match self.facing {
                Direction::East | Direction::West => ulp_x,
                _ => ulp_z,
            };
        block_collision.push_out_of_bounding_box(player_collision, self.facing, max_push_distance);
    }

    /// Get the underlying block collision
    pub fn block_collision(&self) -> &BlockCollision {
        &self.collision
    }
}
