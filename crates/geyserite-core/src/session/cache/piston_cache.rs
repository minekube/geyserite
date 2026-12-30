//! Piston cache for managing piston block entities and player collisions
//!
//! Ported from: org/geysermc/geyser/session/cache/PistonCache.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/PistonCache.java
//!
//! This cache manages:
//! - Active piston block entities and their movement state
//! - Moving block positions being pushed/pulled by pistons
//! - Player collision detection with moving blocks
//! - Player displacement from piston pushes

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::level::block::java_block::JavaBlock;
use crate::level::block::BlockState;
use crate::level::physics::{Axis, BoundingBox, Direction};
use crate::origin::Shift;
use crate::translator::collision::BlockCollision;
use crate::util::block_utils::BlockUtils;

/// Piston cache for a session
///
/// Tracks active pistons and moving blocks for client-side collision
/// and animation purposes.
pub struct PistonCache {
    /// Maps piston position to its state
    /// Key: (x, y, z) piston base position
    pistons: HashMap<(i32, i32, i32), PistonState>,

    /// Maps moving block starting position to the piston moving it
    /// Used for collision detection with blocks in motion
    moving_blocks: HashMap<(i32, i32, i32), (i32, i32, i32)>,

    /// Player displacement from piston collisions this tick
    player_displacement: (f64, f64, f64),

    /// Player motion from slime block collisions
    player_motion: (f32, f32, f32),

    /// Whether player collided with any moving blocks this tick
    player_collided: bool,

    /// Whether the player collides with a slime block. Their movement is not corrected then, the
    /// block is about to throw them. Collision checks set this while they only read the cache.
    player_slime_collision: AtomicBool,

    /// Whether player is attached to a honey block (sticky movement)
    player_attached_to_honey: bool,
}

/// State of an active piston
#[derive(Debug, Clone)]
pub struct PistonState {
    /// Piston base position
    pub position: (i32, i32, i32),
    /// Piston facing direction
    pub direction: Direction,
    /// Whether this is a sticky piston
    pub sticky: bool,
    /// Current action (pushing, pulling, cancelled)
    pub action: PistonAction,
    /// Animation progress (0.0 to 1.0)
    pub progress: f32,
    /// Previous tick's progress
    pub last_progress: f32,
    /// Java block states keyed by their original positions. This is the same
    /// `attachedBlocks` snapshot maintained by Java's PistonBlockEntity while
    /// it substitutes Bedrock moving-block entities for the animation.
    pub attached_blocks: HashMap<(i32, i32, i32), i32>,
    /// Whether the final world states have been restored after this movement.
    pub placed_final_blocks: bool,
    /// Time since piston movement completed
    pub time_since_completion: i64,
}

/// Piston action type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PistonAction {
    /// Piston is pushing outward
    Pushing,
    /// Piston is pulling inward (sticky only)
    Pulling,
    /// Piston push was cancelled mid-push
    CancelledMidPush,
}

impl PistonCache {
    /// Create a new piston cache
    pub fn new() -> Self {
        Self {
            pistons: HashMap::new(),
            moving_blocks: HashMap::new(),
            player_displacement: (0.0, 0.0, 0.0),
            player_motion: (0.0, 0.0, 0.0),
            player_collided: false,
            player_slime_collision: AtomicBool::new(false),
            player_attached_to_honey: false,
        }
    }

    pub(crate) fn shift(&mut self, by: Shift) {
        let pistons = std::mem::take(&mut self.pistons).into_iter().map(|(at, mut piston)| {
            piston.position = by.block(piston.position);
            piston.attached_blocks = piston.attached_blocks.into_iter().map(|(at, it)| (by.block(at), it)).collect();
            (by.block(at), piston)
        });
        self.pistons = pistons.collect();
        let moving = std::mem::take(&mut self.moving_blocks).into_iter();
        self.moving_blocks = moving.map(|(at, piston)| (by.block(at), by.block(piston))).collect();
    }

    pub fn positions(&self) -> Vec<(i32, i32, i32)> {
        self.pistons.keys().copied().collect()
    }

