//! Item registry populator
//!
//! Ported from: org/geysermc/geyser/registry/populator/ItemRegistryPopulator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/populator/ItemRegistryPopulator.java
//!
//! Loads item mappings from JSON resources and creates the bidirectional
//! Java <-> Bedrock item mapping tables.

use std::collections::HashMap;
use indexmap::IndexMap;
use crate::registry::types::ItemMapping;
use crate::translator::item::ItemMappings;
use serde::Deserialize;

/// Bedrock runtime item state from JSON
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BedrockItemState {
    /// Item name (e.g., "minecraft:stone")
    pub name: String,
    /// Bedrock runtime ID
    pub id: i32,
    /// Version
    #[serde(default)]
    pub version: i32,
    /// Whether this uses component-based items
    #[serde(default)]
    pub component_based: bool,
}

/// Java item entry from items.json
///
/// Maps a Java item identifier to its Bedrock equivalent.
/// Note: JSON uses mixed case - snake_case for bedrock_identifier/bedrock_data,
/// camelCase for firstBlockRuntimeId/lastBlockRuntimeId
#[derive(Debug, Clone, Deserialize)]
pub struct JavaItemEntry {
    /// Bedrock item identifier (e.g., "minecraft:stone")
    pub bedrock_identifier: String,
    /// Bedrock data/damage value (for old-style data values)
    #[serde(default)]
    pub bedrock_data: i32,
    /// First block runtime ID (for block items)
    #[serde(rename = "firstBlockRuntimeId")]
    #[serde(default)]
    pub first_block_runtime_id: i32,
    /// Last block runtime ID (for block items with multiple states)
    #[serde(rename = "lastBlockRuntimeId")]
    #[serde(default)]
    pub last_block_runtime_id: i32,
    /// Stack size (if non-standard)
    #[serde(rename = "stackSize")]
    #[serde(default)]
    pub stack_size: Option<i32>,
    /// Tool type (for tool items)
    #[serde(rename = "toolType")]
    #[serde(default)]
    pub tool_type: Option<String>,
    /// Tool tier (for tool items)
    #[serde(rename = "toolTier")]
    #[serde(default)]
    pub tool_tier: Option<String>,
    /// Is this item block (if not set, determined by runtime IDs)
    #[serde(rename = "isBlock")]
    #[serde(default)]
    pub is_block: Option<bool>,
}

/// Item mappings builder
pub struct ItemMappingsBuilder {
    /// Bedrock item states
    bedrock_states: Vec<BedrockItemState>,
    /// Bedrock name to runtime ID
    bedrock_name_to_id: HashMap<String, i32>,
    /// Java item entries from items.json (java identifier -> entry)
    /// Uses IndexMap to preserve JSON key insertion order, which defines the java_id assignments
    java_items: IndexMap<String, JavaItemEntry>,
}

impl ItemMappingsBuilder {
    /// Create a new item mappings builder
    pub fn new() -> Self {
        Self {
            bedrock_states: Vec::new(),
            bedrock_name_to_id: HashMap::new(),
            java_items: IndexMap::new(),
        }
    }

    /// Load Bedrock item states from JSON
    pub fn load_bedrock_states(&mut self, json: &str) -> Result<(), String> {
        let states: Vec<BedrockItemState> = serde_json::from_str(json)
            .map_err(|e| format!("Failed to parse item states JSON: {}", e))?;

        for state in &states {
            self.bedrock_name_to_id.insert(state.name.clone(), state.id);
        }
        self.bedrock_states = states;

        tracing::info!("Loaded {} Bedrock item states", self.bedrock_states.len());
        Ok(())
    }

    /// Load Java item mappings from JSON
    ///
    /// The items.json file maps Java item identifiers to their Bedrock equivalents.
    pub fn load_java_items(&mut self, json: &str) -> Result<(), String> {
        let items: IndexMap<String, JavaItemEntry> = serde_json::from_str(json)
            .map_err(|e| format!("Failed to parse items.json: {}", e))?;

        self.java_items = items;
        tracing::info!("Loaded {} Java item mappings", self.java_items.len());
        Ok(())
    }

