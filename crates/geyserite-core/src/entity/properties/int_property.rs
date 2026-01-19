//! Int entity property type
//!
//! Ported from: org/geysermc/geyser/entity/properties/type/IntProperty.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/properties/type/IntProperty.java

use nbtx::NbtMap;
use geyserite_api::entity::property::{GeyserEntityProperty, GeyserIntEntityProperty};
use geyserite_api::Identifier;
use crate::geyser::Geyser;
use super::property_type::PropertyType;
use super::types::IntEntityProperty;

/// Integer entity property with min/max range validation
#[derive(Debug, Clone)]
pub struct IntProperty {
    identifier: Identifier,
    max: i32,
    min: i32,
    default_value: Option<i32>,
}

impl IntProperty {
    /// Create a new int property with validation
    ///
    /// # Arguments
    /// * `identifier` - Property identifier
    /// * `max` - Maximum value
    /// * `min` - Minimum value
    /// * `default_value` - Optional default value (defaults to min if None)
    ///
    /// # Panics
    /// - If min > max
    /// - If default_value is outside the range [min, max]
    pub fn new(
        identifier: Identifier,
        max: i32,
        min: i32,
        default_value: Option<i32>,
    ) -> Self {
        // Validation from Java compact constructor
        if min > max {
            panic!(
                "Cannot create int entity property ({}) with a minimum value ({}) greater than maximum ({})!",
                identifier, min, max
            );
        }

        if let Some(default) = default_value {
            if default < min || default > max {
                panic!(
                    "Cannot create int entity property ({}) with a default value ({}) outside of the range ({} - {})!",
                    identifier, default, min, max
                );
            }
        }

        // Warning for large values (from Java code)
        if min < -1_000_000 || max > 1_000_000 {
            // https://learn.microsoft.com/en-us/minecraft/creator/documents/introductiontoentityproperties?view=minecraft-bedrock-stable#a-note-on-large-integer-entity-property-values
            if let Some(_geyser) = Geyser::try_instance() {
                tracing::warn!(
                    "Using int entity properties with min / max values larger than +- 1 million is not recommended! (property: {})",
                    identifier
                );
            }
        }

        Self {
            identifier,
            max,
            min,
            default_value,
        }
    }

    /// Get the identifier
    pub fn identifier(&self) -> &Identifier {
        &self.identifier
    }

    /// Get the maximum value
    pub fn max(&self) -> i32 {
        self.max
    }

    /// Get the minimum value
    pub fn min(&self) -> i32 {
        self.min
    }

    /// Get the default value (returns min if not set)
    pub fn default_value_raw(&self) -> i32 {
        self.default_value.unwrap_or(self.min)
    }
}

impl GeyserEntityProperty<i32> for IntProperty {
    fn identifier(&self) -> &Identifier {
        &self.identifier
    }

    fn default_value(&self) -> i32 {
        self.default_value_raw()
    }
}

impl GeyserIntEntityProperty for IntProperty {
    fn max(&self) -> i32 {
        self.max
    }

    fn min(&self) -> i32 {
        self.min
    }
}

impl PropertyType<i32, IntEntityProperty> for IntProperty {
    fn nbt_map(&self) -> NbtMap {
        NbtMap::builder()
            .put_string("name", self.identifier.to_string())
            .put_int("max", self.max)
            .put_int("min", self.min)
            .put_int("type", 0) // Int property type ID
            .build()
    }

    fn default_value_at(&self, index: i32) -> IntEntityProperty {
        self.create_value(index, Some(self.default_value_raw()))
    }

    fn create_value(&self, index: i32, value: Option<i32>) -> IntEntityProperty {
        let actual_value = value.unwrap_or_else(|| self.default_value_raw());
        IntEntityProperty::new(index, actual_value)
    }

    fn to_entity_property(&self, network_rep: IntEntityProperty) -> super::geyser_entity_property_manager::EntityProperty {
        super::geyser_entity_property_manager::EntityProperty::Int(network_rep)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_int_property_creation() {
        let prop = IntProperty::new(
            Identifier::parse("test:damage").unwrap(),
            100,
            0,
            Some(50),
        );
        assert_eq!(prop.min(), 0);
        assert_eq!(prop.max(), 100);
        assert_eq!(prop.default_value_raw(), 50);
    }

    #[test]
    fn test_int_property_default_to_min() {
        let prop = IntProperty::new(
            Identifier::parse("test:health").unwrap(),
            100,
            0,
            None,
        );
        assert_eq!(prop.default_value_raw(), 0); // Defaults to min
    }

    #[test]
    #[should_panic(expected = "minimum value")]
    fn test_int_property_min_greater_than_max() {
        IntProperty::new(
            Identifier::parse("test:bad").unwrap(),
            0,
            100, // min > max
            None,
        );
    }

    #[test]
    #[should_panic(expected = "outside of the range")]
    fn test_int_property_default_out_of_range() {
        IntProperty::new(
            Identifier::parse("test:bad").unwrap(),
            100,
            0,
            Some(150), // default > max
        );
    }

    #[test]
    fn test_nbt_map() {
        let prop = IntProperty::new(
            Identifier::parse("test:prop").unwrap(),
            100,
            0,
            Some(50),
        );
        let nbt = prop.nbt_map();

        // NBT map should contain name, type, min, max
        assert!(nbt.get_string("name").is_some());
        assert_eq!(nbt.get_int("type"), Some(0));
        assert_eq!(nbt.get_int("min"), Some(0));
        assert_eq!(nbt.get_int("max"), Some(100));
    }

    #[test]
    fn test_create_value() {
        let prop = IntProperty::new(
            Identifier::parse("test:value").unwrap(),
            100,
            0,
            Some(50),
        );

        let value = prop.create_value(0, Some(75));
        assert_eq!(value.value, 75);

        let default = prop.create_value(0, None);
        assert_eq!(default.value, 50); // Uses default
    }
}
