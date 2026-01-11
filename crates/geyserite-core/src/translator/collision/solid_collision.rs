//! Solid collision for full blocks
//!
//! Ported from: org/geysermc/geyser/translator/collision/SolidCollision.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/collision/SolidCollision.java

use crate::level::physics::BoundingBox;
use crate::translator::collision::BlockCollision;

/// Collision for blocks that occupy a full cube (1x1x1)
///
/// Used for blocks like shulker boxes which have no collision in the mappings
/// as their collision depends on NBT data.
#[derive(Debug, Clone)]
pub struct SolidCollision {
    collision: BlockCollision,
}

impl SolidCollision {
    /// Create a solid collision with a full cube bounding box
    pub fn new() -> Self {
        Self {
            collision: BlockCollision::new(vec![BoundingBox::new(
                0.5, 0.5, 0.5, // center
                1.0, 1.0, 1.0, // full size
            )]),
        }
    }

    /// Get the underlying block collision
    pub fn collision(&self) -> &BlockCollision {
        &self.collision
    }
}

impl Default for SolidCollision {
    fn default() -> Self {
        Self::new()
    }
}
