//! Horse variant types for item hashing
//!
//! Ported from: org/geysermc/geyser/item/hashing/data/entity/HorseVariant.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/hashing/data/entity/HorseVariant.java

/// Horse variant types (ordered and named by Java ID)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum HorseVariant {
    /// White horse
    White = 0,
    /// Creamy horse
    Creamy = 1,
    /// Chestnut horse
    Chestnut = 2,
    /// Brown horse
    Brown = 3,
    /// Black horse
    Black = 4,
    /// Gray horse
    Gray = 5,
    /// Dark brown horse
    DarkBrown = 6,
}

impl HorseVariant {
    /// Convert from Java variant ID
    pub fn from_java_id(id: i32) -> Option<Self> {
        match id {
            0 => Some(Self::White),
            1 => Some(Self::Creamy),
            2 => Some(Self::Chestnut),
            3 => Some(Self::Brown),
            4 => Some(Self::Black),
            5 => Some(Self::Gray),
            6 => Some(Self::DarkBrown),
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
        assert_eq!(HorseVariant::from_java_id(0), Some(HorseVariant::White));
        assert_eq!(HorseVariant::from_java_id(1), Some(HorseVariant::Creamy));
        assert_eq!(HorseVariant::from_java_id(2), Some(HorseVariant::Chestnut));
        assert_eq!(HorseVariant::from_java_id(3), Some(HorseVariant::Brown));
        assert_eq!(HorseVariant::from_java_id(4), Some(HorseVariant::Black));
        assert_eq!(HorseVariant::from_java_id(5), Some(HorseVariant::Gray));
        assert_eq!(HorseVariant::from_java_id(6), Some(HorseVariant::DarkBrown));
        assert_eq!(HorseVariant::from_java_id(7), None);
    }

    #[test]
    fn test_to_java_id() {
        assert_eq!(HorseVariant::White.to_java_id(), 0);
        assert_eq!(HorseVariant::Creamy.to_java_id(), 1);
        assert_eq!(HorseVariant::Chestnut.to_java_id(), 2);
        assert_eq!(HorseVariant::Brown.to_java_id(), 3);
        assert_eq!(HorseVariant::Black.to_java_id(), 4);
        assert_eq!(HorseVariant::Gray.to_java_id(), 5);
        assert_eq!(HorseVariant::DarkBrown.to_java_id(), 6);
    }
}
