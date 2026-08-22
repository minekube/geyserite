//! Custom block mapping types
//!
//! Ported from: org/geysermc/geyser/registry/mappings/util/CustomBlockMapping.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/mappings/util/CustomBlockMapping.java

use crate::level::block::{GeyserCustomBlockData, GeyserCustomBlockState};
use geyserite_api::block::custom::component::BoxComponent;
use std::collections::HashMap;
use std::sync::Arc;

/// State mapping for a custom block state
///
/// Maps a Java block state string to a custom block state with optional extended collision box.
///
/// Ported from: org/geysermc/geyser/registry/mappings/util/CustomBlockStateMapping.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/mappings/util/CustomBlockStateMapping.java
#[derive(Debug, Clone)]
pub struct CustomBlockStateMapping {
    /// The custom block state
    pub state: GeyserCustomBlockState,
    /// Extended collision box (if any)
    pub extended_collision_box: Option<BoxComponent>,
}

impl CustomBlockStateMapping {
    /// Create a new state mapping
    pub fn new(state: GeyserCustomBlockState, extended_collision_box: Option<BoxComponent>) -> Self {
        Self {
            state,
            extended_collision_box,
        }
    }

    /// Get the state
    pub fn state(&self) -> &GeyserCustomBlockState {
        &self.state
    }

    /// Get the extended collision box
    pub fn extended_collision_box(&self) -> Option<&BoxComponent> {
        self.extended_collision_box.as_ref()
    }
}

/// Custom block mapping for overriding Java blocks with custom Bedrock blocks
///
/// Ported from: org/geysermc/geyser/registry/mappings/util/CustomBlockMapping.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/mappings/util/CustomBlockMapping.java
#[derive(Debug, Clone)]
pub struct CustomBlockMapping {
    /// The custom block data to register
    pub data: Arc<GeyserCustomBlockData>,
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
        data: Arc<GeyserCustomBlockData>,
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

    /// Create a new custom block mapping with just data and identifier (no state mappings)
    pub fn simple(
        data: Arc<GeyserCustomBlockData>,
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
        self.data.identifier().to_string()
    }

    /// Get the custom block data
    pub fn data(&self) -> &Arc<GeyserCustomBlockData> {
        &self.data
    }
}
