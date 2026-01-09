//! Block state property types
//!
//! Ported from:
//! - org/geysermc/geyser/level/block/property/BasicEnumProperty.java
//! - org/geysermc/geyser/level/block/property/ChestType.java
//! - org/geysermc/geyser/level/block/property/FrontAndTop.java
//!
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/level/block/property
//!
//! Represents enum block properties we don't need full classes for in Geyser.

/// Basic string enum property for block states
///
/// Used for simple enum properties where we just need to track
/// valid string values without needing a full enum type.
#[derive(Debug, Clone)]
pub struct BasicEnumProperty {
    /// Property name (e.g., "facing", "axis")
    name: String,
    /// Valid values for this property
    values: Vec<String>,
}

impl BasicEnumProperty {
    /// Create a new enum property
    pub fn new(name: impl Into<String>, values: Vec<String>) -> Self {
        Self {
            name: name.into(),
            values,
        }
    }

    /// Create from a list of string values
    pub fn create(name: &str, values: &[&str]) -> Self {
        Self {
            name: name.to_string(),
            values: values.iter().map(|s| s.to_string()).collect(),
        }
    }

    /// Get the property name
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Get the number of possible values
    pub fn values_count(&self) -> usize {
        self.values.len()
    }

    /// Get index of a value
    pub fn index_of(&self, value: &str) -> Option<usize> {
        self.values.iter().position(|v| v == value)
    }

    /// Get value at index
    pub fn value_at(&self, index: usize) -> Option<&str> {
        self.values.get(index).map(|s| s.as_str())
    }

    /// Check if a value is valid
    pub fn contains(&self, value: &str) -> bool {
        self.values.iter().any(|v| v == value)
    }

    /// Get all values
    pub fn values(&self) -> &[String] {
        &self.values
    }

    /// Parse and validate a value
    pub fn value_of(&self, string: &str) -> Option<&str> {
        if self.contains(string) {
            self.values.iter().find(|v| v.as_str() == string).map(|s| s.as_str())
        } else {
            None
        }
    }
}

impl std::fmt::Display for BasicEnumProperty {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}[{}]", self.name, self.values.join(", "))
    }
}

/// Common block property types
pub mod common {
    use super::BasicEnumProperty;

    /// Create facing property (north, south, east, west)
    pub fn facing_horizontal() -> BasicEnumProperty {
        BasicEnumProperty::create("facing", &["north", "south", "west", "east"])
    }

    /// Create facing property (all directions including up/down)
    pub fn facing() -> BasicEnumProperty {
        BasicEnumProperty::create("facing", &["north", "south", "west", "east", "up", "down"])
    }

    /// Create axis property
    pub fn axis() -> BasicEnumProperty {
        BasicEnumProperty::create("axis", &["x", "y", "z"])
    }

    /// Create horizontal axis property
    pub fn horizontal_axis() -> BasicEnumProperty {
        BasicEnumProperty::create("axis", &["x", "z"])
    }

    /// Create half property (upper/lower)
    pub fn half() -> BasicEnumProperty {
        BasicEnumProperty::create("half", &["upper", "lower"])
    }

    /// Create vertical half property (top/bottom)
    pub fn vertical_half() -> BasicEnumProperty {
        BasicEnumProperty::create("half", &["top", "bottom"])
    }

    /// Create slab type property
    pub fn slab_type() -> BasicEnumProperty {
        BasicEnumProperty::create("type", &["top", "bottom", "double"])
    }

    /// Create stair shape property
    pub fn stair_shape() -> BasicEnumProperty {
        BasicEnumProperty::create("shape", &["straight", "inner_left", "inner_right", "outer_left", "outer_right"])
    }

    /// Create bed part property
    pub fn bed_part() -> BasicEnumProperty {
        BasicEnumProperty::create("part", &["head", "foot"])
    }

    /// Create door hinge property
    pub fn door_hinge() -> BasicEnumProperty {
        BasicEnumProperty::create("hinge", &["left", "right"])
    }

