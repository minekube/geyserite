//! Custom block data API
//!
//! Ported from: org/geysermc/geyser/api/block/custom/CustomBlockData.java
//! and org/geysermc/geyser/api/block/custom/CustomBlockState.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/block/custom

use std::collections::HashMap;

use super::component::CustomBlockComponents;
use super::custom_block_permutation::CustomBlockPermutation;
use super::nonvanilla::NonVanillaCustomBlockData;
use super::property::CustomBlockProperty;
use crate::util::CreativeCategory;

/// Custom block data interface for storing data for a custom block
///
/// Ported from: org/geysermc/geyser/api/block/custom/CustomBlockData.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/block/custom/CustomBlockData.java
///
/// This interface defines the data needed to register a custom block with Bedrock Edition.
/// Custom blocks allow extensions to add new block types that are not part of vanilla Minecraft.
pub trait CustomBlockData: Send + Sync {
    /// Gets the name of the custom block
    ///
    /// This is the internal name used by the block, without namespace prefix.
    fn name(&self) -> &str;

    /// Gets the identifier of the custom block
    ///
    /// The full namespaced identifier (e.g., "geyser:my_block").
    fn identifier(&self) -> &str;

    /// Gets if the custom block is included in the creative inventory
    fn included_in_creative_inventory(&self) -> bool;

    /// Gets the block's creative category, or tab id
    fn creative_category(&self) -> Option<CreativeCategory>;

    /// Gets the block's creative group
    fn creative_group(&self) -> Option<&str>;

    /// Gets the components of the custom block
    fn components(&self) -> Option<&dyn CustomBlockComponents>;

    /// Gets the custom block's map of block property names to CustomBlockProperty objects
    fn properties(&self) -> &HashMap<String, CustomBlockProperty>;

    /// Gets the list of the custom block's permutations
    fn permutations(&self) -> &[CustomBlockPermutation];

    /// Gets the custom block's default block state
    fn default_block_state(&self) -> Box<dyn CustomBlockState>;

    /// Gets a builder for a custom block state
    fn block_state_builder(&self) -> Box<dyn CustomBlockStateBuilder>;

    /// Java's `instanceof NonVanillaCustomBlockData`
    fn as_non_vanilla(&self) -> Option<&dyn NonVanillaCustomBlockData> {
        None
    }
}

/// Custom block state interface for storing state with properties
///
/// Ported from: org/geysermc/geyser/api/block/custom/CustomBlockState.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/block/custom/CustomBlockState.java
///
/// A custom block state represents a specific configuration of a custom block
/// with particular property values set.
pub trait CustomBlockState: Send + Sync {
    /// Gets the custom block data associated with the state
    fn block(&self) -> &dyn CustomBlockData;

    /// Gets the name of the state
    fn name(&self) -> &str;

    /// Gets the given property value for the state
    ///
    /// Returns the property value as a string. For boolean properties, returns "true" or "false".
    /// For integer properties, returns the numeric string.
    fn property(&self, property_name: &str) -> Option<String>;

    /// Gets a map of all properties for the state
    fn properties(&self) -> HashMap<String, String>;
}

/// Builder for creating CustomBlockState instances
pub trait CustomBlockStateBuilder: Send {
    /// Sets a boolean property value
    fn boolean_property(self: Box<Self>, property_name: &str, value: bool) -> Box<dyn CustomBlockStateBuilder>;

    /// Sets an integer property value
    fn int_property(self: Box<Self>, property_name: &str, value: i32) -> Box<dyn CustomBlockStateBuilder>;

    /// Sets a string property value
    fn string_property(self: Box<Self>, property_name: &str, value: &str) -> Box<dyn CustomBlockStateBuilder>;

    /// Builds the custom block state
    fn build(self: Box<Self>) -> Box<dyn CustomBlockState>;
}

/// Builder for creating CustomBlockData instances
///
/// Ported from: org/geysermc/geyser/api/block/custom/CustomBlockData.Builder
pub trait CustomBlockDataBuilder: Send {
    /// Sets the name of the custom block
    fn name(self: Box<Self>, name: &str) -> Box<dyn CustomBlockDataBuilder>;

    /// Sets whether the block is included in the creative inventory
    fn included_in_creative_inventory(self: Box<Self>, included: bool) -> Box<dyn CustomBlockDataBuilder>;

    /// Sets the creative category for the block
    fn creative_category(self: Box<Self>, category: Option<CreativeCategory>) -> Box<dyn CustomBlockDataBuilder>;

    /// Sets the creative group for the block
    fn creative_group(self: Box<Self>, group: Option<&str>) -> Box<dyn CustomBlockDataBuilder>;

    /// Sets the components for the block
    fn components(self: Box<Self>, components: Box<dyn CustomBlockComponents>) -> Box<dyn CustomBlockDataBuilder>;

    /// Adds a boolean property to the block
    fn boolean_property(self: Box<Self>, property_name: &str) -> Box<dyn CustomBlockDataBuilder>;

    /// Adds an integer property to the block with the given values
    fn int_property(self: Box<Self>, property_name: &str, values: Vec<i32>) -> Box<dyn CustomBlockDataBuilder>;

    /// Adds a string property to the block with the given values
    fn string_property(self: Box<Self>, property_name: &str, values: Vec<String>) -> Box<dyn CustomBlockDataBuilder>;

    /// Sets the permutations for the block
    fn permutations(self: Box<Self>, permutations: Vec<CustomBlockPermutation>) -> Box<dyn CustomBlockDataBuilder>;

    /// Builds the custom block data
    fn build(self: Box<Self>) -> Box<dyn CustomBlockData>;
}
