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
//!
//! `correct_position`'s fall-through check now calls
//! [`crate::level::physics::CollisionManager::correct_movement_for_collisions`], matching
//! Java's `session.getCollisionManager().correctMovementForCollisions(...)` (see that method's
//! doc comment for the world-querying block-ID dispatch it performs). That call is only
//! *effective* once `BlockRegistries::collisions()` is populated with real per-block-state
//! collision data (still unported - see the doc comment inside `correct_position` below and
//! `lantern_collision.rs`'s module doc comment) and once something actually constructs
//! `ChestCollision` for real chest block states (also still unported, same registry gap) -
//! until both land, this file is not reachable from the live movement pipeline at all: nothing
//! in this port currently calls `BlockCollision::correct_position`/`correct_position_with_fix`
//! from player movement handling (no `GeyserSession` field holds a `CollisionManager`, and no
//! Bedrock movement translator invokes one), so none of the fix types in `fixes/` execute in
//! production yet regardless of the registry. That wiring is a separate, broader gap outside
//! this file's scope.

use crate::level::physics::{Axis, BoundingBox, CollisionManager};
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
        // Ported from upstream commit range be91861ca..b29a87a64ca63df2284a5458c8c38c6e6876a400
        // (touches ChestCollision.java): Java calls
        // `session.getCollisionManager().correctMovementForCollisions(Vector3d.from(0, beforeYVelocity, 0), previous, true, false)`
        // instead of computing the offset from just this chest's own collision boxes - that
        // checks ALL surrounding block collisions at `previous`, not only this block's, which
        // is the broader/more correct fix (resolves GeyserMC/Geyser#3277 and #4955 more fully).
        // `CollisionManager::correct_movement_for_collisions` (level/physics/collision_manager.rs)
        // now provides that world-querying capability (session-aware iteration over collidable
        // blocks via `session.chunk_cache()`/`session.piston_cache()`, dispatched per block ID
        // through `BlockUtils::get_collision` / `BlockRegistries::collisions()`).
        //
        // NOTE: `BlockRegistries::collisions()` (see `registry/block.rs`) is not yet populated
        // in production - there is no `collisions.nbt` loader wired up, and even once one
        // exists, its value type (`BlockCollision`) can only hold the generic/base collision
        // shape, not fix-specific subtypes like `ChestCollision` itself (Rust has no runtime
        // type identity the way Java's `instanceof` does for `CollisionRegistryLoader`'s
        // per-block-state dispatch - see `lantern_collision.rs`'s module doc comment for the
        // full picture). Until that's built, this call queries a registry that returns `None`
        // for every block, which - like Java's own `blockCollision != null` guard - means no
        // world blocks are found to correct against; the broader query below is nonetheless
        // wired correctly and becomes fully live the moment that registry is populated, with no
        // further changes needed in this file.
        let y_velocity = before_y_velocity.max(
            CollisionManager::correct_movement_for_collisions(
                session,
                (0.0, before_y_velocity, 0.0),
                &previous,
                true,
                false,
            )
            .1,
        );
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