    /// Moves a piston by one tick. Returns it if it was not done yet.
    pub fn move_piston(&mut self, position: (i32, i32, i32)) -> Option<PistonState> {
        let piston = self.pistons.get_mut(&position)?;
        let was_done = piston.is_done();
        piston.update_progress();
        (!was_done).then(|| piston.clone())
    }

    /// Removes the pistons which are done for a while. The blocks they moved belong to nobody one
    /// tick before that.
    pub fn remove_finished(&mut self) {
        for piston in self.pistons.values_mut().filter(|piston| piston.has_let_go()) {
            for block_pos in piston.attached_blocks.keys() {
                self.moving_blocks.remove(block_pos);
            }
            self.moving_blocks.remove(&piston.piston_head_pos());
            piston.attached_blocks.clear();
        }
        self.pistons.retain(|_, piston| !piston.can_be_removed());
    }

    /// The blocks a piston moved belong to nobody now
    pub fn remove_moving_blocks(&mut self, piston: &PistonState) {
        for block_pos in piston.attached_blocks.keys() {
            self.moving_blocks.remove(block_pos);
        }
        self.moving_blocks.remove(&piston.piston_head_pos());
    }

    /// Java `PistonBlockEntity#updateBlocks` final-state transition. This is
    /// intentionally separate from [`Self::move_piston`] so packet emission occurs
    /// outside the cache lock. A piston first becomes `is_done()` with
    /// `time_since_completion == 0`; that is precisely the Java tick where it
    /// restores safe final blocks.
    pub fn take_final_blocks_to_place(&mut self) -> Vec<PistonState> {
        self.pistons
            .values_mut()
            .filter_map(|piston| {
                if piston.is_done() && !piston.placed_final_blocks {
                    piston.placed_final_blocks = true;
                    Some(piston.clone())
                } else {
                    None
                }
            })
            .collect()
    }

    /// Reset player movement state for this tick
    pub fn reset_player_movement(&mut self) {
        self.player_displacement = (0.0, 0.0, 0.0);
        self.player_motion = (0.0, 0.0, 0.0);
        self.player_collided = false;
        self.set_player_slime_collision(false);
        self.player_attached_to_honey = false;
    }

    /// Add or update a piston
    pub fn set_piston(&mut self, pos: (i32, i32, i32), state: PistonState) {
        self.pistons.insert(pos, state);
    }

    /// Get a piston at a position
    pub fn get_piston(&self, pos: &(i32, i32, i32)) -> Option<&PistonState> {
        self.pistons.get(pos)
    }

    /// Check if there are any active pistons
    pub fn has_active_pistons(&self) -> bool {
        !self.pistons.is_empty()
    }

    /// Add a moving block
    pub fn add_moving_block(&mut self, block_pos: (i32, i32, i32), piston_pos: (i32, i32, i32)) {
        self.moving_blocks.insert(block_pos, piston_pos);
    }

    /// Get the piston moving a block at a position
    pub fn get_moving_block_piston(&self, block_pos: &(i32, i32, i32)) -> Option<&(i32, i32, i32)> {
        self.moving_blocks.get(block_pos)
    }

    /// Adds to how far the player was pushed in this tick, but at most half a block. Returns how
    /// far they still have to go.
    pub fn displace_player(&mut self, displacement: (f64, f64, f64)) -> (f64, f64, f64) {
        let old = self.player_displacement;
        let add = |old: f64, displacement: f64| (old + displacement).clamp(-0.51, 0.51);
        let new = (add(old.0, displacement.0), add(old.1, displacement.1), add(old.2, displacement.2));
        self.player_displacement = new;
        (new.0 - old.0, new.1 - old.1, new.2 - old.2)
    }

    /// Set player motion from slime block collision
    pub fn set_player_motion(&mut self, motion: (f32, f32, f32)) {
        self.player_motion = motion;
    }

    /// Get current player displacement
    pub fn player_displacement(&self) -> (f64, f64, f64) {
        self.player_displacement
    }

    /// Get current player motion
    pub fn player_motion(&self) -> (f32, f32, f32) {
        self.player_motion
    }

