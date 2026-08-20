//! Lantern collision fix
//!
//! Ported from: org/geysermc/geyser/translator/collision/fixes/LanternCollision.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/collision/fixes/LanternCollision.java
//!
//! Lantern is 0.0625 blocks higher on Java. Hanging lanterns push down, non-hanging push up.
//!
//! Regex includes upstream commit e7a41c951 ("Fix: Copper lantern collisions"), which extended
//! Java's `@CollisionRemapper(regex = "^lantern$|^soul_lantern$")` to
//! `"^lantern$|^soul_lantern$|^.*copper_lantern$"` - see [`collision_remapper`].
//!
//! NOTE on dispatch: this file's `correct_position_with_block` (the block-specific push logic
//! below) is now actually invoked - see `correct_position`, which routes through
//! `BlockCollision::correct_position_with_fix` (see that method's doc comment in
//! `block_collision.rs` for why the naive `self.collision.correct_position(...)` delegation
//! used to silently no-op this). What's still NOT ported is the *outer* dispatch: nothing yet
//! maps a Java block state ID to "construct a `LanternCollision` with `hanging` read from this
//! state's `Properties.HANGING` value" - that requires (a) loading collision box data from
//! `collisions.nbt` (Java: `CollisionRegistryLoader`) and (b) a generic per-block-state property
//! decoder (Java: `BlockState.getValue(Properties.HANGING)`), neither of which exists in this
//! port yet (see the ad-hoc, block-specific derivations in
//! `registry/populator/block.rs`'s `lectern_has_book` handling and
//! `level/block/chest_block.rs::get_chest_type` for the closest analogues - both hand-roll a
//! single property from block-state ID ordering rather than a general decoder). Building that
//! generically enough to cover all 8 parameterized fixes in this directory correctly is a
//! separate, larger task; `BlockRegistries::collisions()` (`registry/block.rs`) remains
//! unpopulated in production until it lands.

use crate::level::physics::{BoundingBox, Direction};
use crate::session::GeyserSession;
use crate::translator::collision::block_collision::COLLISION_TOLERANCE;
use crate::translator::collision::{BlockCollision, CollisionRemapperConfig};

/// Maximum push distance for lantern collision fix
const MAX_PUSH_DISTANCE: f64 = 0.0625 + COLLISION_TOLERANCE * 1.01;

/// Lantern collision fix
///
/// Lanterns are 0.0625 blocks higher on Java. Hanging lanterns push down,
/// non-hanging lanterns push up.
#[derive(Debug, Clone)]
pub struct LanternCollision {
    collision: BlockCollision,
    /// Whether the lantern is hanging
    hanging: bool,
}

impl LanternCollision {
    /// Create a new lantern collision
    ///
    /// `hanging` should be true if the lantern is in a hanging state
    pub fn new(boxes: Vec<BoundingBox>, hanging: bool) -> Self {
        Self {
            collision: BlockCollision::new(boxes),
            hanging,
        }
    }

