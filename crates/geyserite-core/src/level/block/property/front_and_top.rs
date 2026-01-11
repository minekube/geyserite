//! Front and top property for jigsaw blocks
//!
//! Ported from: org/geysermc/geyser/level/block/property/FrontAndTop.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/property/FrontAndTop.java

/// Front and top orientation for jigsaw blocks
///
/// Ported from: org/geysermc/geyser/level/block/property/FrontAndTop.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/property/FrontAndTop.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FrontAndTop {
    DownEast,
    DownNorth,
    DownSouth,
    DownWest,
    UpEast,
    UpNorth,
    UpSouth,
    UpWest,
    WestUp,
    EastUp,
    NorthUp,
    SouthUp,
}

impl FrontAndTop {
    /// All values
    pub const VALUES: [FrontAndTop; 12] = [
        FrontAndTop::DownEast,
        FrontAndTop::DownNorth,
        FrontAndTop::DownSouth,
        FrontAndTop::DownWest,
        FrontAndTop::UpEast,
        FrontAndTop::UpNorth,
        FrontAndTop::UpSouth,
        FrontAndTop::UpWest,
        FrontAndTop::WestUp,
        FrontAndTop::EastUp,
        FrontAndTop::NorthUp,
        FrontAndTop::SouthUp,
    ];

    /// Check if front direction is horizontal (for WestUp, EastUp, NorthUp, SouthUp)
    pub fn is_horizontal(&self) -> bool {
        matches!(
            self,
            FrontAndTop::WestUp | FrontAndTop::EastUp | FrontAndTop::NorthUp | FrontAndTop::SouthUp
        )
    }

    /// Get from index
    pub fn from_index(index: usize) -> Option<Self> {
        Self::VALUES.get(index).copied()
    }

    /// Get the index
    pub fn index(&self) -> usize {
        match self {
            FrontAndTop::DownEast => 0,
            FrontAndTop::DownNorth => 1,
            FrontAndTop::DownSouth => 2,
            FrontAndTop::DownWest => 3,
            FrontAndTop::UpEast => 4,
            FrontAndTop::UpNorth => 5,
            FrontAndTop::UpSouth => 6,
            FrontAndTop::UpWest => 7,
            FrontAndTop::WestUp => 8,
            FrontAndTop::EastUp => 9,
            FrontAndTop::NorthUp => 10,
            FrontAndTop::SouthUp => 11,
        }
    }

    /// Get the string representation
    pub fn as_str(&self) -> &'static str {
        match self {
            FrontAndTop::DownEast => "down_east",
            FrontAndTop::DownNorth => "down_north",
            FrontAndTop::DownSouth => "down_south",
            FrontAndTop::DownWest => "down_west",
            FrontAndTop::UpEast => "up_east",
            FrontAndTop::UpNorth => "up_north",
            FrontAndTop::UpSouth => "up_south",
            FrontAndTop::UpWest => "up_west",
            FrontAndTop::WestUp => "west_up",
            FrontAndTop::EastUp => "east_up",
            FrontAndTop::NorthUp => "north_up",
            FrontAndTop::SouthUp => "south_up",
        }
    }
}

impl std::fmt::Display for FrontAndTop {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            FrontAndTop::DownEast => "down_east",
            FrontAndTop::DownNorth => "down_north",
            FrontAndTop::DownSouth => "down_south",
            FrontAndTop::DownWest => "down_west",
            FrontAndTop::UpEast => "up_east",
            FrontAndTop::UpNorth => "up_north",
            FrontAndTop::UpSouth => "up_south",
            FrontAndTop::UpWest => "up_west",
            FrontAndTop::WestUp => "west_up",
            FrontAndTop::EastUp => "east_up",
            FrontAndTop::NorthUp => "north_up",
            FrontAndTop::SouthUp => "south_up",
        };
        write!(f, "{}", s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_front_and_top() {
        assert!(!FrontAndTop::DownEast.is_horizontal());
        assert!(!FrontAndTop::UpNorth.is_horizontal());
        assert!(FrontAndTop::WestUp.is_horizontal());
        assert!(FrontAndTop::EastUp.is_horizontal());
    }

    #[test]
    fn test_from_index() {
        assert_eq!(FrontAndTop::from_index(0), Some(FrontAndTop::DownEast));
        assert_eq!(FrontAndTop::from_index(11), Some(FrontAndTop::SouthUp));
        assert_eq!(FrontAndTop::from_index(12), None);
    }
}