    /// Set whether player collided with moving blocks
    pub fn set_player_collided(&mut self, collided: bool) {
        self.player_collided = collided;
    }

    /// Check if player collided with moving blocks
    pub fn player_collided(&self) -> bool {
        self.player_collided
    }

    /// Set whether player collided with slime block
    pub fn set_player_slime_collision(&self, collision: bool) {
        self.player_slime_collision.store(collision, Ordering::Release);
    }

    /// Check if player collided with slime block
    pub fn player_slime_collision(&self) -> bool {
        self.player_slime_collision.load(Ordering::Acquire)
    }

    /// Set whether player is attached to honey block
    pub fn set_player_attached_to_honey(&mut self, attached: bool) {
        self.player_attached_to_honey = attached;
    }

    /// Check if player is attached to honey block
    pub fn player_attached_to_honey(&self) -> bool {
        self.player_attached_to_honey
    }

    /// Clear all piston data
    pub fn clear(&mut self) {
        self.pistons.clear();
        self.moving_blocks.clear();
        self.reset_player_movement();
    }

    /// How far a box can go along an axis before it hits the block that started at `block_pos`
    ///
    /// Ported from: `PistonBlockEntity.computeCollisionOffset`
    pub fn compute_collision_offset(
        &self,
        block_pos: (i32, i32, i32),
        moving: &BoundingBox,
        axis: Axis,
        offset: f64,
    ) -> f64 {
        let Some((state, collision, (x, y, z))) = self.moving_block(block_pos) else {
            return offset;
        };
        let adjusted = collision.compute_collision_offset(x, y, z, moving, axis, offset);
        if is_slime_block(state) && adjusted != offset {
            self.set_player_slime_collision(true);
        }
        adjusted
    }

    /// Whether a box is in the block that started at `block_pos`
    ///
    /// Ported from: `PistonBlockEntity.checkCollision`
    pub fn check_collision(&self, block_pos: (i32, i32, i32), bounding_box: &BoundingBox) -> bool {
        self.moving_block(block_pos)
            .is_some_and(|(_, collision, (x, y, z))| collision.check_intersection(x, y, z, bounding_box))
    }

    /// The block that started at `block_pos`, and where it is now
    fn moving_block(&self, block_pos: (i32, i32, i32)) -> Option<(BlockState, BlockCollision, (f64, f64, f64))> {
        let piston = self.pistons.get(self.moving_blocks.get(&block_pos)?)?;
        let state = piston.block_at(block_pos);
        let collision = BlockUtils::get_collision(state.java_id())?;
        let movement = piston.get_movement();
        let progress = piston.movement_progress(piston.progress);
        let position = (
            block_pos.0 as f64 + movement.0 as f64 * progress,
            block_pos.1 as f64 + movement.1 as f64 * progress,
            block_pos.2 as f64 + movement.2 as f64 * progress,
        );
        Some((state, collision, position))
    }
}

pub(crate) fn is_slime_block(state: BlockState) -> bool {
    state.block().is_some_and(|block| block.id() == "slime_block")
}

impl Default for PistonCache {
    fn default() -> Self {
        Self::new()
    }
}

/// The vector to the next block in a direction
fn offset(direction: Direction) -> (i32, i32, i32) {
    let vector = direction.unit_vector();
    (vector.x, vector.y, vector.z)
}

impl PistonState {
    /// Number of ticks to wait after completion before removal
    const REMOVAL_DELAY: i64 = 5;

    /// Create a new piston state
    pub fn new(position: (i32, i32, i32), direction: Direction, sticky: bool, extended: bool) -> Self {
        let (action, progress) = if extended { (PistonAction::Pushing, 1.0) } else { (PistonAction::Pulling, 0.0) };

        Self {
            position,
            direction,
            sticky,
            action,
            progress,
            last_progress: progress,
            attached_blocks: HashMap::new(),
            placed_final_blocks: true,
            time_since_completion: 0,
        }
    }

