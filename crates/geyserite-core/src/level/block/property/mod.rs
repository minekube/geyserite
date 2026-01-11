//! Block property types
//!
//! Ported from: org/geysermc/geyser/level/block/property/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/level/block/property

pub mod basic_enum;
pub mod boolean_property;
pub mod chest_type;
pub mod enum_property;
pub mod front_and_top;
pub mod integer_property;
pub mod properties;

/// Property trait for block properties
///
/// Ported from: org/geysermc/geyser/level/block/property/Property.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/property/Property.java
pub trait Property {
    /// Get the property name
    fn name(&self) -> &str;

    /// Get the number of possible values
    fn values_count(&self) -> usize;

    /// Get the index of a value
    fn index_of(&self, value: &str) -> Option<usize>;
}

pub use basic_enum::BasicEnumProperty;
pub use boolean_property::BooleanProperty;
pub use chest_type::ChestType;
pub use enum_property::EnumProperty;
pub use front_and_top::FrontAndTop;
pub use integer_property::IntegerProperty;
