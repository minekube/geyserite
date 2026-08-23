//! Collision manager for player movement correction
//!
//! Ported from: org/geysermc/geyser/level/physics/CollisionManager.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/physics/CollisionManager.java
//!
//! This handles:
//! - Player bounding box management
//! - Movement correction for block collisions
//! - Piston push collision detection

use super::{Axis, BlockPositionIterator, BoundingBox};
use crate::entity::Vec3f;
use crate::session::cache::{ChunkCache, PistonCache};
use crate::session::GeyserSession;
use crate::translator::collision::block_collision::BlockCollision;
use crate::util::block_utils::BlockUtils;

/// Small tolerance for collision detection to avoid floating point errors
#[allow(dead_code)]
pub const COLLISION_TOLERANCE: f64 = 0.00001;

/// Fluid collision box used by [`CollisionManager::get_collision_lava_walking`] for entities
/// that can walk on lava (e.g. Strider).
///
/// Ported from: `CollisionManager.FLUID_COLLISION`
fn fluid_collision() -> BlockCollision {
    BlockCollision::new(vec![BoundingBox::new(0.5, 0.25, 0.5, 1.0, 0.5, 1.0)])
}

/// Player step-up height (can step up blocks of this height)
#[allow(dead_code)]
pub const PLAYER_STEP_UP: f64 = 0.6;

/// Maximum distance squared before correcting player position
#[allow(dead_code)]
pub const INCORRECT_MOVEMENT_THRESHOLD: f64 = 0.08;

