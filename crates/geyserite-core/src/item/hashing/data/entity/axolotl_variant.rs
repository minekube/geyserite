//! Axolotl variant types for item hashing
//!
//! Ported from: org/geysermc/geyser/item/hashing/data/entity/AxolotlVariant.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/hashing/data/entity/AxolotlVariant.java

/// Axolotl variant types (ordered and named by Java ID)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum AxolotlVariant {
    /// Lucy (pink) axolotl
    Lucy = 0,
    /// Wild (brown) axolotl
    Wild = 1,
    /// Gold axolotl
    Gold = 2,
    /// Cyan axolotl
    Cyan = 3,
    /// Blue axolotl (rare)
    Blue = 4,
}

impl AxolotlVariant {
    /// Convert from Java variant ID
    pub fn from_java_id(id: i32) -> Option<Self> {
        match id {
            0 => Some(Self::Lucy),
            1 => Some(Self::Wild),
            2 => Some(Self::Gold),
            3 => Some(Self::Cyan),
            4 => Some(Self::Blue),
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
        assert_eq!(AxolotlVariant::from_java_id(0), Some(AxolotlVariant::Lucy));
        assert_eq!(AxolotlVariant::from_java_id(1), Some(AxolotlVariant::Wild));
        assert_eq!(AxolotlVariant::from_java_id(2), Some(AxolotlVariant::Gold));
        assert_eq!(AxolotlVariant::from_java_id(3), Some(AxolotlVariant::Cyan));
        assert_eq!(AxolotlVariant::from_java_id(4), Some(AxolotlVariant::Blue));
        assert_eq!(AxolotlVariant::from_java_id(5), None);
    }

    #[test]
    fn test_to_java_id() {
        assert_eq!(AxolotlVariant::Lucy.to_java_id(), 0);
        assert_eq!(AxolotlVariant::Wild.to_java_id(), 1);
        assert_eq!(AxolotlVariant::Gold.to_java_id(), 2);
        assert_eq!(AxolotlVariant::Cyan.to_java_id(), 3);
        assert_eq!(AxolotlVariant::Blue.to_java_id(), 4);
    }
}
