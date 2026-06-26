//! Block collision handling
//!
//! Ported from:
//! - org/geysermc/geyser/translator/collision/BlockCollision.java
//! - org/geysermc/geyser/translator/collision/OtherCollision.java
//! - org/geysermc/geyser/translator/collision/CollisionRemapper.java
//!
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/translator/collision
//!
//! Handles player collision with blocks for position correction.

use crate::level::physics::{Axis, BoundingBox, Direction};
use crate::session::GeyserSession;

/// Collision tolerance constant
pub const COLLISION_TOLERANCE: f64 = 0.00001;

/// Player collision size (width/depth)
pub const PLAYER_COLLISION_SIZE: f64 = 0.6;

/// Block collision data
///
/// Contains bounding boxes for collision detection and position correction.
#[derive(Debug, Clone)]
pub struct BlockCollision {
    /// Bounding boxes that make up this collision shape
    bounding_boxes: Vec<BoundingBox>,
    /// Tolerance for push-away from faces
    push_away_tolerance: f64,
}

impl BlockCollision {
    /// Create a new block collision
    pub fn new(boxes: Vec<BoundingBox>) -> Self {
        Self {
            bounding_boxes: boxes,
            push_away_tolerance: COLLISION_TOLERANCE * 1.1,
        }
    }

    /// Get the bounding boxes
    pub fn bounding_boxes(&self) -> &[BoundingBox] {
        &self.bounding_boxes
    }

    /// Silently move player bounding box/position out of block when needed.
    ///
    /// Due to floating point errors, or because of block collision differences between
    /// Java and Bedrock, the player could be slightly clipping into a block. We check
    /// if the player is intersecting and push them out. This fixes NoCheatPlus's Passable
    /// check and other anticheat checks.
    ///
    /// Ported from: BlockCollision.correctPosition(GeyserSession, int, int, int, BoundingBox)
    pub fn correct_position(
        &self,
        session: &GeyserSession,
        x: i32,
        y: i32,
        z: i32,
        player_collision: &mut BoundingBox,
    ) {
        let collision_expansion = COLLISION_TOLERANCE * 2.0;
        // Make player collision slightly bigger to pick up on blocks that could cause
        // problems with NoCheatPlus's Passable check.
        player_collision.expand_xyz(collision_expansion, 0.0, collision_expansion);

        for b in &self.bounding_boxes {
            if !b.check_intersection_i(x, y, z, player_collision) {
                continue;
            }

            // Clone the bounding box and translate it to world position
            let mut block_collision = *b;
            block_collision.translate(x as f64, y as f64, z as f64);

            // The ULP should give an upper bound on the floating point error
            let x_ulp = ((player_collision.middle_x().abs() + player_collision.size_x() / 2.0)
                .max((x.abs() + 1) as f64) as f32)
                .abs()
                * f32::EPSILON;
            let z_ulp = ((player_collision.middle_z().abs() + player_collision.size_z() / 2.0)
                .max((z.abs() + 1) as f64) as f32)
                .abs()
                * f32::EPSILON;
            let x_push_away_tolerance = self.push_away_tolerance.max(x_ulp as f64);
            let z_push_away_tolerance = self.push_away_tolerance.max(z_ulp as f64);

            block_collision.push_out_of_bounding_box(
                player_collision,
                Direction::North,
                z_push_away_tolerance,
            );
            block_collision.push_out_of_bounding_box(
                player_collision,
                Direction::South,
                z_push_away_tolerance,
            );
            block_collision.push_out_of_bounding_box(
                player_collision,
                Direction::East,
                x_push_away_tolerance,
            );
            block_collision.push_out_of_bounding_box(
                player_collision,
                Direction::West,
                x_push_away_tolerance,
            );
            block_collision.push_out_of_bounding_box(
                player_collision,
                Direction::Up,
                self.push_away_tolerance,
            );
            block_collision.push_out_of_bounding_box(
                player_collision,
                Direction::Down,
                self.push_away_tolerance,
            );

            self.correct_position_with_block(
                session,
                x,
                y,
                z,
                &block_collision,
                player_collision,
                x_push_away_tolerance,
                z_push_away_tolerance,
            );
        }

        // Revert back to the old collision size.
        player_collision.expand_xyz(-collision_expansion, 0.0, -collision_expansion);
    }

