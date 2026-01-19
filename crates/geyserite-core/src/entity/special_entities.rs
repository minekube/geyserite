//! Special entity types
//!
//! Ported from:
//! - org/geysermc/geyser/entity/type/living/monster/CreakingEntity.java
//! - org/geysermc/geyser/entity/type/living/monster/EnderDragonPartEntity.java
//! - org/geysermc/geyser/entity/type/InteractionEntity.java
//! - org/geysermc/geyser/entity/type/TextDisplayEntity.java
//!
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/entity/type

use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::RwLock;

/// Creaking entity states
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CreakingState {
    #[default]
    Neutral,
    HostileObserved,
    HostileUnobserved,
    Twitching,
    Crumbling,
}

impl CreakingState {
    /// Get state from index
    pub fn from_index(index: i32) -> Self {
        match index {
            0 => CreakingState::Neutral,
            1 => CreakingState::HostileObserved,
            2 => CreakingState::HostileUnobserved,
            3 => CreakingState::Twitching,
            4 => CreakingState::Crumbling,
            _ => CreakingState::Neutral,
        }
    }

    /// Get index for state
    pub fn index(&self) -> i32 {
        match self {
            CreakingState::Neutral => 0,
            CreakingState::HostileObserved => 1,
            CreakingState::HostileUnobserved => 2,
            CreakingState::Twitching => 3,
            CreakingState::Crumbling => 4,
        }
    }
}

/// Creaking entity (pale garden monster)
pub struct CreakingEntity {
    /// Geyser entity ID
    geyser_id: u64,
    /// Current state
    state: RwLock<CreakingState>,
    /// Home position (creaking heart block)
    home_position: RwLock<Option<(i32, i32, i32)>>,
    /// Can the creaking move
    can_move: AtomicBool,
    /// Is active
    is_active: AtomicBool,
    /// Is tearing down
    is_tearing_down: AtomicBool,
}

impl CreakingEntity {
    /// Create a new creaking entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            geyser_id,
            state: RwLock::new(CreakingState::Neutral),
            home_position: RwLock::new(None),
            can_move: AtomicBool::new(true),
            is_active: AtomicBool::new(false),
            is_tearing_down: AtomicBool::new(false),
        }
    }

    /// Set whether the creaking can move
    pub fn set_can_move(&self, can_move: bool) {
        self.can_move.store(can_move, Ordering::Relaxed);
        let new_state = if can_move {
            CreakingState::HostileUnobserved
        } else {
            CreakingState::HostileObserved
        };
        *self.state.write().unwrap() = new_state;
    }

    /// Set active state
    pub fn set_active(&self, active: bool) {
        self.is_active.store(active, Ordering::Relaxed);
        if !active {
            *self.state.write().unwrap() = CreakingState::Neutral;
        }
    }

    /// Set tearing down state
    pub fn set_tearing_down(&self, tearing_down: bool) {
        self.is_tearing_down.store(tearing_down, Ordering::Relaxed);
        if tearing_down {
            *self.state.write().unwrap() = CreakingState::Crumbling;
        }
    }

    /// Set home position (creaking heart block)
    pub fn set_home_position(&self, pos: Option<(i32, i32, i32)>) {
        *self.home_position.write().unwrap() = pos;
    }

    /// Get home position
    pub fn home_position(&self) -> Option<(i32, i32, i32)> {
        *self.home_position.read().unwrap()
    }

    /// Get current state
    pub fn state(&self) -> CreakingState {
        *self.state.read().unwrap()
    }

    /// Get geyser ID
    pub fn geyser_id(&self) -> u64 {
        self.geyser_id
    }
}

/// Ender dragon part entity (hitbox segments)
pub struct EnderDragonPartEntity {
    /// Geyser entity ID
    geyser_id: u64,
    /// Entity ID (Java)
    entity_id: i32,
    /// Width of this part
    width: f32,
    /// Height of this part
    height: f32,
}

impl EnderDragonPartEntity {
    /// Create a new ender dragon part entity
    pub fn new(geyser_id: u64, entity_id: i32, width: f32, height: f32) -> Self {
        Self {
            geyser_id,
            entity_id,
            width,
            height,
        }
    }

    /// Get width
    pub fn width(&self) -> f32 {
        self.width
    }

    /// Get height
    pub fn height(&self) -> f32 {
        self.height
    }

    /// Get geyser ID
    pub fn geyser_id(&self) -> u64 {
        self.geyser_id
    }

    /// Get Java entity ID
    pub fn entity_id(&self) -> i32 {
        self.entity_id
    }
}

/// Interaction entity (invisible hitbox)
pub struct InteractionEntity {
    /// Geyser entity ID
    geyser_id: u64,
    /// Width of hitbox
    width: std::sync::atomic::AtomicU32,
    /// Height of hitbox
    height: std::sync::atomic::AtomicU32,
    /// Whether to show swing animation on interaction
    response: AtomicBool,
    /// Is name tag visible
    is_name_tag_visible: AtomicBool,
    /// Is visible (not invisible flag)
    is_visible: AtomicBool,
    /// Name tag text
    nametag: RwLock<String>,
}

