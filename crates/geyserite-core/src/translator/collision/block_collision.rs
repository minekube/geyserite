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

use crate::level::physics::{Axis, BoundingBox};

/// Collision tolerance constant
pub const COLLISION_TOLERANCE: f64 = 0.00001;

/// Maximum step-up distance in Minecraft (for beds)
pub const MAX_STEP_UP: f64 = 0.5625;

/// Player collision size (width/depth)
pub const PLAYER_COLLISION_SIZE: f64 = 0.6;

/// Block collision data
///
/// Contains bounding boxes for collision detection and position correction.
#[derive(Debug, Clone)]
pub struct BlockCollision {
    /// Bounding boxes that make up this collision shape
    bounding_boxes: Vec<BoundingBox>,
    /// Tolerance for step-up logic (usually 1.0 for beds)
    push_up_tolerance: f64,
    /// Tolerance for push-away from faces
    push_away_tolerance: f64,
}

impl BlockCollision {
    /// Create a new block collision
    pub fn new(boxes: Vec<BoundingBox>) -> Self {
        Self {
            bounding_boxes: boxes,
            push_up_tolerance: 1.0,
            push_away_tolerance: COLLISION_TOLERANCE * 1.1,
        }
    }

    /// Create with custom push-up tolerance
    pub fn with_push_up_tolerance(boxes: Vec<BoundingBox>, tolerance: f64) -> Self {
        Self {
            bounding_boxes: boxes,
            push_up_tolerance: tolerance,
            push_away_tolerance: COLLISION_TOLERANCE * 1.1,
        }
    }

    /// Get the bounding boxes
    pub fn bounding_boxes(&self) -> &[BoundingBox] {
        &self.bounding_boxes
    }

    /// Called before position correction.
    ///
    /// This is an extension point meant to be overridden by specific block types
    /// (e.g., GrassPathCollision) that need custom correction logic before the
    /// main correction runs.
    ///
    /// The base implementation is intentionally a no-op - parameters are unused
    /// in the default case but used in overriding implementations.
    pub fn before_correct_position(&self, _: i32, _: i32, _: i32, _: &mut BoundingBox) {
        // Default: no-op - subclasses override for block-specific behavior
    }

    /// Correct player position based on collision with this block
    ///
    /// Returns false if the movement is invalid and should be cancelled.
    pub fn correct_position(
        &self,
        x: i32,
        y: i32,
        z: i32,
        player_collision: &mut BoundingBox,
    ) -> bool {
        let mut player_min_y = player_collision.middle_y() - (player_collision.size_y() / 2.0);

        for b in &self.bounding_boxes {
            let box_min_y = (b.middle_y() + y as f64) - (b.size_y() / 2.0);
            let box_max_y = (b.middle_y() + y as f64) + (b.size_y() / 2.0);

            // Create an offset box for intersection check
            let offset_box = BoundingBox::new(
                b.middle_x() + x as f64,
                b.middle_y() + y as f64,
                b.middle_z() + z as f64,
                b.size_x(),
                b.size_y(),
                b.size_z(),
            );

            if offset_box.intersects(player_collision)
                && (player_min_y + self.push_up_tolerance) >= box_min_y
            {
                // Step up if within maximum step height
                if box_max_y - player_min_y <= MAX_STEP_UP {
                    player_collision.translate(0.0, box_max_y - player_min_y, 0.0);
                    player_min_y = player_collision.middle_y() - (player_collision.size_y() / 2.0);
                }
            }

            // Temporarily expand collision for passable check
            let original_size_x = player_collision.size_x();
            let original_size_z = player_collision.size_z();
            player_collision.set_size_x(original_size_x + COLLISION_TOLERANCE * 2.0);
            player_collision.set_size_z(original_size_z + COLLISION_TOLERANCE * 2.0);

            // Push player away from block faces if still intersecting
            if offset_box.intersects(player_collision) {
                let rel_x = player_collision.middle_x() - x as f64;
                let rel_y = player_collision.middle_y() - y as f64;
                let rel_z = player_collision.middle_z() - z as f64;

                // Calculate tolerances with ULP consideration
                let x_ulp = ((player_collision.middle_x().abs() + player_collision.size_x() / 2.0)
                    .max((x.abs() + 1) as f64) as f32)
                    .abs()
                    * f32::EPSILON;
                let z_ulp = ((player_collision.middle_z().abs() + player_collision.size_z() / 2.0)
                    .max((z.abs() + 1) as f64) as f32)
                    .abs()
                    * f32::EPSILON;

                let x_push_tolerance = self.push_away_tolerance.max(x_ulp as f64);
                let z_push_tolerance = self.push_away_tolerance.max(z_ulp as f64);

                // Push from north face (negative Z)
                let north_z = b.middle_z() - (b.size_z() / 2.0);
                let translate_dist = north_z - rel_z - (player_collision.size_z() / 2.0);
                if translate_dist.abs() < z_push_tolerance {
                    player_collision.translate(0.0, 0.0, translate_dist);
                }

                // Push from south face (positive Z)
                let south_z = b.middle_z() + (b.size_z() / 2.0);
                let translate_dist = south_z - rel_z + (player_collision.size_z() / 2.0);
                if translate_dist.abs() < z_push_tolerance {
                    player_collision.translate(0.0, 0.0, translate_dist);
                }

                // Push from east face (positive X)
                let east_x = b.middle_x() + (b.size_x() / 2.0);
                let translate_dist = east_x - rel_x + (player_collision.size_x() / 2.0);
                if translate_dist.abs() < x_push_tolerance {
                    player_collision.translate(translate_dist, 0.0, 0.0);
                }

                // Push from west face (negative X)
                let west_x = b.middle_x() - (b.size_x() / 2.0);
                let translate_dist = west_x - rel_x - (player_collision.size_x() / 2.0);
                if translate_dist.abs() < x_push_tolerance {
                    player_collision.translate(translate_dist, 0.0, 0.0);
                }

                // Push from bottom face
                let bottom_y = b.middle_y() - (b.size_y() / 2.0);
                let translate_dist = bottom_y - rel_y - (player_collision.size_y() / 2.0);
                if translate_dist.abs() < self.push_away_tolerance {
                    player_collision.translate(0.0, translate_dist, 0.0);
                }
            }

            // Restore collision size
            player_collision.set_size_x(PLAYER_COLLISION_SIZE);
            player_collision.set_size_z(PLAYER_COLLISION_SIZE);
        }

        true
    }

    /// Check if any bounding box intersects with the player collision
    pub fn check_intersection(&self, x: f64, y: f64, z: f64, player_collision: &BoundingBox) -> bool {
        self.bounding_boxes.iter().any(|b| {
            let offset_box = BoundingBox::new(
                b.middle_x() + x,
                b.middle_y() + y,
                b.middle_z() + z,
                b.size_x(),
                b.size_y(),
                b.size_z(),
            );
            offset_box.intersects(player_collision)
        })
    }

    /// Check intersection with integer position
    pub fn check_intersection_i(&self, x: i32, y: i32, z: i32, player_collision: &BoundingBox) -> bool {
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
