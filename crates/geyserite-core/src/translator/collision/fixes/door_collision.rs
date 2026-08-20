//! Door collision fix
//!
//! Ported from: org/geysermc/geyser/translator/collision/fixes/DoorCollision.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/collision/fixes/DoorCollision.java
//!
//! Doors are 0.1875 blocks thick on Java but 0.1825 blocks thick on Bedrock.

use crate::level::physics::{BoundingBox, Direction};
use crate::session::GeyserSession;
use crate::translator::collision::{BlockCollision, CollisionRemapperConfig};

/// Door facing direction
///
/// 1 = north, 2 = east, 3 = south, 4 = west
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DoorFacing {
    North = 1,
    East = 2,
    South = 3,
    West = 4,
}

/// Door collision fix
///
/// Pushes player in the facing direction because doors are 0.1875 blocks thick
/// on Java but 0.1825 blocks thick on Bedrock.
#[derive(Debug, Clone)]
pub struct DoorCollision {
    collision: BlockCollision,
    /// The effective facing direction (accounts for open state)
    facing: DoorFacing,
}

impl DoorCollision {
    /// Create a new door collision
    ///
    /// `horizontal_facing` is the door's facing direction.
    /// `open` indicates if the door is open (rotates the effective facing).
    /// `hinge_right` indicates if the door hinge is on the right side.
    pub fn new(
        boxes: Vec<BoundingBox>,
        horizontal_facing: Direction,
        open: bool,
        hinge_right: bool,
    ) -> Self {
        // Account for door hinge when open
        // Ported from: DoorCollision.java (updated in 36f815382)
        let direction = if open {
            if hinge_right {
                horizontal_facing.counter_clockwise()
            } else {
                horizontal_facing.clockwise()
            }
        } else {
            horizontal_facing
        };

        let facing = match direction {
            Direction::North => DoorFacing::North,
            Direction::East => DoorFacing::East,
            Direction::South => DoorFacing::South,
            Direction::West => DoorFacing::West,
            _ => DoorFacing::North,
        };

        Self {
            collision: BlockCollision::new(boxes),
            facing,
        }
    }

    /// Correct player position for door collision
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
    /// Ported from: DoorCollision.correctPosition() updated in be91861ca
    pub fn correct_position_with_block(
        &self,
        block_collision: &BoundingBox,
        player_collision: &mut BoundingBox,
        ulp_x: f64,
        ulp_z: f64,
    ) {
        match self.facing {
            DoorFacing::North => block_collision.push_out_of_bounding_box(
                player_collision,
                Direction::North,
                0.005 + ulp_z,
            ),
            DoorFacing::East => block_collision.push_out_of_bounding_box(
                player_collision,
                Direction::East,
                0.005 + ulp_x,
            ),
            DoorFacing::South => block_collision.push_out_of_bounding_box(
                player_collision,
                Direction::South,
                0.005 + ulp_z,
            ),
            DoorFacing::West => block_collision.push_out_of_bounding_box(
                player_collision,
                Direction::West,
                0.005 + ulp_x,
            ),
        }
    }

    /// Get the underlying block collision
    pub fn block_collision(&self) -> &BlockCollision {
        &self.collision
    }

    /// Collision remapper metadata, mirroring Java's `@CollisionRemapper(regex = "_door$",
    /// usesParams = true, passDefaultBoxes = true)` annotation on `DoorCollision.java`. Not yet
    /// wired to a live registry loader - see `lantern_collision.rs`'s module doc comment for
    /// what remains.
    pub fn collision_remapper() -> CollisionRemapperConfig {
        CollisionRemapperConfig::new("_door$")
            .with_params(true)
            .with_default_boxes(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ULP: f64 = 0.0001;

    #[test]
    fn test_closed_door_pushes_in_facing_direction() {
        let door = DoorCollision::new(
            vec![BoundingBox::from_min_max(0.0, 0.0, 0.0, 1.0, 1.0, 1.0)],
            Direction::North,
            false,
            false,
        );
        let block_box = BoundingBox::from_min_max(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
        // Player pokes 0.003 blocks into the block's north face (within the 0.005 tolerance).
        let mut player = BoundingBox::from_min_max(0.0, 0.0, -0.003, 0.6, 1.0, 0.003);
        door.correct_position_with_block(&block_box, &mut player, ULP, ULP);
        assert!(
            player.max_z() <= 0.0 + 1e-9,
            "closed north-facing door should push player north, got max_z={}",
            player.max_z()
        );
    }

    #[test]
    fn test_open_door_hinge_right_rotates_counter_clockwise() {
        // horizontal_facing=North, open, hinge_right -> counter-clockwise -> West.
        let door = DoorCollision::new(
            vec![BoundingBox::from_min_max(0.0, 0.0, 0.0, 1.0, 1.0, 1.0)],
            Direction::North,
            true,
            true,
        );
        let block_box = BoundingBox::from_min_max(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
        let mut player = BoundingBox::from_min_max(-0.003, 0.0, 0.0, 0.003, 1.0, 0.6);
        door.correct_position_with_block(&block_box, &mut player, ULP, ULP);
        assert!(
            player.max_x() <= 0.0 + 1e-9,
            "open door with right hinge should push player west, got max_x={}",
            player.max_x()
        );
    }

    #[test]
    fn test_open_door_hinge_left_rotates_clockwise() {
        // horizontal_facing=North, open, !hinge_right -> clockwise -> East.
        let door = DoorCollision::new(
            vec![BoundingBox::from_min_max(0.0, 0.0, 0.0, 1.0, 1.0, 1.0)],
            Direction::North,
            true,
            false,
        );
        let block_box = BoundingBox::from_min_max(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
        let mut player = BoundingBox::from_min_max(0.997, 0.0, 0.0, 1.003, 1.0, 0.6);
        door.correct_position_with_block(&block_box, &mut player, ULP, ULP);
        assert!(
            player.min_x() >= 1.0 - 1e-9,
            "open door with left hinge should push player east, got min_x={}",
            player.min_x()
        );
    }

    #[test]
    fn test_collision_remapper() {
        let config = DoorCollision::collision_remapper();
        let re = regex::Regex::new(&config.regex).unwrap();
        assert!(config.uses_params);
        assert!(config.pass_default_boxes);
        assert!(re.is_match("oak_door"));
        assert!(re.is_match("iron_door"));
        assert!(!re.is_match("door"));
    }
}
