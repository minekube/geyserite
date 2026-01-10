//! Geyser item mapping data
//!
//! Ported from: org/geysermc/geyser/registry/type/GeyserMappingItem.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/type/GeyserMappingItem.java

use serde::{Deserialize, Serialize};

/// Represents Geyser's own serialized item information before being processed per-version
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub struct GeyserMappingItem {
    /// Bedrock item identifier
    #[serde(rename = "bedrock_identifier")]
    pub bedrock_identifier: String,

    /// Bedrock item data value
    #[serde(rename = "bedrock_data")]
    pub bedrock_data: i32,

    /// First block runtime ID (for block items)
    #[serde(rename = "firstBlockRuntimeId", skip_serializing_if = "Option::is_none")]
    pub first_block_runtime_id: Option<i32>,

    /// Last block runtime ID (for block items)
    #[serde(rename = "lastBlockRuntimeId", skip_serializing_if = "Option::is_none")]
    pub last_block_runtime_id: Option<i32>,

    /// Tool type (e.g., "pickaxe", "axe")
    #[serde(rename = "tool_type", skip_serializing_if = "Option::is_none")]
    pub tool_type: Option<String>,

    /// Armor type (e.g., "helmet", "chestplate")
    #[serde(rename = "armor_type", skip_serializing_if = "Option::is_none")]
    pub armor_type: Option<String>,

    /// Protection value for armor
    #[serde(rename = "protection_value", default)]
    pub protection_value: i32,

    /// Whether this item is edible
    #[serde(rename = "is_edible", default)]
    pub edible: bool,

    /// Whether this item places entities
    #[serde(rename = "is_entity_placer", default)]
    pub entity_placer: bool,
}

impl GeyserMappingItem {
    /// Create a new mapping item with required fields
    pub fn new(bedrock_identifier: impl Into<String>, bedrock_data: i32) -> Self {
        Self {
            bedrock_identifier: bedrock_identifier.into(),
            bedrock_data,
            ..Default::default()
        }
    }

    /// Builder pattern: set first block runtime ID
    pub fn with_first_block_runtime_id(mut self, id: i32) -> Self {
        self.first_block_runtime_id = Some(id);
        self
    }

    /// Builder pattern: set last block runtime ID
    pub fn with_last_block_runtime_id(mut self, id: i32) -> Self {
        self.last_block_runtime_id = Some(id);
        self
    }

    /// Builder pattern: set tool type
    pub fn with_tool_type(mut self, tool_type: impl Into<String>) -> Self {
        self.tool_type = Some(tool_type.into());
        self
    }

    /// Builder pattern: set armor type
    pub fn with_armor_type(mut self, armor_type: impl Into<String>) -> Self {
        self.armor_type = Some(armor_type.into());
        self
    }

    /// Builder pattern: set protection value
    pub fn with_protection_value(mut self, value: i32) -> Self {
        self.protection_value = value;
        self
    }

    /// Builder pattern: mark as edible
    pub fn with_edible(mut self, edible: bool) -> Self {
        self.edible = edible;
        self
    }

    /// Builder pattern: mark as entity placer
    pub fn with_entity_placer(mut self, entity_placer: bool) -> Self {
        self.entity_placer = entity_placer;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mapping_item_creation() {
        let item = GeyserMappingItem::new("minecraft:diamond_sword", 0);
        assert_eq!(item.bedrock_identifier, "minecraft:diamond_sword");
        assert_eq!(item.bedrock_data, 0);
        assert!(!item.edible);
        assert!(!item.entity_placer);
    }

    #[test]
    fn test_mapping_item_builder() {
        let item = GeyserMappingItem::new("minecraft:diamond_pickaxe", 0)
            .with_tool_type("pickaxe")
            .with_first_block_runtime_id(100)
            .with_last_block_runtime_id(200);

        assert_eq!(item.tool_type, Some("pickaxe".to_string()));
        assert_eq!(item.first_block_runtime_id, Some(100));
        assert_eq!(item.last_block_runtime_id, Some(200));
    }

    #[test]
    fn test_edible_item() {
        let item = GeyserMappingItem::new("minecraft:apple", 0)
            .with_edible(true);

        assert!(item.edible);
        assert!(!item.entity_placer);
    }

    #[test]
    fn test_armor_item() {
        let item = GeyserMappingItem::new("minecraft:diamond_helmet", 0)
            .with_armor_type("helmet")
            .with_protection_value(3);

        assert_eq!(item.armor_type, Some("helmet".to_string()));
        assert_eq!(item.protection_value, 3);
    }

    #[test]
    fn test_serialization() {
        let item = GeyserMappingItem::new("test:item", 5)
            .with_edible(true);

        let json = serde_json::to_string(&item).unwrap();
        assert!(json.contains("\"bedrock_identifier\""));
        assert!(json.contains("\"bedrock_data\":5"));
        assert!(json.contains("\"is_edible\":true"));
    }

    #[test]
    fn test_deserialization() {
        let json = r#"{
            "bedrock_identifier": "test:item",
            "bedrock_data": 10,
            "tool_type": "axe",
            "is_edible": false
        }"#;

        let item: GeyserMappingItem = serde_json::from_str(json).unwrap();
        assert_eq!(item.bedrock_identifier, "test:item");
        assert_eq!(item.bedrock_data, 10);
        assert_eq!(item.tool_type, Some("axe".to_string()));
        assert!(!item.edible);
    }
}
