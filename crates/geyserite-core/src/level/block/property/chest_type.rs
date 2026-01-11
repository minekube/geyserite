//! Chest type property
//!
//! Ported from: org/geysermc/geyser/level/block/property/ChestType.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/property/ChestType.java

/// Type of chest block
///
/// Ported from: org/geysermc/geyser/level/block/property/ChestType.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/property/ChestType.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChestType {
    /// Single chest
    Single,
    /// Left side of a double chest
    Left,
    /// Right side of a double chest
    Right,
}

impl ChestType {
    /// All chest type values
    pub const VALUES: [ChestType; 3] = [ChestType::Single, ChestType::Left, ChestType::Right];

    /// Get string representation
    pub fn as_str(&self) -> &'static str {
        match self {
            ChestType::Single => "single",
            ChestType::Left => "left",
            ChestType::Right => "right",
        }
    }
}
