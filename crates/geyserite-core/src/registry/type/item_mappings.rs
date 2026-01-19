//! Item mappings collection
//!
//! Ported from: org/geysermc/geyser/registry/type/ItemMappings.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/type/ItemMappings.java
//!
//! Updated in upstream e7bb76d22 to fix item data -> item mapping lookup
//! by adding zero_block_definition_runtime_id and is_valid_block_item.

use super::{BlockDefinition, ItemDefinition, ItemMapping};
use crate::inventory::item::StoredItemMappings;
use crate::inventory::GeyserItemStack;
use bedrock_protocol_rs::packet::{CreativeItemData, CreativeItemGroup};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Bedrock ItemData representing an item in an inventory slot
/// Ported from: org.cloudburstmc.protocol.bedrock.data.inventory.ItemData
#[derive(Debug, Clone)]
pub struct ItemData {
    /// The item definition (runtime ID and identifier)
    pub definition: Option<ItemDefinition>,
    /// The damage/metadata value
    pub damage: i32,
    /// The block definition if this item is a block
    pub block_definition: Option<BlockDefinition>,
    /// Stack count
    pub count: i32,
}

impl ItemData {
    /// Create an empty/air item
    pub fn empty() -> Self {
        Self {
            definition: None,
            damage: 0,
            block_definition: None,
            count: 0,
        }
    }

    /// Check if this item is air/empty
    pub fn is_empty(&self) -> bool {
        self.definition.is_none() || self.count == 0
    }

    /// Get the definition
    pub fn definition(&self) -> Option<&ItemDefinition> {
        self.definition.as_ref()
    }

    /// Get the block definition
    pub fn block_definition(&self) -> Option<&BlockDefinition> {
        self.block_definition.as_ref()
    }

    /// Get the damage value
    pub fn damage(&self) -> i32 {
        self.damage
    }
}

/// Collection of all item mappings between Java and Bedrock
pub struct ItemMappings {
    /// Cache for Java identifier lookups (WeakHashMap in Java)
    cached_java_mappings: HashMap<String, Option<Arc<ItemMapping>>>,

    /// Array of all item mappings indexed by Java item ID
    items: Vec<Arc<ItemMapping>>,

    /// Lodestone compass - unique item that exists in Bedrock but not Java
    lodestone_compass: Arc<ItemMapping>,

    /// Light block items by runtime ID
    light_blocks: HashMap<i32, Arc<ItemMapping>>,

    /// Creative inventory groups
    creative_item_groups: Vec<CreativeItemGroup>,

    /// Creative inventory items
    creative_items: Vec<CreativeItemData>,

    /// Bedrock item definitions by runtime ID
    item_definitions: HashMap<i32, ItemDefinition>,

    /// Stored item mappings
    stored_items: StoredItemMappings,

    /// Items that only exist in Java Edition (set of item identifiers for fast lookup)
    java_only_items: HashSet<String>,

    /// Bucket item definitions
    buckets: Vec<ItemDefinition>,

    /// Boat item definitions
    boats: Vec<ItemDefinition>,

    /// Custom ID mappings
    custom_id_mappings: HashMap<i32, String>,

    /// Custom block item definitions
    custom_block_item_definitions: HashMap<String, ItemDefinition>,

    /// Item definition runtime IDs for blocks with block definition runtime ID of 0
    ///
    /// Added in upstream e7bb76d22 to fix item data -> item mapping lookup.
    /// Bedrock sends block definitions with runtime ID 0 that aren't air (e.g., cyan terracotta
    /// in 1.21.110). This array stores the item definition runtime IDs for those blocks.
    zero_block_definition_runtime_id: Vec<i32>,
}