    /// Update the animation progress
    pub fn update_progress(&mut self) {
        if self.is_done() {
            self.time_since_completion += 1;
            return;
        }

        self.last_progress = self.progress;

        match self.action {
            PistonAction::Pushing => {
                self.progress = (self.progress + 0.5).min(1.0);
            }
            PistonAction::Pulling | PistonAction::CancelledMidPush => {
                self.progress = (self.progress - 0.5).max(0.0);
            }
        }
    }

    /// Check if piston movement is complete
    pub fn is_done(&self) -> bool {
        match self.action {
            PistonAction::Pushing => self.progress == 1.0 && self.last_progress == 1.0,
            PistonAction::Pulling | PistonAction::CancelledMidPush => self.progress == 0.0 && self.last_progress == 0.0,
        }
    }

    /// Whether collisions with what it moved are over
    fn has_let_go(&self) -> bool {
        self.is_done() && self.time_since_completion >= Self::REMOVAL_DELAY
    }

    /// Check if piston can be removed from cache
    pub fn can_be_removed(&self) -> bool {
        self.is_done() && self.time_since_completion > Self::REMOVAL_DELAY
    }

    /// Get the movement vector for attached blocks
    pub fn get_movement(&self) -> (i32, i32, i32) {
        let direction = self.direction;
        offset(if self.action == PistonAction::Pulling { direction.reversed() } else { direction })
    }

    /// The position in front of the piston
    pub fn block_in_front(&self) -> (i32, i32, i32) {
        let (x, y, z) = offset(self.direction);
        (self.position.0 + x, self.position.1 + y, self.position.2 + z)
    }

    /// How far the blocks moved for a progress of the piston head
    pub fn movement_progress(&self, progress: f32) -> f64 {
        match self.action {
            PistonAction::Pushing => progress as f64,
            PistonAction::Pulling | PistonAction::CancelledMidPush => (1.0 - progress) as f64,
        }
    }

    /// The state of the block that started at `block_pos`
    ///
    /// Ported from: `PistonBlockEntity.getAttachedBlockId`
    fn block_at(&self, block_pos: (i32, i32, i32)) -> BlockState {
        if block_pos == self.piston_head_pos() {
            return self.piston_head();
        }
        BlockState::from_java_id(self.attached_blocks.get(&block_pos).copied().unwrap_or(0))
    }

    pub fn piston_head(&self) -> BlockState {
        let facing = match self.direction {
            Direction::Down => "down",
            Direction::Up => "up",
            Direction::North => "north",
            Direction::South => "south",
            Direction::West => "west",
            Direction::East => "east",
        };
        JavaBlock::by_identifier("piston_head")
            .and_then(|block| {
                block.states().find(|state| state.value("facing") == Some(facing) && !state.is_true("short"))
            })
            .unwrap_or(BlockState::from_java_id(0))
    }

    /// Position occupied by the piston head at the start of this action.
    ///
    /// Ported from `PistonBlockEntity#getPistonHeadPos()`.
    pub fn piston_head_pos(&self) -> (i32, i32, i32) {
        if self.action == PistonAction::Pushing {
            self.position
        } else {
            self.block_in_front()
        }
    }

    /// Flatten attached block coordinates in Java's XYZ wire order for the
    /// Bedrock `PistonArm.AttachedBlocks` tag.
    pub fn flattened_attached_blocks(&self) -> Vec<i32> {
        let mut result = Vec::with_capacity(self.attached_blocks.len() * 3);
        for &(x, y, z) in self.attached_blocks.keys() {
            result.extend([x, y, z]);
        }
        result
    }

