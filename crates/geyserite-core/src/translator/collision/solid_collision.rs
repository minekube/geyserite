//! Solid collision for full blocks
//!
//! Ported from: org/geysermc/geyser/translator/collision/SolidCollision.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/collision/SolidCollision.java

use crate::level::physics::BoundingBox;
use crate::translator::collision::{BlockCollision, CollisionRemapperConfig};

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

    /// Collision remapper metadata, mirroring Java's `@CollisionRemapper(regex =
    /// "shulker_box$")` annotation on `SolidCollision.java` - shulker boxes have no collision
    /// in the mappings data since their actual collision depends on NBT data, so they're
    /// treated as a full solid cube instead. Note: unlike the other fixes in this directory,
    /// this one has neither `usesParams` nor `passDefaultBoxes` set (Java constructs
    /// `SolidCollision` with `null` boxes and always uses the full-cube box - see
    /// `CollisionRegistryLoader.instantiateCollision`'s `type.getDeclaredConstructor(BlockState.class)`
    /// path). Not yet wired to a live registry loader - see `lantern_collision.rs`'s module doc
    /// comment (in `fixes/`) for what remains.
    pub fn collision_remapper() -> CollisionRemapperConfig {
        CollisionRemapperConfig::new("shulker_box$")
    }
}

impl Default for SolidCollision {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_collision_remapper() {
        let config = SolidCollision::collision_remapper();
        let re = regex::Regex::new(&config.regex).unwrap();
        assert!(!config.uses_params);
        assert!(!config.pass_default_boxes);
        assert!(re.is_match("shulker_box"));
        assert!(re.is_match("white_shulker_box"));
        assert!(!re.is_match("chest"));
    }
}
