//! Fox variant types for item hashing
//!
//! Ported from: org/geysermc/geyser/item/hashing/data/entity/FoxVariant.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/hashing/data/entity/FoxVariant.java

/// Fox variant types (ordered and named by Java ID)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum FoxVariant {
    /// Red fox
    Red = 0,
    /// Snow (arctic) fox
    Snow = 1,
}

impl FoxVariant {
    /// Convert from Java variant ID
    pub fn from_java_id(id: i32) -> Option<Self> {
        match id {
            0 => Some(Self::Red),
            1 => Some(Self::Snow),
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
        assert_eq!(FoxVariant::from_java_id(0), Some(FoxVariant::Red));
        assert_eq!(FoxVariant::from_java_id(1), Some(FoxVariant::Snow));
        assert_eq!(FoxVariant::from_java_id(2), None);
    }

    #[test]
    fn test_to_java_id() {
        assert_eq!(FoxVariant::Red.to_java_id(), 0);
        assert_eq!(FoxVariant::Snow.to_java_id(), 1);
    }
}
