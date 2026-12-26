//! Geyser custom block data implementation
//!
//! Ported from: org/geysermc/geyser/level/block/GeyserCustomBlockData.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/GeyserCustomBlockData.java

use crate::level::block::{GeyserCustomBlockState, GeyserCustomBlockStateBuilder, GeyserCustomBlockComponents};
use geyserite_api::block::custom::nonvanilla::NonVanillaCustomBlockData;
use geyserite_api::block::custom::CustomBlockPermutation;
use geyserite_api::block::custom::property::{CustomBlockProperty, PropertyType, PropertyValue};
pub use geyserite_api::util::CreativeCategory;
use std::collections::HashMap;
use std::sync::{Arc, Weak};

/// Geyser custom namespace
const GEYSER_CUSTOM_NAMESPACE: &str = "geyser_custom";

/// Geyser custom block data implementation
#[derive(Debug)]
pub struct GeyserCustomBlockData {
    name: String,
    identifier: String,
    is_non_vanilla: bool,
    included_in_creative_inventory: bool,
    creative_category: Option<CreativeCategory>,
    creative_group: Option<String>,
    components: Option<GeyserCustomBlockComponents>,
    properties: HashMap<String, CustomBlockProperty>,
    permutations: Vec<CustomBlockPermutation>,
    /// This block itself, for its states, which share it
    this: Weak<Self>,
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

    pub fn identifier(&self) -> &str {
        &self.identifier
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

    pub fn properties(&self) -> &HashMap<String, CustomBlockProperty> {
        &self.properties
    }

    pub fn permutations(&self) -> &[CustomBlockPermutation] {
        &self.permutations
    }

    fn shared(&self) -> Arc<Self> {
        self.this.upgrade().expect("whoever has a reference to it keeps it")
    }

    /// The state with the first value of each property. It holds this block, so the block can't keep it.
    pub fn default_block_state(&self) -> GeyserCustomBlockState {
        let first = self.properties.iter().map(|(name, property)| (name.clone(), property.values()[0].clone()));
        GeyserCustomBlockState::new(self.shared(), first.collect())
    }

    pub fn block_state_builder(&self) -> GeyserCustomBlockStateBuilder {
        GeyserCustomBlockStateBuilder::new(self.shared())
    }
}

/// Builder for GeyserCustomBlockData
pub struct GeyserCustomBlockDataBuilder {
    name: Option<String>,
    /// Only blocks that vanilla Java doesn't have can choose it
    pub(super) namespace: Option<String>,
    included_in_creative_inventory: bool,
    creative_category: Option<CreativeCategory>,
    creative_group: Option<String>,
    components: Option<GeyserCustomBlockComponents>,
    properties: HashMap<String, CustomBlockProperty>,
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
            namespace: None,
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
            CustomBlockProperty::new(property_name, values, PropertyType::Boolean),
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
            CustomBlockProperty::new(property_name, prop_values, PropertyType::Integer),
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
            CustomBlockProperty::new(property_name, prop_values, PropertyType::String),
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
        }

        let namespace = self.namespace.as_deref().unwrap_or(GEYSER_CUSTOM_NAMESPACE);
        let identifier = format!("{namespace}:{name}");
        Ok(Arc::new_cyclic(|this| GeyserCustomBlockData {
            name,
            identifier,
            is_non_vanilla: self.namespace.is_some(),
            included_in_creative_inventory: self.included_in_creative_inventory,
            creative_category: self.creative_category,
            creative_group: self.creative_group,
            components: self.components,
            properties: self.properties,
            permutations: self.permutations,
            this: this.clone(),
        }))
    }
}

impl Default for GeyserCustomBlockDataBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl geyserite_api::block::custom::CustomBlockData for GeyserCustomBlockData {
    fn name(&self) -> &str {
        GeyserCustomBlockData::name(self)
    }

    fn identifier(&self) -> &str {
        GeyserCustomBlockData::identifier(self)
    }

    fn included_in_creative_inventory(&self) -> bool {
        GeyserCustomBlockData::included_in_creative_inventory(self)
    }

    fn creative_category(&self) -> Option<CreativeCategory> {
        GeyserCustomBlockData::creative_category(self)
    }

    fn creative_group(&self) -> Option<&str> {
        GeyserCustomBlockData::creative_group(self)
    }

    fn components(&self) -> Option<&dyn geyserite_api::block::custom::component::CustomBlockComponents> {
        GeyserCustomBlockData::components(self)
            .map(|components| components as &dyn geyserite_api::block::custom::component::CustomBlockComponents)
    }

    fn properties(&self) -> &HashMap<String, CustomBlockProperty> {
        GeyserCustomBlockData::properties(self)
    }

    fn permutations(&self) -> &[CustomBlockPermutation] {
        GeyserCustomBlockData::permutations(self)
    }

    fn default_block_state(&self) -> Box<dyn geyserite_api::block::custom::CustomBlockState> {
        Box::new(GeyserCustomBlockData::default_block_state(self))
    }

    fn block_state_builder(&self) -> Box<dyn geyserite_api::block::custom::CustomBlockStateBuilder> {
        Box::new(GeyserCustomBlockData::block_state_builder(self))
    }

    fn as_non_vanilla(&self) -> Option<&dyn NonVanillaCustomBlockData> {
        self.is_non_vanilla.then_some(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_block_ends_with_its_last_owner() {
        let block = GeyserCustomBlockData::builder().name("lamp".to_string()).boolean_property("lit".to_string());
        let block = block.build().unwrap();
        let state = block.default_block_state();
        assert_eq!(state.property("lit"), Some(&block.properties()["lit"].values()[0]));

        let weak = Arc::downgrade(&block);
        drop(block);
        assert_eq!(state.block().name(), "lamp");
        drop(state);
        assert!(weak.upgrade().is_none());
    }
}
