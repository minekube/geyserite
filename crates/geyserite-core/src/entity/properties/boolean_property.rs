//! Boolean entity property type
//!
//! Ported from: org/geysermc/geyser/entity/properties/type/BooleanProperty.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/properties/type/BooleanProperty.java

use nbtx::NbtMap;
use geyserite_api::entity::property::{GeyserBooleanEntityProperty, GeyserEntityProperty};
use geyserite_api::Identifier;
use super::property_type::PropertyType;
use super::types::IntEntityProperty;

/// Boolean entity property (stored as IntEntityProperty with 0/1 values)
#[derive(Debug, Clone)]
pub struct BooleanPropertyType {
    identifier: Identifier,
    default_value: Option<bool>,
}

impl BooleanPropertyType {
    /// Create a new boolean property
    ///
    /// # Arguments
    /// * `identifier` - Property identifier
    /// * `default_value` - Optional default value (defaults to false if None)
    pub fn new(identifier: Identifier, default_value: Option<bool>) -> Self {
        Self {
            identifier,
            default_value,
        }
    }

    /// Get the identifier
    pub fn identifier(&self) -> &Identifier {
        &self.identifier
    }

    /// Get the default value (returns false if not set)
    pub fn default_value_raw(&self) -> bool {
        self.default_value.unwrap_or(false)
    }
}

impl GeyserEntityProperty<bool> for BooleanPropertyType {
    fn identifier(&self) -> &Identifier {
        &self.identifier
    }

    fn default_value(&self) -> bool {
        self.default_value_raw()
    }
}

impl GeyserBooleanEntityProperty for BooleanPropertyType {}

impl PropertyType<bool, IntEntityProperty> for BooleanPropertyType {
    fn nbt_map(&self) -> NbtMap {
        NbtMap::builder()
            .put_string("name", self.identifier.to_string())
            .put_int("type", 2) // Boolean property type ID
            .build()
    }

    fn default_value_at(&self, index: i32) -> IntEntityProperty {
        // Java: createValue(index, defaultValue != null && defaultValue)
        let value = self.default_value.unwrap_or(false);
        self.create_value(index, Some(value))
    }

    fn create_value(&self, index: i32, value: Option<bool>) -> IntEntityProperty {
        let actual_value = value.unwrap_or_else(|| self.default_value_raw());
        IntEntityProperty::new(index, if actual_value { 1 } else { 0 })
    }

    fn to_entity_property(&self, network_rep: IntEntityProperty) -> super::geyser_entity_property_manager::EntityProperty {
        super::geyser_entity_property_manager::EntityProperty::Int(network_rep)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_boolean_property_creation() {
        let prop = BooleanPropertyType::new(
            Identifier::parse("test:is_active").unwrap(),
            Some(true),
        );
        assert_eq!(prop.default_value_raw(), true);
    }

    #[test]
    fn test_boolean_property_default_to_false() {
        let prop = BooleanPropertyType::new(
            Identifier::parse("test:is_enabled").unwrap(),
            None,
        );
        assert_eq!(prop.default_value_raw(), false); // Defaults to false
    }

    #[test]
    fn test_nbt_map() {
        let prop = BooleanPropertyType::new(
            Identifier::parse("test:prop").unwrap(),
            Some(true),
        );
        let nbt = prop.nbt_map();

        // NBT map should contain name and type
        assert!(nbt.get_string("name").is_some());
        assert_eq!(nbt.get_int("type"), Some(2));
    }

    #[test]
    fn test_create_value_true() {
        let prop = BooleanPropertyType::new(
            Identifier::parse("test:flag").unwrap(),
            Some(false),
        );

        let value_true = prop.create_value(0, Some(true));
        assert_eq!(value_true.value, 1);

        let value_false = prop.create_value(0, Some(false));
        assert_eq!(value_false.value, 0);
    }

    #[test]
    fn test_create_value_default() {
        let prop = BooleanPropertyType::new(
            Identifier::parse("test:default").unwrap(),
            Some(true),
        );

        let default = prop.create_value(0, None);
        assert_eq!(default.value, 1); // Uses default (true)
    }
}
