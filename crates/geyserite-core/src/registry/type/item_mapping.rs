//! Item mapping between Java and Bedrock
//!
//! Ported from: org/geysermc/geyser/registry/type/ItemMapping.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/type/ItemMapping.java

use std::sync::Arc;

use crate::item::custom::CustomItemOptions;
use crate::item::types::Item;

/// Bedrock item definition for mapping
///
/// This is a simplified version of the protocol ItemDefinition that stores
/// the identifier and runtime ID for item translation purposes.
/// Not to be confused with bedrock-protocol-rs ItemDefinition which is for packet serialization.
#[derive(Debug, Clone)]
pub struct BedrockItemDefinition {
    /// Item identifier (e.g., "minecraft:diamond_sword")
    pub identifier: String,
    /// Runtime ID assigned by the server
    pub runtime_id: i32,
}

impl BedrockItemDefinition {
    /// AIR item definition constant
    pub const AIR: BedrockItemDefinition = BedrockItemDefinition {
        identifier: String::new(),
        runtime_id: 0,
    };

    /// Create a new item definition
    pub fn new(identifier: impl Into<String>, runtime_id: i32) -> Self {
        Self {
            identifier: identifier.into(),
            runtime_id,
        }
    }
}

impl Default for BedrockItemDefinition {
    fn default() -> Self {
        Self::AIR
    }
}

/// Bedrock block definition for mapping
///
/// Represents a block state with its runtime ID for item-as-block rendering.
/// The specific state matters in how items are rendered and used as crafting ingredients.
/// Required since Bedrock 1.16.220.
#[derive(Debug, Clone)]
pub struct BedrockBlockDefinition {
    /// Block identifier with states (e.g., "minecraft:stone")
    pub identifier: String,
    /// Block state runtime ID
    pub runtime_id: i32,
}

impl BedrockBlockDefinition {
    /// Create a new block definition
    pub fn new(identifier: impl Into<String>, runtime_id: i32) -> Self {
        Self {
            identifier: identifier.into(),
            runtime_id,
        }
    }
}

/// Reference to a Java item
///
/// Used for item mapping to reference the Java item this mapping is for.
/// This stores the item by Arc reference since items are stored in a global registry.
#[derive(Debug, Clone)]
pub struct JavaItemRef {
    /// The Java item
    pub item: Arc<Item>,
}

impl JavaItemRef {
    /// Create a reference to AIR
    pub fn air() -> Self {
        Self {
            item: crate::item::items::AIR.clone(),
        }
    }

    /// Create from an Arc<Item>
    pub fn new(item: Arc<Item>) -> Self {
        Self { item }
    }

    /// Get the Java identifier
    pub fn java_identifier(&self) -> &str {
        &self.item.java_identifier
    }

    /// Get the Java ID
    pub fn java_id(&self) -> Option<i32> {
        self.item.java_id()
    }

    /// Check if this item ignores damage
    pub fn ignore_damage(&self) -> bool {
        self.item.ignore_damage()
    }
}

impl Default for JavaItemRef {
    fn default() -> Self {
        Self::air()
    }
}

/// Mapping between a Java item and its Bedrock representation
///
/// Ported from: org/geysermc/geyser/registry/type/ItemMapping.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/type/ItemMapping.java
#[derive(Debug, Clone)]
pub struct ItemMapping {
    /// Bedrock identifier (e.g., "minecraft:stone")
    pub bedrock_identifier: String,

    /// Bedrock item definition with runtime ID
    pub bedrock_definition: BedrockItemDefinition,

    /// Bedrock item data value (damage/metadata)
    pub bedrock_data: i32,

    /// Bedrock block runtime ID to render this item with.
    /// The specific state matters in how this item is rendered and used as a crafting ingredient.
    /// Required since 1.16.220.
    pub bedrock_block_definition: Option<BedrockBlockDefinition>,

    /// Tool type (e.g., "pickaxe", "axe")
    pub tool_type: Option<String>,

    /// Translation string for this item
    pub translation_string: Option<String>,

    /// Custom item options with their definitions
    pub custom_item_options: Vec<(CustomItemOptions, BedrockItemDefinition)>,

    /// The Java item this mapping is for
    pub java_item: JavaItemRef,
}

impl ItemMapping {
    /// The AIR item mapping (special case)
    pub fn air() -> Arc<Self> {
        Arc::new(Self {
            bedrock_identifier: "minecraft:air".to_string(),
            bedrock_definition: BedrockItemDefinition::AIR,
            bedrock_data: 0,
            bedrock_block_definition: None,
            tool_type: None,
            translation_string: None,
            custom_item_options: Vec::new(),
            java_item: JavaItemRef::air(),
        })
    }

