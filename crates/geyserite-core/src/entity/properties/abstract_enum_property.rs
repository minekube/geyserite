//! Abstract enum property trait with shared functionality
//!
//! Ported from: org/geysermc/geyser/entity/properties/type/AbstractEnumProperty.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/properties/type/AbstractEnumProperty.java

use nbtx::{NbtMap, Value};
use regex::Regex;
use geyserite_api::Identifier;
use super::property_type::PropertyType;
use super::types::IntEntityProperty;

/// Regex pattern for validating enum value names
/// Values must start with a letter and contain only alphanumeric characters and underscores (max 32 chars)
const VALUE_VALIDATION_REGEX: &str = r"^[A-Za-z][A-Za-z0-9_]{0,31}$";

/// Abstract enum property trait providing shared enum property functionality
///
/// Enum properties in Bedrock have limitations:
/// - Cannot have more than 16 values
/// - Value names cannot be longer than 32 chars
/// - Names must start with a letter and may contain numbers and underscores
pub trait AbstractEnumProperty<T>: PropertyType<T, IntEntityProperty> {
    /// Get all Bedrock enum values
    fn all_bedrock_values(&self) -> &[String];

    /// Get the index of a value in the enum
    ///
    /// Returns -1 if the value is not found
    fn index_of(&self, value: &T) -> i32;

    /// Get the default value index
    fn default_index(&self) -> i32;

    /// Validate all enum values against Bedrock constraints
    ///
    /// # Panics
    /// - If there are more than 16 values
    /// - If any value doesn't match the validation regex
    fn validate_all_values(name: &Identifier, values: &[String])
    where
        Self: Sized,
    {
        if values.len() > 16 {
            panic!(
                "Cannot register enum property with name {} because it has more than 16 values!",
                name
            );
        }

        let regex = Regex::new(VALUE_VALIDATION_REGEX).unwrap();
        for value in values {
            if !regex.is_match(value) {
                panic!(
                    "Cannot register enum property with name {} and value {} because enum values can only contain alphanumeric characters and underscores.",
                    name, value
                );
            }
        }
    }
}

/// Default PropertyType implementations for enum properties
///
/// Note: We can't use a blanket impl due to Rust's orphan rules, so concrete types
/// must implement PropertyType themselves, but can use these helper functions
pub trait AbstractEnumPropertyDefaults<T>: AbstractEnumProperty<T> {
    /// Default NBT map implementation for enum properties
    fn default_nbt_map(&self) -> NbtMap {
        let enum_values: Vec<Value> = self
            .all_bedrock_values()
            .iter()
            .map(|s| Value::String(s.clone()))
            .collect();

        NbtMap::builder()
            .put_string("name", self.identifier().to_string())
            .put_list("enum", enum_values)
            .put_int("type", 3) // Enum property type ID
            .build()
    }

    /// Default value at index implementation
    fn default_value_at_impl(&self, index: i32) -> IntEntityProperty {
        IntEntityProperty::new(index, self.default_index())
    }

    /// Create value implementation
    fn create_value_impl(&self, index: i32, value: Option<T>) -> IntEntityProperty
    where
        T: Clone,
    {
        let value = match value {
            Some(v) => v,
            None => return self.default_value_at_impl(index),
        };

        let value_index = self.index_of(&value);
        if value_index == -1 {
            panic!("Enum value is not a valid enum value!");
        }
        IntEntityProperty::new(index, value_index)
    }
}

/// Blanket impl - all AbstractEnumProperty types get the defaults
impl<T, P> AbstractEnumPropertyDefaults<T> for P where P: AbstractEnumProperty<T> {}

#[cfg(test)]
mod tests {
    use super::*;

    // Helper function to test validation without needing dyn
    fn validate_values_test(name: &Identifier, values: &[String]) {
        use crate::entity::properties::string_enum_property::StringEnumPropertyType;
        StringEnumPropertyType::validate_all_values(name, values);
    }

    #[test]
    fn test_validate_all_values_success() {
        let name = Identifier::parse("test:enum").unwrap();
        let values = vec![
            "Value1".to_string(),
            "Value2".to_string(),
            "Value_3".to_string(),
        ];

        // Should not panic
        validate_values_test(&name, &values);
    }

    #[test]
    #[should_panic(expected = "more than 16 values")]
    fn test_validate_too_many_values() {
        let name = Identifier::parse("test:enum").unwrap();
        let values: Vec<String> = (0..17).map(|i| format!("Value{}", i)).collect();

        validate_values_test(&name, &values);
    }

    #[test]
    #[should_panic(expected = "alphanumeric")]
    fn test_validate_invalid_chars() {
        let name = Identifier::parse("test:enum").unwrap();
        let values = vec!["Invalid-Value".to_string()]; // Hyphen not allowed

        validate_values_test(&name, &values);
    }

    #[test]
    #[should_panic(expected = "alphanumeric")]
    fn test_validate_starts_with_number() {
        let name = Identifier::parse("test:enum").unwrap();
        let values = vec!["1Value".to_string()]; // Must start with letter

        validate_values_test(&name, &values);
    }
}
