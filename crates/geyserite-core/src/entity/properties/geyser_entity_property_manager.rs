//! Geyser entity property manager
//!
//! Ported from: org/geysermc/geyser/entity/properties/GeyserEntityPropertyManager.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/properties/GeyserEntityPropertyManager.java

use crate::entity::properties::GeyserEntityProperties;
use std::collections::HashMap;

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
        let mut manager = Self {
            properties,
            int_entity_properties: HashMap::new(),
            float_entity_properties: HashMap::new(),
        };

        // Initialize default values for all properties
        // for property in manager.properties.properties() {
        //     let name = property.identifier().to_string();
        //     let index = manager.properties.get_property_index(&name);
        //     manager.add_property_by_name(&name, property.default_value(index));
        // }

        manager
    }

    /// Adds a property with a value
    ///
    /// # Arguments
    /// * `property_type` - The property type
    /// * `value` - The property value
    pub fn add_property<T>(&mut self, property_type: &PropertyType, value: T) {
        let name = property_type.identifier().to_string();
        let index = self.properties.get_property_index(&name);
        // let entity_property = property_type.create_value(index, value);
        // self.add_property_by_name(&name, entity_property);
    }

    /// Adds a property by name
    ///
    /// # Arguments
    /// * `property_name` - The property name
    /// * `entity_property` - The entity property
    fn add_property_by_name(&mut self, property_name: &str, entity_property: EntityProperty) {
        match entity_property {
            EntityProperty::Float(prop) => {
                self.float_entity_properties
                    .insert(property_name.to_string(), prop);
            }
            EntityProperty::Int(prop) => {
                self.int_entity_properties
                    .insert(property_name.to_string(), prop);
            }
        }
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

/// Placeholder for PropertyType
pub use super::geyser_entity_properties::PropertyType;

/// Placeholder for IntEntityProperty
#[derive(Debug, Clone)]
pub struct IntEntityProperty;

/// Placeholder for FloatEntityProperty
#[derive(Debug, Clone)]
pub struct FloatEntityProperty;

/// Placeholder for EntityProperty enum
pub enum EntityProperty {
    Int(IntEntityProperty),
    Float(FloatEntityProperty),
}

/// Placeholder for NbtMap
pub use super::geyser_entity_properties::NbtMap;
