//! Rabbit variant types for item hashing
//!
//! Ported from: org/geysermc/geyser/item/hashing/data/entity/RabbitVariant.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/hashing/data/entity/RabbitVariant.java

/// Rabbit variant types (named by Java ID)
///
/// Note: IDs are not contiguous - Evil rabbit has ID 99
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RabbitVariant {
    /// Brown rabbit (ID: 0)
    Brown,
    /// White rabbit (ID: 1)
    White,
    /// Black rabbit (ID: 2)
    Black,
    /// White with splotches rabbit (ID: 3)
    WhiteSplotched,
    /// Gold rabbit (ID: 4)
    Gold,
    /// Salt and pepper rabbit (ID: 5)
    Salt,
    /// Evil/Killer rabbit (ID: 99)
    Evil,
}

impl RabbitVariant {
    /// Convert from Java variant ID
    ///
    /// # Panics
    /// Panics if the ID is not a valid rabbit variant ID
    pub fn from_java_id(id: i32) -> Self {
        match id {
            0 => Self::Brown,
            1 => Self::White,
            2 => Self::Black,
            3 => Self::WhiteSplotched,
            4 => Self::Gold,
            5 => Self::Salt,
            99 => Self::Evil,
            _ => panic!("Unknown rabbit variant ID: {}", id),
        }
    }

    /// Try to convert from Java variant ID (non-panicking version)
    pub fn try_from_java_id(id: i32) -> Option<Self> {
        match id {
            0 => Some(Self::Brown),
            1 => Some(Self::White),
            2 => Some(Self::Black),
            3 => Some(Self::WhiteSplotched),
            4 => Some(Self::Gold),
            5 => Some(Self::Salt),
            99 => Some(Self::Evil),
            _ => None,
        }
    }

    /// Get the Java variant ID
    pub fn to_java_id(self) -> i32 {
        match self {
            Self::Brown => 0,
            Self::White => 1,
            Self::Black => 2,
            Self::WhiteSplotched => 3,
            Self::Gold => 4,
            Self::Salt => 5,
            Self::Evil => 99,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_from_java_id() {
        assert_eq!(RabbitVariant::from_java_id(0), RabbitVariant::Brown);
        assert_eq!(RabbitVariant::from_java_id(1), RabbitVariant::White);
        assert_eq!(RabbitVariant::from_java_id(2), RabbitVariant::Black);
        assert_eq!(RabbitVariant::from_java_id(3), RabbitVariant::WhiteSplotched);
        assert_eq!(RabbitVariant::from_java_id(4), RabbitVariant::Gold);
        assert_eq!(RabbitVariant::from_java_id(5), RabbitVariant::Salt);
        assert_eq!(RabbitVariant::from_java_id(99), RabbitVariant::Evil);
    }

    #[test]
    #[should_panic(expected = "Unknown rabbit variant ID")]
    fn test_from_java_id_invalid() {
        RabbitVariant::from_java_id(6);
    }

    #[test]
    fn test_try_from_java_id() {
        assert_eq!(RabbitVariant::try_from_java_id(0), Some(RabbitVariant::Brown));
        assert_eq!(RabbitVariant::try_from_java_id(99), Some(RabbitVariant::Evil));
        assert_eq!(RabbitVariant::try_from_java_id(6), None);
        assert_eq!(RabbitVariant::try_from_java_id(100), None);
    }

    #[test]
    fn test_to_java_id() {
        assert_eq!(RabbitVariant::Brown.to_java_id(), 0);
        assert_eq!(RabbitVariant::White.to_java_id(), 1);
        assert_eq!(RabbitVariant::Black.to_java_id(), 2);
        assert_eq!(RabbitVariant::WhiteSplotched.to_java_id(), 3);
        assert_eq!(RabbitVariant::Gold.to_java_id(), 4);
        assert_eq!(RabbitVariant::Salt.to_java_id(), 5);
        assert_eq!(RabbitVariant::Evil.to_java_id(), 99);
    }
}
