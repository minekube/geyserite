//! Conduit collision fix
//!
//! Ported from: org/geysermc/geyser/translator/collision/fixes/ConduitCollision.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/collision/fixes/ConduitCollision.java
//!
//! Conduit is lifted from the ground on Java unlike Bedrock where it's placed on the ground.

use crate::level::physics::{BoundingBox, Direction};
use crate::session::GeyserSession;
use crate::translator::collision::block_collision::COLLISION_TOLERANCE;
use crate::translator::collision::{BlockCollision, CollisionRemapperConfig};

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

    /// Collision remapper metadata, mirroring Java's `@CollisionRemapper(regex = "^conduit$",
    /// passDefaultBoxes = true)` annotation on `ConduitCollision.java`. Not yet wired to a live
    /// registry loader - see `lantern_collision.rs`'s module doc comment for what remains.
    pub fn collision_remapper() -> CollisionRemapperConfig {
        CollisionRemapperConfig::new("^conduit$").with_default_boxes(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_conduit_pushes_up() {
        let conduit = ConduitCollision::new(vec![BoundingBox::new(0.5, 0.5, 0.5, 1.0, 1.0, 1.0)]);
        let block_box = BoundingBox::new(0.5, 0.5, 0.5, 1.0, 1.0, 1.0); // world-space [0,1]
        // Player pokes 0.1 blocks into the block's top face (within the 0.1875 tolerance).
        let mut player = BoundingBox::new(0.0, 0.95, 0.0, 0.6, 0.1, 0.6); // spans [0.9, 1.0]
        conduit.correct_position_with_block(&block_box, &mut player);
        assert!(
            player.min_y() >= 1.0 - 1e-9,
            "conduit should always push player up above the block, got min_y={}",
            player.min_y()
        );
    }

    #[test]
    fn test_collision_remapper() {
        let config = ConduitCollision::collision_remapper();
        let re = regex::Regex::new(&config.regex).unwrap();
        assert!(config.pass_default_boxes);
        assert!(re.is_match("conduit"));
        assert!(!re.is_match("chest"));
    }
}
