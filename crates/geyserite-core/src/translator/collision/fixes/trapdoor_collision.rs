//! Trapdoor collision fix
//!
//! Ported from: org/geysermc/geyser/translator/collision/fixes/TrapdoorCollision.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/collision/fixes/TrapdoorCollision.java
//!
//! Trapdoors are 0.1875 blocks thick on Java but 0.1825 blocks thick on Bedrock.

use crate::level::physics::{BoundingBox, Direction};
use crate::session::GeyserSession;
use crate::translator::collision::{BlockCollision, CollisionRemapperConfig};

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
            |block_collision, player_collision, ulp_x, ulp_z| {
                self.correct_position_with_block(block_collision, player_collision, ulp_x, ulp_z);
            },
        );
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

    /// Collision remapper metadata, mirroring Java's `@CollisionRemapper(regex = "_trapdoor$",
    /// usesParams = true, passDefaultBoxes = true)` annotation on `TrapdoorCollision.java`. Not
    /// yet wired to a live registry loader - see `lantern_collision.rs`'s module doc comment
    /// for what remains.
    pub fn collision_remapper() -> CollisionRemapperConfig {
        CollisionRemapperConfig::new("_trapdoor$")
            .with_params(true)
            .with_default_boxes(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ULP: f64 = 0.0001;

    #[test]
    fn test_open_trapdoor_pushes_in_facing_direction() {
        let trapdoor = TrapdoorCollision::new(
            vec![BoundingBox::from_min_max(0.0, 0.0, 0.0, 1.0, 1.0, 1.0)],
            Direction::East,
            true,
            true,
        );
        let block_box = BoundingBox::from_min_max(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
        let mut player = BoundingBox::from_min_max(0.997, 0.0, 0.0, 1.003, 1.0, 0.6);
        trapdoor.correct_position_with_block(&block_box, &mut player, ULP, ULP);
        assert!(
            player.min_x() >= 1.0 - 1e-9,
            "open east-facing trapdoor should push player east, got min_x={}",
            player.min_x()
        );
    }

    #[test]
    fn test_closed_bottom_trapdoor_pushes_up() {
        let trapdoor = TrapdoorCollision::new(
            vec![BoundingBox::from_min_max(0.0, 0.0, 0.0, 1.0, 1.0, 1.0)],
            Direction::North, // irrelevant when closed
            false,
            true,
        );
        let block_box = BoundingBox::from_min_max(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
        // Player pokes 0.003 blocks into the block's top face (within the 0.005 tolerance).
        let mut player = BoundingBox::from_min_max(0.0, 0.997, 0.0, 0.6, 1.05, 0.6);
        trapdoor.correct_position_with_block(&block_box, &mut player, ULP, ULP);
        assert!(
            player.min_y() >= 1.0 - 1e-9,
            "closed bottom-half trapdoor should push player up, got min_y={}",
            player.min_y()
        );
    }

    #[test]
    fn test_closed_top_trapdoor_pushes_down() {
        let trapdoor = TrapdoorCollision::new(
            vec![BoundingBox::from_min_max(0.0, 0.0, 0.0, 1.0, 1.0, 1.0)],
            Direction::North, // irrelevant when closed
            false,
            false,
        );
        let block_box = BoundingBox::from_min_max(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
        // Player pokes 0.003 blocks into the block's bottom face (within the 0.005 tolerance).
        let mut player = BoundingBox::from_min_max(0.0, -0.05, 0.0, 0.6, 0.003, 0.6);
        trapdoor.correct_position_with_block(&block_box, &mut player, ULP, ULP);
        assert!(
            player.max_y() <= 0.0 + 1e-9,
            "closed top-half trapdoor should push player down, got max_y={}",
            player.max_y()
        );
    }

    #[test]
    fn test_collision_remapper() {
        let config = TrapdoorCollision::collision_remapper();
        let re = regex::Regex::new(&config.regex).unwrap();
        assert!(config.uses_params);
        assert!(config.pass_default_boxes);
        assert!(re.is_match("oak_trapdoor"));
        assert!(!re.is_match("trapdoor"));
    }
}
