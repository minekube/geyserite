//! Mooshroom variant types for item hashing
//!
//! Ported from: org/geysermc/geyser/item/hashing/data/entity/MooshroomVariant.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/hashing/data/entity/MooshroomVariant.java

/// Mooshroom variant types (ordered and named by Java ID)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum MooshroomVariant {
    /// Red mooshroom
    Red = 0,
    /// Brown mooshroom
    Brown = 1,
}

impl MooshroomVariant {
    /// Convert from Java ID to variant
    pub fn from_java_id(id: i32) -> Option<Self> {
        match id {
            0 => Some(Self::Red),
            1 => Some(Self::Brown),
            _ => None,
        }
    }

    /// Convert variant to Java ID
    pub fn to_java_id(self) -> i32 {
        self as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_from_java_id() {
        assert_eq!(MooshroomVariant::from_java_id(0), Some(MooshroomVariant::Red));
        assert_eq!(MooshroomVariant::from_java_id(1), Some(MooshroomVariant::Brown));
        assert_eq!(MooshroomVariant::from_java_id(999), None);
    }

    #[test]
    fn test_to_java_id() {
        assert_eq!(MooshroomVariant::Red.to_java_id(), 0);
        assert_eq!(MooshroomVariant::Brown.to_java_id(), 1);
    }

    #[test]
    fn test_round_trip() {
        for id in 0..2 {
            if let Some(variant) = MooshroomVariant::from_java_id(id) {
                assert_eq!(variant.to_java_id(), id);
            }
        }
    }
}
