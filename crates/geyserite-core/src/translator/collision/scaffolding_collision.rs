//! Scaffolding collision handling
//!
//! Ported from: org/geysermc/geyser/translator/collision/ScaffoldingCollision.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/collision/ScaffoldingCollision.java
//!
//! In order for scaffolding to work on Bedrock, entity flags need to be sent to the player

use super::block_collision::BlockCollision;
use crate::level::physics::{BoundingBox, CollisionManager};

/// Scaffolding collision handler
///
/// In order for scaffolding to work on Bedrock, entity flags need to be sent to the player.
/// This collision handler sets the appropriate flags when the player intersects with scaffolding.
#[derive(Debug, Clone)]
pub struct ScaffoldingCollision {
    collision: BlockCollision,
}

impl ScaffoldingCollision {
    /// Create a new scaffolding collision with default bounding boxes
    pub fn new(default_boxes: Vec<BoundingBox>) -> Self {
        Self {
            collision: BlockCollision::new(default_boxes),
        }
    }

    /// Correct player position for scaffolding
    ///
    /// This checks intersection with scaffolding blocks and sets the appropriate entity flags
    /// on the collision manager.
    ///
    /// The bounding box adjustments are intentional workarounds to properly detect scaffolding
    /// intersection. When checking for `touchingScaffolding`, the player's bounding box is
    /// shrunk slightly from the bottom (size reduced by 0.001, middle raised by 0.002) to avoid
    /// false positives from blocks directly below. When checking for `onScaffolding` after no
    /// direct intersection, the bounding box is extended slightly downward to detect scaffolding
    /// the player is standing on.
    pub fn correct_position(
        &self,
        collision_manager: &mut CollisionManager,
        x: i32,
        y: i32,
        z: i32,
        player_collision: &mut BoundingBox,
    ) -> bool {
        let original_size_y = player_collision.size_y();
        let original_middle_y = player_collision.middle_y();

        // Shrink bounding box from bottom to avoid detecting blocks directly below
        player_collision.set_size_y(original_size_y - 0.001);
        player_collision.set_middle_y(original_middle_y + 0.002);

        let intersected = self.collision.check_intersection_i(x, y, z, player_collision);

        player_collision.set_size_y(original_size_y);
        player_collision.set_middle_y(original_middle_y);

        if intersected {
            collision_manager.set_touching_scaffolding(true);
            collision_manager.set_on_scaffolding(true);
        } else {
            // Extend bounding box slightly downward to detect scaffolding we're standing on
            player_collision.set_size_y(original_size_y + 0.001);
            player_collision.set_middle_y(original_middle_y - 0.002);

            if self.collision.check_intersection_i(x, y, z, player_collision) {
                collision_manager.set_on_scaffolding(true);
            }

            player_collision.set_size_y(original_size_y);
            player_collision.set_middle_y(original_middle_y);
        }

        // Normal move correction is not needed for scaffolding
        true
    }

    /// Get the underlying block collision
    pub fn block_collision(&self) -> &BlockCollision {
        &self.collision
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scaffolding_collision_creation() {
        let boxes = vec![BoundingBox::new(0.5, 0.5, 0.5, 1.0, 1.0, 1.0)];
        let collision = ScaffoldingCollision::new(boxes);
        assert_eq!(collision.block_collision().bounding_boxes().len(), 1);
    }
}
