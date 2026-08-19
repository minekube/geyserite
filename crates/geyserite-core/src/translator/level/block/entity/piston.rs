//! Piston block entity translator
//!
//! Ported from: org/geysermc/geyser/translator/level/block/entity/PistonBlockEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/level/block/entity/PistonBlockEntity.java
//!
//! Note: This is a simplified translator for piston arm NBT data.
//! The full PistonBlockEntity in Geyser is a complex state machine that handles:
//! - Piston movement animation (tracks progress 0.0-1.0 over 3 ticks)
//! - Attached block tracking (blocks being pushed/pulled)
//! - Player collision and pushing (updates player position during piston movement)
//! - Moving block entity creation (visual moving blocks)
//!
//! For full piston animation support, implement PistonCache (session cache that tracks
//! active pistons) and extend this to a full state machine. See:
//! - PistonBlockEntity.java in Java Geyser for the state machine
//! - PistonCache.java for session-level piston tracking
//!
//! ## Known unported fix (Geyser@864c62cdd)
//!
//! `PistonBlockEntity.placeFinalBlocks()` (around line 647 at that commit) was
//! fixed to stop placing the piston's *cached* attached-block state and instead
//! re-read the current block from the world cache
//! (`session.getGeyser().getWorldManager().blockAt(session, blockPos)`) right
//! before placing it, to avoid occasionally overriding a block that changed
//! while the piston was moving. `placeFinalBlocks()` (and the `attachedBlocks`
//! map / moving-block animation it operates on) is not ported here at all yet
//! - when it is, port the fixed (world-cache-reading) version directly, not
//! the pre-fix cached-state version.

use super::{BlockEntityNbtBuilder, BlockEntityTranslator};

/// Direction for piston facing
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PistonDirection {
    Down = 0,
    Up = 1,
    North = 2,
    South = 3,
    West = 4,
    East = 5,
}

impl PistonDirection {
    /// Parse direction from block state identifier
    ///
    /// Note: Full implementation would extract facing from block registry state properties.
    /// Currently defaults to Up as a fallback.
    #[allow(dead_code)]
    pub fn from_block_state(_: i32) -> Self {
        Self::Up
    }

    /// Parse direction from facing string
    pub fn from_facing_str(facing: &str) -> Self {
        match facing.to_lowercase().as_str() {
            "down" => Self::Down,
            "up" => Self::Up,
            "north" => Self::North,
            "south" => Self::South,
            "west" => Self::West,
            "east" => Self::East,
            _ => Self::Up,
        }
    }
}

/// Piston state
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum PistonState {
    /// Fully retracted (0)
    Retracted = 0,
    /// Extending (1)
    Extending = 1,
    /// Fully extended (2)
    Extended = 2,
    /// Retracting (3)
    Retracting = 3,
}

/// Translator for piston arm block entities
///
/// Bedrock piston arms (PistonArm) need:
/// - State: 0=retracted, 1=extending, 2=extended, 3=retracting
/// - Progress: 0.0 to 1.0 animation progress
/// - LastProgress: previous tick's progress
/// - Sticky: whether it's a sticky piston
/// - AttachedBlocks: positions of blocks being moved
/// - BreakBlocks: positions of blocks being broken
pub struct PistonBlockEntityTranslator;

impl BlockEntityTranslator for PistonBlockEntityTranslator {
    fn translate_tag(
        &self,
        java_nbt: Option<&nbtx::Value>,
        block_state: i32,
        builder: &mut BlockEntityNbtBuilder,
    ) {
        // Default values for a static piston
        let mut state: i8 = PistonState::Retracted as i8;
        let mut progress: f32 = 0.0;
        let mut last_progress: f32 = 0.0;
        let new_state: i8 = 0;

        // Parse Java NBT if present
        if let Some(nbtx::Value::Compound(compound)) = java_nbt {
            // Check for extended state
            if let Some(nbtx::Value::Byte(extended)) = compound.get("extending") {
                if *extended != 0 {
                    state = PistonState::Extended as i8;
                    progress = 1.0;
                    last_progress = 1.0;
                }
            }

            // Source block state (what block the piston is pushing)
            if let Some(nbtx::Value::Int(source)) = compound.get("source") {
                // Source block state is tracked but not directly used in NBT
                let _ = source;
            }

            // Facing direction (parsed from block state in full implementation)
            if let Some(nbtx::Value::String(facing)) = compound.get("facing") {
                let _direction = PistonDirection::from_facing_str(facing);
            }
        }

        // Check if block state indicates extended piston (uses block registry)
        let is_extended = is_piston_extended(block_state);
        if is_extended {
            state = PistonState::Extended as i8;
            progress = 1.0;
            last_progress = 1.0;
        }

        // Check if sticky piston from block state
        let sticky = is_sticky_piston(block_state);

        // Build Bedrock NBT
        // State: 0=retracted, 1=extending, 2=extended, 3=retracting
        builder.put_byte("State", state);
        builder.put_byte("NewState", new_state);
        builder.put_float("Progress", progress);
        builder.put_float("LastProgress", last_progress);
        builder.put_bool("Sticky", sticky);

        // Empty attached blocks (would be populated during animation)
        builder.put_list("AttachedBlocks", Vec::new());
        builder.put_list("BreakBlocks", Vec::new());
    }
}

/// Check if a piston block state represents an extended piston
fn is_piston_extended(block_state: i32) -> bool {
    use crate::registry::BlockRegistries;

    if let Some(mappings) = BlockRegistries::get_default_mappings() {
        if let Some(mapping) = mappings.get_by_java_id(block_state) {
            // Check if identifier contains "extended=true"
            return mapping.identifier.contains("extended=true");
        }
    }

    // Fallback: can't determine, assume not extended
    false
}

/// Check if a piston block state represents a sticky piston
fn is_sticky_piston(block_state: i32) -> bool {
    use crate::registry::BlockRegistries;

    if let Some(mappings) = BlockRegistries::get_default_mappings() {
        if let Some(mapping) = mappings.get_by_java_id(block_state) {
            // Check if identifier contains "sticky_piston"
            return mapping.identifier.contains("sticky_piston");
        }
    }

    false
}

impl PistonBlockEntityTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for PistonBlockEntityTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::BlockEntityType;

    #[test]
    fn test_piston_direction() {
        assert_eq!(PistonDirection::from_facing_str("up"), PistonDirection::Up);
        assert_eq!(PistonDirection::from_facing_str("DOWN"), PistonDirection::Down);
        assert_eq!(PistonDirection::from_facing_str("north"), PistonDirection::North);
    }

    #[test]
    fn test_translator_creation() {
        let translator = PistonBlockEntityTranslator::new();
        let mut builder = BlockEntityNbtBuilder::new(BlockEntityType::Piston, 0, 64, 0);

        translator.translate_tag(None, 1234, &mut builder);

        // Check that required fields were added
        let has_state = builder.fields.iter().any(|(name, _)| name == "State");
        let has_progress = builder.fields.iter().any(|(name, _)| name == "Progress");
        let has_sticky = builder.fields.iter().any(|(name, _)| name == "Sticky");

        assert!(has_state, "State field should be present");
        assert!(has_progress, "Progress field should be present");
        assert!(has_sticky, "Sticky field should be present");
    }

    #[test]
    fn test_piston_states() {
        assert_eq!(PistonState::Retracted as i8, 0);
        assert_eq!(PistonState::Extending as i8, 1);
        assert_eq!(PistonState::Extended as i8, 2);
        assert_eq!(PistonState::Retracting as i8, 3);
    }
}
