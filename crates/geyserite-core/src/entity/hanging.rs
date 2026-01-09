//! Hanging entity base type
//!
//! Ported from: org/geysermc/geyser/entity/type/HangingEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/HangingEntity.java
//!
//! Base type for entities that hang on walls (paintings, item frames).

use std::sync::atomic::{AtomicI32, Ordering};

/// Direction the hanging entity faces
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum HangingDirection {
    /// Facing down (floor)
    Down,
    /// Facing up (ceiling)
    Up,
    /// Facing north
    #[default]
    North,
    /// Facing south
    South,
    /// Facing west
    West,
    /// Facing east
    East,
}

impl HangingDirection {
    /// Create from Java ordinal
    pub fn from_ordinal(ordinal: i32) -> Self {
        match ordinal {
            0 => HangingDirection::Down,
            1 => HangingDirection::Up,
            2 => HangingDirection::North,
            3 => HangingDirection::South,
            4 => HangingDirection::West,
            5 => HangingDirection::East,
            _ => HangingDirection::North,
        }
    }

    /// Get ordinal value
    pub fn ordinal(&self) -> i32 {
        match self {
            HangingDirection::Down => 0,
            HangingDirection::Up => 1,
            HangingDirection::North => 2,
            HangingDirection::South => 3,
            HangingDirection::West => 4,
            HangingDirection::East => 5,
        }
    }

    /// Get horizontal rotation in degrees for Bedrock
    pub fn to_bedrock_rotation(&self) -> f32 {
        match self {
            HangingDirection::South => 0.0,
            HangingDirection::West => 90.0,
            HangingDirection::North => 180.0,
            HangingDirection::East => 270.0,
            _ => 0.0,
        }
    }

    /// Check if this is a horizontal direction
    pub fn is_horizontal(&self) -> bool {
        matches!(
            self,
            HangingDirection::North
                | HangingDirection::South
                | HangingDirection::East
                | HangingDirection::West
        )
    }

    /// Get the opposite direction
    pub fn opposite(&self) -> Self {
        match self {
            HangingDirection::Down => HangingDirection::Up,
            HangingDirection::Up => HangingDirection::Down,
            HangingDirection::North => HangingDirection::South,
            HangingDirection::South => HangingDirection::North,
            HangingDirection::West => HangingDirection::East,
            HangingDirection::East => HangingDirection::West,
        }
    }
}

/// Base hanging entity data
pub struct HangingEntity {
    /// Geyser entity ID
    geyser_id: u64,
    /// Facing direction
    direction: AtomicI32,
}

impl HangingEntity {
    /// Create a new hanging entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            geyser_id,
            direction: AtomicI32::new(HangingDirection::North.ordinal()),
        }
    }

    /// Set the direction
    pub fn set_direction(&self, direction: HangingDirection) {
        self.direction.store(direction.ordinal(), Ordering::Relaxed);
    }

    /// Get the direction
    pub fn direction(&self) -> HangingDirection {
        HangingDirection::from_ordinal(self.direction.load(Ordering::Relaxed))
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
    fn test_direction_ordinal() {
        assert_eq!(HangingDirection::Down.ordinal(), 0);
        assert_eq!(HangingDirection::North.ordinal(), 2);
        assert_eq!(HangingDirection::from_ordinal(3), HangingDirection::South);
    }

    #[test]
    fn test_bedrock_rotation() {
        assert!((HangingDirection::South.to_bedrock_rotation() - 0.0).abs() < f32::EPSILON);
        assert!((HangingDirection::North.to_bedrock_rotation() - 180.0).abs() < f32::EPSILON);
    }

    #[test]
    fn test_opposite() {
        assert_eq!(HangingDirection::North.opposite(), HangingDirection::South);
        assert_eq!(HangingDirection::Up.opposite(), HangingDirection::Down);
    }

    #[test]
    fn test_is_horizontal() {
        assert!(HangingDirection::North.is_horizontal());
        assert!(!HangingDirection::Up.is_horizontal());
    }
}