    /// Correct player position for lantern collision
    ///
    /// Routes through `correct_position_with_fix` so `correct_position_with_block` below is
    /// actually invoked for each intersecting box - see the module doc comment.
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
            |block_collision, player_collision, _ulp_x, _ulp_z| {
                self.correct_position_with_block(block_collision, player_collision);
            },
        );
    }

    /// Block-specific correction: push down for hanging, up for non-hanging
    pub fn correct_position_with_block(
        &self,
        block_collision: &BoundingBox,
        player_collision: &mut BoundingBox,
    ) {
        if self.hanging {
            block_collision.push_out_of_bounding_box(
                player_collision,
                Direction::Down,
                MAX_PUSH_DISTANCE,
            );
        } else {
            block_collision.push_out_of_bounding_box(
                player_collision,
                Direction::Up,
                MAX_PUSH_DISTANCE,
            );
        }
    }

    /// Get the underlying block collision
    pub fn block_collision(&self) -> &BlockCollision {
        &self.collision
    }

    /// Collision remapper metadata, mirroring Java's
    /// `@CollisionRemapper(regex = "^lantern$|^soul_lantern$|^.*copper_lantern$", usesParams =
    /// true, passDefaultBoxes = true)` annotation on `LanternCollision.java` as of upstream
    /// commit e7a41c951 ("Fix: Copper lantern collisions"). Matches against a block's clean
    /// identifier (namespace and block-state properties stripped), e.g. `lantern`,
    /// `soul_lantern`, `copper_lantern`, `exposed_copper_lantern`, `weathered_copper_lantern`,
    /// `oxidized_copper_lantern`, `waxed_copper_lantern`, etc.
    ///
    /// Not yet wired to a live registry loader - see the module doc comment.
    pub fn collision_remapper() -> CollisionRemapperConfig {
        CollisionRemapperConfig::new("^lantern$|^soul_lantern$|^.*copper_lantern$")
            .with_params(true)
            .with_default_boxes(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hanging_lantern_pushes_down() {
        let lantern = LanternCollision::new(vec![BoundingBox::new(0.5, 0.5, 0.5, 1.0, 1.0, 1.0)], true);
        let block_box = BoundingBox::new(0.5, 0.5, 0.5, 1.0, 1.0, 1.0); // world-space [0,1]
        // Player pokes 0.05 blocks into the block's bottom face (within push tolerance).
        let mut player = BoundingBox::new(0.0, 0.0, 0.0, 0.6, 0.1, 0.6); // spans [-0.05, 0.05]
        lantern.correct_position_with_block(&block_box, &mut player);
        // Pushed down: player's max_y should now be at (or below) the block's min_y (0.0).
        assert!(
            player.max_y() <= 0.0 + 1e-9,
            "hanging lantern should push player down below the block, got max_y={}",
            player.max_y()
        );
    }

    #[test]
    fn test_non_hanging_lantern_pushes_up() {
        let lantern = LanternCollision::new(vec![BoundingBox::new(0.5, 0.5, 0.5, 1.0, 1.0, 1.0)], false);
        let block_box = BoundingBox::new(0.5, 0.5, 0.5, 1.0, 1.0, 1.0); // world-space [0,1]
        // Player pokes 0.05 blocks into the block's top face (within push tolerance).
        let mut player = BoundingBox::new(0.0, 1.0, 0.0, 0.6, 0.1, 0.6); // spans [0.95, 1.05]
        lantern.correct_position_with_block(&block_box, &mut player);
        // Pushed up: player's min_y should now be at (or above) the block's max_y (1.0).
        assert!(
            player.min_y() >= 1.0 - 1e-9,
            "non-hanging lantern should push player up above the block, got min_y={}",
            player.min_y()
        );
    }

    #[test]
    fn test_lantern_push_beyond_tolerance_is_ignored() {
        // Player is far from the push-away tolerance (0.0625ish) - push should not apply.
        let lantern = LanternCollision::new(vec![BoundingBox::new(0.5, 0.5, 0.5, 1.0, 1.0, 1.0)], false);
        let block_box = BoundingBox::new(0.5, 0.5, 0.5, 1.0, 1.0, 1.0);
        let mut player = BoundingBox::new(0.0, 0.25, 0.0, 0.6, 0.5, 0.6); // min_y = 0.0, far below max_y=1.0
        let original = player;
        lantern.correct_position_with_block(&block_box, &mut player);
        assert_eq!(player, original, "push should not apply beyond the tolerance distance");
    }

    #[test]
    fn test_collision_remapper_matches_all_lantern_variants() {
        let config = LanternCollision::collision_remapper();
        let re = regex::Regex::new(&config.regex).unwrap();
        assert!(config.uses_params);
        assert!(config.pass_default_boxes);

        for matching in [
            "lantern",
            "soul_lantern",
            "copper_lantern",
            "exposed_copper_lantern",
            "weathered_copper_lantern",
            "oxidized_copper_lantern",
            "waxed_copper_lantern",
            "waxed_exposed_copper_lantern",
            "waxed_weathered_copper_lantern",
            "waxed_oxidized_copper_lantern",
        ] {
            assert!(re.is_match(matching), "expected regex to match `{matching}`");
        }

        for non_matching in ["lantern_dye", "chest", "sea_lantern", "campfire"] {
            assert!(
                !re.is_match(non_matching),
                "expected regex NOT to match `{non_matching}`"
            );
        }
    }
}
