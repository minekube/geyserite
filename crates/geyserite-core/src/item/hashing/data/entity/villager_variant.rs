//! Villager variant types for item hashing
//!
//! Ported from: org/geysermc/geyser/item/hashing/data/entity/VillagerVariant.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/hashing/data/entity/VillagerVariant.java

/// Villager variant types (ordered and named by Java ID)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum VillagerVariant {
    /// Desert villager
    Desert = 0,
    /// Jungle villager
    Jungle = 1,
    /// Plains villager
    Plains = 2,
    /// Savanna villager
    Savanna = 3,
    /// Snow villager
    Snow = 4,
    /// Swamp villager
    Swamp = 5,
    /// Taiga villager
    Taiga = 6,
}

impl VillagerVariant {
    /// Convert from Java variant ID
    pub fn from_java_id(id: i32) -> Option<Self> {
        match id {
            0 => Some(Self::Desert),
            1 => Some(Self::Jungle),
            2 => Some(Self::Plains),
            3 => Some(Self::Savanna),
            4 => Some(Self::Snow),
            5 => Some(Self::Swamp),
            6 => Some(Self::Taiga),
            _ => None,
        }
    }

    /// Get the Java variant ID
    pub fn to_java_id(self) -> i32 {
        self as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_from_java_id() {
        assert_eq!(VillagerVariant::from_java_id(0), Some(VillagerVariant::Desert));
        assert_eq!(VillagerVariant::from_java_id(1), Some(VillagerVariant::Jungle));
        assert_eq!(VillagerVariant::from_java_id(2), Some(VillagerVariant::Plains));
        assert_eq!(VillagerVariant::from_java_id(3), Some(VillagerVariant::Savanna));
        assert_eq!(VillagerVariant::from_java_id(4), Some(VillagerVariant::Snow));
        assert_eq!(VillagerVariant::from_java_id(5), Some(VillagerVariant::Swamp));
        assert_eq!(VillagerVariant::from_java_id(6), Some(VillagerVariant::Taiga));
        assert_eq!(VillagerVariant::from_java_id(7), None);
    }

    #[test]
    fn test_to_java_id() {
        assert_eq!(VillagerVariant::Desert.to_java_id(), 0);
        assert_eq!(VillagerVariant::Jungle.to_java_id(), 1);
        assert_eq!(VillagerVariant::Plains.to_java_id(), 2);
        assert_eq!(VillagerVariant::Savanna.to_java_id(), 3);
        assert_eq!(VillagerVariant::Snow.to_java_id(), 4);
        assert_eq!(VillagerVariant::Swamp.to_java_id(), 5);
        assert_eq!(VillagerVariant::Taiga.to_java_id(), 6);
    }
}
