//! Parrot variant types for item hashing
//!
//! Ported from: org/geysermc/geyser/item/hashing/data/entity/ParrotVariant.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/hashing/data/entity/ParrotVariant.java

/// Parrot variant types (ordered and named by Java ID)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum ParrotVariant {
    /// Red and blue parrot
    RedBlue = 0,
    /// Blue parrot
    Blue = 1,
    /// Green parrot
    Green = 2,
    /// Yellow and blue parrot
    YellowBlue = 3,
    /// Gray parrot
    Gray = 4,
}

impl ParrotVariant {
    /// Convert from Java variant ID
    pub fn from_java_id(id: i32) -> Option<Self> {
        match id {
            0 => Some(Self::RedBlue),
            1 => Some(Self::Blue),
            2 => Some(Self::Green),
            3 => Some(Self::YellowBlue),
            4 => Some(Self::Gray),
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
        assert_eq!(ParrotVariant::from_java_id(0), Some(ParrotVariant::RedBlue));
        assert_eq!(ParrotVariant::from_java_id(1), Some(ParrotVariant::Blue));
        assert_eq!(ParrotVariant::from_java_id(2), Some(ParrotVariant::Green));
        assert_eq!(ParrotVariant::from_java_id(3), Some(ParrotVariant::YellowBlue));
        assert_eq!(ParrotVariant::from_java_id(4), Some(ParrotVariant::Gray));
        assert_eq!(ParrotVariant::from_java_id(5), None);
    }

    #[test]
    fn test_to_java_id() {
        assert_eq!(ParrotVariant::RedBlue.to_java_id(), 0);
        assert_eq!(ParrotVariant::Blue.to_java_id(), 1);
        assert_eq!(ParrotVariant::Green.to_java_id(), 2);
        assert_eq!(ParrotVariant::YellowBlue.to_java_id(), 3);
        assert_eq!(ParrotVariant::Gray.to_java_id(), 4);
    }
}
