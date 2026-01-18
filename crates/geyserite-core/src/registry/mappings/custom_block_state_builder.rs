//! Custom block state builder mapping
//!
//! Ported from: org/geysermc/geyser/registry/mappings/util/CustomBlockStateBuilderMapping.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/mappings/util/CustomBlockStateBuilderMapping.java

use geyserite_api::block::custom::component::BoxComponent;
use std::collections::HashMap;

/// Custom block state builder mapping
///
/// Contains property mappings for creating custom block states and an optional extended collision box.
///
/// Ported from: org/geysermc/geyser/registry/mappings/util/CustomBlockStateBuilderMapping.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/mappings/util/CustomBlockStateBuilderMapping.java
#[derive(Debug, Clone)]
pub struct CustomBlockStateBuilderMapping {
    /// The property name -> value mappings for the block state
    pub properties: HashMap<String, String>,
    /// The extended collision box of the block (if any)
    pub extended_collision_box: Option<BoxComponent>,
}

impl CustomBlockStateBuilderMapping {
    /// Create a new custom block state builder mapping with properties and optional collision box
    pub fn new(
        properties: HashMap<String, String>,
        extended_collision_box: Option<BoxComponent>,
    ) -> Self {
        Self {
            properties,
            extended_collision_box,
        }
    }

    /// Create with just properties
    pub fn with_properties(properties: HashMap<String, String>) -> Self {
        Self {
            properties,
            extended_collision_box: None,
        }
    }

    /// Get the extended collision box
    pub fn extended_collision_box(&self) -> Option<&BoxComponent> {
        self.extended_collision_box.as_ref()
    }

    /// Check if there's an extended collision box
    pub fn has_extended_collision(&self) -> bool {
        self.extended_collision_box.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_builder_mapping() {
        let mut props = HashMap::new();
        props.insert("test".to_string(), "42".to_string());
        let mapping = CustomBlockStateBuilderMapping::with_properties(props);

        assert!(!mapping.has_extended_collision());
        assert!(mapping.extended_collision_box().is_none());
        assert_eq!(mapping.properties.get("test"), Some(&"42".to_string()));
    }

    #[test]
    fn test_with_extended_collision() {
        let collision = BoxComponent::new(0.0, 0.0, 0.0, 16.0, 16.0, 16.0);
        let props = HashMap::new();
        let mapping = CustomBlockStateBuilderMapping::new(props, Some(collision));

        assert!(mapping.has_extended_collision());
        assert!(mapping.extended_collision_box().is_some());
    }
}
