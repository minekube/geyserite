//! Float entity property type
//!
//! Ported from: org/geysermc/geyser/entity/properties/type/FloatProperty.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/properties/type/FloatProperty.java

use nbtx::NbtMap;
use geyserite_api::entity::property::{GeyserEntityProperty, GeyserFloatEntityProperty};
use geyserite_api::Identifier;
use super::property_type::PropertyType;
use super::types::FloatEntityProperty;

/// Float entity property with min/max range validation
#[derive(Debug, Clone)]
pub struct FloatProperty {
    identifier: Identifier,
    max: f32,
    min: f32,
    default_value: Option<f32>,
}

impl FloatProperty {
    /// Create a new float property with validation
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
        max: f32,
        min: f32,
        default_value: Option<f32>,
    ) -> Self {
        // Validation from Java compact constructor
        if min > max {
            panic!(
                "Cannot create float entity property ({}) with a minimum value ({}) greater than maximum ({})!",
                identifier, min, max
            );
        }

        if let Some(default) = default_value {
            if default < min || default > max {
                panic!(
                    "Cannot create float entity property ({}) with a default value ({}) outside of the range ({} - {})!",
                    identifier, default, min, max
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
    pub fn max(&self) -> f32 {
        self.max
    }

    /// Get the minimum value
    pub fn min(&self) -> f32 {
        self.min
    }

    /// Get the default value (returns min if not set)
    pub fn default_value_raw(&self) -> f32 {
        self.default_value.unwrap_or(self.min)
    }
}

impl GeyserEntityProperty<f32> for FloatProperty {
    fn identifier(&self) -> &Identifier {
        &self.identifier
    }

    fn default_value(&self) -> f32 {
        self.default_value_raw()
    }
}

impl GeyserFloatEntityProperty for FloatProperty {
    fn max(&self) -> f32 {
        self.max
    }

    fn min(&self) -> f32 {
        self.min
    }
}

impl PropertyType<f32, FloatEntityProperty> for FloatProperty {
    fn nbt_map(&self) -> NbtMap {
        NbtMap::builder()
            .put_string("name", self.identifier.to_string())
            .put_float("max", self.max)
            .put_float("min", self.min)
            .put_int("type", 1) // Float property type ID
            .build()
    }

    fn default_value_at(&self, index: i32) -> FloatEntityProperty {
        self.create_value(index, Some(self.default_value_raw()))
    }

    fn create_value(&self, index: i32, value: Option<f32>) -> FloatEntityProperty {
        let actual_value = value.unwrap_or_else(|| self.default_value_raw());
        FloatEntityProperty::new(index, actual_value)
    }

    fn to_entity_property(&self, network_rep: FloatEntityProperty) -> super::geyser_entity_property_manager::EntityProperty {
        super::geyser_entity_property_manager::EntityProperty::Float(network_rep)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_float_property_creation() {
        let prop = FloatProperty::new(
            Identifier::parse("test:speed").unwrap(),
            100.0,
            0.0,
            Some(50.0),
        );
        assert_eq!(prop.min(), 0.0);
        assert_eq!(prop.max(), 100.0);
        assert_eq!(prop.default_value_raw(), 50.0);
    }

    #[test]
    fn test_float_property_default_to_min() {
        let prop = FloatProperty::new(
            Identifier::parse("test:velocity").unwrap(),
            100.0,
            0.0,
            None,
        );
        assert_eq!(prop.default_value_raw(), 0.0); // Defaults to min
    }

    #[test]
    #[should_panic(expected = "minimum value")]
    fn test_float_property_min_greater_than_max() {
        FloatProperty::new(
            Identifier::parse("test:bad").unwrap(),
            0.0,
            100.0, // min > max
            None,
        );
    }

    #[test]
    #[should_panic(expected = "outside of the range")]
    fn test_float_property_default_out_of_range() {
        FloatProperty::new(
            Identifier::parse("test:bad").unwrap(),
            100.0,
            0.0,
            Some(150.0), // default > max
        );
    }

    #[test]
    fn test_nbt_map() {
        let prop = FloatProperty::new(
            Identifier::parse("test:prop").unwrap(),
            100.0,
            0.0,
            Some(50.0),
        );
        let nbt = prop.nbt_map();

        // NBT map should contain name, type, min, max
        assert!(nbt.get_string("name").is_some());
        assert_eq!(nbt.get_int("type"), Some(1));
        assert_eq!(nbt.get_float("min"), Some(0.0));
        assert_eq!(nbt.get_float("max"), Some(100.0));
    }

    #[test]
    fn test_create_value() {
        let prop = FloatProperty::new(
            Identifier::parse("test:value").unwrap(),
            100.0,
            0.0,
            Some(50.0),
        );

        let value = prop.create_value(0, Some(75.0));
        assert_eq!(value.value, 75.0);

        let default = prop.create_value(0, None);
        assert_eq!(default.value, 50.0); // Uses default
    }
}