    /// Build item mappings from loaded data
    ///
    /// Uses items.json for proper Java->Bedrock mappings. Falls back to
    /// identity mapping (same identifier) if items.json wasn't loaded.
    pub fn build(&self) -> ItemMappings {
        let mut mappings = ItemMappings::new();

        // If we have Java items loaded from items.json, use those
        if !self.java_items.is_empty() {
            let mut java_id = 0;
            for (java_identifier, entry) in &self.java_items {
                // Get Bedrock runtime ID from the bedrock_identifier
                let bedrock_id = self.bedrock_name_to_id
                    .get(&entry.bedrock_identifier)
                    .copied()
                    .unwrap_or(0); // Air as fallback

                // Determine if this is a block item
                let is_block = entry.is_block.unwrap_or(entry.first_block_runtime_id > 0);

                // Get stack size - use entry value or calculate from identifier
                let stack_size = entry.stack_size.unwrap_or_else(|| get_stack_size(java_identifier));

                let mapping = ItemMapping {
                    java_id,
                    bedrock_runtime_id: bedrock_id,
                    bedrock_identifier: entry.bedrock_identifier.clone(),
                    java_identifier: java_identifier.clone(),
                    stack_size,
                    is_block,
                    default_block_state_id: entry.first_block_runtime_id,
                };

                mappings.add(mapping);
                java_id += 1;
            }

            tracing::info!("Built {} item mappings from items.json", self.java_items.len());
        } else {
            // Fallback to common items list
            for (java_id, java_identifier) in COMMON_JAVA_ITEMS.iter().enumerate() {
                let bedrock_id = self.bedrock_name_to_id
                    .get(*java_identifier)
                    .copied()
                    .unwrap_or(0); // Air as fallback

                let mapping = ItemMapping {
                    java_id: java_id as i32,
                    bedrock_runtime_id: bedrock_id,
                    bedrock_identifier: java_identifier.to_string(),
                    java_identifier: java_identifier.to_string(),
                    stack_size: get_stack_size(java_identifier),
                    is_block: is_block_item(java_identifier),
                    default_block_state_id: 0,
                };

                mappings.add(mapping);
            }

            tracing::info!("Built {} item mappings from fallback list", COMMON_JAVA_ITEMS.len());
        }

        mappings
    }

    /// Get Bedrock runtime ID for an item name
    pub fn get_bedrock_id(&self, name: &str) -> Option<i32> {
        self.bedrock_name_to_id.get(name).copied()
    }
}

impl Default for ItemMappingsBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// Get stack size for an item
fn get_stack_size(identifier: &str) -> i32 {
    match identifier {
        // Unstackable items
        s if s.contains("sword") || s.contains("axe") || s.contains("pickaxe")
            || s.contains("shovel") || s.contains("hoe") => 1,
        s if s.contains("armor") || s.contains("helmet") || s.contains("chestplate")
            || s.contains("leggings") || s.contains("boots") => 1,
        "minecraft:bow" | "minecraft:crossbow" | "minecraft:trident" => 1,
        "minecraft:shield" | "minecraft:elytra" => 1,
        "minecraft:fishing_rod" | "minecraft:carrot_on_a_stick" => 1,
        "minecraft:shears" | "minecraft:flint_and_steel" => 1,

        // Stack to 16
        s if s.contains("egg") && !s.contains("spawn") => 16,
        "minecraft:snowball" | "minecraft:ender_pearl" => 16,
        "minecraft:bucket" | "minecraft:water_bucket" | "minecraft:lava_bucket" => 1,

        // Default stack size
        _ => 64,
    }
}

/// Check if an item is a block item
fn is_block_item(identifier: &str) -> bool {
    // Common block items - this is a simplified check
    // A full implementation would check against block registry
    matches!(identifier,
        s if s.contains("stone") || s.contains("dirt") || s.contains("grass")
            || s.contains("sand") || s.contains("gravel") || s.contains("log")
            || s.contains("planks") || s.contains("leaves") || s.contains("glass")
            || s.contains("brick") || s.contains("wool") || s.contains("concrete")
            || s.contains("terracotta") || s.contains("ore") || s.contains("block")
    )
}

