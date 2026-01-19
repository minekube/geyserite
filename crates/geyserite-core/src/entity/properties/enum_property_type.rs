//! Enum entity property type (for Rust enum types)
//!
//! Ported from: org/geysermc/geyser/entity/properties/type/EnumProperty.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/properties/type/EnumProperty.java

use nbtx::NbtMap;
use geyserite_api::entity::property::{GeyserEntityProperty, GeyserEnumEntityProperty};
use geyserite_api::Identifier;
use super::abstract_enum_property::{AbstractEnumProperty, AbstractEnumPropertyDefaults};
use super::property_type::PropertyType;
use super::types::IntEntityProperty;

/// Trait for enum types that can be used in EnumPropertyType
///
/// This provides the necessary conversions between Rust enums and Bedrock property values
pub trait PropertyEnum: Clone + PartialEq + Eq + 'static {
    /// Get all possible values of this enum
    fn all_values() -> &'static [Self];

    /// Get the Bedrock string representation of this enum value (lowercase)
    fn to_bedrock_string(&self) -> String;

    /// Get the ordinal (index) of this enum value
    fn ordinal(&self) -> i32;
}

/// Enum-backed entity property
///
/// In Java, this uses reflection to get enum constants. In Rust, we use a trait
/// to provide equivalent functionality.
///
/// Enum property limitations:
/// - Cannot have more than 16 values
/// - Value names cannot be longer than 32 chars
/// - Names must start with a letter and may contain numbers and underscores
#[derive(Debug, Clone)]
pub struct EnumPropertyType<E: PropertyEnum> {
    identifier: Identifier,
    default_value: E,
    cached_bedrock_values: Vec<String>,
}

impl<E: PropertyEnum> EnumPropertyType<E> {
    /// Create a new enum property
    ///
    /// # Arguments
    /// * `identifier` - Property identifier
    /// * `default_value` - Default enum value
    ///
    /// # Panics
    /// - If enum values violate constraints (see validate_all_values)
    pub fn new(identifier: Identifier, default_value: E) -> Self {
        // Get all Bedrock string values
        let bedrock_values: Vec<String> = E::all_values()
            .iter()
            .map(|v| v.to_bedrock_string())
            .collect();

        // Validate all values against Bedrock constraints
        Self::validate_all_values(&identifier, &bedrock_values);

        Self {
            identifier,
            default_value,
            cached_bedrock_values: bedrock_values,
        }
    }

    /// Get all enum values
    pub fn values(&self) -> &'static [E] {
        E::all_values()
    }

    /// Get the identifier
    pub fn identifier(&self) -> &Identifier {
        &self.identifier
    }
}

impl<E: PropertyEnum> GeyserEntityProperty<E> for EnumPropertyType<E> {
    fn identifier(&self) -> &Identifier {
        &self.identifier
    }

    fn default_value(&self) -> E {
        self.default_value.clone()
    }
}

impl<E: PropertyEnum> GeyserEnumEntityProperty<E> for EnumPropertyType<E> {}

impl<E: PropertyEnum> AbstractEnumProperty<E> for EnumPropertyType<E> {
    fn all_bedrock_values(&self) -> &[String] {
        &self.cached_bedrock_values
    }

    fn index_of(&self, value: &E) -> i32 {
        value.ordinal()
    }

    fn default_index(&self) -> i32 {
        self.default_value.ordinal()
    }
}

impl<E: PropertyEnum> PropertyType<E, IntEntityProperty> for EnumPropertyType<E> {
    fn nbt_map(&self) -> NbtMap {
        self.default_nbt_map()
    }

    fn default_value_at(&self, index: i32) -> IntEntityProperty {
        self.default_value_at_impl(index)
    }

    fn create_value(&self, index: i32, value: Option<E>) -> IntEntityProperty {
        self.create_value_impl(index, value)
    }

