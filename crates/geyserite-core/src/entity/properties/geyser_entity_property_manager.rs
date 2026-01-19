//! Geyser entity property manager
//!
//! Ported from: org/geysermc/geyser/entity/properties/GeyserEntityPropertyManager.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/properties/GeyserEntityPropertyManager.java

use crate::entity::properties::GeyserEntityProperties;
use std::collections::HashMap;

// Use the real types from the types module
pub use super::types::{FloatEntityProperty, IntEntityProperty};
// Re-export NbtMap from geyser_entity_properties
pub use super::geyser_entity_properties::NbtMap;

/// Entity property enum for storing either int or float properties
#[derive(Debug, Clone)]
pub enum EntityProperty {
    /// Integer property value
    Int(IntEntityProperty),
    /// Float property value
    Float(FloatEntityProperty),
}

impl EntityProperty {
    /// Create an int property
    pub fn int(index: i32, value: i32) -> Self {
        Self::Int(IntEntityProperty::new(index, value))
    }

    /// Create a float property
    pub fn float(index: i32, value: f32) -> Self {
        Self::Float(FloatEntityProperty::new(index, value))
    }
}

/// Manager for entity properties
///
/// Handles property creation, storage, and application to entity data.
pub struct GeyserEntityPropertyManager {
    /// The entity properties definition
    properties: GeyserEntityProperties,

    /// Integer entity properties
    int_entity_properties: HashMap<String, IntEntityProperty>,

    /// Float entity properties
    float_entity_properties: HashMap<String, FloatEntityProperty>,
}

impl GeyserEntityPropertyManager {
    /// Creates a new entity property manager
    ///
    /// # Arguments
    /// * `properties` - The entity properties definition
    pub fn new(properties: GeyserEntityProperties) -> Self {
        Self {
            properties,
            int_entity_properties: HashMap::new(),
            float_entity_properties: HashMap::new(),
        }
    }

    /// Adds an int property by name
    ///
    /// # Arguments
    /// * `property_name` - The property name
    /// * `value` - The property value (index and int value)
    pub fn add_int_property(&mut self, property_name: impl Into<String>, value: IntEntityProperty) {
        self.int_entity_properties.insert(property_name.into(), value);
    }

    /// Adds a float property by name
    ///
    /// # Arguments
    /// * `property_name` - The property name
    /// * `value` - The property value (index and float value)
    pub fn add_float_property(&mut self, property_name: impl Into<String>, value: FloatEntityProperty) {
        self.float_entity_properties.insert(property_name.into(), value);
    }

    /// Adds a property by name
    ///
    /// # Arguments
    /// * `property_name` - The property name
    /// * `entity_property` - The entity property
    pub fn add_property(&mut self, property_name: impl Into<String>, entity_property: EntityProperty) {
        let name = property_name.into();
        match entity_property {
            EntityProperty::Float(prop) => {
                self.float_entity_properties.insert(name, prop);
            }
            EntityProperty::Int(prop) => {
                self.int_entity_properties.insert(name, prop);
            }
        }
    }

    /// Gets the property index for a named property
    pub fn get_property_index(&self, name: &str) -> i32 {
        self.properties.get_property_index(name)
    }

    /// Checks if there are float properties
    pub fn has_float_properties(&self) -> bool {
        !self.float_entity_properties.is_empty()
    }

    /// Checks if there are int properties
    pub fn has_int_properties(&self) -> bool {
        !self.int_entity_properties.is_empty()
    }

    /// Checks if there are any properties
    pub fn has_properties(&self) -> bool {
        self.has_float_properties() || self.has_int_properties()
    }

    /// Applies int properties to a list and clears internal storage
    ///
    /// # Arguments
    /// * `properties` - The list to add properties to
    pub fn apply_int_properties(&mut self, properties: &mut Vec<IntEntityProperty>) {
        properties.extend(self.int_entity_properties.drain().map(|(_, v)| v));
    }

    /// Applies float properties to a list and clears internal storage
    ///
    /// # Arguments
    /// * `properties` - The list to add properties to
    pub fn apply_float_properties(&mut self, properties: &mut Vec<FloatEntityProperty>) {
        properties.extend(self.float_entity_properties.drain().map(|(_, v)| v));
    }

    /// Converts properties to NBT map
    ///
    /// # Arguments
    /// * `entity_type` - The entity type
    ///
    /// # Returns
    /// The NBT map
    pub fn to_nbt_map(&self, entity_type: &str) -> NbtMap {
        self.properties.to_nbt_map(entity_type)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entity::properties::geyser_entity_properties::NbtMapBuilder;

    #[test]
    fn test_property_manager_empty() {
        let props = GeyserEntityProperties::new();
        let manager = GeyserEntityPropertyManager::new(props);
        assert!(!manager.has_properties());
        assert!(!manager.has_int_properties());
        assert!(!manager.has_float_properties());
    }

    #[test]
    fn test_add_int_property() {
        let props = GeyserEntityProperties::new();
        let mut manager = GeyserEntityPropertyManager::new(props);

        manager.add_int_property("test:prop", IntEntityProperty::new(0, 42));

        assert!(manager.has_properties());
        assert!(manager.has_int_properties());
        assert!(!manager.has_float_properties());
    }

    #[test]
    fn test_add_float_property() {
        let props = GeyserEntityProperties::new();
        let mut manager = GeyserEntityPropertyManager::new(props);

        manager.add_float_property("test:speed", FloatEntityProperty::new(0, 1.5));

        assert!(manager.has_properties());
        assert!(!manager.has_int_properties());
        assert!(manager.has_float_properties());
    }

    #[test]
    fn test_apply_properties() {
        let props = GeyserEntityProperties::new();
        let mut manager = GeyserEntityPropertyManager::new(props);

        manager.add_int_property("test:prop1", IntEntityProperty::new(0, 10));
        manager.add_int_property("test:prop2", IntEntityProperty::new(1, 20));
        manager.add_float_property("test:speed", FloatEntityProperty::new(2, 3.14));

        let mut int_props = Vec::new();
        let mut float_props = Vec::new();

        manager.apply_int_properties(&mut int_props);
        manager.apply_float_properties(&mut float_props);

        assert_eq!(int_props.len(), 2);
        assert_eq!(float_props.len(), 1);
        assert_eq!(float_props[0].value, 3.14);

        // After apply, manager should be empty
        assert!(!manager.has_properties());
    }
}
