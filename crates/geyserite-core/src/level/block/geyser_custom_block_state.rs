//! Geyser custom block state implementation
//!
//! Ported from: org/geysermc/geyser/level/block/GeyserCustomBlockState.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/GeyserCustomBlockState.java

use crate::level::block::GeyserCustomBlockData;
use geyserite_api::block::custom::property::PropertyValue;
use std::collections::HashMap;
use std::sync::Arc;

/// Custom block state with properties
#[derive(Debug, Clone)]
pub struct GeyserCustomBlockState {
    block: Arc<GeyserCustomBlockData>,
    properties: HashMap<String, PropertyValue>,
}

impl GeyserCustomBlockState {
    pub fn new(block: Arc<GeyserCustomBlockData>, properties: HashMap<String, PropertyValue>) -> Self {
        Self { block, properties }
    }

    pub fn block(&self) -> &GeyserCustomBlockData {
        &self.block
    }

    pub fn name(&self) -> &str {
        self.block.name()
    }

    pub fn property(&self, property_name: &str) -> Option<&PropertyValue> {
        self.properties.get(property_name)
    }

    pub fn properties(&self) -> &HashMap<String, PropertyValue> {
        &self.properties
    }
}

/// Builder for GeyserCustomBlockState
pub struct GeyserCustomBlockStateBuilder {
    block_data: Arc<GeyserCustomBlockData>,
    properties: HashMap<String, PropertyValue>,
}

impl GeyserCustomBlockStateBuilder {
    pub fn new(block_data: Arc<GeyserCustomBlockData>) -> Self {
        Self {
            block_data,
            properties: HashMap::new(),
        }
    }

    pub fn boolean_property(mut self, property_name: String, value: bool) -> Self {
        self.properties
            .insert(property_name, PropertyValue::Boolean(if value { 1 } else { 0 }));
        self
    }

    pub fn int_property(mut self, property_name: String, value: i32) -> Self {
        self.properties
            .insert(property_name, PropertyValue::Integer(value));
        self
    }

    pub fn string_property(mut self, property_name: String, value: String) -> Self {
        self.properties
            .insert(property_name, PropertyValue::String(value));
        self
    }

    pub fn build(self) -> Result<GeyserCustomBlockState, String> {
        // Validate all properties are set
        for property_name in self.block_data.properties().keys() {
            if !self.properties.contains_key(property_name) {
                return Err(format!("Missing property: {}", property_name));
            }
        }

        // Validate property values
        for (property_name, property_value) in &self.properties {
            let property = self
                .block_data
                .properties()
                .get(property_name)
                .ok_or_else(|| format!("Unknown property: {}", property_name))?;

            if !property.values().contains(property_value) {
                return Err(format!(
                    "Invalid value: {:?} for property: {}",
                    property_value, property_name
                ));
            }
        }

        Ok(GeyserCustomBlockState::new(
            self.block_data,
            self.properties,
        ))
    }
}
