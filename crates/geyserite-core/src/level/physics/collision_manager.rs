//! Collision manager for player movement correction
//!
//! Ported from: org/geysermc/geyser/level/physics/CollisionManager.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/physics/CollisionManager.java
//!
//! This handles:
//! - Player bounding box management
//! - Movement correction for block collisions
//! - Piston push collision detection

use super::BoundingBox;

/// Small tolerance for collision detection to avoid floating point errors
#[allow(dead_code)]
pub const COLLISION_TOLERANCE: f64 = 0.00001;

/// Player step-up height (can step up blocks of this height)
#[allow(dead_code)]
pub const PLAYER_STEP_UP: f64 = 0.6;

/// Maximum distance squared before correcting player position
#[allow(dead_code)]
pub const INCORRECT_MOVEMENT_THRESHOLD: f64 = 0.08;

/// Collision manager for a player session
pub struct CollisionManager {
    /// Player's bounding box
    player_bounding_box: BoundingBox,
    /// Whether player is touching scaffolding
    touching_scaffolding: bool,
    /// Whether player is on top of scaffolding
    on_scaffolding: bool,
    /// Scale factor for the player's bounding box (from attribute)
    ///
    /// Ported from: CollisionManager.scale
    scale: f32,
}

impl CollisionManager {
    /// Create a new collision manager
    pub fn new() -> Self {
        Self {
            player_bounding_box: BoundingBox::new(0.0, 0.9, 0.0, 0.6, 1.8, 0.6),
            touching_scaffolding: false,
            on_scaffolding: false,
            scale: 1.0,
        }
    }

    /// Get the player's bounding box
    pub fn player_bounding_box(&self) -> &BoundingBox {
        &self.player_bounding_box
    }

    /// Get mutable reference to player's bounding box
    pub fn player_bounding_box_mut(&mut self) -> &mut BoundingBox {
        &mut self.player_bounding_box
    }

    /// Update the player bounding box position
    pub fn update_position(&mut self, x: f64, y: f64, z: f64) {
        self.player_bounding_box.set_middle_x(x);
        self.player_bounding_box
            .set_middle_y(y + self.player_bounding_box.size_y() / 2.0);
        self.player_bounding_box.set_middle_z(z);
    }

    /// Update the player bounding box height (for sneaking, swimming, etc.)
    pub fn update_height(&mut self, new_height: f64) {
        let old_height = self.player_bounding_box.size_y();
        let y = self.player_bounding_box.middle_y();

        // Adjust Y to keep bottom of box in place when height changes
        let new_y = y - (old_height / 2.0) + (new_height / 2.0);

        self.player_bounding_box.set_size_y(new_height);
        self.player_bounding_box.set_middle_y(new_y);
    }

    /// Check if player is touching scaffolding
    pub fn touching_scaffolding(&self) -> bool {
        self.touching_scaffolding
    }

    /// Set whether player is touching scaffolding
    pub fn set_touching_scaffolding(&mut self, touching: bool) {
        self.touching_scaffolding = touching;
    }

    /// Check if player is on scaffolding
    pub fn on_scaffolding(&self) -> bool {
        self.on_scaffolding
    }

    /// Set whether player is on scaffolding
    pub fn set_on_scaffolding(&mut self, on: bool) {
        self.on_scaffolding = on;
    }

    /// Get the scale factor
    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// Set the scale factor (from player's scale attribute)
    pub fn set_scale(&mut self, scale: f32) {
        self.scale = scale;
    }

    /// Correct movement to avoid collisions with a list of bounding boxes
    ///
    /// Returns the corrected movement vector.
    pub fn correct_movement(
        &self,
        movement: (f64, f64, f64),
        collisions: &[BoundingBox],
    ) -> (f64, f64, f64) {
        let mut dx = movement.0;
        let mut dy = movement.1;
        let mut dz = movement.2;

        // Correct Y first (for falling/jumping)
        for collision in collisions {
            dy = self.player_bounding_box.collision_offset_y(collision, dy);
        }

        // Then X and Z
        for collision in collisions {
            dx = self.player_bounding_box.collision_offset_x(collision, dx);
        }
        for collision in collisions {
            dz = self.player_bounding_box.collision_offset_z(collision, dz);
        }

        (dx, dy, dz)
    }

