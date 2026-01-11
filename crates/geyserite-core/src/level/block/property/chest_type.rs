//! Chest type property
//!
//! Ported from: org/geysermc/geyser/level/block/property/ChestType.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/property/ChestType.java

/// Chest type enum for double chests
///
/// Ported from: org/geysermc/geyser/level/block/property/ChestType.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/property/ChestType.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ChestType {
    /// Single chest (not connected)
    #[default]
    Single,
    /// Left side of a double chest
    Left,
    /// Right side of a double chest
    Right,
}

impl ChestType {
    /// All values
    pub const VALUES: [ChestType; 3] = [ChestType::Single, ChestType::Left, ChestType::Right];

    /// Get ChestType from index
    pub fn from_index(index: usize) -> Option<Self> {
        Self::VALUES.get(index).copied()
    }

    /// Get the index of this chest type
    pub fn index(&self) -> usize {
        match self {
            ChestType::Single => 0,
            ChestType::Left => 1,
            ChestType::Right => 2,
        }
    }

    /// Check if this is part of a double chest
    pub fn is_double(&self) -> bool {
        matches!(self, ChestType::Left | ChestType::Right)
    }

    /// Get the string representation of this chest type
    pub fn as_str(&self) -> &'static str {
        match self {
            ChestType::Single => "single",
            ChestType::Left => "left",
            ChestType::Right => "right",
        }
    }
}

impl std::fmt::Display for ChestType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ChestType::Single => write!(f, "single"),
            ChestType::Left => write!(f, "left"),
            ChestType::Right => write!(f, "right"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_chest_type() {
        assert!(!ChestType::Single.is_double());
        assert!(ChestType::Left.is_double());
        assert!(ChestType::Right.is_double());
    }

    #[test]
    fn test_from_index() {
        assert_eq!(ChestType::from_index(0), Some(ChestType::Single));
        assert_eq!(ChestType::from_index(1), Some(ChestType::Left));
        assert_eq!(ChestType::from_index(2), Some(ChestType::Right));
        assert_eq!(ChestType::from_index(3), None);
    }
}
