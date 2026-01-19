//! String enum entity property type
//!
//! Ported from: org/geysermc/geyser/entity/properties/type/StringEnumProperty.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/properties/type/StringEnumProperty.java

use nbtx::NbtMap;
use geyserite_api::entity::property::{GeyserEntityProperty, GeyserStringEnumProperty};
use geyserite_api::Identifier;
use super::abstract_enum_property::{AbstractEnumProperty, AbstractEnumPropertyDefaults};
use super::property_type::PropertyType;
use super::types::IntEntityProperty;

/// String-backed enum property
///
/// Enum property limitations:
/// - Cannot have more than 16 values
/// - Value names cannot be longer than 32 chars
/// - Names must start with a letter and may contain numbers and underscores
#[derive(Debug, Clone)]
pub struct StringEnumPropertyType {
    identifier: Identifier,
    values: Vec<String>,
    default_index: i32,
}

impl StringEnumPropertyType {
    /// Create a new string enum property with a default index
    ///
    /// # Arguments
    /// * `identifier` - Property identifier
    /// * `values` - List of enum value names
    /// * `default_index` - Index of the default value
    ///
    /// # Panics
    /// - If default_index is negative
    /// - If values violate enum constraints (see validate_all_values)
    pub fn new(identifier: Identifier, values: Vec<String>, default_index: i32) -> Self {
        if default_index < 0 {
            panic!(
                "Unable to find default value for enum property with name {}",
                identifier
            );
        }

        // Validate all values against Bedrock constraints
        Self::validate_all_values(&identifier, &values);

        Self {
            identifier,
            values,
            default_index,
        }
    }

    /// Create a new string enum property with a default value
    ///
    /// # Arguments
    /// * `identifier` - Property identifier
    /// * `values` - List of enum value names
    /// * `default_value` - Default value (must be in values list, or None to use first value)
    ///
    /// # Panics
    /// - If default_value is Some but not in values list
    /// - If values violate enum constraints
    pub fn with_default_value(
        identifier: Identifier,
        values: Vec<String>,
        default_value: Option<&str>,
    ) -> Self {
        let default_index = match default_value {
            None => 0,
            Some(val) => {
                values
                    .iter()
                    .position(|v| v == val)
                    .map(|i| i as i32)
                    .unwrap_or_else(|| panic!("Default value '{}' not found in values list", val))
            }
        };

        Self::new(identifier, values, default_index)
    }

    /// Get the identifier
    pub fn identifier(&self) -> &Identifier {
        &self.identifier
    }
}

impl GeyserEntityProperty<String> for StringEnumPropertyType {
    fn identifier(&self) -> &Identifier {
        &self.identifier
    }

    fn default_value(&self) -> String {
        self.values
            .get(self.default_index as usize)
            .cloned()
            .expect("default_index out of range")
    }
}

impl GeyserStringEnumProperty for StringEnumPropertyType {
    fn values(&self) -> &[String] {
        &self.values
    }
}

impl AbstractEnumProperty<String> for StringEnumPropertyType {
    fn all_bedrock_values(&self) -> &[String] {
        &self.values
    }

    fn index_of(&self, value: &String) -> i32 {
        self.values
            .iter()
            .position(|v| v == value)
            .map(|i| i as i32)
            .unwrap_or(-1)
    }

    fn default_index(&self) -> i32 {
        self.default_index
    }
}

impl PropertyType<String, IntEntityProperty> for StringEnumPropertyType {
    fn nbt_map(&self) -> NbtMap {
        self.default_nbt_map()
    }

    fn default_value_at(&self, index: i32) -> IntEntityProperty {
        self.default_value_at_impl(index)
    }

    fn create_value(&self, index: i32, value: Option<String>) -> IntEntityProperty {
        self.create_value_impl(index, value)
    }

    fn to_entity_property(&self, network_rep: IntEntityProperty) -> super::geyser_entity_property_manager::EntityProperty {
        super::geyser_entity_property_manager::EntityProperty::Int(network_rep)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_string_enum_property_creation() {
        let prop = StringEnumPropertyType::new(
            Identifier::parse("test:color").unwrap(),
            vec!["Red".to_string(), "Green".to_string(), "Blue".to_string()],
            1, // Default to "Green"
        );

        assert_eq!(prop.default_value(), "Green");
        assert_eq!(prop.values().len(), 3);
    }

    #[test]
    fn test_string_enum_with_default_value() {
        let prop = StringEnumPropertyType::with_default_value(
            Identifier::parse("test:size").unwrap(),
            vec!["Small".to_string(), "Medium".to_string(), "Large".to_string()],
            Some("Large"),
        );

        assert_eq!(prop.default_value(), "Large");
        assert_eq!(prop.default_index(), 2);
    }

    #[test]
    fn test_string_enum_default_to_first() {
        let prop = StringEnumPropertyType::with_default_value(
            Identifier::parse("test:variant").unwrap(),
            vec!["A".to_string(), "B".to_string(), "C".to_string()],
            None,
        );

        assert_eq!(prop.default_value(), "A");
        assert_eq!(prop.default_index(), 0);
    }

    #[test]
    fn test_index_of() {
        let prop = StringEnumPropertyType::new(
            Identifier::parse("test:type").unwrap(),
            vec!["Oak".to_string(), "Spruce".to_string(), "Birch".to_string()],
            0,
        );

        assert_eq!(prop.index_of(&"Spruce".to_string()), 1);
        assert_eq!(prop.index_of(&"Birch".to_string()), 2);
        assert_eq!(prop.index_of(&"NotFound".to_string()), -1);
    }

    #[test]
    #[should_panic(expected = "Unable to find default value")]
    fn test_negative_default_index() {
        StringEnumPropertyType::new(
            Identifier::parse("test:bad").unwrap(),
            vec!["A".to_string(), "B".to_string()],
            -1,
        );
    }

    #[test]
    #[should_panic(expected = "Default value")]
    fn test_default_value_not_in_list() {
        StringEnumPropertyType::with_default_value(
            Identifier::parse("test:bad").unwrap(),
            vec!["A".to_string(), "B".to_string()],
            Some("C"),
        );
    }

    #[test]
    fn test_nbt_map() {
        let prop = StringEnumPropertyType::new(
            Identifier::parse("test:variant").unwrap(),
            vec!["Oak".to_string(), "Spruce".to_string()],
            0,
        );

        let nbt = prop.nbt_map();
        assert_eq!(nbt.get_int("type"), Some(3)); // Enum type
        assert!(nbt.get_string("name").is_some());
    }

    #[test]
    fn test_create_value() {
        let prop = StringEnumPropertyType::new(
            Identifier::parse("test:wood").unwrap(),
            vec!["Oak".to_string(), "Birch".to_string()],
            0,
        );

        let birch = prop.create_value(0, Some("Birch".to_string()));
        assert_eq!(birch.value, 1);

        let default = prop.create_value(0, None);
        assert_eq!(default.value, 0); // Uses default (Oak)
    }

    #[test]
    #[should_panic(expected = "not a valid enum value")]
    fn test_create_value_invalid() {
        let prop = StringEnumPropertyType::new(
            Identifier::parse("test:type").unwrap(),
            vec!["A".to_string(), "B".to_string()],
            0,
        );

        prop.create_value(0, Some("Invalid".to_string()));
    }
}
