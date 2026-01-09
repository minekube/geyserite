//! Input cache for tracking player input state
//!
//! Ported from: org/geysermc/geyser/session/cache/InputCache.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/InputCache.java
//!
//! Tracks player input (movement, jumping, sneaking, etc.) and translates
//! between Bedrock input formats and Java input packets.

use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::RwLock;

/// Input mode used by the Bedrock client
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InputMode {
    /// Mouse and keyboard (PC)
    Mouse,
    /// Touch controls (mobile)
    Touch,
    /// Game controller (gamepad with joysticks)
    Gamepad,
    /// Motion controller (VR)
    MotionController,
}

impl InputMode {
    /// Parse from Bedrock protocol ID
    pub fn from_bedrock_id(id: i32) -> Option<Self> {
        match id {
            1 => Some(InputMode::Mouse),
            2 => Some(InputMode::Touch),
            3 => Some(InputMode::Gamepad),
            4 => Some(InputMode::MotionController),
            _ => None,
        }
    }
}

/// Interaction model for touch input
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InputInteractionModel {
    /// Classic touch with WASD buttons
    Classic,
    /// Crosshair touch mode
    Crosshair,
    /// Touch joystick mode
    Touch,
}

impl InputInteractionModel {
    /// Parse from Bedrock protocol ID
    pub fn from_bedrock_id(id: i32) -> Option<Self> {
        match id {
            0 => Some(InputInteractionModel::Touch),
            1 => Some(InputInteractionModel::Crosshair),
            2 => Some(InputInteractionModel::Classic),
            _ => None,
        }
    }
}

/// Cached player input state
///
/// Tracks movement inputs, jumping, sneaking, sprinting and converts
/// between Bedrock and Java input formats.
pub struct InputCache {
    /// Forward movement input
    forward: AtomicBool,
    /// Backward movement input
    backward: AtomicBool,
    /// Left movement input
    left: AtomicBool,
    /// Right movement input
    right: AtomicBool,
    /// Jump input
    jump: AtomicBool,
    /// Shift (sneak) input
    shift: AtomicBool,
    /// Sprint input
    sprint: AtomicBool,
    /// Whether there was a horizontal collision last tick
    last_horizontal_collision: AtomicBool,
    /// Ticks since last move packet was sent
    ticks_since_last_move_packet: AtomicI32,
    /// Jumping ticks for vehicle jump charging
    jumping_ticks: AtomicI32,
    /// Jump scale for horse jumping
    jump_scale: RwLock<f32>,
    /// Current input mode
    input_mode: RwLock<Option<InputMode>>,
}

impl InputCache {
    /// Create a new input cache
    pub fn new() -> Self {
        Self {
            forward: AtomicBool::new(false),
            backward: AtomicBool::new(false),
            left: AtomicBool::new(false),
            right: AtomicBool::new(false),
            jump: AtomicBool::new(false),
            shift: AtomicBool::new(false),
            sprint: AtomicBool::new(false),
            last_horizontal_collision: AtomicBool::new(false),
            ticks_since_last_move_packet: AtomicI32::new(0),
            jumping_ticks: AtomicI32::new(0),
            jump_scale: RwLock::new(0.0),
            input_mode: RwLock::new(None),
        }
    }

    /// Update movement inputs
    pub fn set_movement(&self, forward: bool, backward: bool, left: bool, right: bool) {
        self.forward.store(forward, Ordering::Relaxed);
        self.backward.store(backward, Ordering::Relaxed);
        self.left.store(left, Ordering::Relaxed);
        self.right.store(right, Ordering::Relaxed);
    }

    /// Update action inputs
    pub fn set_actions(&self, jump: bool, shift: bool, sprint: bool) {
        self.jump.store(jump, Ordering::Relaxed);
        self.shift.store(shift, Ordering::Relaxed);
        self.sprint.store(sprint, Ordering::Relaxed);
    }

    /// Check if was jumping this tick
    pub fn was_jumping(&self) -> bool {
        self.jump.load(Ordering::Relaxed)
    }

    /// Check if forward is pressed
    pub fn is_forward(&self) -> bool {
        self.forward.load(Ordering::Relaxed)
    }

    /// Check if backward is pressed
    pub fn is_backward(&self) -> bool {
        self.backward.load(Ordering::Relaxed)
    }

    /// Check if left is pressed
    pub fn is_left(&self) -> bool {
        self.left.load(Ordering::Relaxed)
    }

    /// Check if right is pressed
    pub fn is_right(&self) -> bool {
        self.right.load(Ordering::Relaxed)
    }

    /// Check if shifting (sneaking)
    pub fn is_shifting(&self) -> bool {
        self.shift.load(Ordering::Relaxed)
    }

    /// Check if sprinting
    pub fn is_sprinting(&self) -> bool {
        self.sprint.load(Ordering::Relaxed)
    }

    /// Mark that a position packet was sent
    pub fn mark_position_packet_sent(&self) {
        self.ticks_since_last_move_packet.store(0, Ordering::Relaxed);
    }

    /// Check if we should send a position reminder (every 20 ticks)
    pub fn should_send_position_reminder(&self) -> bool {
        self.ticks_since_last_move_packet.fetch_add(1, Ordering::Relaxed) >= 19
    }

    /// Set horizontal collision state
    pub fn set_last_horizontal_collision(&self, collision: bool) {
        self.last_horizontal_collision.store(collision, Ordering::Relaxed);
    }

    /// Get last horizontal collision state
    pub fn last_horizontal_collision(&self) -> bool {
        self.last_horizontal_collision.load(Ordering::Relaxed)
    }

    /// Set jumping ticks
    pub fn set_jumping_ticks(&self, ticks: i32) {
        self.jumping_ticks.store(ticks, Ordering::Relaxed);
    }

    /// Get jumping ticks
    pub fn jumping_ticks(&self) -> i32 {
        self.jumping_ticks.load(Ordering::Relaxed)
    }

    /// Set jump scale
    pub fn set_jump_scale(&self, scale: f32) {
        *self.jump_scale.write().unwrap() = scale;
    }

    /// Get jump scale
    pub fn jump_scale(&self) -> f32 {
        *self.jump_scale.read().unwrap()
    }

    /// Set input mode
    pub fn set_input_mode(&self, mode: InputMode) {
        *self.input_mode.write().unwrap() = Some(mode);
    }

    /// Get input mode
    pub fn input_mode(&self) -> Option<InputMode> {
        *self.input_mode.read().unwrap()
    }

    /// Check if any movement input is active
    pub fn has_movement_input(&self) -> bool {
        self.is_forward() || self.is_backward() || self.is_left() || self.is_right()
    }
}

impl Default for InputCache {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_input_cache() {
        let cache = InputCache::new();
        assert!(!cache.was_jumping());
        
        cache.set_actions(true, false, true);
        assert!(cache.was_jumping());
        assert!(!cache.is_shifting());
        assert!(cache.is_sprinting());
    }

    #[test]
    fn test_movement() {
        let cache = InputCache::new();
        assert!(!cache.has_movement_input());
        
        cache.set_movement(true, false, false, false);
        assert!(cache.has_movement_input());
        assert!(cache.is_forward());
    }

    #[test]
    fn test_position_reminder() {
        let cache = InputCache::new();
        cache.mark_position_packet_sent();
        
        // Should not need reminder yet
        for _ in 0..19 {
            assert!(!cache.should_send_position_reminder());
        }
        // 20th tick should trigger reminder
        assert!(cache.should_send_position_reminder());
    }
}