impl InteractionEntity {
    /// Maximum allowed height (Bedrock limitation)
    pub const MAX_HEIGHT: f32 = 64.0;

    /// Create a new interaction entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            geyser_id,
            width: std::sync::atomic::AtomicU32::new(0),
            height: std::sync::atomic::AtomicU32::new(0),
            response: AtomicBool::new(false),
            is_name_tag_visible: AtomicBool::new(false),
            is_visible: AtomicBool::new(true),
            nametag: RwLock::new(String::new()),
        }
    }

    /// Set width
    pub fn set_width(&self, width: f32) {
        self.width.store(width.to_bits(), Ordering::Relaxed);
    }

    /// Get width
    pub fn width(&self) -> f32 {
        f32::from_bits(self.width.load(Ordering::Relaxed))
    }

    /// Set height (clamped to MAX_HEIGHT)
    pub fn set_height(&self, height: f32) {
        let clamped = height.min(Self::MAX_HEIGHT);
        self.height.store(clamped.to_bits(), Ordering::Relaxed);
    }

    /// Get height
    pub fn height(&self) -> f32 {
        f32::from_bits(self.height.load(Ordering::Relaxed))
    }

    /// Set response (whether to show swing animation)
    pub fn set_response(&self, response: bool) {
        self.response.store(response, Ordering::Relaxed);
    }

    /// Get response
    pub fn response(&self) -> bool {
        self.response.load(Ordering::Relaxed)
    }

    /// Set name tag visible
    pub fn set_name_tag_visible(&self, visible: bool) {
        self.is_name_tag_visible.store(visible, Ordering::Relaxed);
    }

    /// Set nametag
    pub fn set_nametag(&self, nametag: String) {
        *self.nametag.write().unwrap() = nametag;
    }

    /// Get nametag
    pub fn nametag(&self) -> String {
        self.nametag.read().unwrap().clone()
    }

    /// Get geyser ID
    pub fn geyser_id(&self) -> u64 {
        self.geyser_id
    }

    /// Check if the entity is visible
    pub fn is_visible(&self) -> bool {
        self.is_visible.load(Ordering::Relaxed)
    }

    /// Set visibility
    pub fn set_visible(&self, visible: bool) {
        self.is_visible.store(visible, Ordering::Relaxed);
    }
}

/// Text display entity
pub struct TextDisplayEntity {
    /// Geyser entity ID
    geyser_id: u64,
    /// The text content
    text: RwLock<String>,
    /// Number of lines
    line_count: AtomicI32,
}

impl TextDisplayEntity {
    /// Height offset per line for vertical centering
    pub const LINE_HEIGHT_OFFSET: f32 = 0.12;

    /// Create a new text display entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            geyser_id,
            text: RwLock::new(String::new()),
            line_count: AtomicI32::new(0),
        }
    }

    /// Set text
    pub fn set_text(&self, text: String) {
        let line_count = text.lines().count() as i32;
        self.line_count.store(line_count, Ordering::Relaxed);
        *self.text.write().unwrap() = text;
    }

    /// Get text
    pub fn text(&self) -> String {
        self.text.read().unwrap().clone()
    }

    /// Get line count
    pub fn line_count(&self) -> i32 {
        self.line_count.load(Ordering::Relaxed)
    }

    /// Calculate Y offset for multi-line centering
    pub fn calculate_line_offset(&self) -> f32 {
        let lines = self.line_count.load(Ordering::Relaxed);
        if lines == 0 {
            0.0
        } else {
            Self::LINE_HEIGHT_OFFSET * lines as f32
        }
    }

    /// Get geyser ID
    pub fn geyser_id(&self) -> u64 {
        self.geyser_id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_creaking_state() {
        let creaking = CreakingEntity::new(1);
        assert_eq!(creaking.state(), CreakingState::Neutral);
        
        creaking.set_can_move(true);
        assert_eq!(creaking.state(), CreakingState::HostileUnobserved);
        
        creaking.set_can_move(false);
        assert_eq!(creaking.state(), CreakingState::HostileObserved);
    }

    #[test]
    fn test_dragon_part() {
        let part = EnderDragonPartEntity::new(1, 100, 2.0, 3.0);
        assert!((part.width() - 2.0).abs() < f32::EPSILON);
        assert!((part.height() - 3.0).abs() < f32::EPSILON);
    }

    #[test]
    fn test_interaction_height_clamp() {
        let interaction = InteractionEntity::new(1);
        interaction.set_height(100.0);
        assert!((interaction.height() - InteractionEntity::MAX_HEIGHT).abs() < f32::EPSILON);
    }

    #[test]
    fn test_text_display_lines() {
        let display = TextDisplayEntity::new(1);
        display.set_text("Line 1\nLine 2\nLine 3".to_string());
        assert_eq!(display.line_count(), 3);
        
        let offset = display.calculate_line_offset();
        assert!((offset - 0.36).abs() < f32::EPSILON);
    }
}