/// Common Java items fallback list
///
/// This is only used if items.json cannot be loaded. The primary path
/// loads all items from resources/mappings/items.json which maps Java
/// identifiers to Bedrock equivalents.
static COMMON_JAVA_ITEMS: &[&str] = &[
    "minecraft:air",
    "minecraft:stone",
    "minecraft:granite",
    "minecraft:polished_granite",
    "minecraft:diorite",
    "minecraft:polished_diorite",
    "minecraft:andesite",
    "minecraft:polished_andesite",
    "minecraft:grass_block",
    "minecraft:dirt",
    "minecraft:coarse_dirt",
    "minecraft:podzol",
    "minecraft:cobblestone",
    "minecraft:oak_planks",
    "minecraft:spruce_planks",
    "minecraft:birch_planks",
    "minecraft:jungle_planks",
    "minecraft:acacia_planks",
    "minecraft:dark_oak_planks",
    "minecraft:oak_log",
    "minecraft:spruce_log",
    "minecraft:birch_log",
    "minecraft:jungle_log",
    "minecraft:acacia_log",
    "minecraft:dark_oak_log",
    "minecraft:oak_leaves",
    "minecraft:spruce_leaves",
    "minecraft:birch_leaves",
    "minecraft:jungle_leaves",
    "minecraft:acacia_leaves",
    "minecraft:dark_oak_leaves",
    "minecraft:glass",
    "minecraft:sand",
    "minecraft:red_sand",
    "minecraft:gravel",
    "minecraft:gold_ore",
    "minecraft:iron_ore",
    "minecraft:coal_ore",
    "minecraft:diamond_ore",
    "minecraft:redstone_ore",
    "minecraft:lapis_ore",
    "minecraft:emerald_ore",
    "minecraft:gold_block",
    "minecraft:iron_block",
    "minecraft:coal_block",
    "minecraft:diamond_block",
    "minecraft:redstone_block",
    "minecraft:lapis_block",
    "minecraft:emerald_block",
    "minecraft:netherite_block",
    "minecraft:crafting_table",
    "minecraft:furnace",
    "minecraft:chest",
    "minecraft:ender_chest",
    "minecraft:anvil",
    "minecraft:enchanting_table",
    "minecraft:brewing_stand",
    "minecraft:beacon",
    "minecraft:torch",
    "minecraft:lantern",
    "minecraft:ladder",
    "minecraft:rail",
    "minecraft:powered_rail",
    "minecraft:detector_rail",
    "minecraft:activator_rail",
    "minecraft:tnt",
    "minecraft:obsidian",
    "minecraft:crying_obsidian",
    "minecraft:bedrock",
    "minecraft:netherrack",
    "minecraft:soul_sand",
    "minecraft:soul_soil",
    "minecraft:glowstone",
    "minecraft:end_stone",
    "minecraft:dragon_egg",
    // Tools
    "minecraft:wooden_sword",
    "minecraft:stone_sword",
    "minecraft:iron_sword",
    "minecraft:golden_sword",
    "minecraft:diamond_sword",
    "minecraft:netherite_sword",
    "minecraft:wooden_pickaxe",
    "minecraft:stone_pickaxe",
    "minecraft:iron_pickaxe",
    "minecraft:golden_pickaxe",
    "minecraft:diamond_pickaxe",
    "minecraft:netherite_pickaxe",
    "minecraft:wooden_axe",
    "minecraft:stone_axe",
    "minecraft:iron_axe",
    "minecraft:golden_axe",
    "minecraft:diamond_axe",
    "minecraft:netherite_axe",
    "minecraft:wooden_shovel",
    "minecraft:stone_shovel",
    "minecraft:iron_shovel",
    "minecraft:golden_shovel",
    "minecraft:diamond_shovel",
    "minecraft:netherite_shovel",
    "minecraft:wooden_hoe",
    "minecraft:stone_hoe",
    "minecraft:iron_hoe",
    "minecraft:golden_hoe",
    "minecraft:diamond_hoe",
    "minecraft:netherite_hoe",
    "minecraft:bow",
    "minecraft:crossbow",
    "minecraft:arrow",
    "minecraft:spectral_arrow",
    "minecraft:shield",
    "minecraft:trident",
    "minecraft:fishing_rod",
    "minecraft:flint_and_steel",
    "minecraft:shears",
    // Armor
    "minecraft:leather_helmet",
    "minecraft:leather_chestplate",
    "minecraft:leather_leggings",
    "minecraft:leather_boots",
    "minecraft:chainmail_helmet",
    "minecraft:chainmail_chestplate",
    "minecraft:chainmail_leggings",
    "minecraft:chainmail_boots",
    "minecraft:iron_helmet",
    "minecraft:iron_chestplate",
    "minecraft:iron_leggings",
    "minecraft:iron_boots",
    "minecraft:golden_helmet",
    "minecraft:golden_chestplate",
    "minecraft:golden_leggings",
    "minecraft:golden_boots",
    "minecraft:diamond_helmet",
    "minecraft:diamond_chestplate",
    "minecraft:diamond_leggings",
    "minecraft:diamond_boots",
    "minecraft:netherite_helmet",
    "minecraft:netherite_chestplate",
    "minecraft:netherite_leggings",
    "minecraft:netherite_boots",
    "minecraft:elytra",
    // Food
    "minecraft:apple",
    "minecraft:golden_apple",
    "minecraft:enchanted_golden_apple",
    "minecraft:bread",
    "minecraft:porkchop",
    "minecraft:cooked_porkchop",
    "minecraft:beef",
    "minecraft:cooked_beef",
    "minecraft:chicken",
    "minecraft:cooked_chicken",
    "minecraft:mutton",
    "minecraft:cooked_mutton",
    "minecraft:rabbit",
    "minecraft:cooked_rabbit",
    "minecraft:cod",
    "minecraft:cooked_cod",
    "minecraft:salmon",
    "minecraft:cooked_salmon",
    "minecraft:carrot",
    "minecraft:golden_carrot",
    "minecraft:potato",
    "minecraft:baked_potato",
    "minecraft:beetroot",
    "minecraft:melon_slice",
    "minecraft:pumpkin_pie",
    "minecraft:cookie",
    "minecraft:cake",
    // Materials
    "minecraft:coal",
    "minecraft:charcoal",
    "minecraft:diamond",
    "minecraft:emerald",
    "minecraft:gold_ingot",
    "minecraft:iron_ingot",
    "minecraft:netherite_ingot",
    "minecraft:netherite_scrap",
    "minecraft:copper_ingot",
    "minecraft:raw_iron",
    "minecraft:raw_gold",
    "minecraft:raw_copper",
    "minecraft:lapis_lazuli",
    "minecraft:redstone",
    "minecraft:glowstone_dust",
    "minecraft:flint",
    "minecraft:stick",
    "minecraft:bone",
    "minecraft:bone_meal",
    "minecraft:string",
    "minecraft:leather",
    "minecraft:feather",
    "minecraft:paper",
    "minecraft:book",
    "minecraft:slime_ball",
    "minecraft:ender_pearl",
    "minecraft:blaze_rod",
    "minecraft:blaze_powder",
    "minecraft:nether_star",
    "minecraft:ghast_tear",
    "minecraft:gunpowder",
    // Buckets
    "minecraft:bucket",
    "minecraft:water_bucket",
    "minecraft:lava_bucket",
    "minecraft:milk_bucket",
    // Misc
    "minecraft:egg",
    "minecraft:snowball",
    "minecraft:experience_bottle",
    "minecraft:firework_rocket",
    "minecraft:compass",
    "minecraft:clock",
    "minecraft:map",
    "minecraft:filled_map",
    "minecraft:name_tag",
    "minecraft:lead",
    "minecraft:saddle",
    "minecraft:totem_of_undying",
];