    /// Create chest type property
    pub fn chest_type() -> BasicEnumProperty {
        BasicEnumProperty::create("type", &["single", "left", "right"])
    }

    /// Create attachment property
    pub fn attachment() -> BasicEnumProperty {
        BasicEnumProperty::create("attachment", &["floor", "ceiling", "single_wall", "double_wall"])
    }

    /// Create piston type property
    pub fn piston_type() -> BasicEnumProperty {
        BasicEnumProperty::create("type", &["normal", "sticky"])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_basic_enum() {
        let prop = BasicEnumProperty::create("facing", &["north", "south", "east", "west"]);
        
        assert_eq!(prop.name(), "facing");
        assert_eq!(prop.values_count(), 4);
        assert_eq!(prop.index_of("north"), Some(0));
        assert_eq!(prop.index_of("south"), Some(1));
        assert_eq!(prop.index_of("up"), None);
    }

    #[test]
    fn test_value_at() {
        let prop = BasicEnumProperty::create("axis", &["x", "y", "z"]);
        
        assert_eq!(prop.value_at(0), Some("x"));
        assert_eq!(prop.value_at(2), Some("z"));
        assert_eq!(prop.value_at(3), None);
    }

    #[test]
    fn test_value_of() {
        let prop = common::half();
        
        assert_eq!(prop.value_of("upper"), Some("upper"));
        assert_eq!(prop.value_of("lower"), Some("lower"));
        assert_eq!(prop.value_of("middle"), None);
    }

    #[test]
    fn test_common_properties() {
        let facing = common::facing();
        assert_eq!(facing.values_count(), 6);
        assert!(facing.contains("up"));

        let axis = common::axis();
        assert_eq!(axis.values_count(), 3);
    }
}

/// Chest type (single, left, right)
///
/// Ported from: ChestType.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ChestType {
    #[default]
    Single,
    Left,
    Right,
}

impl ChestType {
    /// All values in ordinal order
    pub const VALUES: [ChestType; 3] = [ChestType::Single, ChestType::Left, ChestType::Right];

    /// Get from ordinal
    pub fn from_ordinal(ordinal: i32) -> Self {
        match ordinal {
            0 => ChestType::Single,
            1 => ChestType::Left,
            2 => ChestType::Right,
            _ => ChestType::Single,
        }
    }

    /// Get ordinal value
    pub fn ordinal(&self) -> i32 {
        match self {
            ChestType::Single => 0,
            ChestType::Left => 1,
            ChestType::Right => 2,
        }
    }

    /// Parse from string
    pub fn from_str(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "single" => Some(ChestType::Single),
            "left" => Some(ChestType::Left),
            "right" => Some(ChestType::Right),
            _ => None,
        }
    }
}

/// Front and top orientation (for jigsaw blocks)
///
/// Ported from: FrontAndTop.java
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
    /// All values in ordinal order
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

    /// Check if the front direction is horizontal
    pub fn is_horizontal(&self) -> bool {
        matches!(
            self,
            FrontAndTop::WestUp
                | FrontAndTop::EastUp
                | FrontAndTop::NorthUp
                | FrontAndTop::SouthUp
        )
    }

    /// Get from ordinal
    pub fn from_ordinal(ordinal: usize) -> Option<Self> {
        Self::VALUES.get(ordinal).copied()
    }

    /// Get ordinal value
    pub fn ordinal(&self) -> usize {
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
}

#[cfg(test)]
mod property_tests {
    use super::*;

    #[test]
    fn test_chest_type() {
        assert_eq!(ChestType::from_ordinal(0), ChestType::Single);
        assert_eq!(ChestType::from_ordinal(1), ChestType::Left);
        assert_eq!(ChestType::Left.ordinal(), 1);
    }

    #[test]
    fn test_front_and_top() {
        assert!(!FrontAndTop::DownEast.is_horizontal());
        assert!(FrontAndTop::NorthUp.is_horizontal());
        assert_eq!(FrontAndTop::from_ordinal(0), Some(FrontAndTop::DownEast));
    }
}