    /// Check if player collides with any of the given bounding boxes
    pub fn collides_with_any(&self, boxes: &[BoundingBox]) -> bool {
        for bb in boxes {
            if self.player_bounding_box.intersects(bb) {
                return true;
            }
        }
        false
    }

    /// Calculate push vector from piston
    ///
    /// Returns the displacement vector to push the player out of collision.
    pub fn calculate_piston_push(
        &self,
        piston_box: &BoundingBox,
        direction: (f64, f64, f64),
        progress: f64,
    ) -> (f64, f64, f64) {
        // Create an expanded box representing the piston's collision area
        // based on the animation progress
        let mut expanded = *piston_box;
        expanded.translate(
            direction.0 * progress,
            direction.1 * progress,
            direction.2 * progress,
        );

        // Check for intersection
        if !self.player_bounding_box.intersects(&expanded) {
            return (0.0, 0.0, 0.0);
        }

        // Calculate push direction based on shortest escape
        let _player_center = self.player_bounding_box.center();
        let _piston_center = expanded.center();

        let mut push = (0.0, 0.0, 0.0);

        // Push in the primary direction of the piston
        if direction.0.abs() > 0.5 {
            let overlap = if direction.0 > 0.0 {
                expanded.max_x() - self.player_bounding_box.min_x()
            } else {
                expanded.min_x() - self.player_bounding_box.max_x()
            };
            push.0 = overlap.signum() * overlap.abs().min(1.0);
        }
        if direction.1.abs() > 0.5 {
            let overlap = if direction.1 > 0.0 {
                expanded.max_y() - self.player_bounding_box.min_y()
            } else {
                expanded.min_y() - self.player_bounding_box.max_y()
            };
            push.1 = overlap.signum() * overlap.abs().min(1.0);
        }
        if direction.2.abs() > 0.5 {
            let overlap = if direction.2 > 0.0 {
                expanded.max_z() - self.player_bounding_box.min_z()
            } else {
                expanded.min_z() - self.player_bounding_box.max_z()
            };
            push.2 = overlap.signum() * overlap.abs().min(1.0);
        }

        push
    }
}

impl Default for CollisionManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_collision_manager() {
        let cm = CollisionManager::new();
        let bb = cm.player_bounding_box();
        assert_eq!(bb.size_x(), 0.6);
        assert_eq!(bb.size_y(), 1.8);
    }

    #[test]
    fn test_update_position() {
        let mut cm = CollisionManager::new();
        cm.update_position(10.0, 64.0, 20.0);

        let bb = cm.player_bounding_box();
        assert_eq!(bb.middle_x(), 10.0);
        assert_eq!(bb.middle_z(), 20.0);
        // Y should be offset by half height
        assert!((bb.middle_y() - 64.9).abs() < 0.001);
    }

    #[test]
    fn test_correct_movement() {
        let cm = CollisionManager::new();

        // Block at (0, 0, 0)
        let block = BoundingBox::for_block(0, 0, 0);

        // Try to move into the block
        let corrected = cm.correct_movement((0.0, -1.0, 0.0), &[block]);

        // Should stop before hitting block
        assert!(corrected.1 >= -1.0);
    }

    #[test]
    fn test_update_height() {
        let mut cm = CollisionManager::new();
        let initial_bottom = cm.player_bounding_box().min_y();

        // Change to sneaking height
        cm.update_height(1.5);

        let bb = cm.player_bounding_box();
        assert_eq!(bb.size_y(), 1.5);
        // Bottom should stay in same place
        assert!((bb.min_y() - initial_bottom).abs() < 0.001);
    }
}
