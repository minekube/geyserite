//! Geyser custom block data implementation
//!
//! Ported from: org/geysermc/geyser/level/block/GeyserCustomBlockData.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/GeyserCustomBlockData.java

use crate::level::block::{GeyserCustomBlockProperty, GeyserCustomBlockState, GeyserCustomBlockStateBuilder, GeyserCustomBlockComponents};
use geyserite_api::block::custom::CustomBlockPermutation;
use geyserite_api::block::custom::property::{PropertyType, PropertyValue};
use std::collections::HashMap;
use std::sync::Arc;

/// Creative inventory category for custom blocks
///
/// Determines which tab in the Bedrock creative inventory the block appears under.
/// Based on Bedrock's creative category system.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreativeCategory {
    Construction,
    Nature,
    Equipment,
    Items,
}

/// Geyser custom namespace
const GEYSER_CUSTOM_NAMESPACE: &str = "geyser_custom";

/// Geyser custom block data implementation
#[derive(Debug, Clone)]
pub struct GeyserCustomBlockData {
    name: String,
    included_in_creative_inventory: bool,
    creative_category: Option<CreativeCategory>,
    creative_group: Option<String>,
    components: Option<GeyserCustomBlockComponents>,
    properties: HashMap<String, GeyserCustomBlockProperty>,
    permutations: Vec<CustomBlockPermutation>,
    default_properties: HashMap<String, PropertyValue>,
}

impl GeyserCustomBlockData {
    pub fn builder() -> GeyserCustomBlockDataBuilder {
        GeyserCustomBlockDataBuilder::new()
    }

    /// Create from a builder
    pub fn from_builder(builder: GeyserCustomBlockDataBuilder) -> Result<Arc<Self>, String> {
        builder.build()
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn identifier(&self) -> String {
        format!("{}:{}", GEYSER_CUSTOM_NAMESPACE, self.name)
    }

    pub fn included_in_creative_inventory(&self) -> bool {
        self.included_in_creative_inventory
    }

    pub fn creative_category(&self) -> Option<CreativeCategory> {
        self.creative_category
    }

    pub fn creative_group(&self) -> Option<&str> {
        self.creative_group.as_deref()
    }

    pub fn components(&self) -> Option<&GeyserCustomBlockComponents> {
        self.components.as_ref()
    }

    pub fn properties(&self) -> &HashMap<String, GeyserCustomBlockProperty> {
        &self.properties
    }

    pub fn permutations(&self) -> &[CustomBlockPermutation] {
        &self.permutations
    }

    pub fn default_block_state(self: &Arc<Self>) -> GeyserCustomBlockState {
        GeyserCustomBlockState::new(Arc::clone(self), self.default_properties.clone())
    }

    pub fn block_state_builder(self: &Arc<Self>) -> GeyserCustomBlockStateBuilder {
        GeyserCustomBlockStateBuilder::new(Arc::clone(self))
    }
}

/// Builder for GeyserCustomBlockData
pub struct GeyserCustomBlockDataBuilder {
    name: Option<String>,
    included_in_creative_inventory: bool,
    creative_category: Option<CreativeCategory>,
    creative_group: Option<String>,
    components: Option<GeyserCustomBlockComponents>,
    properties: HashMap<String, GeyserCustomBlockProperty>,
    permutations: Vec<CustomBlockPermutation>,
}

impl std::fmt::Debug for GeyserCustomBlockDataBuilder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GeyserCustomBlockDataBuilder")
            .field("name", &self.name)
            .field("included_in_creative_inventory", &self.included_in_creative_inventory)
            .field("creative_category", &self.creative_category)
            .field("creative_group", &self.creative_group)
            .field("components", &self.components.as_ref().map(|_| "<GeyserCustomBlockComponents>"))
            .field("properties", &self.properties.len())
            .field("permutations", &self.permutations.len())
            .finish()
    }
}

impl GeyserCustomBlockDataBuilder {
    pub fn new() -> Self {
        Self {
            name: None,
            included_in_creative_inventory: false,
            creative_category: None,
            creative_group: None,
            components: None,
            properties: HashMap::new(),
            permutations: Vec::new(),
        }
    }

    pub fn name(mut self, name: String) -> Self {
        self.name = Some(name);
        self
    }

    pub fn included_in_creative_inventory(mut self, included: bool) -> Self {
        self.included_in_creative_inventory = included;
        self
    }

    pub fn creative_category(mut self, category: Option<CreativeCategory>) -> Self {
        self.creative_category = category;
        self
    }

    pub fn creative_group(mut self, group: Option<String>) -> Self {
        self.creative_group = group;
        self
    }

    pub fn components(mut self, components: GeyserCustomBlockComponents) -> Self {
        self.components = Some(components);
        self
    }

    pub fn boolean_property(mut self, property_name: String) -> Self {
        let values = vec![PropertyValue::Boolean(0), PropertyValue::Boolean(1)];
        self.properties.insert(
            property_name.clone(),
            GeyserCustomBlockProperty::new(property_name, values, PropertyType::Boolean),
        );
        self
    }

    pub fn int_property(mut self, property_name: String, values: Vec<i32>) -> Self {
        let prop_values: Vec<PropertyValue> = values
            .into_iter()
            .map(PropertyValue::Integer)
            .collect();
        self.properties.insert(
            property_name.clone(),
            GeyserCustomBlockProperty::new(property_name, prop_values, PropertyType::Integer),
        );
        self
    }

    pub fn string_property(mut self, property_name: String, values: Vec<String>) -> Self {
        let prop_values: Vec<PropertyValue> = values
            .into_iter()
            .map(PropertyValue::String)
            .collect();
        self.properties.insert(
            property_name.clone(),
            GeyserCustomBlockProperty::new(property_name, prop_values, PropertyType::String),
        );
        self
    }

    pub fn permutations(mut self, permutations: Vec<CustomBlockPermutation>) -> Self {
        self.permutations = permutations;
        self
    }

    pub fn build(self) -> Result<Arc<GeyserCustomBlockData>, String> {
        let name = self.name.ok_or_else(|| "Name must be set".to_string())?;

        // Validate properties
        let mut default_properties = HashMap::new();
        for (prop_name, property) in &self.properties {
            let values = property.values();

            if values.len() > 16 {
                tracing::warn!(
                    "{} contains more than 16 values, but BDS specifies it should not. This may break in future versions.",
                    prop_name
                );
            }

            // Check for duplicates (comparing PropertyValue enum values)
            let mut seen = std::collections::HashSet::new();
            for value in values {
                if !seen.insert(format!("{:?}", value)) {
                    return Err(format!("{} has duplicate values", prop_name));
                }
            }

            if values.is_empty() {
                return Err(format!("{} contains no values", prop_name));
            }

            // Set default to first value
            default_properties.insert(prop_name.clone(), values[0].clone());
        }

        Ok(Arc::new(GeyserCustomBlockData {
            name,
            included_in_creative_inventory: self.included_in_creative_inventory,
            creative_category: self.creative_category,
            creative_group: self.creative_group,
            components: self.components,
            properties: self.properties,
            permutations: self.permutations,
            default_properties,
        }))
    }
}

impl Default for GeyserCustomBlockDataBuilder {
    fn default() -> Self {
        Self::new()
    }
}