// Static storage for item definitions
use std::sync::OnceLock;

/// Pre-loaded Bedrock item definitions for ItemComponentPacket
static BEDROCK_ITEM_DEFINITIONS: OnceLock<Vec<BedrockItemState>> = OnceLock::new();

/// Get all Bedrock item definitions for ItemComponentPacket
///
/// For v776+, item definitions must be sent via ItemComponentPacket.
/// This returns all vanilla Bedrock items with their runtime IDs.
pub fn get_bedrock_item_definitions() -> &'static [BedrockItemState] {
    BEDROCK_ITEM_DEFINITIONS.get_or_init(|| {
        let runtime_states_json = include_str!("../../../../../resources/mappings/runtime_item_states.json");
        match serde_json::from_str::<Vec<BedrockItemState>>(runtime_states_json) {
            Ok(states) => {
                tracing::info!("Loaded {} Bedrock item definitions for ItemComponentPacket", states.len());
                states
            }
            Err(e) => {
                tracing::error!("Failed to parse runtime_item_states.json: {}", e);
                Vec::new()
            }
        }
    })
}

/// Populate item mappings from resources
///
/// Architectural note: Java's `ItemRegistryPopulator` maintains a `PaletteVersion`
/// fallback chain (one item-state table per supported Bedrock protocol range, e.g.
/// 1_21_120/v859, 1_21_130/v898, 1_26_0/v924) so older clients still connecting on
/// a lower protocol version get item runtime IDs matching what they actually
/// negotiated. This port simplifies that to a single unified table
/// (`resources/mappings/runtime_item_states.json`, currently the 1_26_0/v924
/// content) used for every session regardless of negotiated Bedrock protocol
/// version. This correctly covers clients on the latest version (matches Java's
/// `PaletteVersion("1_26_0", Bedrock_v924...)` entry, which itself just reuses the
/// 1.21.130 table unchanged), but is a pre-existing gap for older-protocol clients
/// falling back through `SUPPORTED_PROTOCOLS` in `network/protocol.rs` - not
/// introduced by any specific commit, worth a wider look if that fallback path is
/// ever exercised in practice.
pub fn populate_item_mappings() -> Result<ItemMappings, String> {
    let mut builder = ItemMappingsBuilder::new();

    // Load Bedrock runtime item states (maps item names to runtime IDs)
    let runtime_states_json = include_str!("../../../../../resources/mappings/runtime_item_states.json");
    builder.load_bedrock_states(runtime_states_json)?;

    // Load Java item mappings (maps Java identifiers to Bedrock identifiers)
    let items_json = include_str!("../../../../../resources/mappings/items.json");
    builder.load_java_items(items_json)?;

    Ok(builder.build())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stack_sizes() {
        assert_eq!(get_stack_size("minecraft:diamond_sword"), 1);
        assert_eq!(get_stack_size("minecraft:stone"), 64);
        assert_eq!(get_stack_size("minecraft:egg"), 16);
        assert_eq!(get_stack_size("minecraft:bucket"), 1);
    }

    #[test]
    fn test_is_block_item() {
        assert!(is_block_item("minecraft:stone"));
        assert!(is_block_item("minecraft:dirt"));
        assert!(!is_block_item("minecraft:diamond_sword"));
    }

    #[test]
    fn test_populate_item_mappings() {
        let mappings = populate_item_mappings().expect("Failed to populate item mappings");

        // Try to find some common items
        let stone = mappings.get_by_identifier("minecraft:stone");
        assert!(stone.is_some(), "Stone should be in item mappings");
        if let Some(stone) = stone {
            println!("Stone: java_id={}, bedrock_id={}", stone.java_id, stone.bedrock_runtime_id);
        }

        let diamond = mappings.get_by_identifier("minecraft:diamond");
        assert!(diamond.is_some(), "Diamond should be in item mappings");
        if let Some(diamond) = diamond {
            println!("Diamond: java_id={}, bedrock_id={}", diamond.java_id, diamond.bedrock_runtime_id);
        }

        let sword = mappings.get_by_identifier("minecraft:diamond_sword");
        assert!(sword.is_some(), "Diamond sword should be in item mappings");
        if let Some(sword) = sword {
            println!("Diamond sword: java_id={}, bedrock_id={}", sword.java_id, sword.bedrock_runtime_id);
        }

        // Verify dirt is at java_id=28 (critical: this must match the Java protocol's ID assignment)
        let dirt = mappings.get_by_identifier("minecraft:dirt");
        assert!(dirt.is_some(), "Dirt should be in item mappings");
        let dirt = dirt.unwrap();
        assert_eq!(dirt.java_id, 28, "Dirt must be java_id=28 to match Java protocol");
        assert!(dirt.bedrock_runtime_id > 0, "Dirt must have a valid bedrock_runtime_id");
        println!("Dirt: java_id={}, bedrock_id={}", dirt.java_id, dirt.bedrock_runtime_id);

        // Verify lookup by java_id works
        let by_id = mappings.get_mapping(28);
        assert!(by_id.is_some(), "get_mapping(28) should return dirt");
        assert_eq!(by_id.unwrap().java_identifier, "minecraft:dirt");

        println!("Item mappings populated successfully");
    }
}
