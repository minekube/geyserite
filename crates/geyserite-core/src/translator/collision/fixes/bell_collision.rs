//! Bell collision fix
//!
//! Ported from: org/geysermc/geyser/translator/collision/fixes/BellCollision.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/collision/fixes/BellCollision.java
//!
//! Bell on Java is 0.1875 blocks higher than Bedrock when floor-standing.

use crate::level::physics::{BoundingBox, Direction};
use crate::session::GeyserSession;
use crate::translator::collision::block_collision::COLLISION_TOLERANCE;
use crate::translator::collision::{BlockCollision, CollisionRemapperConfig};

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
    ///
    /// Routes through `correct_position_with_fix` so `correct_position_with_block` below is
    /// actually invoked for each intersecting box - see `block_collision.rs`'s doc comment on
    /// `correct_position_with_fix` for why plain delegation to `correct_position` would
    /// silently no-op this.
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

    /// Collision remapper metadata, mirroring Java's `@CollisionRemapper(regex = "^bell$",
    /// passDefaultBoxes = true)` annotation on `BellCollision.java`. Not yet wired to a live
    /// registry loader - see `lantern_collision.rs`'s module doc comment for what remains.
    pub fn collision_remapper() -> CollisionRemapperConfig {
        CollisionRemapperConfig::new("^bell$").with_default_boxes(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_standing_bell_pushes_up() {
        let bell = BellCollision::new(vec![BoundingBox::new(0.5, 0.5, 0.5, 1.0, 1.0, 1.0)], true);
        let block_box = BoundingBox::new(0.5, 0.5, 0.5, 1.0, 1.0, 1.0); // world-space [0,1]
        // Player pokes 0.1 blocks into the block's top face (within the 0.1875 tolerance).
        let mut player = BoundingBox::new(0.0, 0.95, 0.0, 0.6, 0.1, 0.6); // spans [0.9, 1.0]
        bell.correct_position_with_block(&block_box, &mut player);
        assert!(
            player.min_y() >= 1.0 - 1e-9,
            "standing bell should push player up above the block, got min_y={}",
            player.min_y()
        );
    }

    #[test]
    fn test_non_standing_bell_does_not_push() {
        let bell = BellCollision::new(vec![BoundingBox::new(0.5, 0.5, 0.5, 1.0, 1.0, 1.0)], false);
        let block_box = BoundingBox::new(0.5, 0.5, 0.5, 1.0, 1.0, 1.0);
        let mut player = BoundingBox::new(0.0, 0.95, 0.0, 0.6, 0.1, 0.6);
        let original = player;
        bell.correct_position_with_block(&block_box, &mut player);
        assert_eq!(player, original, "non-standing bell must not push the player");
    }

    #[test]
    fn test_collision_remapper() {
        let config = BellCollision::collision_remapper();
        let re = regex::Regex::new(&config.regex).unwrap();
        assert!(config.pass_default_boxes);
        assert!(re.is_match("bell"));
        assert!(!re.is_match("bell_dye"));
        assert!(!re.is_match("chest"));
    }
}
