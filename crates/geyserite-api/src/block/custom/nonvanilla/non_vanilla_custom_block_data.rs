//! Non-vanilla custom block data API
//!
//! Ported from: org/geysermc/geyser/api/block/custom/NonVanillaCustomBlockData.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/block/custom/NonVanillaCustomBlockData.java

use crate::block::custom::component::CustomBlockComponents;
use crate::block::custom::custom_block_permutation::CustomBlockPermutation;
use crate::util::CreativeCategory;

/// Represents a completely custom block that is not based on an existing vanilla Minecraft block
///
/// Non-vanilla custom blocks have a namespace and are completely independent from any
/// vanilla Minecraft block type. They can define their own components, properties, and
/// permutations from scratch.
pub trait NonVanillaCustomBlockData: Send + Sync {
    /// Gets the namespace of the custom block
    ///
    /// The namespace is typically the mod or pack identifier (e.g., "mymod")
    /// and is combined with the name to form the full identifier.
    ///
    /// # Returns
    /// The namespace of the custom block
    fn namespace(&self) -> &str;

    /// Gets the name of the custom block
    ///
    /// # Returns
    /// The name of the custom block
    fn name(&self) -> &str;

    /// Gets the full identifier of the custom block
    ///
    /// The identifier is typically `namespace:name`.
    ///
    /// # Returns
    /// The identifier of the custom block
    fn identifier(&self) -> String {
        format!("{}:{}", self.namespace(), self.name())
    }

    /// Gets if the custom block is included in the creative inventory
    ///
    /// # Returns
    /// `true` if the block appears in creative mode inventory
    fn included_in_creative_inventory(&self) -> bool;

    /// Gets the block's creative category (tab ID)
    ///
    /// # Returns
    /// The creative category, or `None` if not in creative inventory
    fn creative_category(&self) -> Option<CreativeCategory>;

    /// Gets the block's creative group
    ///
    /// The creative group is used to organize blocks within a creative tab.
    ///
    /// # Returns
    /// The creative group name, or `None` if not specified
    fn creative_group(&self) -> Option<&str>;

    /// Gets the components of the custom block
    ///
    /// Components define the block's behavior, rendering, and properties.
    ///
    /// # Returns
    /// The block's components, or `None` if using defaults
    fn components(&self) -> Option<&dyn CustomBlockComponents>;

    /// Gets the list of the custom block's permutations
    ///
    /// Permutations define different states or variants of the block.
    ///
    /// # Returns
    /// The permutations of the custom block
    fn permutations(&self) -> &[CustomBlockPermutation];
}

/// Builder for NonVanillaCustomBlockData
///
/// Use this builder to construct a non-vanilla custom block with fluent API:
///
/// ```rust,ignore
/// use geyserite_api::block::custom::*;
/// use geyserite_api::util::CreativeCategory;
///
/// let block = NonVanillaCustomBlockDataBuilder::new()
///     .namespace("mymod")
///     .name("custom_ore")
///     .included_in_creative_inventory(true)
///     .creative_category(Some(CreativeCategory::Construction))
///     .build();
/// ```
pub trait NonVanillaCustomBlockDataBuilder: Send + Sync {
    /// Sets the namespace of the custom block
    ///
    /// # Arguments
    /// * `namespace` - The namespace identifier (e.g., "mymod")
    fn namespace(&mut self, namespace: String) -> &mut Self;

    /// Sets the name of the custom block
    ///
    /// # Arguments
    /// * `name` - The block name (e.g., "custom_ore")
    fn name(&mut self, name: String) -> &mut Self;

    /// Sets whether the block is included in the creative inventory
    ///
    /// # Arguments
    /// * `included` - `true` to include in creative inventory
    fn included_in_creative_inventory(&mut self, included: bool) -> &mut Self;

    /// Sets the block's creative category
    ///
    /// # Arguments
    /// * `category` - The creative tab category
    fn creative_category(&mut self, category: Option<CreativeCategory>) -> &mut Self;

    /// Sets the block's creative group
    ///
    /// # Arguments
    /// * `group` - The creative group name
    fn creative_group(&mut self, group: Option<String>) -> &mut Self;

    /// Sets the block's components
    ///
    /// # Arguments
    /// * `components` - The block components defining behavior
    fn components(&mut self, components: Box<dyn CustomBlockComponents>) -> &mut Self;

    /// Adds a boolean property to the block
    ///
    /// # Arguments
    /// * `property_name` - The name of the boolean property
    fn boolean_property(&mut self, property_name: String) -> &mut Self;

    /// Adds an integer property to the block with specific allowed values
    ///
    /// # Arguments
    /// * `property_name` - The name of the integer property
    /// * `values` - List of allowed integer values
    fn int_property(&mut self, property_name: String, values: Vec<i32>) -> &mut Self;

    /// Adds a string property to the block with specific allowed values
    ///
    /// # Arguments
    /// * `property_name` - The name of the string property
    /// * `values` - List of allowed string values
    fn string_property(&mut self, property_name: String, values: Vec<String>) -> &mut Self;

    /// Sets the block's permutations
    ///
    /// # Arguments
    /// * `permutations` - List of block permutations/variants
    fn permutations(&mut self, permutations: Vec<CustomBlockPermutation>) -> &mut Self;

    /// Builds the NonVanillaCustomBlockData
    ///
    /// # Returns
    /// The constructed non-vanilla custom block data
    ///
    /// # Errors
    /// Returns an error if required fields are missing or invalid
    fn build(&self) -> Result<Box<dyn NonVanillaCustomBlockData>, String>;
}
