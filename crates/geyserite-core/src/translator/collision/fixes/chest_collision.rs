//! Chest collision fix
//!
//! Ported from: org/geysermc/geyser/translator/collision/fixes/ChestCollision.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/collision/fixes/ChestCollision.java
//!
//! Chests are 0.875 blocks thick on Java but 0.95 blocks thick on Bedrock.
//! This fix corrects the Y position when the player falls onto a chest.
//!
//! NOTE on dispatch: unlike Lantern/Bell/Conduit/EndPortal/SeaPickle/Door/Trapdoor/GlassPane
//! (see `lantern_collision.rs`'s module doc comment), Chest doesn't hook into
//! `BlockCollision`'s per-box `correct_position_with_block` extension point at all - in Java,
//! `ChestCollision` overrides the *outer* `correctPosition(session, x, y, z, playerCollision)`
//! directly (calling `super.correctPosition(...)` first, then adding its own Y-correction
//! logic below), which this file already mirrors correctly as a self-contained method. So
//! there's nothing to "unbreak" here the way there was for the per-box-hook fixes - once the
//! outer block-ID -> fix-instance registry (still unported, see `lantern_collision.rs`) calls
//! `ChestCollision::correct_position`, this method's logic runs as-is.

use crate::level::physics::{Axis, BoundingBox};
use crate::session::GeyserSession;
use crate::translator::collision::block_collision::COLLISION_TOLERANCE;
use crate::translator::collision::{BlockCollision, CollisionRemapperConfig};

/// Chest collision fix
///
/// Corrects Y position when the player falls onto a chest, because chests are
/// 0.875 blocks thick on Java but 0.95 blocks on Bedrock. This resolves issues
/// where the player gets stuck or mispositioned on top of chests.
///
/// Resolves #3277 and #4955
#[derive(Debug, Clone)]
pub struct ChestCollision {
    collision: BlockCollision,
}

impl ChestCollision {
    /// Create a new chest collision
    pub fn new(boxes: Vec<BoundingBox>) -> Self {
        Self {
            collision: BlockCollision::new(boxes),
        }
    }

    /// Correct player position for chest collision
    ///
    /// This overrides the base correctPosition to add Y correction logic
    /// after the base collision correction.
    pub fn correct_position(
        &self,
        session: &GeyserSession,
        x: i32,
        y: i32,
        z: i32,
        player_collision: &mut BoundingBox,
    ) {
        // Run base correction first
        self.collision
            .correct_position(session, x, y, z, player_collision);

        let player = session.player_entity();

        // Player didn't fall on the blocks yet, no need to move them down.
        if !player.is_colliding_vertically() {
            return;
        }

        let collision_expansion = COLLISION_TOLERANCE * 2.0;
        // Slightly expand the collision so we can see if the player is actually colliding with the block or not.
        player_collision.set_size_y(player_collision.size_y() + collision_expansion);

        let before_y_velocity = player.last_tick_end_velocity_y();
        // If the player is already colliding with the block or player velocity y is larger than 0,
        // then the player likely does not need a correction
        if before_y_velocity > 0.0
            || player_collision.get_min(Axis::Y) - player.position_y() > 0.0
            || self
                .collision
                .check_intersection_i(x, y, z, player_collision)
        {
            player_collision.set_size_y(player_collision.size_y() - collision_expansion);
            return;
        }
        player_collision.set_size_y(player_collision.size_y() - collision_expansion);

        // Create a copy of the collision at the player's previous position
        let mut previous = *player_collision;
        previous.set_middle_x(player.position_x());
        previous.set_middle_y(player.position_y() + (player_collision.size_y() / 2.0));
        previous.set_middle_z(player.position_z());

        // Check for chest bug: grab the player velocity from last tick then apply collision on it,
        // if the player can still fall then correct their position to fall down.
        //
        // TODO: blocked on CollisionManager not having a correctMovementForCollisions-equivalent
        // (upstream commit within be91861ca..b29a87a64ca63df2284a5458c8c38c6e6876a400, touches
        // ChestCollision.java). Java now calls
        // `session.getCollisionManager().correctMovementForCollisions(Vector3d.from(0, beforeYVelocity, 0), previous, true, false)`
        // instead of computing the offset from just this chest's own collision boxes - that
        // checks ALL surrounding block collisions at `previous`, not only this block's, which
        // is a broader/more correct fix (resolves GeyserMC/Geyser#3277 and #4955 more fully).
        // The current Rust `CollisionManager::correct_movement` (level/physics/collision_manager.rs)
        // takes pre-gathered boxes rather than querying the world around a position, so this
        // can't be ported as a drop-in replacement yet - needs that broader querying capability
        // first (session-aware iteration over collidable blocks, dispatch through a block-ID ->
        // BlockCollision-fix registry - the latter is also unported, see `lantern_collision.rs`'s
        // module doc comment).
        //
        // NOTE: this is a *different* blocker from `SingleChestInventoryTranslator::prepare_inventory`'s
        // real-block-reuse gap (`translator/inventory/chest/single_chest_inventory_translator.rs`),
        // which needs a generic per-Java-block-state property decoder. That decoder wouldn't help
        // here - this fix needs a movement/collision *query* capability over the world, not a
        // block-state *property* decoder. Both stem from the same general immaturity of the
        // world-querying/collision subsystem in this port, but are independent, unrelated pieces
        // of missing infrastructure that live outside `translator/collision/`
        // (`level/physics/collision_manager.rs`) and outside `translator/inventory/chest/`
        // (`registry/populator/block.rs`) respectively - neither is fixable from within this file.
        let y_velocity = before_y_velocity.max(self.collision.compute_collision_offset(
            x as f64,
            y as f64,
            z as f64,
            &previous,
            Axis::Y,
            before_y_velocity,
        ));
        // Player velocity is close enough, no need to correct. Avoid moving player position silently
        // if possible. Also don't move the player upwards.
        if (before_y_velocity - y_velocity).abs() <= COLLISION_TOLERANCE
            || y_velocity > COLLISION_TOLERANCE
        {
            return;
        }

        previous.translate(0.0, y_velocity, 0.0);
        player_collision.set_middle_y(previous.middle_y());
    }

    /// Get the underlying block collision
    pub fn block_collision(&self) -> &BlockCollision {
        &self.collision
    }

    /// Collision remapper metadata, mirroring Java's `@CollisionRemapper(regex = "^chest$",
    /// passDefaultBoxes = true)` annotation on `ChestCollision.java`. Not yet wired to a live
    /// registry loader - see `lantern_collision.rs`'s module doc comment for what remains.
    pub fn collision_remapper() -> CollisionRemapperConfig {
        CollisionRemapperConfig::new("^chest$").with_default_boxes(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_collision_remapper() {
        let config = ChestCollision::collision_remapper();
        let re = regex::Regex::new(&config.regex).unwrap();
        assert!(config.pass_default_boxes);
        assert!(re.is_match("chest"));
        assert!(!re.is_match("trapped_chest"));
        assert!(!re.is_match("ender_chest"));
    }
}
