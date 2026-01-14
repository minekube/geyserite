//! Geyser entity properties
//!
//! Ported from: org/geysermc/geyser/entity/properties/GeyserEntityProperties.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/properties/GeyserEntityProperties.java

use regex::Regex;
use std::collections::HashMap;
use std::sync::OnceLock;

/// Pattern for validating entity property names
static ENTITY_PROPERTY_PATTERN: OnceLock<Regex> = OnceLock::new();

fn get_entity_property_pattern() -> &'static Regex {
    ENTITY_PROPERTY_PATTERN.get_or_init(|| {
        Regex::new("^[a-z0-9_.:-]*:[a-z0-9_.:-]*$").unwrap()
    })
}

/// Entity properties container for custom entity properties
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeyserEntityProperties {
    properties: Vec<PropertyType>,
    property_indices: HashMap<String, usize>,
}

impl GeyserEntityProperties {
    /// Creates a new empty entity properties container
    pub fn new() -> Self {
        Self {
            properties: Vec::new(),
            property_indices: HashMap::new(),
        }
    }

    /// Converts this entity properties to an NBT map
    ///
    /// # Arguments
    /// * `entity_type` - The entity type identifier
    ///
    /// # Returns
    /// The NBT map representation
    pub fn to_nbt_map(&self, entity_type: &str) -> NbtMap {
        let mut map_builder = NbtMapBuilder::new();
        let mut nbt_properties = Vec::new();

        for property in &self.properties {
            nbt_properties.push(property.nbt_map());
        }

        map_builder.put_list("properties", nbt_properties);
        map_builder.put_string("type", entity_type);
        map_builder.build()
    }

    /// Adds a property to this entity
    ///
    /// # Arguments
    /// * `entity_type` - The entity type identifier
    /// * `property` - The property to add
    ///
    /// # Panics
    /// - If called outside the GeyserDefineEntityProperties event
    /// - If more than 32 properties are registered
    /// - If a property with the same name already exists
    /// - If the property name doesn't match the required pattern
    pub fn add(&mut self, entity_type: &str, property: PropertyType) {
        // TODO: Check if registries are frozen
        // if (!Registries.BEDROCK_ENTITY_PROPERTIES.get().isEmpty()) {
        //     throw new IllegalStateException("Cannot add properties outside the GeyserDefineEntityProperties event!");
        // }

        if self.properties.len() >= 32 {
            panic!(
                "Cannot register more than 32 properties for entity type {}",
                entity_type
            );
        }

        let name = property.identifier().to_string();
        if self.property_indices.contains_key(&name) {
            panic!("Property with name {} already exists on builder!", name);
        }

        let pattern = get_entity_property_pattern();
        if !pattern.is_match(&name) {
            panic!(
                "Cannot register property with name {} because property name is invalid! Must match: {}",
                name,
                pattern.as_str()
            );
        }

        self.property_indices
            .insert(name, self.properties.len());
        self.properties.push(property);
    }

    /// Gets the list of properties
    pub fn properties(&self) -> &[PropertyType] {
        &self.properties
    }

    /// Checks if this container has no properties
    pub fn is_empty(&self) -> bool {
        self.properties.is_empty()
    }

    /// Gets the index of a property by name
    ///
    /// # Arguments
    /// * `name` - The property name
    ///
    /// # Returns
    /// The property index, or -1 if not found
    pub fn get_property_index(&self, name: &str) -> i32 {
        self.property_indices
            .get(name)
            .map(|&idx| idx as i32)
            .unwrap_or(-1)
    }
}

impl Default for GeyserEntityProperties {
    fn default() -> Self {
        Self::new()
    }
}

/// Builder for GeyserEntityProperties
pub struct GeyserEntityPropertiesBuilder {
    properties: Option<GeyserEntityProperties>,
    identifier: String,
}

impl GeyserEntityPropertiesBuilder {
    /// Creates a new builder
    ///
    /// # Arguments
    /// * `identifier` - The entity identifier
    pub fn new(identifier: String) -> Self {
        Self {
            properties: None,
            identifier,
        }
    }

    /// Adds a property to this builder
    ///
    /// # Arguments
    /// * `property` - The property to add
    pub fn add(mut self, property: PropertyType) -> Self {
        if self.properties.is_none() {
            self.properties = Some(GeyserEntityProperties::new());
        }
        self.properties
            .as_mut()
            .unwrap()
            .add(&self.identifier, property);
        self
    }

    /// Builds the entity properties
    pub fn build(self) -> Option<GeyserEntityProperties> {
        self.properties
    }
}

/// Placeholder for PropertyType
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropertyType;

impl PropertyType {
    pub fn identifier(&self) -> &str {
        "placeholder:property"
    }

    pub fn nbt_map(&self) -> NbtMap {
        NbtMap
    }
}

/// Placeholder for NbtMap
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NbtMap;

/// Placeholder for NbtMapBuilder
pub struct NbtMapBuilder;

impl NbtMapBuilder {
    pub fn new() -> Self {
        Self
    }

    pub fn put_list(&mut self, _key: &str, _value: Vec<NbtMap>) {}
    pub fn put_string(&mut self, _key: &str, _value: &str) {}

    pub fn build(self) -> NbtMap {
        NbtMap
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_entity_properties_empty() {
        let props = GeyserEntityProperties::new();
        assert!(props.is_empty());
        assert_eq!(props.properties().len(), 0);
    }

    #[test]
    fn test_property_name_validation() {
        let pattern = get_entity_property_pattern();
        assert!(pattern.is_match("minecraft:test_property"));
        assert!(pattern.is_match("geyser:custom.prop"));
        assert!(!pattern.is_match("InvalidName"));
        assert!(!pattern.is_match("test property"));
    }

    #[test]
    #[should_panic(expected = "Cannot register more than 32 properties")]
    fn test_max_properties_limit() {
        let mut props = GeyserEntityProperties::new();
        for i in 0..33 {
            let mut property = PropertyType;
            props.add("test:entity", property);
        }
    }
}
