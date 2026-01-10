//! Tropical fish pattern types for item hashing
//!
//! Ported from: org/geysermc/geyser/item/hashing/data/entity/TropicalFishPattern.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/hashing/data/entity/TropicalFishPattern.java

/// Tropical fish base size
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum TropicalFishBase {
    /// Small fish
    Small = 0,
    /// Large fish
    Large = 1,
}

/// Tropical fish pattern types (named by Java ID)
///
/// Each pattern has a packed ID format: `base.ordinal() | pattern_id << 8`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TropicalFishPattern {
    /// Kob (small, pattern 0)
    Kob,
    /// Sunstreak (small, pattern 1)
    Sunstreak,
    /// Snooper (small, pattern 2)
    Snooper,
    /// Dasher (small, pattern 3)
    Dasher,
    /// Brinely (small, pattern 4)
    Brinely,
    /// Spotty (small, pattern 5)
    Spotty,
    /// Flopper (large, pattern 0)
    Flopper,
    /// Stripey (large, pattern 1)
    Stripey,
    /// Glitter (large, pattern 2)
    Glitter,
    /// Blockfish (large, pattern 3)
    Blockfish,
    /// Betty (large, pattern 4)
    Betty,
    /// Clayfish (large, pattern 5)
    Clayfish,
}

impl TropicalFishPattern {
    /// Get the packed ID for this pattern
    ///
    /// Packed format: `base.ordinal() | pattern_id << 8`
    pub fn packed_id(self) -> i32 {
        let (base, pattern_id) = match self {
            Self::Kob => (TropicalFishBase::Small, 0),
            Self::Sunstreak => (TropicalFishBase::Small, 1),
            Self::Snooper => (TropicalFishBase::Small, 2),
            Self::Dasher => (TropicalFishBase::Small, 3),
            Self::Brinely => (TropicalFishBase::Small, 4),
            Self::Spotty => (TropicalFishBase::Small, 5),
            Self::Flopper => (TropicalFishBase::Large, 0),
            Self::Stripey => (TropicalFishBase::Large, 1),
            Self::Glitter => (TropicalFishBase::Large, 2),
            Self::Blockfish => (TropicalFishBase::Large, 3),
            Self::Betty => (TropicalFishBase::Large, 4),
            Self::Clayfish => (TropicalFishBase::Large, 5),
        };

        (base as i32) | (pattern_id << 8)
    }

    /// Convert from packed ID
    ///
    /// # Panics
    /// Panics if the packed ID is not a valid tropical fish pattern
    pub fn from_packed_id(packed_id: i32) -> Self {
        match packed_id {
            0 => Self::Kob,           // SMALL (0) | 0 << 8
            256 => Self::Sunstreak,   // SMALL (0) | 1 << 8
            512 => Self::Snooper,     // SMALL (0) | 2 << 8
            768 => Self::Dasher,      // SMALL (0) | 3 << 8
            1024 => Self::Brinely,    // SMALL (0) | 4 << 8
            1280 => Self::Spotty,     // SMALL (0) | 5 << 8
            1 => Self::Flopper,       // LARGE (1) | 0 << 8
            257 => Self::Stripey,     // LARGE (1) | 1 << 8
            513 => Self::Glitter,     // LARGE (1) | 2 << 8
            769 => Self::Blockfish,   // LARGE (1) | 3 << 8
            1025 => Self::Betty,      // LARGE (1) | 4 << 8
            1281 => Self::Clayfish,   // LARGE (1) | 5 << 8
            _ => panic!("Illegal packed tropical fish pattern ID: {}", packed_id),
        }
    }

    /// Try to convert from packed ID (non-panicking version)
    pub fn try_from_packed_id(packed_id: i32) -> Option<Self> {
        match packed_id {
            0 => Some(Self::Kob),
            256 => Some(Self::Sunstreak),
            512 => Some(Self::Snooper),
            768 => Some(Self::Dasher),
            1024 => Some(Self::Brinely),
            1280 => Some(Self::Spotty),
            1 => Some(Self::Flopper),
            257 => Some(Self::Stripey),
            513 => Some(Self::Glitter),
            769 => Some(Self::Blockfish),
            1025 => Some(Self::Betty),
            1281 => Some(Self::Clayfish),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packed_id() {
        // Small fish (base = 0)
        assert_eq!(TropicalFishPattern::Kob.packed_id(), 0);
        assert_eq!(TropicalFishPattern::Sunstreak.packed_id(), 256);
        assert_eq!(TropicalFishPattern::Snooper.packed_id(), 512);
        assert_eq!(TropicalFishPattern::Dasher.packed_id(), 768);
        assert_eq!(TropicalFishPattern::Brinely.packed_id(), 1024);
        assert_eq!(TropicalFishPattern::Spotty.packed_id(), 1280);

        // Large fish (base = 1)
        assert_eq!(TropicalFishPattern::Flopper.packed_id(), 1);
        assert_eq!(TropicalFishPattern::Stripey.packed_id(), 257);
        assert_eq!(TropicalFishPattern::Glitter.packed_id(), 513);
        assert_eq!(TropicalFishPattern::Blockfish.packed_id(), 769);
        assert_eq!(TropicalFishPattern::Betty.packed_id(), 1025);
        assert_eq!(TropicalFishPattern::Clayfish.packed_id(), 1281);
    }

    #[test]
    fn test_from_packed_id() {
        assert_eq!(TropicalFishPattern::from_packed_id(0), TropicalFishPattern::Kob);
        assert_eq!(TropicalFishPattern::from_packed_id(256), TropicalFishPattern::Sunstreak);
        assert_eq!(TropicalFishPattern::from_packed_id(1), TropicalFishPattern::Flopper);
        assert_eq!(TropicalFishPattern::from_packed_id(1281), TropicalFishPattern::Clayfish);
    }

    #[test]
    #[should_panic(expected = "Illegal packed tropical fish pattern ID")]
    fn test_from_packed_id_invalid() {
        TropicalFishPattern::from_packed_id(9999);
    }

    #[test]
    fn test_try_from_packed_id() {
        assert_eq!(TropicalFishPattern::try_from_packed_id(0), Some(TropicalFishPattern::Kob));
        assert_eq!(TropicalFishPattern::try_from_packed_id(1281), Some(TropicalFishPattern::Clayfish));
        assert_eq!(TropicalFishPattern::try_from_packed_id(9999), None);
    }

    #[test]
    fn test_round_trip() {
        for &pattern in &[
            TropicalFishPattern::Kob,
            TropicalFishPattern::Sunstreak,
            TropicalFishPattern::Flopper,
            TropicalFishPattern::Clayfish,
        ] {
            let packed = pattern.packed_id();
            assert_eq!(TropicalFishPattern::from_packed_id(packed), pattern);
        }
    }
}