    fn to_entity_property(&self, network_rep: IntEntityProperty) -> super::geyser_entity_property_manager::EntityProperty {
        super::geyser_entity_property_manager::EntityProperty::Int(network_rep)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Example enum for testing
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum TestColor {
        Red,
        Green,
        Blue,
    }

    impl PropertyEnum for TestColor {
        fn all_values() -> &'static [Self] {
            &[TestColor::Red, TestColor::Green, TestColor::Blue]
        }

        fn to_bedrock_string(&self) -> String {
            match self {
                TestColor::Red => "red".to_string(),
                TestColor::Green => "green".to_string(),
                TestColor::Blue => "blue".to_string(),
            }
        }

        fn ordinal(&self) -> i32 {
            match self {
                TestColor::Red => 0,
                TestColor::Green => 1,
                TestColor::Blue => 2,
            }
        }
    }

    #[test]
    fn test_enum_property_creation() {
        let prop = EnumPropertyType::new(
            Identifier::parse("test:color").unwrap(),
            TestColor::Green,
        );

        assert_eq!(prop.default_value(), TestColor::Green);
        assert_eq!(prop.values().len(), 3);
    }

    #[test]
    fn test_all_bedrock_values() {
        let prop = EnumPropertyType::new(
            Identifier::parse("test:color").unwrap(),
            TestColor::Red,
        );

        let bedrock_values = prop.all_bedrock_values();
        assert_eq!(bedrock_values.len(), 3);
        assert_eq!(bedrock_values[0], "red");
        assert_eq!(bedrock_values[1], "green");
        assert_eq!(bedrock_values[2], "blue");
    }

    #[test]
    fn test_index_of() {
        let prop = EnumPropertyType::new(
            Identifier::parse("test:color").unwrap(),
            TestColor::Red,
        );

        assert_eq!(prop.index_of(&TestColor::Red), 0);
        assert_eq!(prop.index_of(&TestColor::Green), 1);
        assert_eq!(prop.index_of(&TestColor::Blue), 2);
    }

    #[test]
    fn test_default_index() {
        let prop = EnumPropertyType::new(
            Identifier::parse("test:color").unwrap(),
            TestColor::Blue,
        );

        assert_eq!(prop.default_index(), 2);
    }

    #[test]
    fn test_nbt_map() {
        let prop = EnumPropertyType::new(
            Identifier::parse("test:color").unwrap(),
            TestColor::Red,
        );

        let nbt = prop.nbt_map();
        assert_eq!(nbt.get_int("type"), Some(3)); // Enum type
        assert!(nbt.get_string("name").is_some());
    }

    #[test]
    fn test_create_value() {
        let prop = EnumPropertyType::new(
            Identifier::parse("test:color").unwrap(),
            TestColor::Red,
        );

        let green = prop.create_value(0, Some(TestColor::Green));
        assert_eq!(green.value, 1);

        let default = prop.create_value(0, None);
        assert_eq!(default.value, 0); // Uses default (Red)
    }

    // Test with invalid enum (too many values)
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum TooBigEnum {
        V0, V1, V2, V3, V4, V5, V6, V7,
        V8, V9, V10, V11, V12, V13, V14, V15,
        V16, // 17 values - exceeds limit
    }

    impl PropertyEnum for TooBigEnum {
        fn all_values() -> &'static [Self] {
            &[
                Self::V0, Self::V1, Self::V2, Self::V3, Self::V4, Self::V5, Self::V6, Self::V7,
                Self::V8, Self::V9, Self::V10, Self::V11, Self::V12, Self::V13, Self::V14, Self::V15,
                Self::V16,
            ]
        }

        fn to_bedrock_string(&self) -> String {
            format!("v{}", self.ordinal())
        }

        fn ordinal(&self) -> i32 {
            match self {
                Self::V0 => 0, Self::V1 => 1, Self::V2 => 2, Self::V3 => 3,
                Self::V4 => 4, Self::V5 => 5, Self::V6 => 6, Self::V7 => 7,
                Self::V8 => 8, Self::V9 => 9, Self::V10 => 10, Self::V11 => 11,
                Self::V12 => 12, Self::V13 => 13, Self::V14 => 14, Self::V15 => 15,
                Self::V16 => 16,
            }
        }
    }

    #[test]
    #[should_panic(expected = "more than 16 values")]
    fn test_enum_too_many_values() {
        EnumPropertyType::new(
            Identifier::parse("test:big").unwrap(),
            TooBigEnum::V0,
        );
    }
}
