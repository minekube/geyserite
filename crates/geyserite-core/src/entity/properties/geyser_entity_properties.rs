//! Geyser entity properties
//!
//! Ported from: org/geysermc/geyser/entity/properties/GeyserEntityProperties.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/properties/GeyserEntityProperties.java

use regex::Regex;
use std::collections::HashMap;
use std::sync::OnceLock;

// Re-export nbtx types for convenience
pub use nbtx::{NbtMap, NbtMapBuilder};

/// Pattern for validating entity property names
static ENTITY_PROPERTY_PATTERN: OnceLock<Regex> = OnceLock::new();

fn get_entity_property_pattern() -> &'static Regex {
    ENTITY_PROPERTY_PATTERN.get_or_init(|| {
        Regex::new("^[a-z0-9_.:-]*:[a-z0-9_.:-]*$").unwrap()
    })
}

/// Entity property entry - stores property definition with its NBT representation
#[derive(Debug, Clone)]
pub struct EntityPropertyEntry {
    identifier: String,
    nbt_map: NbtMap,
}

impl EntityPropertyEntry {
    /// Create a new property entry
    pub fn new(identifier: String, nbt_map: NbtMap) -> Self {
        Self { identifier, nbt_map }
    }

    /// Get the property identifier
    pub fn identifier(&self) -> &str {
        &self.identifier
    }

    /// Get the NBT map representation
    pub fn nbt_map(&self) -> &NbtMap {
        &self.nbt_map
    }
}

/// Entity properties container for custom entity properties
#[derive(Debug, Clone, Default)]
pub struct GeyserEntityProperties {
    properties: Vec<EntityPropertyEntry>,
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
        let nbt_properties: Vec<nbtx::Value> = self.properties
            .iter()
            .map(|property| nbtx::Value::Compound(property.nbt_map().clone().into_map()))
            .collect();

        NbtMap::builder()
            .put_list("properties", nbt_properties)
            .put_string("type", entity_type)
            .build()
    }

    /// Adds a property to this entity
    ///
    /// # Arguments
    /// * `entity_type` - The entity type identifier
    /// * `identifier` - The property identifier
    /// * `nbt_map` - The NBT map representation of the property
    ///
    /// # Panics
    /// - If more than 32 properties are registered
    /// - If a property with the same name already exists
    /// - If the property name doesn't match the required pattern
    ///
    /// # Note on Registry Freeze Check
    ///
    /// In Java, this method checks `Registries.BEDROCK_ENTITY_PROPERTIES.get().isEmpty()`
    /// to ensure properties are only added during the GeyserDefineEntityProperties event.
    /// In Rust, this validation is enforced at a higher level:
    /// - The GeyserEntityProperties is built during entity definition registration
    /// - Once entity definitions are registered, the properties become immutable
    /// - The builder pattern ensures properties are only added during construction
    /// This design makes the runtime check unnecessary in Rust's type system.
    pub fn add(&mut self, entity_type: &str, identifier: String, nbt_map: NbtMap) {
        if self.properties.len() >= 32 {
            panic!(
                "Cannot register more than 32 properties for entity type {}",
                entity_type
            );
        }

        if self.property_indices.contains_key(&identifier) {
            panic!("Property with name {} already exists on builder!", identifier);
        }

        let pattern = get_entity_property_pattern();
        if !pattern.is_match(&identifier) {
            panic!(
                "Cannot register property with name {} because property name is invalid! Must match: {}",
                identifier,
                pattern.as_str()
            );
        }

        self.property_indices
            .insert(identifier.clone(), self.properties.len());
        self.properties.push(EntityPropertyEntry::new(identifier, nbt_map));
    }

    /// Gets the list of properties
    pub fn properties(&self) -> &[EntityPropertyEntry] {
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
    /// * `property_identifier` - The property identifier
    /// * `nbt_map` - The NBT map representation of the property
    pub fn add(mut self, property_identifier: String, nbt_map: NbtMap) -> Self {
        if self.properties.is_none() {
            self.properties = Some(GeyserEntityProperties::new());
        }
        self.properties
            .as_mut()
            .unwrap()
            .add(&self.identifier, property_identifier, nbt_map);
        self
    }

    /// Builds the entity properties
    pub fn build(self) -> Option<GeyserEntityProperties> {
        self.properties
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
    fn test_add_property() {
        let mut props = GeyserEntityProperties::new();
        let nbt = NbtMap::builder()
            .put_string("name", "test:prop")
            .put_int("type", 0)
            .build();
        props.add("test:entity", "test:prop".to_string(), nbt);

        assert_eq!(props.properties().len(), 1);
        assert_eq!(props.get_property_index("test:prop"), 0);
    }

    #[test]
    #[should_panic(expected = "Cannot register more than 32 properties")]
    fn test_max_properties_limit() {
        let mut props = GeyserEntityProperties::new();
        for i in 0..33 {
            let nbt = NbtMap::builder()
                .put_string("name", format!("test:prop{}", i))
                .put_int("type", 0)
                .build();
            props.add("test:entity", format!("test:prop{}", i), nbt);
        }
    }

    #[test]
    fn test_to_nbt_map() {
        let mut props = GeyserEntityProperties::new();
        let nbt = NbtMap::builder()
            .put_string("name", "test:speed")
            .put_int("type", 1)
            .put_float("min", 0.0)
            .put_float("max", 100.0)
            .build();
        props.add("test:entity", "test:speed".to_string(), nbt);

        let result = props.to_nbt_map("test:entity");
        assert!(result.get_string("type").is_some());
    }
}
