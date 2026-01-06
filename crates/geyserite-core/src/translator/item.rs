//! Item translator - converts between Java and Bedrock item formats
//!
//! Ported from: org/geysermc/geyser/translator/item/ItemTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/item/ItemTranslator.java
//!
//! This module handles the translation of items between Java Edition and Bedrock Edition.
//! It uses item mappings to convert item IDs and translates item components (NBT data)
//! to the appropriate format for each platform.

use std::collections::HashMap;

use crate::inventory::{GeyserItemStack, ItemComponents};
use crate::registry::ItemMapping;
use crate::session::GeyserSession;

/// Item translator for converting between Java and Bedrock item formats
pub struct ItemTranslator;

impl ItemTranslator {
    /// Translate a Java item stack to Bedrock format
    ///
    /// Returns (bedrock_runtime_id, bedrock_data, count, nbt)
    ///
    /// Based on Java's ItemTranslator.translateToBedrock()
    pub fn translate_to_bedrock(
        session: &GeyserSession,
        item: &GeyserItemStack,
    ) -> BedrockItemData {
        if item.is_empty() {
            return BedrockItemData::AIR;
        }

        // Look up the item mapping
        let mapping = session.item_mappings().get_mapping(item.java_id());
        if mapping.is_none() {
            tracing::debug!("ItemMapping returned air for java_id: {}", item.java_id());
            return BedrockItemData::AIR;
        }
        let mapping = mapping.unwrap();

        // Create basic bedrock item data
        let mut result = BedrockItemData {
            runtime_id: mapping.bedrock_runtime_id,
            count: item.amount() as u16,
            damage: 0,
            nbt: None,
            block_runtime_id: 0,
            can_place: Vec::new(),
            can_break: Vec::new(),
        };

        // Translate components/NBT if present
        if let Some(components) = item.components() {
            translate_components_to_bedrock(components, &mut result);
        }

        // Handle block items
        if mapping.is_block {
            // TODO: Get block runtime ID from block state
            // result.block_runtime_id = get_block_runtime_id(item);
        }

        result
    }

    /// Translate a Bedrock item to Java format
    ///
    /// Based on Java's ItemTranslator.translateToJava()
    pub fn translate_to_java(
        session: &GeyserSession,
        bedrock_item: &BedrockItemData,
    ) -> GeyserItemStack {
        if bedrock_item.runtime_id <= 0 || bedrock_item.count == 0 {
            return GeyserItemStack::EMPTY;
        }

        // Look up the reverse mapping (Bedrock -> Java)
        let java_id = session.item_mappings().get_java_id(bedrock_item.runtime_id);
        if java_id.is_none() {
            tracing::debug!(
                "No Java item mapping for Bedrock runtime_id: {}",
                bedrock_item.runtime_id
            );
            return GeyserItemStack::EMPTY;
        }
        let java_id = java_id.unwrap();

        let mut item = GeyserItemStack::new(java_id, bedrock_item.count as i32);

        // Translate NBT back to components if present
        if bedrock_item.nbt.is_some() {
            // TODO: Translate NBT to Java components
        }

        item
    }

    /// Translate multiple items (inventory contents)
    pub fn translate_items_to_bedrock(
        session: &GeyserSession,
        items: &[GeyserItemStack],
    ) -> Vec<BedrockItemData> {
        items
            .iter()
            .map(|item| Self::translate_to_bedrock(session, item))
            .collect()
    }
}

/// Bedrock item data representation
///
/// Based on CloudburstMC Protocol's ItemData
#[derive(Debug, Clone, Default)]
pub struct BedrockItemData {
    /// Bedrock runtime item ID
    pub runtime_id: i32,
    /// Item count
    pub count: u16,
    /// Item damage/meta value
    pub damage: i16,
    /// NBT data (serialized)
    pub nbt: Option<Vec<u8>>,
    /// Block runtime ID for block items
    pub block_runtime_id: i32,
    /// Blocks this item can be placed on
    pub can_place: Vec<String>,
    /// Blocks this item can break
    pub can_break: Vec<String>,
}

impl BedrockItemData {
    /// Empty/air item
    pub const AIR: BedrockItemData = BedrockItemData {
        runtime_id: 0,
        count: 0,
        damage: 0,
        nbt: None,
        block_runtime_id: 0,
        can_place: Vec::new(),
        can_break: Vec::new(),
    };

    /// Check if this is an empty item
    pub fn is_empty(&self) -> bool {
        self.runtime_id <= 0 || self.count == 0
    }
}

/// Translate Java item components to Bedrock NBT format
fn translate_components_to_bedrock(components: &ItemComponents, result: &mut BedrockItemData) {
    // Build NBT tag from components
    // Bedrock uses NBT for item metadata

    // Handle damage value
    if let Some(damage) = components.damage {
        result.damage = damage as i16;
    }

    // TODO: Create NBT for:
    // - Custom name (display.Name)
    // - Lore (display.Lore)
    // - Enchantments (ench)
    // - Custom data

    if components.custom_name.is_some() || components.lore.is_some() || components.enchantments.is_some() {
        // Build the NBT compound
        let nbt = build_bedrock_nbt(components);
        if !nbt.is_empty() {
            result.nbt = Some(nbt);
        }
    }
}

/// Build Bedrock NBT from Java components
fn build_bedrock_nbt(components: &ItemComponents) -> Vec<u8> {
    use std::io::Cursor;

    // Simple NBT building - will be expanded
    // For now, just return empty if we don't have proper NBT serialization

    // TODO: Use nbtx crate to build proper NBT compound
    // The structure should be:
    // - Compound "tag"
    //   - Compound "display"
    //     - String "Name" (custom name as JSON)
    //     - List "Lore" (lore lines as JSON strings)
    //   - List "ench"
    //     - Compound entries with "id" (short) and "lvl" (short)

    Vec::new()
}

/// Item mappings for a session
///
/// Contains version-specific mappings between Java and Bedrock item IDs
#[derive(Debug, Clone)]
pub struct ItemMappings {
    /// Java ID -> ItemMapping
    java_to_bedrock: HashMap<i32, ItemMapping>,
    /// Bedrock runtime ID -> Java ID
    bedrock_to_java: HashMap<i32, i32>,
}

impl ItemMappings {
    /// Create empty mappings
    pub fn new() -> Self {
        Self {
            java_to_bedrock: HashMap::new(),
            bedrock_to_java: HashMap::new(),
        }
    }

    /// Get the mapping for a Java item ID
    pub fn get_mapping(&self, java_id: i32) -> Option<&ItemMapping> {
        self.java_to_bedrock.get(&java_id)
    }

    /// Get the Java ID for a Bedrock runtime ID
    pub fn get_java_id(&self, bedrock_runtime_id: i32) -> Option<i32> {
        self.bedrock_to_java.get(&bedrock_runtime_id).copied()
    }

    /// Add a mapping
    pub fn add(&mut self, mapping: ItemMapping) {
        let java_id = mapping.java_id;
        let bedrock_id = mapping.bedrock_runtime_id;
        self.java_to_bedrock.insert(java_id, mapping);
        self.bedrock_to_java.insert(bedrock_id, java_id);
    }
}

impl Default for ItemMappings {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_air_item() {
        assert!(BedrockItemData::AIR.is_empty());
    }

    #[test]
    fn test_empty_mappings() {
        let mappings = ItemMappings::new();
        assert!(mappings.get_mapping(1).is_none());
        assert!(mappings.get_java_id(1).is_none());
    }
}
