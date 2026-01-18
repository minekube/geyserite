//! Custom block mapping types
//!
//! Ported from: org/geysermc/geyser/registry/mappings/util/CustomBlockMapping.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/mappings/util/CustomBlockMapping.java

use std::collections::HashMap;
use crate::block::custom::CustomBlockData;

/// State mapping for a custom block state
///
/// Maps a Java block state string to a custom block state.
#[derive(Debug, Clone)]
pub struct CustomBlockStateMapping {
    /// The Java block state string (e.g., "facing=north,half=bottom")
    pub java_state: String,
    /// The corresponding custom block state properties
    pub custom_properties: HashMap<String, String>,
}

impl CustomBlockStateMapping {
    /// Create a new state mapping
    pub fn new(java_state: impl Into<String>) -> Self {
        Self {
            java_state: java_state.into(),
            custom_properties: HashMap::new(),
        }
    }

    /// Add a custom property
    pub fn with_property(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.custom_properties.insert(name.into(), value.into());
        self
    }
}

/// Custom block mapping for overriding Java blocks with custom Bedrock blocks
///
/// Ported from: org/geysermc/geyser/registry/mappings/util/CustomBlockMapping.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/mappings/util/CustomBlockMapping.java
#[derive(Debug, Clone)]
pub struct CustomBlockMapping {
    /// The custom block data to register
    pub data: CustomBlockData,
    /// Map of Java block state strings to custom block state mappings
    pub states: HashMap<String, CustomBlockStateMapping>,
    /// The Java block identifier being overridden
    pub java_identifier: String,
    /// Whether to also override the corresponding item
    pub override_item: bool,
}

impl CustomBlockMapping {
    /// Create a new custom block mapping with all parameters
    pub fn new(
        data: CustomBlockData,
        states: HashMap<String, CustomBlockStateMapping>,
        java_identifier: impl Into<String>,
        override_item: bool,
    ) -> Self {
        Self {
            data,
            states,
            java_identifier: java_identifier.into(),
            override_item,
        }
    }

    /// Create a new custom block mapping with just data and identifier
    pub fn simple(
        data: CustomBlockData,
        java_identifier: impl Into<String>,
    ) -> Self {
        Self {
            data,
            states: HashMap::new(),
            java_identifier: java_identifier.into(),
            override_item: false,
        }
    }

    /// Set whether to override the item
    pub fn with_override_item(mut self, override_item: bool) -> Self {
        self.override_item = override_item;
        self
    }

    /// Add a state mapping
    pub fn with_state(
        mut self,
        state_string: impl Into<String>,
        mapping: CustomBlockStateMapping,
    ) -> Self {
        self.states.insert(state_string.into(), mapping);
        self
    }

    /// Get the custom block identifier
    pub fn block_identifier(&self) -> String {
        self.data.identifier()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::custom::CustomBlockData;

    #[test]
    fn test_custom_block_mapping() {
        let data = CustomBlockData::builder()
            .name("test_block")
            .build()
            .unwrap();

        let mapping = CustomBlockMapping::simple(data, "minecraft:stone")
            .with_override_item(true)
            .with_state(
                "variant=stone",
                CustomBlockStateMapping::new("variant=stone"),
            );

        assert_eq!(mapping.java_identifier, "minecraft:stone");
        assert!(mapping.override_item);
        assert!(mapping.states.contains_key("variant=stone"));
    }

    #[test]
    fn test_state_mapping() {
        let state = CustomBlockStateMapping::new("facing=north")
            .with_property("direction", "0");

        assert_eq!(state.java_state, "facing=north");
        assert_eq!(state.custom_properties.get("direction"), Some(&"0".to_string()));
    }
}
