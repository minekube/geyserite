//! Item mapping between Java and Bedrock
//!
//! Ported from: org/geysermc/geyser/registry/type/ItemMapping.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/type/ItemMapping.java

use std::sync::Arc;

// Placeholder for ItemDefinition from CloudburstMC/Protocol
// TODO: Use bedrock-protocol-rs types when available
#[derive(Debug, Clone)]
pub struct ItemDefinition {
    pub identifier: String,
    pub runtime_id: i32,
}

impl ItemDefinition {
    pub const AIR: ItemDefinition = ItemDefinition {
        identifier: String::new(),
        runtime_id: 0,
    };
}

// Placeholder for BlockDefinition from CloudburstMC/Protocol
// TODO: Use bedrock-protocol-rs types when available
#[derive(Debug, Clone)]
pub struct BlockDefinition {
    pub identifier: String,
    pub runtime_id: i32,
}

// Placeholder for CustomItemOptions
// TODO: Port from geyserite-api when available
#[derive(Debug, Clone)]
pub struct CustomItemOptions {
    pub custom_model_data: Option<i32>,
}

// Placeholder for Item type
// TODO: Use actual Item type when ported
#[derive(Debug, Clone)]
pub struct Item {
    pub identifier: String,
    /// Whether this item ignores damage values when mapping from Bedrock to Java
    pub ignore_damage: bool,
}

impl Item {
    pub const AIR: Item = Item {
        identifier: String::new(),
        ignore_damage: false,
    };

    /// Create a new item
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            ignore_damage: false,
        }
    }

    /// Create a new item that ignores damage values
    pub fn new_ignore_damage(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            ignore_damage: true,
        }
    }
}

/// Mapping between a Java item and its Bedrock representation
#[derive(Debug, Clone)]
pub struct ItemMapping {
    /// Bedrock identifier (e.g., "minecraft:stone")
    pub bedrock_identifier: String,

    /// Bedrock item definition
    pub bedrock_definition: ItemDefinition,

    /// Bedrock item data value
    pub bedrock_data: i32,

    /// Bedrock block runtime ID to render this item with.
    /// The specific state matters in how this item is rendered and used as a crafting ingredient.
    /// Required since 1.16.220.
    pub bedrock_block_definition: Option<BlockDefinition>,

    /// Tool type (e.g., "pickaxe", "axe")
    pub tool_type: Option<String>,

    /// Translation string for this item
    pub translation_string: Option<String>,

    /// Custom item options with their definitions
    pub custom_item_options: Vec<(CustomItemOptions, ItemDefinition)>,

    /// The Java item this mapping is for
    pub java_item: Item,
}

impl ItemMapping {
    /// The AIR item mapping (special case)
    pub fn air() -> Arc<Self> {
        Arc::new(Self {
            bedrock_identifier: "minecraft:air".to_string(),
            bedrock_definition: ItemDefinition::AIR,
            bedrock_data: 0,
            bedrock_block_definition: None,
            tool_type: None,
            translation_string: None,
            custom_item_options: Vec::new(),
            java_item: Item::AIR,
        })
    }

    /// Creates a new ItemMapping
    pub fn new(
        bedrock_identifier: String,
        bedrock_definition: ItemDefinition,
        bedrock_data: i32,
        bedrock_block_definition: Option<BlockDefinition>,
        tool_type: Option<String>,
        translation_string: Option<String>,
        custom_item_options: Vec<(CustomItemOptions, ItemDefinition)>,
        java_item: Item,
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
    pub fn bedrock_definition(&self) -> &ItemDefinition {
        &self.bedrock_definition
    }

    /// Gets the bedrock data value
    pub fn bedrock_data(&self) -> i32 {
        self.bedrock_data
    }

    /// Gets the bedrock block definition if this is a block item
    pub fn bedrock_block_definition(&self) -> Option<&BlockDefinition> {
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
    pub fn custom_item_options(&self) -> &[(CustomItemOptions, ItemDefinition)] {
        &self.custom_item_options
    }

    /// Gets the Java item
    pub fn java_item(&self) -> &Item {
        &self.java_item
    }
}

/// Builder for ItemMapping
pub struct ItemMappingBuilder {
    bedrock_identifier: Option<String>,
    bedrock_definition: Option<ItemDefinition>,
    bedrock_data: i32,
    bedrock_block_definition: Option<BlockDefinition>,
    tool_type: Option<String>,
    translation_string: Option<String>,
    custom_item_options: Vec<(CustomItemOptions, ItemDefinition)>,
    java_item: Option<Item>,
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

    pub fn bedrock_definition(mut self, definition: ItemDefinition) -> Self {
        self.bedrock_definition = Some(definition);
        self
    }

    pub fn bedrock_data(mut self, data: i32) -> Self {
        self.bedrock_data = data;
        self
    }

    pub fn bedrock_block_definition(mut self, definition: BlockDefinition) -> Self {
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
        options: Vec<(CustomItemOptions, ItemDefinition)>,
    ) -> Self {
        self.custom_item_options = options;
        self
    }

    pub fn java_item(mut self, item: Item) -> Self {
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
