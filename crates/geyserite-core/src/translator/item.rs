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

        // Handle block items - need to set block_runtime_id for placement
        if mapping.is_block {
            result.block_runtime_id = get_block_runtime_id_for_item(session, item, mapping);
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

    /// Convert to bedrock-protocol-rs ItemData for packet sending
    pub fn to_item_data(&self) -> bedrock_protocol_rs::packet::ItemData {
        if self.is_empty() {
            return bedrock_protocol_rs::packet::ItemData::air();
        }

        let mut item = bedrock_protocol_rs::packet::ItemData::new(
            self.runtime_id,
            self.count as u8,
            self.damage as i32,
        );
        item.block_runtime_id = self.block_runtime_id;
        if let Some(ref nbt) = self.nbt {
            item.nbt_data = nbt.clone();
        }
        // TODO: Handle can_place and can_break
        item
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
///
/// Based on Java's ItemTranslator NBT building.
/// The structure for Bedrock items is:
/// - Compound "tag"
///   - Compound "display"
///     - String "Name" (custom name as JSON)
///     - List "Lore" (lore lines as JSON strings)
///   - List "ench"
///     - Compound entries with "id" (short) and "lvl" (short)
fn build_bedrock_nbt(components: &ItemComponents) -> Vec<u8> {
    use std::collections::HashMap;

    let mut tag: HashMap<String, nbtx::Value> = HashMap::new();

    // Build display compound for name and lore
    if components.custom_name.is_some() || components.lore.is_some() {
        let mut display: HashMap<String, nbtx::Value> = HashMap::new();

        if let Some(ref name) = components.custom_name {
            // Bedrock expects the name as a string (possibly with formatting codes)
            display.insert("Name".to_string(), nbtx::Value::String(name.clone()));
        }

        if let Some(ref lore) = components.lore {
            // Lore is a list of strings
            let lore_list: Vec<nbtx::Value> = lore
                .iter()
                .map(|line| nbtx::Value::String(line.clone()))
                .collect();
            display.insert("Lore".to_string(), nbtx::Value::List(lore_list));
        }

        if !display.is_empty() {
            tag.insert("display".to_string(), nbtx::Value::Compound(display));
        }
    }

    // Build enchantments list
    if let Some(ref enchants) = components.enchantments {
        let ench_list: Vec<nbtx::Value> = enchants
            .iter()
            .map(|ench_data| {
                let mut ench: HashMap<String, nbtx::Value> = HashMap::new();
                ench.insert("id".to_string(), nbtx::Value::Short(ench_data.id as i16));
                ench.insert("lvl".to_string(), nbtx::Value::Short(ench_data.level as i16));
                nbtx::Value::Compound(ench)
            })
            .collect();
        tag.insert("ench".to_string(), nbtx::Value::List(ench_list));
    }

    if tag.is_empty() {
        return Vec::new();
    }

    // Serialize to bytes using nbtx
    let root = nbtx::Value::Compound(tag);
    match nbtx::to_net_bytes(&root) {
        Ok(bytes) => bytes,
        Err(e) => {
            tracing::warn!("Failed to serialize item NBT: {}", e);
            Vec::new()
        }
    }
}

/// Get the Bedrock block runtime ID for a block item
///
/// Block items in Bedrock need a block_runtime_id for proper placement.
/// This looks up the corresponding block state from the block registry.
fn get_block_runtime_id_for_item(
    session: &GeyserSession,
    item: &GeyserItemStack,
    mapping: &ItemMapping,
) -> i32 {
    use crate::registry::BlockRegistries;

    // Get the block state ID from item components if available
    // Some items store their block state (e.g., different wood types)
    let block_state_id = if let Some(components) = item.components() {
        components.block_state_id.unwrap_or(mapping.default_block_state_id)
    } else {
        mapping.default_block_state_id
    };

    // Look up the Bedrock block runtime ID from the block registry
    if let Some(mappings) = BlockRegistries::get_mappings(session.protocol_version()) {
        mappings.get_bedrock_block_id(block_state_id)
    } else if let Some(mappings) = BlockRegistries::get_default_mappings() {
        mappings.get_bedrock_block_id(block_state_id)
    } else {
        // Fallback: use 0 (air) if registry not loaded
        0
    }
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