/// Margin used when deciding whether a Java teleport lands on top of a collision shape.
///
/// Ported from `CollisionManager.POSITION_ADJUSTMENT_MARGIN`.
const POSITION_ADJUSTMENT_MARGIN: f64 = 0.05;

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

    /// Whether the player's eyes are currently submerged in water.
    ///
    /// Ported from: `CollisionManager.isWaterInEyes()`. The eye position is the player's
    /// feet-level position plus `session.eyeHeight()`, minus one fluid layer's height (matching
    /// Java exactly), floored to a block position and looked up in the local chunk cache.
    pub fn is_water_in_eyes(session: &GeyserSession) -> bool {
        use crate::level::block::get_water_height;

        const NUM_FLUID_LEVELS: f64 = 9.0;

        let position = session.player_entity().position();
        let eye_x = position.x as f64;
        let eye_y = position.y as f64 + session.eye_height() as f64 - 1.0 / NUM_FLUID_LEVELS;
        let eye_z = position.z as f64;

        let block_state = session.chunk_cache().read().get_block_at(
            eye_x.floor() as i32,
            eye_y.floor() as i32,
            eye_z.floor() as i32,
        );
        let water_height = get_water_height(block_state);

        water_height != -1.0 && eye_y < (eye_y.floor() + water_height)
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

    /// Builds an iterator over every block position that could collide with `bb`.
    ///
    /// Ported from: `CollisionManager.collidableBlocksIterator(BoundingBox)`
    pub fn collidable_blocks_iterator(
        piston_cache: &PistonCache,
        bb: &BoundingBox,
    ) -> BlockPositionIterator {
        let pos_x = bb.middle_x();
        let pos_y = bb.middle_y() - (bb.size_y() / 2.0);
        let pos_z = bb.middle_z();

        // Expand volume by 1 in each direction to include moving (piston-pushed) blocks.
        let piston_expand = if piston_cache.has_active_pistons() {
            1.0
        } else {
            0.0
        };

        // Loop through all blocks that could collide
        let min_collision_x =
            (pos_x - ((bb.size_x() / 2.0) + COLLISION_TOLERANCE + piston_expand)).floor() as i32;
        let max_collision_x =
            (pos_x + (bb.size_x() / 2.0) + COLLISION_TOLERANCE + piston_expand).floor() as i32;

        // Y extends 0.5 blocks down because of fence hitboxes
        let min_collision_y =
            (pos_y - 0.5 - COLLISION_TOLERANCE - piston_expand / 2.0).floor() as i32;
        let max_collision_y = (pos_y + bb.size_y() + piston_expand).floor() as i32;

        let min_collision_z =
            (pos_z - ((bb.size_z() / 2.0) + COLLISION_TOLERANCE + piston_expand)).floor() as i32;
        let max_collision_z =
            (pos_z + (bb.size_z() / 2.0) + COLLISION_TOLERANCE + piston_expand).floor() as i32;

        BlockPositionIterator::from_min_max(
            min_collision_x,
            min_collision_y,
            min_collision_z,
            max_collision_x,
            max_collision_y,
            max_collision_z,
        )
    }

    /// Returns the block collision appropriate for entities that can walk on lava (Strider).
    ///
    /// Ported from: `CollisionManager.getCollisionLavaWalking(int, int, BoundingBox)`
    pub fn get_collision_lava_walking(
        block_id: i32,
        block_y: i32,
        bounding_box: &BoundingBox,
    ) -> Option<BlockCollision> {
        if crate::level::block::block_state_values::get_lava_level(block_id) == 0
            && fluid_collision().is_below(block_y, bounding_box)
        {
            return Some(fluid_collision());
        }
        BlockUtils::get_collision(block_id)
    }

    /// Computes the collision-limited offset along a single axis by walking every block
    /// position `iter` yields, dispatching each block's ID to its registered
    /// [`BlockCollision`] (if any) and to the session's [`PistonCache`].
    ///
    /// Ported from: `CollisionManager.computeCollisionOffset(BoundingBox, Axis, double,
    /// BlockPositionIterator, boolean, boolean)`
    fn compute_collision_offset(
        chunk_cache: &ChunkCache,
        piston_cache: &PistonCache,
        bounding_box: &BoundingBox,
        axis: Axis,
        mut offset: f64,
        iter: &mut BlockPositionIterator,
        check_world: bool,
        walk_on_lava: bool,
    ) -> f64 {
        iter.reset();
        while iter.has_next() {
            let x = iter.x();
            let y = iter.y();
            let z = iter.z();

            if check_world {
                let block_id = chunk_cache.get_block_at(x, y, z);

                let block_collision = if walk_on_lava {
                    Self::get_collision_lava_walking(block_id, y, bounding_box)
                } else {
                    BlockUtils::get_collision(block_id)
                };

                // Java also excludes `ScaffoldingCollision` instances here
                // (`!(blockCollision instanceof ScaffoldingCollision)`) since scaffolding's
                // fall-through behavior is handled separately by `ScaffoldingCollision` itself
                // via `session`-level state, not through this generic offset accumulation.
                // `BlockRegistries::collisions()` (see `registry/block.rs`) can currently only
                // ever yield a plain `BlockCollision`, never the `ScaffoldingCollision` wrapper
                // type specifically - Rust has no runtime type identity for that distinction the
                // way Java's `instanceof` does, and the registry's value type would need to
                // become an enum/trait object over the fix wrapper types to represent it. That's
                // part of the same block-ID -> fix-instance dispatch gap described in
                // `translator/collision/fixes/lantern_collision.rs`'s module doc comment, so
                // this exclusion is a no-op today rather than a functional gap introduced here.
                if let Some(block_collision) = block_collision {
                    offset = block_collision.compute_collision_offset(
                        x as f64,
                        y as f64,
                        z as f64,
                        bounding_box,
                        axis,
                        offset,
                    );
                }
            }

            let piston_axis = match axis {
                Axis::X => crate::session::cache::piston_cache::Axis::X,
                Axis::Y => crate::session::cache::piston_cache::Axis::Y,
                Axis::Z => crate::session::cache::piston_cache::Axis::Z,
            };
            offset = piston_cache.compute_collision_offset((x, y, z), piston_axis, offset);

            if offset.abs() < COLLISION_TOLERANCE {
                return 0.0;
            }

            iter.next();
        }
        offset
    }

    /// Silently compensate for movement problems due to collision by checking ALL blocks
    /// surrounding `bounding_box` (not just a single block's own boxes), across all three
    /// axes, and returning the movement vector clipped to whatever those blocks (and any
    /// moving pistons) allow.
    ///
    /// Unlike [`Self::correct_movement`] (which only checks a pre-gathered list of boxes),
    /// this queries `chunk_cache`/`piston_cache` for every block position the movement could
    /// possibly touch, matching Java's broader, more correct collision resolution.
    ///
    /// Ported from: `CollisionManager.correctMovementForCollisions(Vector3d, BoundingBox,
    /// boolean, boolean)`
    pub fn correct_movement_for_collisions_with(
        chunk_cache: &ChunkCache,
        piston_cache: &PistonCache,
        movement: (f64, f64, f64),
        bounding_box: &BoundingBox,
        check_world: bool,
        walk_on_lava: bool,
    ) -> (f64, f64, f64) {
        let (mut movement_x, mut movement_y, mut movement_z) = movement;

        // Java mutates `boundingBox` in place while resolving each axis, then restores it to
        // its original position before returning - the box's caller-visible position never
        // actually changes, only the returned movement vector does. We use a local mutable
        // copy instead of `&mut BoundingBox` so that invariant holds by construction.
        let mut bb = *bounding_box;

        let mut movement_bounding_box = bb;
        movement_bounding_box.extend(movement_x, movement_y, movement_z);
        let mut iter = Self::collidable_blocks_iterator(piston_cache, &movement_bounding_box);

        if movement_y.abs() > COLLISION_TOLERANCE {
            movement_y = Self::compute_collision_offset(
                chunk_cache,
                piston_cache,
                &bb,
                Axis::Y,
                movement_y,
                &mut iter,
                check_world,
                walk_on_lava,
            );
            bb.translate(0.0, movement_y, 0.0);
        }
        let check_z_first = movement_z.abs() > movement_x.abs();
        if check_z_first && movement_z.abs() > COLLISION_TOLERANCE {
            movement_z = Self::compute_collision_offset(
                chunk_cache,
                piston_cache,
                &bb,
                Axis::Z,
                movement_z,
                &mut iter,
                check_world,
                walk_on_lava,
            );
            bb.translate(0.0, 0.0, movement_z);
        }
        if movement_x.abs() > COLLISION_TOLERANCE {
            movement_x = Self::compute_collision_offset(
                chunk_cache,
                piston_cache,
                &bb,
                Axis::X,
                movement_x,
                &mut iter,
                check_world,
                walk_on_lava,
            );
            bb.translate(movement_x, 0.0, 0.0);
        }
        if !check_z_first && movement_z.abs() > COLLISION_TOLERANCE {
            movement_z = Self::compute_collision_offset(
                chunk_cache,
                piston_cache,
                &bb,
                Axis::Z,
                movement_z,
                &mut iter,
                check_world,
                walk_on_lava,
            );
            bb.translate(0.0, 0.0, movement_z);
        }

        (movement_x, movement_y, movement_z)
    }

    /// [`Self::correct_movement_for_collisions_with`], locking `session`'s chunk cache and
    /// piston cache for the caller. This is the direct equivalent of Java's
    /// `session.getCollisionManager().correctMovementForCollisions(...)`.
    pub fn correct_movement_for_collisions(
        session: &GeyserSession,
        movement: (f64, f64, f64),
        bounding_box: &BoundingBox,
        check_world: bool,
        walk_on_lava: bool,
    ) -> (f64, f64, f64) {
        let chunk_cache = session.chunk_cache().read();
        let piston_cache = session.piston_cache().read();
        Self::correct_movement_for_collisions_with(
            &chunk_cache,
            &piston_cache,
            movement,
            bounding_box,
            check_world,
            walk_on_lava,
        )
    }

    /// Adjust a Java feet-level teleport destination for Bedrock collision differences.
    ///
    /// Java chests are 0.875 blocks tall while Bedrock chests are 0.95 blocks tall. Sending
    /// the unadjusted destination makes Bedrock believe the player is inside the chest and can
    /// trigger a teleport loop. This mirrors `CollisionManager.adjustPositionForBedrock`.
    pub fn adjust_position_for_bedrock(session: &GeyserSession, position: Vec3f) -> Vec3f {
        let player = session.player_entity();
        let scale = player.base().scale() as f64;
        let width = player.base().bounding_box_width() as f64 * scale;
        let height = player.base().bounding_box_height() as f64 * scale;
        let player_box = BoundingBox::new(0.0, height / 2.0, 0.0, width, height, width);
        let chunk_cache = session.chunk_cache().read();
        let piston_cache = session.piston_cache().read();
        Self::adjust_position_for_bedrock_with(&chunk_cache, &piston_cache, &player_box, position)
    }

    fn adjust_position_for_bedrock_with(
        chunk_cache: &ChunkCache,
        piston_cache: &PistonCache,
        player_bounding_box: &BoundingBox,
        position: Vec3f,
    ) -> Vec3f {
        Self::adjust_position_for_bedrock_with_lookup(
            chunk_cache,
            piston_cache,
            player_bounding_box,
            position,
            BlockUtils::get_collision,
        )
    }

    fn adjust_position_for_bedrock_with_lookup(
        chunk_cache: &ChunkCache,
        piston_cache: &PistonCache,
        player_bounding_box: &BoundingBox,
        position: Vec3f,
        collision_for: impl Fn(i32) -> Option<BlockCollision>,
    ) -> Vec3f {
        let mut player_box = *player_bounding_box;
        player_box.set_middle_x(position.x as f64);
        player_box.set_middle_y(position.y as f64 + player_box.size_y() / 2.0);
        player_box.set_middle_z(position.z as f64);

        let mut iter = Self::collidable_blocks_iterator(piston_cache, &player_box);
        let mut total_push_up = 0.0_f64;
        while iter.has_next() {
            let block_x = iter.x();
            let block_y = iter.y();
            let block_z = iter.z();
            let block_id = chunk_cache.get_block_at(block_x, block_y, block_z);

            if let Some(collision) = collision_for(block_id) {
                for collision_box in collision.bounding_boxes() {
                    let overlaps_x =
                        ((collision_box.middle_x() + block_x as f64) - player_box.middle_x())
                            .abs()
                            * 2.0
                            < collision_box.size_x() + player_box.size_x();
                    let overlaps_z =
                        ((collision_box.middle_z() + block_z as f64) - player_box.middle_z())
                            .abs()
                            * 2.0
                            < collision_box.size_z() + player_box.size_z();

                    if overlaps_x && overlaps_z {
                        let push_up = collision.push_up_for_teleport();
                        if push_up > 0.0 {
                            let block_max_y = block_y as f64
                                + collision_box.middle_y()
                                + collision_box.size_y() / 2.0;
                            let player_min_y = player_box.min_y();
                            if player_min_y >= block_max_y - POSITION_ADJUSTMENT_MARGIN
                                && player_min_y < block_max_y + push_up
                            {
                                total_push_up =
                                    total_push_up.max(block_max_y + push_up - player_min_y);
                            }
                        }
                    }
                }
            }
            iter.next();
        }

        if total_push_up > 0.0 {
            Vec3f::new(
                position.x,
                (position.y as f64 + total_push_up) as f32,
                position.z,
            )
        } else {
            position
        }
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

    #[test]
    fn test_adjust_position_for_taller_bedrock_collision() {
        const TEST_BLOCK_ID: i32 = 30_000;
        let chest_collision =
            BlockCollision::new(vec![BoundingBox::new(0.5, 0.4375, 0.5, 1.0, 0.875, 1.0)])
                .with_push_up_for_teleport(0.075);

        let mut chunk_cache = ChunkCache::new();
        chunk_cache.add_chunk(crate::session::cache::CachedChunk::new(
            crate::session::cache::ChunkPosition::new(0, 0),
            chunk_cache.section_count(),
        ));
        chunk_cache.set_block_at(0, 0, 0, TEST_BLOCK_ID);
        let piston_cache = PistonCache::new();
        let player_box = BoundingBox::new(0.0, 0.9, 0.0, 0.6, 1.8, 0.6);
        let adjusted = CollisionManager::adjust_position_for_bedrock_with_lookup(
            &chunk_cache,
            &piston_cache,
            &player_box,
            Vec3f::new(0.5, 0.875, 0.5),
            |block_id| (block_id == TEST_BLOCK_ID).then(|| chest_collision.clone()),
        );

        assert!(
            (adjusted.y - 0.95).abs() < 1.0e-6,
            "expected 0.95, got {} (cached state {})",
            adjusted.y,
            chunk_cache.get_block_at(0, 0, 0)
        );
        assert_eq!(adjusted.x, 0.5);
        assert_eq!(adjusted.z, 0.5);
    }

    #[test]
    fn test_collidable_blocks_iterator_no_pistons() {
        let piston_cache = PistonCache::new();
        let bb = BoundingBox::new(0.0, 1.0, 0.0, 1.0, 2.0, 1.0);

        let iter = CollisionManager::collidable_blocks_iterator(&piston_cache, &bb);

        assert_eq!((iter.min_x(), iter.max_x()), (-1, 0));
        assert_eq!((iter.min_y(), iter.max_y()), (-1, 2));
        assert_eq!((iter.min_z(), iter.max_z()), (-1, 0));
    }

    #[test]
    fn test_collidable_blocks_iterator_with_active_piston() {
        use crate::session::cache::piston_cache::{Direction as PistonDirection, PistonState};

        let mut piston_cache = PistonCache::new();
        piston_cache.set_piston(
            (5, 5, 5),
            PistonState::new((5, 5, 5), PistonDirection::Up, false, true),
        );

        let bb = BoundingBox::new(0.0, 1.0, 0.0, 1.0, 2.0, 1.0);
        let iter = CollisionManager::collidable_blocks_iterator(&piston_cache, &bb);

        // With an active piston, the search volume expands by 1 block on every side
        // (and by 0.5 below on Y, matching Java's `pistonExpand / 2.0`).
        assert_eq!((iter.min_x(), iter.max_x()), (-2, 1));
        assert_eq!((iter.min_y(), iter.max_y()), (-2, 3));
        assert_eq!((iter.min_z(), iter.max_z()), (-2, 1));
    }

    #[test]
    fn test_correct_movement_for_collisions_with_solid_block_stops_fall() {
        // Sentinel Java block state ID unlikely to collide with any other test using the
        // process-wide `BlockRegistries::collisions()` registry.
        const SOLID_BLOCK_ID: i32 = 91_827_361;
        crate::registry::BlockRegistries::collisions().register(
            SOLID_BLOCK_ID,
            BlockCollision::new(vec![BoundingBox::new(0.5, 0.5, 0.5, 1.0, 1.0, 1.0)]),
        );

        let mut chunk_cache = ChunkCache::new();
        let section_count = chunk_cache.section_count();
        chunk_cache.add_chunk(crate::session::cache::CachedChunk::new(
            crate::session::cache::ChunkPosition::new(0, 0),
            section_count,
        ));
        // A solid block occupying world Y in [5, 6].
        chunk_cache.set_block_at(0, 5, 0, SOLID_BLOCK_ID);
        let piston_cache = PistonCache::new();

        // Player box with its bottom at Y=8.0, falling toward the block.
        let bb = BoundingBox::new(0.5, 8.9, 0.5, 0.6, 1.8, 0.6);
        assert!((bb.min_y() - 8.0).abs() < 1e-9);

        let (dx, dy, dz) = CollisionManager::correct_movement_for_collisions_with(
            &chunk_cache,
            &piston_cache,
            (0.0, -5.0, 0.0),
            &bb,
            true,
            false,
        );

        // The fall must stop exactly when the player's feet reach the block's top (Y=6.0),
        // i.e. a Y offset of 6.0 - 8.0 = -2.0, not the full requested -5.0.
        assert!((dy - -2.0).abs() < 1e-9, "expected dy≈-2.0, got {dy}");
        assert_eq!(dx, 0.0);
        assert_eq!(dz, 0.0);

        // The bounding box passed in must be unchanged by the call (Java resets it internally
        // before returning too - only the movement vector is the observable result).
        assert!((bb.min_y() - 8.0).abs() < 1e-9);
    }

    #[test]
    fn test_correct_movement_for_collisions_with_check_world_false_ignores_blocks() {
        const SOLID_BLOCK_ID: i32 = 91_827_362;
        crate::registry::BlockRegistries::collisions().register(
            SOLID_BLOCK_ID,
            BlockCollision::new(vec![BoundingBox::new(0.5, 0.5, 0.5, 1.0, 1.0, 1.0)]),
        );

        let mut chunk_cache = ChunkCache::new();
        let section_count = chunk_cache.section_count();
        chunk_cache.add_chunk(crate::session::cache::CachedChunk::new(
            crate::session::cache::ChunkPosition::new(0, 0),
            section_count,
        ));
        chunk_cache.set_block_at(0, 5, 0, SOLID_BLOCK_ID);
        let piston_cache = PistonCache::new();

        let bb = BoundingBox::new(0.5, 8.9, 0.5, 0.6, 1.8, 0.6);

        let (_, dy, _) = CollisionManager::correct_movement_for_collisions_with(
            &chunk_cache,
            &piston_cache,
            (0.0, -5.0, 0.0),
            &bb,
            false, // check_world = false: world blocks must not be queried at all
            false,
        );

        // With no world check and no active pistons, movement passes through unmodified.
        assert_eq!(dy, -5.0);
    }

    #[test]
    fn test_get_collision_lava_walking_returns_fluid_when_below_lava_surface() {
        const LAVA_BLOCK_ID: i32 = 91_827_363;
        crate::registry::BlockRegistries::lava_levels().register(LAVA_BLOCK_ID, 0);

        // Fluid collision box top is at local Y 0.5, so world top = block_y + 0.5 = 5.5.
        // A bounding box whose bottom sits exactly at 5.5 is "below" the lava surface per
        // `BlockCollision::is_below`.
        let bb = BoundingBox::new(0.5, 6.4, 0.5, 0.6, 1.8, 0.6);
        assert!((bb.min_y() - 5.5).abs() < 1e-9);

        let collision = CollisionManager::get_collision_lava_walking(LAVA_BLOCK_ID, 5, &bb);
        let collision = collision.expect("expected fluid collision for a lava-level-0 block");
        assert_eq!(collision.bounding_boxes(), fluid_collision().bounding_boxes());
    }

    #[test]
    fn test_get_collision_lava_walking_falls_back_to_block_collision_when_not_lava() {
        const NON_LAVA_BLOCK_ID: i32 = 91_827_364;
        crate::registry::BlockRegistries::collisions().register(
            NON_LAVA_BLOCK_ID,
            BlockCollision::new(vec![BoundingBox::new(0.5, 0.5, 0.5, 1.0, 1.0, 1.0)]),
        );

        let bb = BoundingBox::new(0.5, 6.4, 0.5, 0.6, 1.8, 0.6);
        let collision = CollisionManager::get_collision_lava_walking(NON_LAVA_BLOCK_ID, 5, &bb)
            .expect("expected the block's registered collision, not fluid collision");
        assert_eq!(
            collision.bounding_boxes(),
            BlockUtils::get_collision(NON_LAVA_BLOCK_ID)
                .unwrap()
                .bounding_boxes()
        );
    }

    #[test]
    fn test_piston_axis_mapping_matches_piston_cache_directly() {
        use crate::session::cache::piston_cache::{Direction as PistonDirection, PistonState};

        let mut piston_cache = PistonCache::new();
        piston_cache.set_piston(
            (0, 4, 0),
            PistonState::new((0, 4, 0), PistonDirection::Up, false, true),
        );
        piston_cache.add_moving_block((0, 5, 0), (0, 4, 0));

        let chunk_cache = ChunkCache::new(); // all air - isolates the piston contribution
        let bb = BoundingBox::new(0.5, 5.9, 0.5, 0.6, 1.8, 0.6);

        for axis in Axis::VALUES {
            let mut iter = BlockPositionIterator::from_min_max(0, 5, 0, 0, 5, 0);
            let via_manager = CollisionManager::compute_collision_offset(
                &chunk_cache,
                &piston_cache,
                &bb,
                axis,
                -1.0,
                &mut iter,
                true,
                false,
            );

            let piston_axis = match axis {
                Axis::X => crate::session::cache::piston_cache::Axis::X,
                Axis::Y => crate::session::cache::piston_cache::Axis::Y,
                Axis::Z => crate::session::cache::piston_cache::Axis::Z,
            };
            let direct = piston_cache.compute_collision_offset((0, 5, 0), piston_axis, -1.0);

            assert_eq!(via_manager, direct, "axis {axis:?} mapping mismatch");
        }
    }
}