    /// Creates a new ItemMapping
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        bedrock_identifier: String,
        bedrock_definition: BedrockItemDefinition,
        bedrock_data: i32,
        bedrock_block_definition: Option<BedrockBlockDefinition>,
        tool_type: Option<String>,
        translation_string: Option<String>,
        custom_item_options: Vec<(CustomItemOptions, BedrockItemDefinition)>,
        java_item: JavaItemRef,
    ) -> Self {
        Self {
            bedrock_identifier,
            bedrock_definition,
            bedrock_data,
            bedrock_block_definition,
            tool_type,
            translation_string,
            custom_item_options,
            java_item,
        }
    }

    /// Gets if this item is a block
    pub fn is_block(&self) -> bool {
        self.bedrock_block_definition.is_some()
    }

    /// Gets if this item has a translation string present
    pub fn has_translation(&self) -> bool {
        self.translation_string.is_some()
    }

    /// Gets if this item is a tool
    pub fn is_tool(&self) -> bool {
        self.tool_type.is_some()
    }

    /// Gets the bedrock identifier
    pub fn bedrock_identifier(&self) -> &str {
        &self.bedrock_identifier
    }

    /// Gets the bedrock definition
    pub fn bedrock_definition(&self) -> &BedrockItemDefinition {
        &self.bedrock_definition
    }

    /// Gets the bedrock data value
    pub fn bedrock_data(&self) -> i32 {
        self.bedrock_data
    }

    /// Gets the bedrock block definition if this is a block item
    pub fn bedrock_block_definition(&self) -> Option<&BedrockBlockDefinition> {
        self.bedrock_block_definition.as_ref()
    }

    /// Gets the tool type if this is a tool
    pub fn tool_type(&self) -> Option<&str> {
        self.tool_type.as_deref()
    }

    /// Gets the translation string
    pub fn translation_string(&self) -> Option<&str> {
        self.translation_string.as_deref()
    }

    /// Gets the custom item options
    pub fn custom_item_options(&self) -> &[(CustomItemOptions, BedrockItemDefinition)] {
        &self.custom_item_options
    }

    /// Gets the Java item reference
    pub fn java_item(&self) -> &JavaItemRef {
        &self.java_item
    }
}

/// Builder for ItemMapping
pub struct ItemMappingBuilder {
    bedrock_identifier: Option<String>,
    bedrock_definition: Option<BedrockItemDefinition>,
    bedrock_data: i32,
    bedrock_block_definition: Option<BedrockBlockDefinition>,
    tool_type: Option<String>,
    translation_string: Option<String>,
    custom_item_options: Vec<(CustomItemOptions, BedrockItemDefinition)>,
    java_item: Option<JavaItemRef>,
}

impl ItemMappingBuilder {
    pub fn new() -> Self {
        Self {
            bedrock_identifier: None,
            bedrock_definition: None,
            bedrock_data: 0,
            bedrock_block_definition: None,
            tool_type: None,
            translation_string: None,
            custom_item_options: Vec::new(),
            java_item: None,
        }
    }

    pub fn bedrock_identifier(mut self, identifier: String) -> Self {
        self.bedrock_identifier = Some(identifier);
        self
    }

    pub fn bedrock_definition(mut self, definition: BedrockItemDefinition) -> Self {
        self.bedrock_definition = Some(definition);
        self
    }

    pub fn bedrock_data(mut self, data: i32) -> Self {
        self.bedrock_data = data;
        self
    }

    pub fn bedrock_block_definition(mut self, definition: BedrockBlockDefinition) -> Self {
        self.bedrock_block_definition = Some(definition);
        self
    }

    pub fn tool_type(mut self, tool_type: String) -> Self {
        self.tool_type = Some(tool_type);
        self
    }

    pub fn translation_string(mut self, translation: String) -> Self {
        self.translation_string = Some(translation);
        self
    }

    pub fn custom_item_options(
        mut self,
        options: Vec<(CustomItemOptions, BedrockItemDefinition)>,
    ) -> Self {
        self.custom_item_options = options;
        self
    }

    pub fn java_item(mut self, item: JavaItemRef) -> Self {
        self.java_item = Some(item);
        self
    }

    pub fn build(self) -> Result<ItemMapping, String> {
        Ok(ItemMapping {
            bedrock_identifier: self
                .bedrock_identifier
                .ok_or("bedrock_identifier is required")?,
            bedrock_definition: self
                .bedrock_definition
                .ok_or("bedrock_definition is required")?,
            bedrock_data: self.bedrock_data,
            bedrock_block_definition: self.bedrock_block_definition,
            tool_type: self.tool_type,
            translation_string: self.translation_string,
            custom_item_options: self.custom_item_options,
            java_item: self.java_item.ok_or("java_item is required")?,
        })
    }
}

impl Default for ItemMappingBuilder {
    fn default() -> Self {
        Self::new()
    }
}

// Type aliases for backward compatibility
pub type ItemDefinition = BedrockItemDefinition;
pub type BlockDefinition = BedrockBlockDefinition;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_air_mapping() {
        let air = ItemMapping::air();
        assert_eq!(air.bedrock_identifier, "minecraft:air");
        assert_eq!(air.bedrock_data, 0);
        assert!(!air.is_block());
        assert!(!air.is_tool());
        assert!(!air.has_translation());
    }

    #[test]
    fn test_item_mapping_builder() {
        let mapping = ItemMappingBuilder::new()
            .bedrock_identifier("minecraft:stone".to_string())
            .bedrock_definition(BedrockItemDefinition::new("minecraft:stone", 1))
            .bedrock_data(0)
            .bedrock_block_definition(BedrockBlockDefinition::new("minecraft:stone", 100))
            .java_item(JavaItemRef::air())
            .build()
            .unwrap();

        assert_eq!(mapping.bedrock_identifier(), "minecraft:stone");
        assert!(mapping.is_block());
    }

    #[test]
    fn test_bedrock_item_definition() {
        let def = BedrockItemDefinition::new("minecraft:diamond", 264);
        assert_eq!(def.identifier, "minecraft:diamond");
        assert_eq!(def.runtime_id, 264);
    }
}
