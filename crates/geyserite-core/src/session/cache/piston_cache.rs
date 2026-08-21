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

    /// Whether player collided with a slime block (for bounce physics)
    player_slime_collision: bool,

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

/// Direction facing
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Down,
    Up,
    North,
    South,
    West,
    East,
}

impl Direction {
    /// Get the unit vector for this direction
    pub fn unit_vector(&self) -> (i32, i32, i32) {
        match self {
            Direction::Down => (0, -1, 0),
            Direction::Up => (0, 1, 0),
            Direction::North => (0, 0, -1),
            Direction::South => (0, 0, 1),
            Direction::West => (-1, 0, 0),
            Direction::East => (1, 0, 0),
        }
    }

    /// Get the reversed direction
    pub fn reversed(&self) -> Self {
        match self {
            Direction::Down => Direction::Up,
            Direction::Up => Direction::Down,
            Direction::North => Direction::South,
            Direction::South => Direction::North,
            Direction::West => Direction::East,
            Direction::East => Direction::West,
        }
    }

    /// Check if this direction is vertical
    pub fn is_vertical(&self) -> bool {
        matches!(self, Direction::Up | Direction::Down)
    }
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
            player_slime_collision: false,
            player_attached_to_honey: false,
        }
    }

    /// Tick the piston cache
    ///
    /// Updates all active piston animations and player collisions.
    /// Returns (should_send_movement, should_send_motion) to indicate if the caller
    /// should send player movement/motion packets.
    pub fn tick(&mut self) -> (bool, bool) {
        self.reset_player_movement();

        if self.pistons.is_empty() {
            return (false, false);
        }

        // Update piston movement
        for piston in self.pistons.values_mut() {
            piston.update_progress();
        }

        // Determine if we need to send player packets
        // Player movement is sent when there's displacement but no motion (pushed by piston)
        let send_movement = !self.is_displacement_zero() && self.is_motion_zero();
        // Player motion is sent when there's motion (bounced off slime block)
        let send_motion = !self.is_motion_zero();

        // Remove completed pistons after delay
        let removed: Vec<_> = self
            .pistons
            .iter()
            .filter_map(|(pos, piston)| piston.can_be_removed().then_some((*pos, piston.clone())))
            .collect();
        for (position, piston) in removed {
            for block_pos in piston.attached_blocks.keys() {
                self.moving_blocks.remove(block_pos);
            }
            self.moving_blocks.remove(&piston.piston_head_pos());
            self.pistons.remove(&position);
        }

        (send_movement, send_motion)
    }

    /// Snapshot the current animation entities after [`Self::tick`]. The
    /// session sends their dynamic PistonArm tags outside the cache lock.
    pub fn active_pistons(&self) -> Vec<PistonState> {
        self.pistons.values().cloned().collect()
    }

    /// Java `PistonBlockEntity#updateBlocks` final-state transition. This is
    /// intentionally separate from [`Self::tick`] so packet emission occurs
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

    /// Check if player displacement is zero
    fn is_displacement_zero(&self) -> bool {
        self.player_displacement.0.abs() < f64::EPSILON
            && self.player_displacement.1.abs() < f64::EPSILON
            && self.player_displacement.2.abs() < f64::EPSILON
    }

    /// Check if player motion is zero
    fn is_motion_zero(&self) -> bool {
        self.player_motion.0.abs() < f32::EPSILON
            && self.player_motion.1.abs() < f32::EPSILON
            && self.player_motion.2.abs() < f32::EPSILON
    }

    /// Reset player movement state for this tick
    fn reset_player_movement(&mut self) {
        self.player_displacement = (0.0, 0.0, 0.0);
        self.player_motion = (0.0, 0.0, 0.0);
        self.player_collided = false;
        self.player_slime_collision = false;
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

    /// Remove a piston
    pub fn remove_piston(&mut self, pos: &(i32, i32, i32)) -> Option<PistonState> {
        self.pistons.remove(pos)
    }

    /// Check if there are any active pistons
    pub fn has_active_pistons(&self) -> bool {
        !self.pistons.is_empty()
    }

    /// Add a moving block
    pub fn add_moving_block(&mut self, block_pos: (i32, i32, i32), piston_pos: (i32, i32, i32)) {
        self.moving_blocks.insert(block_pos, piston_pos);
    }

    /// Remove a moving block
    pub fn remove_moving_block(&mut self, block_pos: &(i32, i32, i32)) {
        self.moving_blocks.remove(block_pos);
    }

    /// Get the piston moving a block at a position
    pub fn get_moving_block_piston(&self, block_pos: &(i32, i32, i32)) -> Option<&(i32, i32, i32)> {
        self.moving_blocks.get(block_pos)
    }

    /// Displace the player by the given amount
    ///
    /// The total displacement is clamped to -0.51 to 0.51 per axis.
    pub fn displace_player(&mut self, displacement: (f64, f64, f64)) {
        let new_displacement = (
            (self.player_displacement.0 + displacement.0).clamp(-0.51, 0.51),
            (self.player_displacement.1 + displacement.1).clamp(-0.51, 0.51),
            (self.player_displacement.2 + displacement.2).clamp(-0.51, 0.51),
        );
        self.player_displacement = new_displacement;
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
    pub fn set_player_slime_collision(&mut self, collision: bool) {
        self.player_slime_collision = collision;
    }

    /// Check if player collided with slime block
    pub fn player_slime_collision(&self) -> bool {
        self.player_slime_collision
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

    /// Compute collision offset for a moving block
    ///
    /// Based on PistonCache.computeCollisionOffset()
    /// Returns the new maximum distance the bounding box can travel without
    /// colliding with the tested moving block.
    pub fn compute_collision_offset(
        &self,
        block_pos: (i32, i32, i32),
        axis: Axis,
        offset: f64,
    ) -> f64 {
        if let Some(piston_pos) = self.moving_blocks.get(&block_pos) {
            if let Some(piston) = self.pistons.get(piston_pos) {
                // Calculate the block's current position based on piston progress
                let movement = piston.get_movement();
                let progress = piston.progress as f64;

                // Block starts at block_pos and moves toward block_pos + movement
                let current_x = block_pos.0 as f64 + movement.0 as f64 * progress;
                let current_y = block_pos.1 as f64 + movement.1 as f64 * progress;
                let current_z = block_pos.2 as f64 + movement.2 as f64 * progress;

                // Return reduced offset based on block position
                match axis {
                    Axis::X => {
                        if offset > 0.0 {
                            offset.min(current_x - 0.5 - offset)
                        } else {
                            offset.max(current_x + 1.5 - offset)
                        }
                    }
                    Axis::Y => {
                        if offset > 0.0 {
                            offset.min(current_y - 0.5 - offset)
                        } else {
                            offset.max(current_y + 1.5 - offset)
                        }
                    }
                    Axis::Z => {
                        if offset > 0.0 {
                            offset.min(current_z - 0.5 - offset)
                        } else {
                            offset.max(current_z + 1.5 - offset)
                        }
                    }
                }
            } else {
                offset
            }
        } else {
            offset
        }
    }

    /// Check if a bounding box would collide with a moving block at the given position
    ///
    /// Based on PistonCache.checkCollision()
    pub fn check_collision(&self, block_pos: (i32, i32, i32)) -> bool {
        if let Some(piston_pos) = self.moving_blocks.get(&block_pos) {
            if let Some(piston) = self.pistons.get(piston_pos) {
                // The block is being moved by this piston
                // Check if the piston movement is in progress
                return !piston.is_done();
            }
        }
        false
    }
}

/// Axis for collision calculations
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
    Z,
}

impl Default for PistonCache {
    fn default() -> Self {
        Self::new()
    }
}

impl PistonState {
    /// Number of ticks to wait after completion before removal
    const REMOVAL_DELAY: i64 = 5;

    /// Create a new piston state
    pub fn new(
        position: (i32, i32, i32),
        direction: Direction,
        sticky: bool,
        extended: bool,
    ) -> Self {
        let (action, progress) = if extended {
            (PistonAction::Pushing, 1.0)
        } else {
            (PistonAction::Pulling, 0.0)
        };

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
            PistonAction::Pulling | PistonAction::CancelledMidPush => {
                self.progress == 0.0 && self.last_progress == 0.0
            }
        }
    }

    /// Check if piston can be removed from cache
    pub fn can_be_removed(&self) -> bool {
        self.is_done() && self.time_since_completion > Self::REMOVAL_DELAY
    }

    /// Get the movement vector for attached blocks
    pub fn get_movement(&self) -> (i32, i32, i32) {
        if self.action == PistonAction::Pulling {
            self.direction.reversed().unit_vector()
        } else {
            self.direction.unit_vector()
        }
    }

    /// Position occupied by the piston head at the start of this action.
    ///
    /// Ported from `PistonBlockEntity#getPistonHeadPos()`.
    pub fn piston_head_pos(&self) -> (i32, i32, i32) {
        if self.action == PistonAction::Pushing {
            self.position
        } else {
            let d = self.direction.unit_vector();
            (self.position.0 + d.0, self.position.1 + d.1, self.position.2 + d.2)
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
    fn test_direction_vectors() {
        assert_eq!(Direction::Up.unit_vector(), (0, 1, 0));
        assert_eq!(Direction::Down.unit_vector(), (0, -1, 0));
        assert_eq!(Direction::North.unit_vector(), (0, 0, -1));
    }

    #[test]
    fn test_direction_reversed() {
        assert_eq!(Direction::Up.reversed(), Direction::Down);
        assert_eq!(Direction::North.reversed(), Direction::South);
        assert_eq!(Direction::East.reversed(), Direction::West);
    }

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
        assert!(flattened.chunks_exact(3).all(|xyz| {
            (xyz == [4, 64, 5]) || (xyz == [5, 64, 5])
        }));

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
        state.time_since_completion = 6;
        let mut cache = PistonCache::new();
        cache.set_piston(pos, state);
        cache.add_moving_block(block, pos);
        cache.tick();
        assert!(!cache.has_active_pistons());
        assert!(cache.get_moving_block_piston(&block).is_none());
    }
}