impl ItemMappings {
    /// Creates a new ItemMappings collection
    pub fn new(
        items: Vec<Arc<ItemMapping>>,
        lodestone_compass: Arc<ItemMapping>,
        light_blocks: HashMap<i32, Arc<ItemMapping>>,
        creative_item_groups: Vec<CreativeItemGroup>,
        creative_items: Vec<CreativeItemData>,
        item_definitions: HashMap<i32, ItemDefinition>,
        stored_items: StoredItemMappings,
        java_only_items: HashSet<String>,
        buckets: Vec<ItemDefinition>,
        boats: Vec<ItemDefinition>,
        custom_id_mappings: HashMap<i32, String>,
        custom_block_item_definitions: HashMap<String, ItemDefinition>,
        zero_block_definition_runtime_id: Vec<i32>,
    ) -> Self {
        Self {
            cached_java_mappings: HashMap::new(),
            items,
            lodestone_compass,
            light_blocks,
            creative_item_groups,
            creative_items,
            item_definitions,
            stored_items,
            java_only_items,
            buckets,
            boats,
            custom_id_mappings,
            custom_block_item_definitions,
            zero_block_definition_runtime_id,
        }
    }

    /// Gets an ItemMapping from a Geyser item stack
    pub fn get_mapping_from_stack(&self, item_stack: &GeyserItemStack) -> Arc<ItemMapping> {
        self.get_mapping(item_stack.java_id())
    }

    /// Gets an ItemMapping from a Java Edition item ID
    pub fn get_mapping(&self, java_id: i32) -> Arc<ItemMapping> {
        if java_id >= 0 && (java_id as usize) < self.items.len() {
            self.items[java_id as usize].clone()
        } else {
            ItemMapping::air()
        }
    }

    /// Gets an ItemMapping from a Java Edition identifier string
    pub fn get_mapping_by_identifier(&mut self, java_identifier: &str) -> Option<Arc<ItemMapping>> {
        // Check cache first
        if let Some(cached) = self.cached_java_mappings.get(java_identifier) {
            return cached.clone();
        }

        // Search through all mappings
        for mapping in &self.items {
            if mapping.java_item().java_identifier() == java_identifier {
                let result = Some(mapping.clone());
                self.cached_java_mappings
                    .insert(java_identifier.to_string(), result.clone());
                return result;
            }
        }

        self.cached_java_mappings
            .insert(java_identifier.to_string(), None);
        None
    }

    /// Gets an ItemMapping from Bedrock ItemData
    ///
    /// Ported from: org/geysermc/geyser/registry/type/ItemMappings.java#getMapping(ItemData)
    pub fn get_mapping_from_item_data(&self, data: &ItemData) -> Arc<ItemMapping> {
        // Check for AIR/empty
        let Some(definition) = data.definition() else {
            return ItemMapping::air();
        };

        // Check for lodestone compass (special Bedrock-only item)
        if definition.runtime_id == self.lodestone_compass.bedrock_definition().runtime_id {
            return self.lodestone_compass.clone();
        }

        // Check for light blocks
        if let Some(light_block) = self.light_blocks.get(&definition.runtime_id) {
            return light_block.clone();
        }

        let is_block = self.is_valid_block_item(data);
        let has_damage = data.damage() != 0;

        // Search through all mappings for a match
        for mapping in &self.items {
            if mapping.bedrock_definition().runtime_id == definition.runtime_id {
                if is_block && !has_damage {
                    // For block items without damage, check block definition matches
                    // Pre-1.16.220 will not use block runtime IDs, so we only check if both exist
                    match (
                        data.block_definition(),
                        mapping.bedrock_block_definition(),
                    ) {
                        (Some(data_block), Some(mapping_block)) => {
                            if data_block.runtime_id != mapping_block.runtime_id {
                                continue;
                            }
                        }
                        (None, Some(_)) | (Some(_), None) => {
                            // Block definition mismatch
                            continue;
                        }
                        (None, None) => {
                            // Both have no block definition, that's fine
                        }
                    }
                } else {
                    // For non-block items or items with damage, check damage value matches
                    let mapping_damage = mapping.bedrock_data();
                    let data_damage = data.damage();

                    // Check if damage matches, or if the item ignores damage
                    // (ignoreDamage is true for items like suspicious stew)
                    let damage_matches = mapping_damage == data_damage
                        || mapping.java_item().ignore_damage()
                        || mapping.java_item().java_identifier() == "minecraft:suspicious_stew";

                    if !damage_matches {
                        continue;
                    }
                }

                // Check that this item isn't a Java-only item
                // (From Bedrock item data, we shouldn't be getting one of these)
                if !self.java_only_items.contains(mapping.java_item().java_identifier()) {
                    return mapping.clone();
                }
            }
        }

        tracing::debug!("Missing mapping for bedrock item {:?}", data);
        ItemMapping::air()
    }