    /// Extension point for block-specific collision fixes.
    ///
    /// Called for each intersecting bounding box after the base push-out logic.
    /// Subclasses override this to apply block-specific corrections.
    ///
    /// `ulp_x` and `ulp_z` are the ULP-based push-away tolerances for the X and Z axes,
    /// passed through so block-specific fixes can use them for scale-aware push distances.
    ///
    /// Ported from: BlockCollision.correctPosition(GeyserSession, int, int, int, BoundingBox, BoundingBox, double, double)
    pub fn correct_position_with_block(
        &self,
        _session: &GeyserSession,
        _x: i32,
        _y: i32,
        _z: i32,
        _block_collision: &BoundingBox,
        _player_collision: &mut BoundingBox,
        _ulp_x: f64,
        _ulp_z: f64,
    ) {
        // Default: no-op - subclasses override for block-specific behavior
    }

    /// Check if any bounding box intersects with the player collision
    pub fn check_intersection(
        &self,
        x: f64,
        y: f64,
        z: f64,
        player_collision: &BoundingBox,
    ) -> bool {
        self.bounding_boxes
            .iter()
            .any(|b| b.check_intersection(x, y, z, player_collision))
    }

    /// Check intersection with integer position
    pub fn check_intersection_i(
        &self,
        x: i32,
        y: i32,
        z: i32,
        player_collision: &BoundingBox,
    ) -> bool {
        self.check_intersection(x as f64, y as f64, z as f64, player_collision)
    }

    /// Compute collision offset along an axis
    pub fn compute_collision_offset(
        &self,
        x: f64,
        y: f64,
        z: f64,
        bounding_box: &BoundingBox,
        axis: Axis,
        mut offset: f64,
    ) -> f64 {
        for b in &self.bounding_boxes {
            // Create offset box
            let offset_box = BoundingBox::new(
                b.middle_x() + x,
                b.middle_y() + y,
                b.middle_z() + z,
                b.size_x(),
                b.size_y(),
                b.size_z(),
            );
            // Use the collision offset methods
            offset = match axis {
                Axis::X => offset_box.collision_offset_x(bounding_box, offset),
                Axis::Y => offset_box.collision_offset_y(bounding_box, offset),
                Axis::Z => offset_box.collision_offset_z(bounding_box, offset),
            };
            if offset.abs() < COLLISION_TOLERANCE {
                return 0.0;
            }
        }
        offset
    }

    /// Check if this collision is below the given bounding box
    pub fn is_below(&self, block_y: i32, bounding_box: &BoundingBox) -> bool {
        let min_y = bounding_box.middle_y() - bounding_box.size_y() / 2.0;
        for b in &self.bounding_boxes {
            let offset = block_y as f64 + b.middle_y() + b.size_y() / 2.0 - min_y;
            if offset > COLLISION_TOLERANCE {
                return false;
            }
        }
        true
    }
}

impl Default for BlockCollision {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

/// "Other" collision - basic collision that just uses the provided boxes
///
/// Ported from: OtherCollision.java
pub type OtherCollision = BlockCollision;

/// Collision remapper configuration
///
/// Ported from: CollisionRemapper.java annotation
#[derive(Debug, Clone)]
pub struct CollisionRemapperConfig {
    /// Regex of block identifiers this collision applies to
    pub regex: String,
    /// Whether a new instance is needed for every block state
    pub uses_params: bool,
    /// Whether default bounding boxes should be passed to constructor
    pub pass_default_boxes: bool,
}

impl CollisionRemapperConfig {
    /// Create a new collision remapper config
    pub fn new(regex: impl Into<String>) -> Self {
        Self {
            regex: regex.into(),
            uses_params: false,
            pass_default_boxes: false,
        }
    }

    /// Set whether this uses params
    pub fn with_params(mut self, uses_params: bool) -> Self {
        self.uses_params = uses_params;
        self
    }

    /// Set whether to pass default boxes
    pub fn with_default_boxes(mut self, pass_default_boxes: bool) -> Self {
        self.pass_default_boxes = pass_default_boxes;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_empty_collision() {
        let collision = BlockCollision::default();
        assert!(collision.bounding_boxes().is_empty());
    }

    #[test]
    fn test_collision_remapper_config() {
        let config = CollisionRemapperConfig::new(".*_slab")
            .with_params(true)
            .with_default_boxes(true);

        assert_eq!(config.regex, ".*_slab");
        assert!(config.uses_params);
        assert!(config.pass_default_boxes);
    }
}
