//! Sea pickle collision fix
//!
//! Ported from: org/geysermc/geyser/translator/collision/fixes/SeaPickleCollision.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/collision/fixes/SeaPickleCollision.java
//!
//! Sea pickles have no collision on Bedrock but do on Java.

use crate::level::physics::{BoundingBox, Direction};
use crate::session::GeyserSession;
use crate::translator::collision::block_collision::COLLISION_TOLERANCE;
use crate::translator::collision::{BlockCollision, CollisionRemapperConfig};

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
                self.correct_position_with_block(y, block_collision, player_collision);
            },
        );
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

    /// Collision remapper metadata, mirroring Java's `@CollisionRemapper(regex =
    /// "^sea_pickle$", passDefaultBoxes = true)` annotation on `SeaPickleCollision.java`. Not
    /// yet wired to a live registry loader - see `lantern_collision.rs`'s module doc comment
    /// for what remains.
    pub fn collision_remapper() -> CollisionRemapperConfig {
        CollisionRemapperConfig::new("^sea_pickle$").with_default_boxes(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sea_pickle_pushes_player_fully_above_block() {
        let pickle = SeaPickleCollision::new(vec![BoundingBox::new(0.5, 0.5, 0.5, 1.0, 1.0, 1.0)]);
        // Block at world Y=0, spanning [0, 1].
        let block_box = BoundingBox::new(0.5, 0.5, 0.5, 1.0, 1.0, 1.0);
        // Player is halfway inside the block.
        let mut player = BoundingBox::new(0.0, 0.55, 0.0, 0.6, 0.1, 0.6); // spans [0.5, 0.6]
        pickle.correct_position_with_block(0, &block_box, &mut player);
        assert!(
            player.min_y() >= 1.0 - 1e-6,
            "sea pickle should push player above the full block height, got min_y={}",
            player.min_y()
        );
    }

    #[test]
    fn test_sea_pickle_normalizes_by_world_y() {
        let pickle = SeaPickleCollision::new(vec![BoundingBox::new(0.5, 0.5, 0.5, 1.0, 1.0, 1.0)]);
        // Block at world Y=3, spanning [3, 4].
        let block_box = BoundingBox::new(0.5, 3.5, 0.5, 1.0, 1.0, 1.0);
        let mut player = BoundingBox::new(0.0, 3.55, 0.0, 0.6, 0.1, 0.6); // spans [3.5, 3.6]
        pickle.correct_position_with_block(3, &block_box, &mut player);
        assert!(
            player.min_y() >= 4.0 - 1e-6,
            "sea pickle at y=3 should push player above y=4, got min_y={}",
            player.min_y()
        );
    }

    #[test]
    fn test_collision_remapper() {
        let config = SeaPickleCollision::collision_remapper();
        let re = regex::Regex::new(&config.regex).unwrap();
        assert!(config.pass_default_boxes);
        assert!(re.is_match("sea_pickle"));
        assert!(!re.is_match("chest"));
    }
}
