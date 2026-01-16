//! Non-vanilla custom block data implementation
//!
//! Ported from: org/geysermc/geyser/level/block/GeyserNonVanillaCustomBlockData.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/GeyserNonVanillaCustomBlockData.java

use super::geyser_custom_block_data::GeyserCustomBlockData;
use geyserite_api::block::custom::component::CustomBlockComponents;
use geyserite_api::block::custom::CustomBlockPermutation;
use geyserite_api::util::CreativeCategory;

/// Non-vanilla custom block data
///
/// Represents a completely custom block that is not based on an existing vanilla block.
/// These blocks have a custom namespace and identifier.
#[derive(Debug, Clone)]
pub struct GeyserNonVanillaCustomBlockData {
    /// Base custom block data
    base: GeyserCustomBlockData,

    /// Custom namespace for the block
    namespace: String,
}

impl GeyserNonVanillaCustomBlockData {
    /// Creates a new non-vanilla custom block data from a builder
    ///
    /// # Arguments
    /// * `builder` - The builder containing the block configuration
    ///
    /// # Returns
    /// The constructed non-vanilla custom block data
    ///
    /// # Errors
    /// Returns an error if the namespace is not set
    pub fn from_builder(builder: GeyserNonVanillaCustomBlockDataBuilder) -> Result<Self, String> {
        let namespace = builder.namespace
            .ok_or_else(|| "Namespace must be set".to_string())?;

        let base = GeyserCustomBlockData::from_builder(builder.base)?;

        Ok(Self { base, namespace })
    }

    /// Gets the full identifier for this custom block
    ///
    /// The identifier is formatted as `namespace:name`.
    ///
    /// # Returns
    /// The full block identifier
    pub fn identifier(&self) -> String {
        format!("{}:{}", self.namespace, self.base.name())
    }

    /// Gets the namespace of this custom block
    ///
    /// # Returns
    /// The block's namespace
    pub fn namespace(&self) -> &str {
        &self.namespace
    }

    /// Gets the base custom block data
    ///
    /// # Returns
    /// Reference to the base block data
    pub fn base(&self) -> &GeyserCustomBlockData {
        &self.base
    }

    /// Gets mutable access to the base custom block data
    ///
    /// # Returns
    /// Mutable reference to the base block data
    pub fn base_mut(&mut self) -> &mut GeyserCustomBlockData {
        &mut self.base
    }
}

/// Builder for GeyserNonVanillaCustomBlockData
///
/// Provides a fluent interface for constructing non-vanilla custom blocks.
#[derive(Debug, Default)]
pub struct GeyserNonVanillaCustomBlockDataBuilder {
    /// Base builder for common custom block properties
    base: super::geyser_custom_block_data::GeyserCustomBlockDataBuilder,

    /// Custom namespace
    namespace: Option<String>,
}

impl GeyserNonVanillaCustomBlockDataBuilder {
    /// Creates a new builder
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the namespace
    ///
    /// # Arguments
    /// * `namespace` - The block's namespace (e.g., "mymod")
    pub fn namespace(mut self, namespace: String) -> Self {
        self.namespace = Some(namespace);
        self
    }

    /// Sets the block name
    ///
    /// # Arguments
    /// * `name` - The block name
    pub fn name(mut self, name: String) -> Self {
        self.base = self.base.name(name);
        self
    }

    /// Sets whether the block is included in creative inventory
    ///
    /// # Arguments
    /// * `included` - `true` to include in creative inventory
    pub fn included_in_creative_inventory(mut self, included: bool) -> Self {
        self.base = self.base.included_in_creative_inventory(included);
        self
    }

    /// Sets the creative category
    ///
    /// # Arguments
    /// * `category` - The creative tab category
    pub fn creative_category(mut self, category: Option<CreativeCategory>) -> Self {
        self.base = self.base.creative_category(category);
        self
    }

    /// Sets the creative group
    ///
    /// # Arguments
    /// * `group` - The creative group name
    pub fn creative_group(mut self, group: Option<String>) -> Self {
        self.base = self.base.creative_group(group);
        self
    }

    /// Sets the block components
    ///
    /// # Arguments
    /// * `components` - The block components
    pub fn components(mut self, components: crate::level::block::GeyserCustomBlockComponents) -> Self {
        self.base = self.base.components(components);
        self
    }

    /// Adds a boolean property
    ///
    /// # Arguments
    /// * `property_name` - The property name
    pub fn boolean_property(mut self, property_name: String) -> Self {
        self.base = self.base.boolean_property(property_name);
        self
    }

    /// Adds an integer property with allowed values
    ///
    /// # Arguments
    /// * `property_name` - The property name
    /// * `values` - Allowed integer values
    pub fn int_property(mut self, property_name: String, values: Vec<i32>) -> Self {
        self.base = self.base.int_property(property_name, values);
        self
    }

    /// Adds a string property with allowed values
    ///
    /// # Arguments
    /// * `property_name` - The property name
    /// * `values` - Allowed string values
    pub fn string_property(mut self, property_name: String, values: Vec<String>) -> Self {
        self.base = self.base.string_property(property_name, values);
        self
    }

    /// Sets the block permutations
    ///
    /// # Arguments
    /// * `permutations` - List of block permutations
    pub fn permutations(mut self, permutations: Vec<CustomBlockPermutation>) -> Self {
        self.base = self.base.permutations(permutations);
        self
    }

    /// Builds the non-vanilla custom block data
    ///
    /// # Returns
    /// The constructed block data
    ///
    /// # Errors
    /// Returns an error if required fields are missing
    pub fn build(self) -> Result<GeyserNonVanillaCustomBlockData, String> {
        GeyserNonVanillaCustomBlockData::from_builder(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_builder_requires_namespace() {
        let builder = GeyserNonVanillaCustomBlockDataBuilder::new()
            .name("test_block".to_string());

        let result = builder.build();
        assert!(result.is_err());
        assert_eq!(result.unwrap_err(), "Namespace must be set");
    }

    #[test]
    fn test_identifier_format() {
        let block = GeyserNonVanillaCustomBlockDataBuilder::new()
            .namespace("mymod".to_string())
            .name("custom_ore".to_string())
            .build();

        assert!(block.is_ok());
        let block = block.unwrap();
        assert_eq!(block.identifier(), "mymod:custom_ore");
        assert_eq!(block.namespace(), "mymod");
    }

    #[test]
    fn test_creative_inventory_settings() {
        let block = GeyserNonVanillaCustomBlockDataBuilder::new()
            .namespace("test".to_string())
            .name("block".to_string())
            .included_in_creative_inventory(true)
            .creative_category(Some(CreativeCategory::Construction))
            .creative_group(Some("Test Group".to_string()))
            .build();

        assert!(block.is_ok());
        let block = block.unwrap();
        assert!(block.base().included_in_creative_inventory());
    }
}
