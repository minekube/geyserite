//! Salmon variant types for item hashing
//!
//! Ported from: org/geysermc/geyser/item/hashing/data/entity/SalmonVariant.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/hashing/data/entity/SalmonVariant.java

/// Salmon variant types (ordered and named by Java ID)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum SalmonVariant {
    /// Small salmon
    Small = 0,
    /// Medium salmon
    Medium = 1,
    /// Large salmon
    Large = 2,
}

impl SalmonVariant {
    /// Convert from Java variant ID
    pub fn from_java_id(id: i32) -> Option<Self> {
        match id {
            0 => Some(Self::Small),
            1 => Some(Self::Medium),
            2 => Some(Self::Large),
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
        assert_eq!(SalmonVariant::from_java_id(0), Some(SalmonVariant::Small));
        assert_eq!(SalmonVariant::from_java_id(1), Some(SalmonVariant::Medium));
        assert_eq!(SalmonVariant::from_java_id(2), Some(SalmonVariant::Large));
        assert_eq!(SalmonVariant::from_java_id(3), None);
    }

    #[test]
    fn test_to_java_id() {
        assert_eq!(SalmonVariant::Small.to_java_id(), 0);
        assert_eq!(SalmonVariant::Medium.to_java_id(), 1);
        assert_eq!(SalmonVariant::Large.to_java_id(), 2);
    }
}
