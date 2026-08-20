//! Scaffolding collision handling
//!
//! Ported from: org/geysermc/geyser/translator/collision/fixes/ScaffoldingCollision.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/collision/fixes/ScaffoldingCollision.java
//!
//! In order for scaffolding to work on Bedrock, entity flags need to be sent to the player.
//! Also handles bottom scaffolding step-up when stability_distance != 0.

use crate::level::physics::{Axis, BoundingBox, CollisionManager};
use crate::session::GeyserSession;
use crate::translator::collision::block_collision::COLLISION_TOLERANCE;
use crate::translator::collision::{BlockCollision, CollisionRemapperConfig};

/// Scaffolding collision handler
///
/// Handles scaffolding entity flags and bottom scaffolding step-up.
/// This overrides the base `correctPosition` entirely rather than using
/// `correctPosition(session, x, y, z, blockCollision, playerCollision)`.
#[derive(Debug, Clone)]
pub struct ScaffoldingCollision {
    collision: BlockCollision,
    /// Whether this is a bottom scaffolding with non-zero stability distance
    bottom: bool,
}

impl ScaffoldingCollision {
    /// Create a new scaffolding collision
    ///
    /// `bottom` should be true if Properties.BOTTOM is true and stability_distance != 0
    pub fn new(default_boxes: Vec<BoundingBox>, bottom: bool) -> Self {
        Self {
            collision: BlockCollision::new(default_boxes),
            bottom,
        }
    }

    /// Correct player position for scaffolding
    ///
    /// This checks intersection with scaffolding blocks and sets the appropriate entity flags
    /// on the collision manager. Also handles bottom scaffolding step-up.
    pub fn correct_position(
        &self,
        session: &GeyserSession,
        collision_manager: &mut CollisionManager,
        x: i32,
        y: i32,
        z: i32,
        player_collision: &mut BoundingBox,
    ) {
        let original_size_y = player_collision.size_y();
        let original_middle_y = player_collision.middle_y();

        // Hack to not check below the player - matches Java's ScaffoldingCollision.correctPosition
        // verbatim (same comment, same 0.001/0.002 nudge); this is Java's own workaround, not an
        // incomplete Rust port.
        player_collision.set_size_y(original_size_y - 0.001);
        player_collision.set_middle_y(original_middle_y + 0.002);

        let intersected = self
            .collision
            .check_intersection_i(x, y, z, player_collision);

        player_collision.set_size_y(original_size_y);
        player_collision.set_middle_y(original_middle_y);

        let can_stand_on =
            player_collision.get_min(Axis::Y) >= (y + 1) as f64 && !session.sneaking();

        // If these conditions are met, the scaffolding will have a bottom collision that is
        // 0.125 block high. However, this is not the case in Bedrock, so we push the player
        // up by 0.125 blocks so the player won't get setback.
        if !can_stand_on && self.bottom && player_collision.get_min(Axis::Y) >= y as f64 {
            let distance = y as f64 + 0.125 - player_collision.get_min(Axis::Y);
            if distance.abs() < 0.125 + COLLISION_TOLERANCE * 1.01 {
                player_collision.translate(0.0, distance, 0.0);
            }
        }

        if intersected {
            collision_manager.set_touching_scaffolding(true);
            collision_manager.set_on_scaffolding(true);
        } else {
            // Hack to check slightly below the player - matches Java's ScaffoldingCollision
            // verbatim; intentional, not an incomplete Rust port.
            player_collision.set_size_y(original_size_y + 0.001);
            player_collision.set_middle_y(original_middle_y - 0.002);

            if self
                .collision
                .check_intersection_i(x, y, z, player_collision)
            {
                collision_manager.set_on_scaffolding(true);
            }

            player_collision.set_size_y(original_size_y);
            player_collision.set_middle_y(original_middle_y);
        }
    }

    /// Get the underlying block collision
    pub fn block_collision(&self) -> &BlockCollision {
        &self.collision
    }

    /// Collision remapper metadata, mirroring Java's `@CollisionRemapper(regex =
    /// "^scaffolding$", usesParams = true, passDefaultBoxes = true)` annotation on
    /// `ScaffoldingCollision.java`. Not yet wired to a live registry loader - see
    /// `lantern_collision.rs`'s module doc comment for what remains.
    pub fn collision_remapper() -> CollisionRemapperConfig {
        CollisionRemapperConfig::new("^scaffolding$")
            .with_params(true)
            .with_default_boxes(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scaffolding_collision_creation() {
        let boxes = vec![BoundingBox::new(0.5, 0.5, 0.5, 1.0, 1.0, 1.0)];
        let collision = ScaffoldingCollision::new(boxes, false);
        assert_eq!(collision.block_collision().bounding_boxes().len(), 1);
    }

    #[test]
    fn test_collision_remapper() {
        let config = ScaffoldingCollision::collision_remapper();
        let re = regex::Regex::new(&config.regex).unwrap();
        assert!(config.uses_params);
        assert!(config.pass_default_boxes);
        assert!(re.is_match("scaffolding"));
        assert!(!re.is_match("chest"));
    }
}
