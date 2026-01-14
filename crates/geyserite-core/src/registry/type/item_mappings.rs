//! Item mappings collection
//!
//! Ported from: org/geysermc/geyser/registry/type/ItemMappings.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/type/ItemMappings.java

use super::{ItemDefinition, ItemMapping};
use std::collections::HashMap;
use std::sync::Arc;

// Placeholder types - TODO: Port these from their respective modules
pub type GeyserItemStack = i32; // Placeholder
pub type ItemStack = i32; // Placeholder
pub type ItemData = i32; // Placeholder
pub type CreativeItemGroup = String; // Placeholder
pub type CreativeItemData = String; // Placeholder
pub type StoredItemMappings = HashMap<String, String>; // Placeholder
pub type CustomBlockData = String; // Placeholder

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

    /// Items that only exist in Java Edition
    java_only_items: Vec<String>, // Using String identifier as placeholder

    /// Bucket item definitions
    buckets: Vec<ItemDefinition>,

    /// Boat item definitions
    boats: Vec<ItemDefinition>,

    /// Custom ID mappings
    custom_id_mappings: HashMap<i32, String>,

    /// Custom block item definitions
    custom_block_item_definitions: HashMap<String, ItemDefinition>,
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
        java_only_items: Vec<String>,
        buckets: Vec<ItemDefinition>,
        boats: Vec<ItemDefinition>,
        custom_id_mappings: HashMap<i32, String>,
        custom_block_item_definitions: HashMap<String, ItemDefinition>,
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
        }
    }

    /// Gets an ItemMapping from a Geyser item stack
    pub fn get_mapping_from_stack(&self, _item_stack: GeyserItemStack) -> Arc<ItemMapping> {
        // TODO: Extract Java ID from GeyserItemStack
        self.get_mapping(0)
    }

    /// Gets an ItemMapping from a Java Edition item stack
    pub fn get_mapping_from_java_stack(&self, _item_stack: ItemStack) -> Arc<ItemMapping> {
        // TODO: Extract ID from ItemStack
        self.get_mapping(0)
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
            if mapping.java_item().identifier == java_identifier {
                let result = Some(mapping.clone());
                self.cached_java_mappings.insert(java_identifier.to_string(), result.clone());
                return result;
            }
        }

        self.cached_java_mappings.insert(java_identifier.to_string(), None);
        None
    }

    /// Gets an ItemMapping from Bedrock ItemData
    pub fn get_mapping_from_item_data(&self, _data: ItemData) -> Arc<ItemMapping> {
        // TODO: Implement complete lookup logic from ItemData
        // - Check for AIR
        // - Check for lodestone compass
        // - Check light blocks
        // - Search through items matching definition, block definition, and damage
        // - Filter out java-only items
        tracing::debug!("Getting mapping from ItemData (not fully implemented)");
        ItemMapping::air()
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
    pub fn java_only_items(&self) -> &[String] {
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
}

/// Builder for ItemMappings
pub struct ItemMappingsBuilder {
    items: Vec<Arc<ItemMapping>>,
    lodestone_compass: Option<Arc<ItemMapping>>,
    light_blocks: HashMap<i32, Arc<ItemMapping>>,
    creative_item_groups: Vec<CreativeItemGroup>,
    creative_items: Vec<CreativeItemData>,
    item_definitions: HashMap<i32, ItemDefinition>,
    stored_items: StoredItemMappings,
    java_only_items: Vec<String>,
    buckets: Vec<ItemDefinition>,
    boats: Vec<ItemDefinition>,
    custom_id_mappings: HashMap<i32, String>,
    custom_block_item_definitions: HashMap<String, ItemDefinition>,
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
            stored_items: HashMap::new(),
            java_only_items: Vec::new(),
            buckets: Vec::new(),
            boats: Vec::new(),
            custom_id_mappings: HashMap::new(),
            custom_block_item_definitions: HashMap::new(),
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

    pub fn build(self) -> Result<ItemMappings, String> {
        Ok(ItemMappings::new(
            self.items,
            self.lodestone_compass.ok_or("lodestone_compass required")?,
            self.light_blocks,
            self.creative_item_groups,
            self.creative_items,
            self.item_definitions,
            self.stored_items,
            self.java_only_items,
            self.buckets,
            self.boats,
            self.custom_id_mappings,
            self.custom_block_item_definitions,
        ))
    }
}

impl Default for ItemMappingsBuilder {
    fn default() -> Self {
        Self::new()
    }
}