    /// Get the Bedrock state byte
    ///
    /// Returns: 0=retracted, 1=extending, 2=extended, 3=retracting
    pub fn get_bedrock_state(&self) -> u8 {
        match self.action {
            PistonAction::Pushing => {
                if self.is_done() {
                    2 // Extended
                } else {
                    1 // Extending
                }
            }
            PistonAction::Pulling => {
                if self.is_done() {
                    0 // Retracted
                } else {
                    3 // Retracting
                }
            }
            PistonAction::CancelledMidPush => {
                if self.progress == 1.0 {
                    2 // Extended
                } else if self.is_done() {
                    0 // Retracted
                } else {
                    2 // Treat as extended during retraction
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_piston_state_progress() {
        let mut state = PistonState::new((0, 0, 0), Direction::Up, false, false);
        state.action = PistonAction::Pushing;
        state.progress = 0.0;
        state.last_progress = 0.0;

        // First update: 0.0 -> 0.5
        state.update_progress();
        assert_eq!(state.progress, 0.5);

        // Second update: 0.5 -> 1.0
        state.update_progress();
        assert_eq!(state.progress, 1.0);

        // Third update: stays at 1.0
        state.update_progress();
        assert!(state.is_done());
    }

    #[test]
    fn final_blocks_are_emitted_once_on_java_completion_tick() {
        let mut cache = PistonCache::new();
        let mut piston = PistonState::new((0, 0, 0), Direction::East, false, false);
        piston.action = PistonAction::Pushing;
        piston.progress = 1.0;
        piston.last_progress = 1.0;
        piston.placed_final_blocks = false;
        cache.set_piston((0, 0, 0), piston);
        assert_eq!(cache.take_final_blocks_to_place().len(), 1);
        assert!(cache.take_final_blocks_to_place().is_empty());
    }

    #[test]
    fn test_bedrock_state() {
        let mut state = PistonState::new((0, 0, 0), Direction::Up, false, false);

        // Pushing, not done
        state.action = PistonAction::Pushing;
        state.progress = 0.5;
        assert_eq!(state.get_bedrock_state(), 1); // Extending

        // Pushing, done
        state.progress = 1.0;
        state.last_progress = 1.0;
        assert_eq!(state.get_bedrock_state(), 2); // Extended

        // Pulling, not done
        state.action = PistonAction::Pulling;
        state.progress = 0.5;
        state.last_progress = 1.0;
        assert_eq!(state.get_bedrock_state(), 3); // Retracting

        // Pulling, done
        state.progress = 0.0;
        state.last_progress = 0.0;
        assert_eq!(state.get_bedrock_state(), 0); // Retracted
    }

    #[test]
    fn test_player_displacement_clamping() {
        let mut cache = PistonCache::new();

        // Displacement should be clamped to [-0.51, 0.51]
        cache.displace_player((1.0, 1.0, 1.0));
        assert_eq!(cache.player_displacement(), (0.51, 0.51, 0.51));

        cache.player_displacement = (0.0, 0.0, 0.0);
        cache.displace_player((-1.0, -1.0, -1.0));
        assert_eq!(cache.player_displacement(), (-0.51, -0.51, -0.51));
    }

    #[test]
    fn action_transition_uses_java_progress_endpoints_and_xyz_flattening() {
        let mut state = PistonState::new((3, 64, 5), Direction::East, true, false);
        state.action = PistonAction::Pushing;
        state.progress = 0.0;
        state.last_progress = 0.0;
        state.attached_blocks.insert((4, 64, 5), 17);
        state.attached_blocks.insert((5, 64, 5), 18);

        assert_eq!(state.piston_head_pos(), (3, 64, 5));
        let flattened = state.flattened_attached_blocks();
        assert_eq!(flattened.len(), 6);
        assert!(flattened.as_chunks::<3>().0.iter().all(|xyz| [[4, 64, 5], [5, 64, 5]].contains(xyz)));

        state.update_progress();
        assert_eq!(state.progress, 0.5);
        state.update_progress();
        assert_eq!(state.progress, 1.0);
    }

    #[test]
    fn reaped_piston_removes_moving_block_ownership() {
        let pos = (0, 64, 0);
        let block = (1, 64, 0);
        let mut state = PistonState::new(pos, Direction::East, false, true);
        state.attached_blocks.insert(block, 1);
        let mut cache = PistonCache::new();
        cache.set_piston(pos, state);
        cache.add_moving_block(block, pos);
        // What it moved lets go of the player one tick before the piston is gone
        for (moves, exists) in [(true, true), (true, true), (true, true), (true, true), (false, true), (false, false)] {
            assert!(cache.move_piston(pos).is_none());
            cache.remove_finished();
            assert_eq!(cache.get_moving_block_piston(&block).is_some(), moves);
            assert_eq!(cache.has_active_pistons(), exists);
        }
    }
}
