//! Door collision fix
//!
//! Ported from: org/geysermc/geyser/translator/collision/fixes/DoorCollision.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/collision/fixes/DoorCollision.java
//!
//! Doors are 0.1875 blocks thick on Java but 0.1825 blocks thick on Bedrock.

use crate::level::physics::{BoundingBox, Direction};
use crate::session::GeyserSession;
use crate::translator::collision::BlockCollision;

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
}