    /// Checks if an ItemData represents a valid block item
    ///
    /// Added in upstream e7bb76d22 to fix item data -> item mapping lookup.
    /// Returns true if the item has a valid block definition. Handles the edge case
    /// where block definitions with runtime ID 0 aren't air but another block
    /// (e.g., cyan terracotta in 1.21.110).
    pub fn is_valid_block_item(&self, item_data: &ItemData) -> bool {
        let Some(block_definition) = item_data.block_definition() else {
            return false;
        };

        if block_definition.runtime_id != 0 {
            return true;
        }

        // Bedrock sends "block definitions" that aren't actually any block.
        // Unlike Java, a block definition with runtime ID 0 is not air but
        // another block (e.g., cyan terracotta in 1.21.110).
        let Some(item_definition) = item_data.definition() else {
            return false;
        };

        for &other in &self.zero_block_definition_runtime_id {
            if item_definition.runtime_id == other {
                return true;
            }
        }

        false
    }

    /// Gets a Bedrock item definition by runtime ID
    pub fn get_definition(&self, bedrock_id: i32) -> Option<&ItemDefinition> {
        self.item_definitions.get(&bedrock_id)
    }

    /// Gets a Bedrock item definition by identifier
    pub fn get_definition_by_identifier(&self, bedrock_identifier: &str) -> Option<&ItemDefinition> {
        self.item_definitions
            .values()
            .find(|def| def.identifier == bedrock_identifier)
    }

    /// Checks if a definition is registered
    pub fn is_registered(&self, definition: &ItemDefinition) -> bool {
        self.get_definition(definition.runtime_id)
            .map(|d| d.runtime_id == definition.runtime_id)
            .unwrap_or(false)
    }

    /// Gets all items
    pub fn items(&self) -> &[Arc<ItemMapping>] {
        &self.items
    }

    /// Gets the lodestone compass mapping
    pub fn lodestone_compass(&self) -> &Arc<ItemMapping> {
        &self.lodestone_compass
    }

    /// Gets light block mappings
    pub fn light_blocks(&self) -> &HashMap<i32, Arc<ItemMapping>> {
        &self.light_blocks
    }

    /// Gets creative item groups
    pub fn creative_item_groups(&self) -> &[CreativeItemGroup] {
        &self.creative_item_groups
    }

    /// Gets creative items
    pub fn creative_items(&self) -> &[CreativeItemData] {
        &self.creative_items
    }

    /// Gets all item definitions
    pub fn item_definitions(&self) -> &HashMap<i32, ItemDefinition> {
        &self.item_definitions
    }

    /// Gets stored item mappings
    pub fn stored_items(&self) -> &StoredItemMappings {
        &self.stored_items
    }

    /// Gets Java-only items
    pub fn java_only_items(&self) -> &HashSet<String> {
        &self.java_only_items
    }

    /// Gets bucket definitions
    pub fn buckets(&self) -> &[ItemDefinition] {
        &self.buckets
    }

    /// Gets boat definitions
    pub fn boats(&self) -> &[ItemDefinition] {
        &self.boats
    }

    /// Gets custom ID mappings
    pub fn custom_id_mappings(&self) -> &HashMap<i32, String> {
        &self.custom_id_mappings
    }

    /// Gets custom block item definitions
    pub fn custom_block_item_definitions(&self) -> &HashMap<String, ItemDefinition> {
        &self.custom_block_item_definitions
    }

    /// Gets the item definition runtime IDs for blocks with block definition runtime ID of 0
    ///
    /// Added in upstream e7bb76d22 to fix item data -> item mapping lookup.
    pub fn zero_block_definition_runtime_id(&self) -> &[i32] {
        &self.zero_block_definition_runtime_id
    }
}

