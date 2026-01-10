//! Item rarity enumeration
//!
//! Ported from: org/geysermc/geyser/item/components/Rarity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/components/Rarity.java

/// Represents the rarity of an item
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Rarity {
    /// Common rarity (white color, 'f' chat code)
    Common,
    /// Uncommon rarity (yellow color, 'e' chat code)
    Uncommon,
    /// Rare rarity (aqua/cyan color, 'b' chat code)
    Rare,
    /// Epic rarity (light purple color, 'd' chat code)
    Epic,
}

impl Rarity {
    /// Get the string name of this rarity
    pub fn name(&self) -> &'static str {
        match self {
            Rarity::Common => "common",
            Rarity::Uncommon => "uncommon",
            Rarity::Rare => "rare",
            Rarity::Epic => "epic",
        }
    }

    /// Get the Minecraft chat color code for this rarity
    pub fn color(&self) -> char {
        match self {
            Rarity::Common => 'f',
            Rarity::Uncommon => 'e',
            Rarity::Rare => 'b',
            Rarity::Epic => 'd',
        }
    }

    /// Create a Rarity from its ordinal ID
    ///
    /// # Arguments
    /// * `id` - The ordinal index (0-3)
    ///
    /// # Returns
    /// The corresponding rarity, or Common if the ID is invalid
    pub fn from_id(id: i32) -> Self {
        match id {
            0 => Rarity::Common,
            1 => Rarity::Uncommon,
            2 => Rarity::Rare,
            3 => Rarity::Epic,
            _ => Rarity::Common, // Default to Common for invalid IDs
        }
    }

    /// Get the ordinal ID of this rarity
    pub fn to_id(&self) -> i32 {
        match self {
            Rarity::Common => 0,
            Rarity::Uncommon => 1,
            Rarity::Rare => 2,
            Rarity::Epic => 3,
        }
    }

    /// Get all rarity values
    pub const fn values() -> [Rarity; 4] {
        [Rarity::Common, Rarity::Uncommon, Rarity::Rare, Rarity::Epic]
    }
}

impl Default for Rarity {
    fn default() -> Self {
        Rarity::Common
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_names() {
        assert_eq!(Rarity::Common.name(), "common");
        assert_eq!(Rarity::Uncommon.name(), "uncommon");
        assert_eq!(Rarity::Rare.name(), "rare");
        assert_eq!(Rarity::Epic.name(), "epic");
    }

    #[test]
    fn test_colors() {
        assert_eq!(Rarity::Common.color(), 'f');
        assert_eq!(Rarity::Uncommon.color(), 'e');
        assert_eq!(Rarity::Rare.color(), 'b');
        assert_eq!(Rarity::Epic.color(), 'd');
    }

    #[test]
    fn test_from_id() {
        assert_eq!(Rarity::from_id(0), Rarity::Common);
        assert_eq!(Rarity::from_id(1), Rarity::Uncommon);
        assert_eq!(Rarity::from_id(2), Rarity::Rare);
        assert_eq!(Rarity::from_id(3), Rarity::Epic);
        // Invalid IDs should return Common
        assert_eq!(Rarity::from_id(4), Rarity::Common);
        assert_eq!(Rarity::from_id(-1), Rarity::Common);
    }

    #[test]
    fn test_to_id() {
        assert_eq!(Rarity::Common.to_id(), 0);
        assert_eq!(Rarity::Uncommon.to_id(), 1);
        assert_eq!(Rarity::Rare.to_id(), 2);
        assert_eq!(Rarity::Epic.to_id(), 3);
    }

    #[test]
    fn test_default() {
        assert_eq!(Rarity::default(), Rarity::Common);
    }

    #[test]
    fn test_values() {
        let values = Rarity::values();
        assert_eq!(values.len(), 4);
        assert_eq!(values[0], Rarity::Common);
        assert_eq!(values[1], Rarity::Uncommon);
        assert_eq!(values[2], Rarity::Rare);
        assert_eq!(values[3], Rarity::Epic);
    }
}