/// Builder for ItemMappings
pub struct ItemMappingsBuilder {
    items: Vec<Arc<ItemMapping>>,
    lodestone_compass: Option<Arc<ItemMapping>>,
    light_blocks: HashMap<i32, Arc<ItemMapping>>,
    creative_item_groups: Vec<CreativeItemGroup>,
    creative_items: Vec<CreativeItemData>,
    item_definitions: HashMap<i32, ItemDefinition>,
    stored_items: Option<StoredItemMappings>,
    java_only_items: HashSet<String>,
    buckets: Vec<ItemDefinition>,
    boats: Vec<ItemDefinition>,
    custom_id_mappings: HashMap<i32, String>,
    custom_block_item_definitions: HashMap<String, ItemDefinition>,
    zero_block_definition_runtime_id: Vec<i32>,
}

impl ItemMappingsBuilder {
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            lodestone_compass: None,
            light_blocks: HashMap::new(),
            creative_item_groups: Vec::new(),
            creative_items: Vec::new(),
            item_definitions: HashMap::new(),
            stored_items: None,
            java_only_items: HashSet::new(),
            buckets: Vec::new(),
            boats: Vec::new(),
            custom_id_mappings: HashMap::new(),
            custom_block_item_definitions: HashMap::new(),
            zero_block_definition_runtime_id: Vec::new(),
        }
    }

    pub fn items(mut self, items: Vec<Arc<ItemMapping>>) -> Self {
        self.items = items;
        self
    }

    pub fn lodestone_compass(mut self, compass: Arc<ItemMapping>) -> Self {
        self.lodestone_compass = Some(compass);
        self
    }

    pub fn light_blocks(mut self, blocks: HashMap<i32, Arc<ItemMapping>>) -> Self {
        self.light_blocks = blocks;
        self
    }

    pub fn item_definitions(mut self, definitions: HashMap<i32, ItemDefinition>) -> Self {
        self.item_definitions = definitions;
        self
    }

    pub fn stored_items(mut self, stored_items: StoredItemMappings) -> Self {
        self.stored_items = Some(stored_items);
        self
    }

    pub fn java_only_items(mut self, items: HashSet<String>) -> Self {
        self.java_only_items = items;
        self
    }

    pub fn creative_item_groups(mut self, groups: Vec<CreativeItemGroup>) -> Self {
        self.creative_item_groups = groups;
        self
    }

    pub fn creative_items(mut self, items: Vec<CreativeItemData>) -> Self {
        self.creative_items = items;
        self
    }

    pub fn buckets(mut self, buckets: Vec<ItemDefinition>) -> Self {
        self.buckets = buckets;
        self
    }

    pub fn boats(mut self, boats: Vec<ItemDefinition>) -> Self {
        self.boats = boats;
        self
    }

    pub fn custom_id_mappings(mut self, mappings: HashMap<i32, String>) -> Self {
        self.custom_id_mappings = mappings;
        self
    }

    pub fn custom_block_item_definitions(mut self, definitions: HashMap<String, ItemDefinition>) -> Self {
        self.custom_block_item_definitions = definitions;
        self
    }

    pub fn zero_block_definition_runtime_id(mut self, ids: Vec<i32>) -> Self {
        self.zero_block_definition_runtime_id = ids;
        self
    }

    pub fn build(self) -> Result<ItemMappings, String> {
        Ok(ItemMappings::new(
            self.items,
            self.lodestone_compass.ok_or("lodestone_compass required")?,
            self.light_blocks,
            self.creative_item_groups,
            self.creative_items,
            self.item_definitions,
            self.stored_items.ok_or("stored_items required")?,
            self.java_only_items,
            self.buckets,
            self.boats,
            self.custom_id_mappings,
            self.custom_block_item_definitions,
            self.zero_block_definition_runtime_id,
        ))
    }
}

impl Default for ItemMappingsBuilder {
    fn default() -> Self {
        Self::new()
    }
}
