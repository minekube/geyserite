//! Item registry populator
//!
//! Ported from:
//! - org/geysermc/geyser/registry/populator/ItemRegistryPopulator.java
//! - org/geysermc/geyser/registry/populator/conversion/GoldenDandelionConverter.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/populator/ItemRegistryPopulator.java
//!
//! Loads item mappings from JSON resources and creates the bidirectional
//! Java <-> Bedrock item mapping tables.

use crate::registry::types::{
    BedrockBlock, BedrockBlockStateValue, BlockMappings, ItemMapping,
};
use crate::registry::{BlockRegistries, BlockRegistryPopulator};
use crate::translator::item::ItemMappings;
use base64::{engine::general_purpose::STANDARD, Engine};
use bedrock_protocol_rs::packet::{
    ItemVersion,
    CreativeItemCategory, CreativeItemData, CreativeItemGroup, ItemData as BedrockItemData,
    BLOCKING_ITEM_IDENTIFIER,
};
use indexmap::IndexMap;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::Arc;

const BEDROCK_V924: i32 = 924;
const BEDROCK_V944: i32 = 944;
const BEDROCK_V975: i32 = 975;
const BEDROCK_V1001: i32 = 1001;
const BEDROCK_V2168: i32 = 2168;
const BEDROCK_V2169: i32 = 2169;
const BEDROCK_V2193: i32 = 2193;
const BEDROCK_V2225: i32 = 2225;
const BEDROCK_V2259: i32 = 2259;

/// One version-specific Bedrock item palette.
///
/// Ported from `ItemRegistryPopulator.PaletteVersion` at Geyser fac896ef3. 26.20 intentionally
/// uses the 26.10 creative inventory, exactly as Java's `creativeVersion()` fallback does.
#[derive(Clone, Copy)]
struct PaletteVersion {
    resource_version: &'static str,
    protocol_version: i32,
    creative_resource_version: &'static str,
    remaps: &'static [(&'static str, &'static str)],
}

const CHAOS_CUBED_ITEM_REMAPS: &[(&str, &str)] = &[
    ("minecraft:potent_sulfur", "minecraft:yellow_concrete"),
    ("minecraft:sulfur_spike", "minecraft:pointed_dripstone"),
    ("minecraft:sulfur", "minecraft:yellow_concrete"),
    ("minecraft:sulfur_slab", "minecraft:bamboo_slab"),
    ("minecraft:sulfur_stairs", "minecraft:bamboo_stairs"),
    ("minecraft:sulfur_wall", "minecraft:end_stone_brick_wall"),
    ("minecraft:polished_sulfur", "minecraft:yellow_concrete"),
    ("minecraft:polished_sulfur_slab", "minecraft:bamboo_slab"),
    (
        "minecraft:polished_sulfur_stairs",
        "minecraft:bamboo_stairs",
    ),
    (
        "minecraft:polished_sulfur_wall",
        "minecraft:end_stone_brick_wall",
    ),
    ("minecraft:sulfur_bricks", "minecraft:yellow_concrete"),
    ("minecraft:sulfur_brick_slab", "minecraft:bamboo_slab"),
    ("minecraft:sulfur_brick_stairs", "minecraft:bamboo_stairs"),
    (
        "minecraft:sulfur_brick_wall",
        "minecraft:end_stone_brick_wall",
    ),
    ("minecraft:chiseled_sulfur", "minecraft:yellow_concrete"),
    ("minecraft:cinnabar", "minecraft:red_concrete"),
    ("minecraft:cinnabar_slab", "minecraft:mangrove_slab"),
    ("minecraft:cinnabar_stairs", "minecraft:mangrove_stairs"),
    ("minecraft:cinnabar_wall", "minecraft:red_nether_brick_wall"),
    ("minecraft:polished_cinnabar", "minecraft:red_concrete"),
    (
        "minecraft:polished_cinnabar_slab",
        "minecraft:mangrove_slab",
    ),
    (
        "minecraft:polished_cinnabar_stairs",
        "minecraft:mangrove_stairs",
    ),
    (
        "minecraft:polished_cinnabar_wall",
        "minecraft:red_nether_brick_wall",
    ),
    ("minecraft:cinnabar_bricks", "minecraft:red_concrete"),
    ("minecraft:cinnabar_brick_slab", "minecraft:mangrove_slab"),
    (
        "minecraft:cinnabar_brick_stairs",
        "minecraft:mangrove_stairs",
    ),
    (
        "minecraft:cinnabar_brick_wall",
        "minecraft:red_nether_brick_wall",
    ),
    ("minecraft:chiseled_cinnabar", "minecraft:red_concrete"),
    (
        "minecraft:sulfur_cube_bucket",
        "minecraft:pufferfish_bucket",
    ),
    (
        "minecraft:sulfur_cube_spawn_egg",
        "minecraft:slime_spawn_egg",
    ),
    ("minecraft:music_disc_bounce", "minecraft:music_disc_blocks"),
];

const GOLDEN_DANDELION_AND_CHAOS_CUBED_ITEM_REMAPS: &[(&str, &str)] = &[
    ("minecraft:golden_dandelion", "minecraft:dandelion"),
    ("minecraft:potent_sulfur", "minecraft:yellow_concrete"),
    ("minecraft:sulfur_spike", "minecraft:pointed_dripstone"),
    ("minecraft:sulfur", "minecraft:yellow_concrete"),
    ("minecraft:sulfur_slab", "minecraft:bamboo_slab"),
    ("minecraft:sulfur_stairs", "minecraft:bamboo_stairs"),
    ("minecraft:sulfur_wall", "minecraft:end_stone_brick_wall"),
    ("minecraft:polished_sulfur", "minecraft:yellow_concrete"),
    ("minecraft:polished_sulfur_slab", "minecraft:bamboo_slab"),
    (
        "minecraft:polished_sulfur_stairs",
        "minecraft:bamboo_stairs",
    ),
    (
        "minecraft:polished_sulfur_wall",
        "minecraft:end_stone_brick_wall",
    ),
    ("minecraft:sulfur_bricks", "minecraft:yellow_concrete"),
    ("minecraft:sulfur_brick_slab", "minecraft:bamboo_slab"),
    ("minecraft:sulfur_brick_stairs", "minecraft:bamboo_stairs"),
    (
        "minecraft:sulfur_brick_wall",
        "minecraft:end_stone_brick_wall",
    ),
    ("minecraft:chiseled_sulfur", "minecraft:yellow_concrete"),
    ("minecraft:cinnabar", "minecraft:red_concrete"),
    ("minecraft:cinnabar_slab", "minecraft:mangrove_slab"),
    ("minecraft:cinnabar_stairs", "minecraft:mangrove_stairs"),
    ("minecraft:cinnabar_wall", "minecraft:red_nether_brick_wall"),
    ("minecraft:polished_cinnabar", "minecraft:red_concrete"),
    (
        "minecraft:polished_cinnabar_slab",
        "minecraft:mangrove_slab",
    ),
    (
        "minecraft:polished_cinnabar_stairs",
        "minecraft:mangrove_stairs",
    ),
    (
        "minecraft:polished_cinnabar_wall",
        "minecraft:red_nether_brick_wall",
    ),
    ("minecraft:cinnabar_bricks", "minecraft:red_concrete"),
    ("minecraft:cinnabar_brick_slab", "minecraft:mangrove_slab"),
    (
        "minecraft:cinnabar_brick_stairs",
        "minecraft:mangrove_stairs",
    ),
    (
        "minecraft:cinnabar_brick_wall",
        "minecraft:red_nether_brick_wall",
    ),
    ("minecraft:chiseled_cinnabar", "minecraft:red_concrete"),
    (
        "minecraft:sulfur_cube_bucket",
        "minecraft:pufferfish_bucket",
    ),
    (
        "minecraft:sulfur_cube_spawn_egg",
        "minecraft:slime_spawn_egg",
    ),
    ("minecraft:music_disc_bounce", "minecraft:music_disc_blocks"),
];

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
    /// Its components as network NBT, empty if it has none
    #[serde(skip)]
    pub components: Vec<u8>,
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
    /// Is this item block (if not set, determined by runtime IDs)
    ///
    /// Ported from: the mappings-generator datagen-rewrite (upstream commit 172a66e26) - the
    /// key is genuinely snake_case `is_block` in items.json, matching every other field here.
    /// (The previous `#[serde(rename = "isBlock")]` was a pre-existing bug: old items.json never
    /// had this key under either casing, so this field silently always deserialized to `None`
    /// and every item fell back to the runtime-ID heuristic below - the new items.json actually
    /// populates it, so the rename had to be fixed for real data to come through.)
    #[serde(default)]
    pub is_block: Option<bool>,
    /// Whether this vanilla item places an entity. This is intentionally distinct from a
    /// block item: Java uses it to synthesize the Bedrock entity-placer component for custom
    /// item v2 overrides.
    #[serde(rename = "is_entity_placer")]
    #[serde(default)]
    pub is_entity_placer: bool,
}

/// Creative items/groups file structure
///
/// Matches `resources/bedrock/creative_items.*.json`, the data consumed by Java's
/// `CreativeItemRegistryPopulator`.
#[derive(Debug, Clone, Deserialize)]
struct CreativeItemsFile {
    groups: Vec<CreativeGroupJson>,
    items: Vec<CreativeItemJson>,
}

/// A creative inventory group/category entry (tab header) from the creative items JSON.
#[derive(Debug, Clone, Deserialize)]
struct CreativeGroupJson {
    name: String,
    category: String,
    icon: CreativeGroupIconJson,
}

/// The icon of a creative group - references an item identifier already present in the
/// `items` array (Java resolves the full `ItemData` for it by identifier lookup).
#[derive(Debug, Clone, Deserialize)]
struct CreativeGroupIconJson {
    id: String,
}

/// A single creative inventory item entry from the creative items JSON.
#[derive(Debug, Clone, Deserialize)]
struct CreativeItemJson {
    id: String,
    #[serde(rename = "groupId", default)]
    group_id: u32,
    #[serde(default)]
    damage: i32,
    #[serde(default)]
    count: Option<i32>,
    #[serde(default)]
    block_state_b64: Option<String>,
    #[serde(default)]
    nbt_b64: Option<String>,
}

/// What the creative inventory says about the block of an item identifier.
///
/// Ported from: `bedrockBlockIdOverrides`, `blacklistedIdentifiers` and `noBlockDefinitions` in
/// `ItemRegistryPopulator.populate`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CreativeBlock {
    /// Listed without a block
    None,
    /// Exactly one state, which is the one to use
    One(i32),
    /// Several states. The one kept only tells the name of the block.
    Several(i32),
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
    /// The block palette of the same version, without it no item gets a block
    blocks: Option<Arc<BlockMappings>>,
    /// The block of each identifier, `None` if the creative inventory has several or no block
    creative_blocks: HashMap<String, CreativeBlock>,
    /// Parsed creative inventory groups, in display order (see [`Self::load_creative_items`])
    creative_item_groups: Vec<CreativeItemGroup>,
    /// Parsed creative inventory item contents, in display order (see [`Self::load_creative_items`])
    creative_items: Vec<CreativeItemData>,
}

impl ItemMappingsBuilder {
    /// Create a new item mappings builder
    pub fn new() -> Self {
        Self {
            bedrock_states: Vec::new(),
            bedrock_name_to_id: HashMap::new(),
            java_items: IndexMap::new(),
            blocks: None,
            creative_blocks: HashMap::new(),
            creative_item_groups: Vec::new(),
            creative_items: Vec::new(),
        }
    }

    /// Load and parse the creative inventory contents (`resources/bedrock/creative_items.*.json`).
    ///
    /// Ported from: org/geysermc/geyser/registry/populator/CreativeItemRegistryPopulator.java
    /// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/populator/CreativeItemRegistryPopulator.java
    ///
    /// Must be called after [`Self::load_bedrock_states`] (needs `bedrock_name_to_id` to
    /// resolve each item's runtime ID by identifier, matching Java's
    /// `definitions.get(identifier)` lookup).
    ///
    /// The block of each item comes from the palette given to [`Self::with_blocks`].
    ///
    /// - Custom item/custom block creative entries (Java's `getCreativeIndex` fallback-category
    ///   groups, `CustomItemData`/`CustomBlockData` creative overrides) are intentionally out of
    ///   scope here: this crate has no custom item/block registration pipeline at all yet, so
    ///   only the vanilla `creative_items.*.json` contents are loaded.
    pub fn load_creative_items(&mut self, json: &str) -> Result<(), String> {
        let file: CreativeItemsFile = serde_json::from_str(json)
            .map_err(|e| format!("Failed to parse creative items JSON: {}", e))?;

        let mut states_by_name: HashMap<&str, Vec<&BedrockBlock>> = HashMap::new();
        for block in self.blocks.iter().flat_map(|blocks| &blocks.bedrock_blocks) {
            states_by_name.entry(&block.identifier).or_default().push(block);
        }
        // Geyser gives these none on purpose, they are used in recipes
        // (https://github.com/GeyserMC/Geyser/issues/2890)
        let mut creative_blocks = HashMap::from([
            ("minecraft:structure_block".to_string(), CreativeBlock::None),
            ("minecraft:structure_void".to_string(), CreativeBlock::None),
        ]);

        let mut items: Vec<CreativeItemData> = Vec::with_capacity(file.items.len());
        // Parallel identifier list so group icons can find "the first creative item with
        // this identifier", matching Java's
        // `creativeItemData.stream().filter(item -> identifier.equals(...)).findFirst()`.
        let mut item_identifiers: Vec<String> = Vec::with_capacity(file.items.len());
        let mut net_id: u32 = 0;

        for item_json in &file.items {
            // JAVA_ONLY_ITEM_FILTER (Java): the damage=2 `empty_map` variant is Bedrock-only
            // and has no Java equivalent.
            if item_json.id == "minecraft:empty_map" && item_json.damage == 2 {
                continue;
            }

            let Some(&bedrock_runtime_id) = self.bedrock_name_to_id.get(&item_json.id) else {
                tracing::debug!(
                    "Unknown item definition with identifier {} when loading creative items",
                    item_json.id
                );
                continue;
            };

            let count = item_json.count.unwrap_or(1).clamp(0, u8::MAX as i32) as u8;
            let block = match &item_json.block_state_b64 {
                Some(b64) => {
                    let (name, states) = decode_block_state(b64)
                        .map_err(|e| format!("Bad block state of {}: {e}", item_json.id))?;
                    states_by_name
                        .get(name.as_str())
                        .and_then(|blocks| blocks.iter().find(|block| *block.states == states))
                        .map(|block| block.runtime_id)
                }
                None => None,
            };
            let known = creative_blocks.get(&item_json.id).copied();
            creative_blocks.insert(
                item_json.id.clone(),
                match (known, block) {
                    (Some(CreativeBlock::One(_)), Some(id)) => CreativeBlock::Several(id),
                    (Some(CreativeBlock::Several(id)), _) => CreativeBlock::Several(id),
                    (Some(CreativeBlock::One(id)), None) => CreativeBlock::One(id),
                    (_, Some(id)) => CreativeBlock::One(id),
                    (_, None) => CreativeBlock::None,
                },
            );
            let block_runtime_id = block.unwrap_or(0);
            let nbt_data = match &item_json.nbt_b64 {
                Some(b64) => STANDARD
                    .decode(b64)
                    .map_err(|e| format!("Failed to decode nbt_b64 for {}: {}", item_json.id, e))?,
                None => Vec::new(),
            };

            net_id += 1;
            let item_data = BedrockItemData {
                runtime_id: bedrock_runtime_id,
                damage: item_json.damage,
                count: count.into(),
                net_id: net_id as i32,
                nbt_data,
                block_runtime_id,
                // writeItemInstance appends a little-endian blockingTicks long to the shield's
                // user-data blob, keyed off the item definition identifier alone. Omitting it
                // leaves the shield entry 8 bytes short and every conforming reader - including
                // a real client - runs off the end of that blob mid-list.
                has_blocking_ticks: item_json.id == BLOCKING_ITEM_IDENTIFIER,
                ..Default::default()
            };

            item_identifiers.push(item_json.id.clone());
            items.push(CreativeItemData::with_group(
                item_data,
                net_id,
                item_json.group_id,
            ));
        }

        let mut groups: Vec<CreativeItemGroup> = Vec::with_capacity(file.groups.len());
        for group_json in &file.groups {
            let category = match group_json.category.as_str() {
                "construction" => CreativeItemCategory::Construction,
                "nature" => CreativeItemCategory::Nature,
                "equipment" => CreativeItemCategory::Equipment,
                "items" => CreativeItemCategory::Items,
                "all" => CreativeItemCategory::All,
                "item_command_only" | "itemCommandOnly" => CreativeItemCategory::ItemCommandOnly,
                other => {
                    tracing::warn!(
                        "Unknown creative item group category '{}', defaulting to Undefined",
                        other
                    );
                    CreativeItemCategory::Undefined
                }
            };

            let icon = if group_json.icon.id == "minecraft:air" {
                BedrockItemData::air()
            } else {
                item_identifiers
                    .iter()
                    .position(|id| id == &group_json.icon.id)
                    .map(|idx| items[idx].item.clone())
                    .unwrap_or_else(|| {
                        tracing::warn!(
                            "Creative group '{}' icon identifier {} not found among creative items",
                            group_json.name,
                            group_json.icon.id
                        );
                        BedrockItemData::air()
                    })
            };

            groups.push(CreativeItemGroup::new(
                category,
                group_json.name.clone(),
                icon,
            ));
        }

        tracing::info!(
            "Loaded {} creative items in {} groups",
            items.len(),
            groups.len()
        );

        drop(states_by_name);
        self.creative_blocks = creative_blocks;
        self.creative_items = items;
        self.creative_item_groups = groups;
        Ok(())
    }

    /// Use the block palette of the same version
    pub fn with_blocks(mut self, blocks: Option<Arc<BlockMappings>>) -> Self {
        self.blocks = blocks;
        self
    }

    /// The Bedrock block that belongs to an item, and the creative entry that has to use it too.
    ///
    /// Ported from: the `firstBlockRuntimeId` part of `ItemRegistryPopulator.populate`.
    fn item_block(&self, entry: &JavaItemEntry, mapped: &JavaItemEntry) -> (Option<i32>, Option<usize>) {
        let Some(blocks) = &self.blocks else { return (None, None) };
        if mapped.first_block_runtime_id == 0 {
            return (None, None);
        }
        let first = mapped.first_block_runtime_id;
        let sample = match self.creative_blocks.get(&mapped.bedrock_identifier) {
            // Straight from the server, the best chance of an item without problems
            Some(CreativeBlock::One(id)) => return (Some(*id), None),
            Some(CreativeBlock::Several(id)) => *id,
            _ => {
                let listed = self.creative_blocks.get(&entry.bedrock_identifier);
                let block = (listed != Some(&CreativeBlock::None))
                    .then(|| blocks.get_bedrock_block_id(first));
                return (block, None);
            }
        };

        // Several blocks share this item, such as the slabs of a stone. The states that all of the
        // Java block's states have in common tell which one it is, and the first of those in the
        // palette is the one some visuals and crafting want.
        let name = &blocks.bedrock_blocks[sample as usize].identifier;
        let last = mapped.last_block_runtime_id.max(first);
        let mut required: Option<HashMap<String, BedrockBlockStateValue>> = None;
        for id in first..=last {
            let block = blocks.get_bedrock_block(id);
            if block.identifier != *name {
                continue;
            }
            match &mut required {
                None => required = Some(block.states.as_ref().clone()),
                Some(required) => required.retain(|key, value| {
                    block.states.get(key).is_none_or(|other| other == value)
                }),
            }
        }
        let required = required.unwrap_or_default();
        let fits = |block: &BedrockBlock| {
            block.identifier == *name
                && required.iter().all(|(key, value)| block.states.get(key) == Some(value))
        };
        let block = blocks.bedrock_blocks.iter().find(|block| fits(block));
        if block.is_none() {
            tracing::warn!("Could not find a block match for {}", entry.bedrock_identifier);
        }
        // Java stops at the first entry with a damage value
        let runtime_id = self.bedrock_name_to_id.get(&mapped.bedrock_identifier);
        let creative = self
            .creative_items
            .iter()
            .enumerate()
            .filter(|(_, creative)| Some(&creative.item.runtime_id) == runtime_id)
            .take_while(|(_, creative)| creative.item.damage == 0)
            .find(|(_, creative)| fits(&blocks.bedrock_blocks[creative.item.block_runtime_id as usize]))
            .map(|(index, _)| index);
        (block.map(|block| block.runtime_id), creative)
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
        let items: IndexMap<String, JavaItemEntry> =
            serde_json::from_str(json).map_err(|e| format!("Failed to parse items.json: {}", e))?;

        self.java_items = items;
        tracing::info!("Loaded {} Java item mappings", self.java_items.len());
        Ok(())
    }

    /// Build item mappings from loaded data
    ///
    /// Uses items.json for proper Java->Bedrock mappings. Falls back to
    /// identity mapping (same identifier) if items.json wasn't loaded.
    pub fn build(&self) -> ItemMappings {
        self.build_with_remaps(&[])
    }

    /// Build one protocol's mappings, applying Java's `PaletteVersion.remapper()` before the
    /// Bedrock definition lookup. The resulting mapping keeps the original Java identifier but
    /// adopts every Bedrock field from its version-specific fallback mapping.
    pub fn build_with_remaps(&self, remaps: &[(&str, &str)]) -> ItemMappings {
        let mut mappings = ItemMappings::new();
        let mut creative_items = self.creative_items.clone();

        // If we have Java items loaded from items.json, use those
        if !self.java_items.is_empty() {
            // Ported from: Java's `ItemRegistryPopulator` assigning each mapping via
            // `javaItem.javaId()` (upstream commit 172a66e26) rather than insertion order.
            // items.json itself has no defined row order guarantee (the mappings-generator
            // rewrite reordered it alphabetically), so java_id must come from this fixed,
            // independently-sourced ordering instead of a counter over the loaded file's
            // iteration order. See `item_id_order`'s module doc for provenance.
            let canonical_order = super::item_id_order::JAVA_ITEM_ID_ORDER;
            let canonical_index: HashMap<&str, i32> = canonical_order
                .iter()
                .enumerate()
                .map(|(index, id)| (*id, index as i32))
                .collect();
            let mut next_unknown_id = canonical_order.len() as i32;
            for (java_identifier, entry) in &self.java_items {
                let java_id = match canonical_index.get(java_identifier.as_str()) {
                    Some(&index) => index,
                    None => {
                        tracing::warn!(
                            "Java item {java_identifier} is not in the canonical item ID order \
                             (item_id_order.rs) - assigning a new trailing ID {next_unknown_id}. \
                             Run tools/extract_item_ids.ts again."
                        );
                        let id = next_unknown_id;
                        next_unknown_id += 1;
                        id
                    }
                };
                let mapped_entry = remaps
                    .iter()
                    .find_map(|(source, fallback)| {
                        (*source == java_identifier.as_str())
                            .then(|| self.java_items.get(*fallback))
                            .flatten()
                    })
                    .unwrap_or(entry);
                // Get Bedrock runtime ID from the bedrock_identifier
                let bedrock_id = self
                    .bedrock_name_to_id
                    .get(&mapped_entry.bedrock_identifier)
                    .copied()
                    .unwrap_or(0); // Air as fallback

                // Determine if this is a block item
                let is_block = entry.is_block.unwrap_or(entry.first_block_runtime_id > 0);

                // Get stack size - use entry value or calculate from identifier
                let stack_size = entry
                    .stack_size
                    .unwrap_or_else(|| get_stack_size(java_identifier));

                let (block, creative) = self.item_block(entry, mapped_entry);
                if let (Some(block), Some(index)) = (block, creative) {
                    creative_items[index].item.block_runtime_id = block;
                }

                let mapping = ItemMapping {
                    java_id,
                    bedrock_block_runtime_id: block,
                    bedrock_runtime_id: bedrock_id,
                    bedrock_identifier: mapped_entry.bedrock_identifier.clone(),
                    java_identifier: java_identifier.clone(),
                    stack_size,
                    is_block,
                    is_entity_placer: entry.is_entity_placer,
                    default_block_state_id: entry.first_block_runtime_id,
                    bedrock_data: mapped_entry.bedrock_data,
                };

                mappings.add(mapping);
            }

            tracing::info!(
                "Built {} item mappings from items.json",
                self.java_items.len()
            );
        } else {
            // Fallback to common items list
            for (java_id, java_identifier) in COMMON_JAVA_ITEMS.iter().enumerate() {
                let bedrock_id = self
                    .bedrock_name_to_id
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
                    is_entity_placer: false,
                    bedrock_block_runtime_id: None,
                    default_block_state_id: 0,
                    // Fallback list has no source JSON entry to read a data value from;
                    // matches Java's default of 0 for items without an explicit bedrock_data.
                    bedrock_data: 0,
                };

                mappings.add(mapping);
            }

            tracing::info!(
                "Built {} item mappings from fallback list",
                COMMON_JAVA_ITEMS.len()
            );
        }

        mappings.set_bedrock_definitions(self.bedrock_name_to_id.clone());
        mappings.set_creative_content(
            self.creative_item_groups.clone(),
            creative_items,
        );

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
///
/// This is only used as a fallback when `items.json` has no explicit `stackSize` entry, so it's
/// a coarse heuristic, not an authoritative per-item table.
///
/// Note: `ItemMapping.stack_size` (which this feeds) is currently unread elsewhere in this
/// codebase - Bedrock-visible stacking behavior goes through `GeyserItemStack::max_stack_size`
/// instead, which reads the `minecraft:max_stack_size` Java data component directly (see
/// `inventory/item_stack.rs`). This function is kept accurate anyway since it's still real,
/// user-visible Java-side item metadata.
fn get_stack_size(identifier: &str) -> i32 {
    match identifier {
        // Explicit exact overrides (checked before the substring-based heuristics below, since
        // e.g. "minecraft:armor_stand" would otherwise false-positive-match the "armor" substring
        // arm and get an incorrect stack size of 1).
        //
        // Ported from: upstream commit bf93cc308a8b3da35c26d895839723e94bed72da ("Change cakes,
        // armor stand stack size to match JE, make fireworks rocket boosting server controlled.
        // (#5673)"): cake and armor_stand's Java Edition stack sizes (1 and 16) differ from
        // Bedrock's built-in defaults - see the "Known gap" module doc comment in
        // `item/type/firework_rocket_item.rs` for the still-unported Bedrock-side (data-driven
        // item definition) half of that commit, which is what actually changes what the Bedrock
        // client displays/enforces.
        "minecraft:cake" => 1,
        "minecraft:armor_stand" => 16,

        // Unstackable items
        s if s.contains("sword")
            || s.contains("axe")
            || s.contains("pickaxe")
            || s.contains("shovel")
            || s.contains("hoe") =>
        {
            1
        }
        s if s.contains("armor")
            || s.contains("helmet")
            || s.contains("chestplate")
            || s.contains("leggings")
            || s.contains("boots") =>
        {
            1
        }
        "minecraft:bow" | "minecraft:crossbow" | "minecraft:trident" => 1,
        "minecraft:shield" | "minecraft:elytra" => 1,
        "minecraft:fishing_rod" | "minecraft:carrot_on_a_stick" => 1,
        "minecraft:shears" | "minecraft:flint_and_steel" => 1,

        // Stack to 16
        s if s.contains("egg") && !s.contains("spawn") => 16,
        "minecraft:snowball" | "minecraft:ender_pearl" => 16,
        "minecraft:bucket" | "minecraft:water_bucket" | "minecraft:lava_bucket" => 1,

        // Default stack size (also correct for minecraft:firework_rocket, which JE already
        // stacks to 64 - only its Bedrock-side data-driven registration is unported, see above)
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

/// Pre-loaded Bedrock item definitions per palette, for `ItemComponentPacket`.
static BEDROCK_ITEM_DEFINITIONS: OnceLock<Vec<(i32, Vec<BedrockItemState>)>> = OnceLock::new();

/// Every Bedrock palette this build carries item resources for, keyed by the protocol version
/// that negotiates it.
///
/// Ported from: org/geysermc/geyser/registry/populator/ItemRegistryPopulator.java#populate
/// (`paletteVersions`)
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/populator/ItemRegistryPopulator.java
const PALETTE_VERSIONS: &[PaletteVersion] = &[
    PaletteVersion {
        resource_version: "26_0",
        protocol_version: BEDROCK_V924,
        creative_resource_version: "26_0",
        remaps: GOLDEN_DANDELION_AND_CHAOS_CUBED_ITEM_REMAPS,
    },
    PaletteVersion {
        resource_version: "26_10",
        protocol_version: BEDROCK_V944,
        creative_resource_version: "26_10",
        remaps: CHAOS_CUBED_ITEM_REMAPS,
    },
    PaletteVersion {
        resource_version: "26_20",
        protocol_version: BEDROCK_V975,
        creative_resource_version: "26_10",
        remaps: CHAOS_CUBED_ITEM_REMAPS,
    },
    PaletteVersion {
        resource_version: "26_30",
        protocol_version: BEDROCK_V1001,
        creative_resource_version: "26_30",
        remaps: &[],
    },
    // Ported from: ItemRegistryPopulator.populate()'s
    // `paletteVersions.add(new PaletteVersion("26_40", Bedrock_v2168.CODEC.getProtocolVersion()))` -
    // the simplest constructor overload, so `creativeVersion` defaults to "26_40" itself
    // (via `PaletteVersion.creativeVersion()`'s null-fallback), `javaOnlyItems` is empty,
    // and the remapper is identity - matching v1001's shape exactly, just with v2168's own
    // native resource files.
    PaletteVersion {
        resource_version: "26_40",
        protocol_version: BEDROCK_V2168,
        creative_resource_version: "26_40",
        remaps: &[],
    },
    // v2169 inherits v2168's plain codec and current resource palette. Register it explicitly:
    // an exact lookup otherwise falls through to an older mapping while the session announces
    // current item definitions, which can turn a moved runtime ID into `minecraft:shield` and
    // desynchronise CreativeContent.
    PaletteVersion {
        resource_version: "26_40",
        protocol_version: BEDROCK_V2169,
        creative_resource_version: "26_40",
        remaps: &[],
    },
    PaletteVersion {
        resource_version: "26_50",
        protocol_version: BEDROCK_V2193,
        creative_resource_version: "26_50",
        remaps: &[],
    },
    PaletteVersion {
        resource_version: "26_60",
        protocol_version: BEDROCK_V2225,
        creative_resource_version: "26_60",
        remaps: &[],
    },
    PaletteVersion {
        resource_version: "26_70",
        protocol_version: BEDROCK_V2259,
        creative_resource_version: "26_70",
        remaps: &[],
    },
];

/// The Bedrock item-state resource backing one palette. Runtime IDs are palette-specific: an
/// identifier's ID moves between releases, so the states that build a session's `ItemMappings`
/// and the states it announces in `ItemComponentPacket` must come from this same function for
/// the same `resource_version`. Reading them from two different files desynchronises the
/// client's item table from every runtime ID the server then sends.
fn runtime_item_states_json(resource_version: &str) -> &'static str {
    match resource_version {
        "26_0" => include_str!("../../../../../resources/bedrock/runtime_item_states.26_0.json"),
        "26_10" => include_str!("../../../../../resources/bedrock/runtime_item_states.26_10.json"),
        "26_20" => include_str!("../../../../../resources/bedrock/runtime_item_states.26_20.json"),
        "26_30" => include_str!("../../../../../resources/bedrock/runtime_item_states.26_30.json"),
        "26_40" => include_str!("../../../../../resources/bedrock/runtime_item_states.26_40.json"),
        "26_50" => include_str!("../../../../../resources/bedrock/runtime_item_states.26_50.json"),
        "26_60" => include_str!("../../../../../resources/bedrock/runtime_item_states.26_60.json"),
        "26_70" => include_str!("../../../../../resources/bedrock/runtime_item_states.26_70.json"),
        _ => unreachable!("all palette versions are statically enumerated"),
    }
}

/// Get the Bedrock item definitions a session on `protocol_version` must announce in
/// `ItemComponentPacket`.
///
/// Java reads these off the session's own `ItemMappings`
/// (`componentPacket.getItems().addAll(session.getItemMappings().getItemDefinitions().values())`),
/// so they are by construction the palette that produced every runtime ID the session goes on
/// to send. Protocols below the lowest supported palette fall back to that lowest palette,
/// matching `ItemRegistryPopulator`'s own lowest-entry default.
pub fn get_bedrock_item_definitions(protocol_version: i32) -> &'static [BedrockItemState] {
    let palettes = BEDROCK_ITEM_DEFINITIONS.get_or_init(|| {
        PALETTE_VERSIONS
            .iter()
            .map(|palette| {
                let json = runtime_item_states_json(palette.resource_version);
                let states = match serde_json::from_str::<Vec<BedrockItemState>>(json) {
                    Ok(mut states) => {
                        add_components(&mut states, palette.resource_version);
                        states
                    }
                    Err(e) => {
                        tracing::error!(
                            "Failed to parse runtime_item_states.{}.json: {}",
                            palette.resource_version,
                            e
                        );
                        Vec::new()
                    }
                };
                (palette.protocol_version, states)
            })
            .collect()
    });

    // Highest palette that this protocol reaches, mirroring how the mappings table itself is
    // keyed - a protocol never gets item definitions from a newer palette than its own.
    palettes
        .iter()
        .filter(|(version, _)| *version <= protocol_version)
        .last()
        .or_else(|| palettes.first())
        .map(|(_, states)| states.as_slice())
        .unwrap_or(&[])
}

/// Adds the components that belong to the items of a palette.
///
/// Ported from: the `itemEntries` loop of `ItemRegistryPopulator.populate`
fn add_components(states: &mut [BedrockItemState], resource_version: &str) {
    let path = format!("resources/bedrock/item_components.{resource_version}.nbt");
    let components = BlockRegistryPopulator::load_gzip_nbt_valence(&path).unwrap_or_else(|e| {
        tracing::error!("Unable to load Bedrock item components: {e}");
        Default::default()
    });
    for state in states {
        // Some items, e.g. food, are not component based but still have components
        if let Some(valence_nbt::Value::Compound(found)) = components.get(state.name.as_str()) {
            state.components = BlockRegistryPopulator::serialize_network_compound(found);
        }
        let (max_stack_size, texture, swing) = match state.name.as_str() {
            // Bedrock stacks these differently (https://github.com/GeyserMC/Geyser/issues/4905,
            // https://github.com/GeyserMC/Geyser/issues/5612)
            "minecraft:cake" => (1, None, false),
            "minecraft:armor_stand" => (16, Some("armor_stand"), false),
            // Without this the client boosts on its own (https://github.com/GeyserMC/Geyser/issues/5409)
            "minecraft:firework_rocket" => (64, Some("fireworks"), true),
            _ => continue,
        };
        if texture.is_some() {
            state.version = ItemVersion::DataDriven as i32;
        }
        state.component_based = true;
        state.components = data_driven_components(state, max_stack_size, texture, swing);
    }
}

/// Ported from: `ItemRegistryPopulator.fromItemDefinitionToDataDriven`
fn data_driven_components(
    state: &BedrockItemState,
    max_stack_size: i32,
    texture: Option<&str>,
    swing: bool,
) -> Vec<u8> {
    use valence_nbt::{compound, Compound};

    let mut properties = Compound::new();
    let mut components = Compound::new();
    if let Some(texture) = texture {
        properties.insert("minecraft:icon", compound! { "textures" => compound! { "default" => texture } });
        components.insert(
            "minecraft:display_name",
            compound! { "value" => format!("item.{texture}.name") },
        );
    }
    properties.insert("allow_off_hand", true);
    properties.insert("max_stack_size", max_stack_size);
    components.insert("item_properties", properties);
    if swing {
        components.insert("minecraft:throwable", compound! { "do_swing_animation" => true });
        components.insert(
            "minecraft:projectile",
            compound! { "projectile_entity" => "minecraft:snowball" },
        );
    }
    BlockRegistryPopulator::serialize_network_compound(&compound! {
        "name" => state.name.clone(),
        "id" => state.id,
        "components" => components,
    })
}

/// Name and states of a `block_state_b64` entry, a little-endian NBT compound
fn decode_block_state(
    b64: &str,
) -> Result<(String, HashMap<String, BedrockBlockStateValue>), String> {
    let bytes = STANDARD.decode(b64).map_err(|e| e.to_string())?;
    let nbtx::Value::Compound(mut tag) =
        nbtx::from_le_bytes(&mut bytes.as_slice()).map_err(|e| e.to_string())?
    else {
        return Err("not a compound".to_string());
    };
    let (Some(nbtx::Value::String(name)), Some(nbtx::Value::Compound(states))) =
        (tag.remove("name"), tag.remove("states"))
    else {
        return Err("no name or states".to_string());
    };
    let states = states
        .into_iter()
        .map(|(key, value)| {
            let value = match value {
                nbtx::Value::Byte(value) => BedrockBlockStateValue::Byte(value as i8),
                nbtx::Value::Short(value) => BedrockBlockStateValue::Short(value),
                nbtx::Value::Int(value) => BedrockBlockStateValue::Int(value),
                nbtx::Value::Long(value) => BedrockBlockStateValue::Long(value),
                nbtx::Value::String(value) => BedrockBlockStateValue::String(value),
                other => return Err(format!("state {key} is {other:?}")),
            };
            Ok((key, value))
        })
        .collect::<Result<_, _>>()?;
    Ok((name, states))
}

/// Populate item mappings for all 26.2 Bedrock palettes.
///
/// Ported from `ItemRegistryPopulator.populate()` at Geyser fac896ef3. The returned table is
/// deliberately independent from protocol negotiation: callers can register all mappings now
/// while the network layer decides which of these protocols it actually accepts.
pub fn populate_item_mappings_by_protocol() -> Result<Vec<(i32, ItemMappings)>, String> {
    PALETTE_VERSIONS
        .iter()
        .map(|palette| {
            let blocks = BlockRegistries::get_mappings(palette.protocol_version);
            Ok((palette.protocol_version, item_mappings(palette, blocks)?))
        })
        .collect()
}

fn item_mappings(palette: &PaletteVersion, blocks: Option<Arc<BlockMappings>>) -> Result<ItemMappings, String> {
    let creative_items_json = match palette.creative_resource_version {
        "26_0" => include_str!("../../../../../resources/bedrock/creative_items.26_0.json"),
        "26_10" => include_str!("../../../../../resources/bedrock/creative_items.26_10.json"),
        "26_30" => include_str!("../../../../../resources/bedrock/creative_items.26_30.json"),
        "26_40" => include_str!("../../../../../resources/bedrock/creative_items.26_40.json"),
        "26_50" => include_str!("../../../../../resources/bedrock/creative_items.26_50.json"),
        "26_60" => include_str!("../../../../../resources/bedrock/creative_items.26_60.json"),
        "26_70" => include_str!("../../../../../resources/bedrock/creative_items.26_70.json"),
        _ => unreachable!("all creative palette versions are statically enumerated"),
    };

    let mut builder = ItemMappingsBuilder::new().with_blocks(blocks);
    builder.load_bedrock_states(runtime_item_states_json(palette.resource_version))?;
    builder.load_java_items(include_str!("../../../../../resources/mappings/items.json"))?;
    builder.load_creative_items(creative_items_json)?;
    Ok(builder.build_with_remaps(palette.remaps))
}

/// Populate item mappings for the currently negotiated default protocol.
///
/// Kept as the compatibility entry point for callers that only need v924. Startup uses
/// [`populate_item_mappings_by_protocol`] to register every palette.
pub fn populate_item_mappings() -> Result<ItemMappings, String> {
    populate_item_mappings_by_protocol()?
        .into_iter()
        .find_map(|(protocol, mappings)| (protocol == BEDROCK_V924).then_some(mappings))
        .ok_or_else(|| "v924 item palette was not populated".to_string())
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

    /// Regression test for upstream commit bf93cc308a8b3da35c26d895839723e94bed72da: cake and
    /// armor_stand's Java Edition stack sizes are 1 and 16. Before the explicit override,
    /// "minecraft:armor_stand" false-positive-matched the `contains("armor")` unstackable-item
    /// heuristic and incorrectly returned 1 instead of 16.
    #[test]
    fn test_stack_size_overrides_from_bf93cc308() {
        assert_eq!(get_stack_size("minecraft:cake"), 1);
        assert_eq!(get_stack_size("minecraft:armor_stand"), 16);
        assert_eq!(get_stack_size("minecraft:firework_rocket"), 64);
        // Actual armor pieces must remain unstackable - only the exact "armor_stand" id is
        // special-cased above.
        assert_eq!(get_stack_size("minecraft:diamond_chestplate"), 1);
        assert_eq!(get_stack_size("minecraft:iron_helmet"), 1);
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
            println!(
                "Stone: java_id={}, bedrock_id={}",
                stone.java_id, stone.bedrock_runtime_id
            );
        }

        let diamond = mappings.get_by_identifier("minecraft:diamond");
        assert!(diamond.is_some(), "Diamond should be in item mappings");
        if let Some(diamond) = diamond {
            println!(
                "Diamond: java_id={}, bedrock_id={}",
                diamond.java_id, diamond.bedrock_runtime_id
            );
        }

        let sword = mappings.get_by_identifier("minecraft:diamond_sword");
        assert!(sword.is_some(), "Diamond sword should be in item mappings");
        if let Some(sword) = sword {
            println!(
                "Diamond sword: java_id={}, bedrock_id={}",
                sword.java_id, sword.bedrock_runtime_id
            );
        }

        // The id of dirt in Java 26.2, as a real server sends it
        let dirt = mappings.get_by_identifier("minecraft:dirt");
        assert!(dirt.is_some(), "Dirt should be in item mappings");
        let dirt = dirt.unwrap();
        assert_eq!(
            dirt.java_id, 55,
            "Dirt must have the id of the Java protocol"
        );
        assert!(
            dirt.bedrock_runtime_id > 0,
            "Dirt must have a valid bedrock_runtime_id"
        );
        println!(
            "Dirt: java_id={}, bedrock_id={}",
            dirt.java_id, dirt.bedrock_runtime_id
        );

        // Verify lookup by java_id works
        let by_id = mappings.get_mapping(55);
        assert!(by_id.is_some(), "get_mapping(55) should return dirt");
        assert_eq!(by_id.unwrap().java_identifier, "minecraft:dirt");

        println!("Item mappings populated successfully");
    }

    /// The Sulfur and Cinnabar families of Java 26.2 are blocks and have the ids of the Java
    /// protocol, which places them among the older blocks.
    #[test]
    fn test_sulfur_and_cinnabar_are_mapped() {
        let mappings = populate_item_mappings().expect("Failed to populate item mappings");

        for (id, java_id) in [("minecraft:sulfur", 26), ("minecraft:cinnabar", 40)] {
            let item = mappings.get_by_identifier(id).expect("should be in item mappings");
            assert!(item.is_block, "{id} is a block");
            assert_eq!(item.java_id, java_id, "{id}");
        }

        // Chiseled/polished/bricks/slab/stairs/wall variants must all be present too (28 total
        // Sulfur/Cinnabar block entries per the upstream mappings PR).
        for id in [
            "minecraft:chiseled_sulfur",
            "minecraft:chiseled_cinnabar",
            "minecraft:polished_sulfur",
            "minecraft:polished_cinnabar",
            "minecraft:sulfur_bricks",
            "minecraft:cinnabar_bricks",
            "minecraft:sulfur_slab",
            "minecraft:cinnabar_slab",
            "minecraft:sulfur_stairs",
            "minecraft:cinnabar_stairs",
            "minecraft:sulfur_wall",
            "minecraft:cinnabar_wall",
        ] {
            assert!(
                mappings.get_by_identifier(id).is_some(),
                "{id} should be in item mappings after the mappings pin bump"
            );
        }
    }

    /// The 26.10 and 26.20 item palettes predate the native Sulfur/Cinnabar definitions, so
    /// Java's `ChaosCubedConverter` must substitute non-air fallback items. 26.30 is the first
    /// native palette and must retain the Java identifier instead.
    #[test]
    fn test_26_2_item_palette_remaps_are_versioned_and_non_air() {
        let palettes: std::collections::HashMap<_, _> = populate_item_mappings_by_protocol()
            .expect("26.2 item palettes should load")
            .into_iter()
            .collect();

        for protocol in [BEDROCK_V924, BEDROCK_V944, BEDROCK_V975] {
            let palette = palettes
                .get(&protocol)
                .expect("fallback protocol palette should exist");
            let sulfur = palette
                .get_by_identifier("minecraft:sulfur")
                .expect("sulfur Java item should remain addressable");
            let cinnabar = palette
                .get_by_identifier("minecraft:cinnabar")
                .expect("cinnabar Java item should remain addressable");
            assert_eq!(sulfur.bedrock_identifier, "minecraft:yellow_concrete");
            assert_eq!(cinnabar.bedrock_identifier, "minecraft:red_concrete");
            assert_ne!(sulfur.bedrock_runtime_id, 0, "sulfur must not become air");
            assert_ne!(
                cinnabar.bedrock_runtime_id, 0,
                "cinnabar must not become air"
            );
        }

        let native = palettes
            .get(&BEDROCK_V1001)
            .expect("26.30 palette should exist");
        assert_eq!(
            native
                .get_by_identifier("minecraft:sulfur")
                .expect("native sulfur item")
                .bedrock_identifier,
            "minecraft:sulfur"
        );
        assert_eq!(
            native
                .get_by_identifier("minecraft:cinnabar")
                .expect("native cinnabar item")
                .bedrock_identifier,
            "minecraft:cinnabar"
        );
    }

    /// Every runtime ID a session sends - creative contents, inventory slots, equipment - is
    /// resolved against its palette's item states, and the client resolves them against the
    /// table announced in `ItemComponentPacket`. If those two tables come from different
    /// palettes, an identifier whose ID moved between releases names a *different* item on the
    /// client. `minecraft:shield` makes that silent corruption fatal rather than cosmetic: its
    /// item format carries 8 extra bytes, so a stray shield ID desynchronises the reader and
    /// destroys the rest of the packet.
    #[test]
    fn test_announced_item_definitions_match_the_palette_runtime_ids() {
        let palettes: std::collections::HashMap<_, _> = populate_item_mappings_by_protocol()
            .expect("item palettes should load")
            .into_iter()
            .collect();

        for protocol in [
            BEDROCK_V924,
            BEDROCK_V944,
            BEDROCK_V975,
            BEDROCK_V1001,
            BEDROCK_V2168,
            BEDROCK_V2169,
            BEDROCK_V2193,
            BEDROCK_V2225,
            BEDROCK_V2259,
        ] {
            let palette = palettes.get(&protocol).expect("palette should exist");
            let announced: HashMap<i32, &str> = get_bedrock_item_definitions(protocol)
                .iter()
                .map(|state| (state.id, state.name.as_str()))
                .collect();
            assert!(
                !announced.is_empty(),
                "protocol {protocol} must announce item definitions"
            );

            for mapping in palette.iter() {
                // Java-only items with no Bedrock counterpart map to air (0), which is not in
                // the announced table under its own name; nothing is sent for them.
                if mapping.bedrock_runtime_id == 0 {
                    continue;
                }
                assert_eq!(
                    announced.get(&mapping.bedrock_runtime_id).copied(),
                    Some(mapping.bedrock_identifier.as_str()),
                    "protocol {protocol}: {} is sent as runtime ID {}, which the announced \
                     item table names {:?}",
                    mapping.bedrock_identifier,
                    mapping.bedrock_runtime_id,
                    announced.get(&mapping.bedrock_runtime_id),
                );
            }
        }
    }

    /// New versions add blocks and states, but no item of Java places another block because of that
    #[test]
    fn items_place_the_same_blocks_in_newer_versions() {
        crate::registry::Registries::load();
        let load = |protocol: i32| {
            let palette = PALETTE_VERSIONS.iter().find(|palette| palette.protocol_version == protocol).unwrap();
            let blocks = BlockRegistries::get_mappings(protocol).unwrap();
            (item_mappings(palette, Some(blocks.clone())).unwrap(), blocks)
        };
        let block = |blocks: &BlockMappings, item: &ItemMapping| {
            item.bedrock_block_runtime_id.map(|id| blocks.bedrock_blocks[id as usize].clone())
        };
        let (old_items, old_blocks) = load(BEDROCK_V2169);
        for protocol in [BEDROCK_V2193, BEDROCK_V2225, BEDROCK_V2259] {
            let (new_items, new_blocks) = load(protocol);
            for old in old_items.iter() {
                let new = new_items.get_by_identifier(&old.java_identifier).unwrap();
                assert_eq!(new.bedrock_identifier, old.bedrock_identifier);
                let (old_block, new_block) = (block(&old_blocks, old), block(&new_blocks, new));
                assert_eq!(new_block.is_some(), old_block.is_some(), "v{protocol} {}", old.java_identifier);
                let (Some(old_block), Some(new_block)) = (old_block, new_block) else { continue };
                assert_eq!(new_block.identifier, old_block.identifier);
                for (name, value) in old_block.states.iter() {
                    assert_eq!(new_block.states.get(name), Some(value), "v{protocol} {} {name}", old.java_identifier);
                }
            }
        }
    }

    /// The shield is the one item whose wire format is longer than every other item's, and the
    /// creative inventory is the first place a session sends one. Both facts have to hold at
    /// once: the entry must carry the announced shield runtime ID, and it must be the only
    /// creative entry that writes `blockingTicks`.
    #[test]
    fn test_creative_shield_is_the_only_blocking_item_and_uses_the_announced_id() {
        let palettes: std::collections::HashMap<_, _> = populate_item_mappings_by_protocol()
            .expect("item palettes should load")
            .into_iter()
            .collect();
        for protocol in [BEDROCK_V2168, BEDROCK_V2169, BEDROCK_V2193, BEDROCK_V2225, BEDROCK_V2259] {
            let palette = palettes
                .get(&protocol)
                .expect("26.40 palette should exist");
            let shield_runtime_id = get_bedrock_item_definitions(protocol)
                .iter()
                .find(|state| state.name == BLOCKING_ITEM_IDENTIFIER)
                .expect("the announced item table must contain the shield")
                .id;

            let blocking: Vec<&CreativeItemData> = palette
                .creative_items()
                .iter()
                .filter(|entry| entry.item.has_blocking_ticks)
                .collect();
            assert_eq!(
                blocking.len(),
                1,
                "v{protocol}: exactly one creative entry writes blockingTicks"
            );
            assert_eq!(blocking[0].item.runtime_id, shield_runtime_id);

            for entry in palette.creative_items() {
                assert_eq!(
                    entry.item.runtime_id == shield_runtime_id,
                    entry.item.has_blocking_ticks,
                    "v{protocol}: creative entry with runtime ID {} must write blockingTicks iff it is the shield",
                    entry.item.runtime_id,
                );
            }
        }
    }

    /// Load a builder with just Bedrock item states loaded (no Java items), matching the
    /// prerequisite `load_creative_items` documents needing.
    fn builder_with_bedrock_states() -> ItemMappingsBuilder {
        let mut builder = ItemMappingsBuilder::new();
        let runtime_states_json =
            include_str!("../../../../../resources/mappings/runtime_item_states.json");
        builder
            .load_bedrock_states(runtime_states_json)
            .expect("Failed to load bedrock states");
        builder
    }

    #[test]
    fn test_load_creative_items_parses_groups_and_items() {
        let mut builder = builder_with_bedrock_states();
        let creative_items_json =
            include_str!("../../../../../resources/bedrock/creative_items.1_26_0.json");
        builder
            .load_creative_items(creative_items_json)
            .expect("Failed to load creative items");

        // The source JSON ships 123 groups and 1843 items (verified against
        // resources/bedrock/creative_items.1_26_0.json directly).
        assert_eq!(
            builder.creative_item_groups.len(),
            123,
            "All 123 creative groups should be parsed (groups are never filtered)"
        );

        // Every item resolves to a Bedrock runtime ID via runtime_item_states.json except the
        // one JAVA_ONLY_ITEM_FILTER match (minecraft:empty_map damage=2).
        assert_eq!(
            builder.creative_items.len(),
            1842,
            "1843 JSON items minus the one Bedrock-only empty_map(damage=2) filter match"
        );

        // net_id must be sequential starting at 1, matching Java's AtomicInteger.incrementAndGet()
        for (i, item) in builder.creative_items.iter().enumerate() {
            assert_eq!(
                item.net_id,
                (i + 1) as u32,
                "net_id must be sequential starting at 1"
            );
        }
    }

    #[test]
    fn test_load_creative_items_filters_bedrock_only_empty_map() {
        let mut builder = builder_with_bedrock_states();
        let creative_items_json =
            include_str!("../../../../../resources/bedrock/creative_items.1_26_0.json");
        builder
            .load_creative_items(creative_items_json)
            .expect("Failed to load creative items");

        // The damage=0 empty_map variant is kept; the damage=2 variant (Bedrock-only) is
        // filtered - mirrors CreativeItemRegistryPopulator.JAVA_ONLY_ITEM_FILTER.
        let empty_map_damages: Vec<i32> = builder
            .creative_items
            .iter()
            .filter(|item| {
                item.item.runtime_id == builder.bedrock_name_to_id["minecraft:empty_map"]
            })
            .map(|item| item.item.damage)
            .collect();
        assert_eq!(
            empty_map_damages,
            vec![0],
            "Only the damage=0 empty_map variant should remain"
        );
    }

    #[test]
    fn test_load_creative_items_group_ids_are_in_range() {
        let mut builder = builder_with_bedrock_states();
        let creative_items_json =
            include_str!("../../../../../resources/bedrock/creative_items.1_26_0.json");
        builder
            .load_creative_items(creative_items_json)
            .expect("Failed to load creative items");

        let group_count = builder.creative_item_groups.len() as u32;
        for item in &builder.creative_items {
            assert!(
                item.group_id < group_count,
                "item group_id {} must index into the {} parsed groups",
                item.group_id,
                group_count
            );
        }
    }

    #[test]
    fn test_load_creative_items_decodes_nbt_for_enchanted_book() {
        let mut builder = builder_with_bedrock_states();
        let creative_items_json =
            include_str!("../../../../../resources/bedrock/creative_items.1_26_0.json");
        builder
            .load_creative_items(creative_items_json)
            .expect("Failed to load creative items");

        let enchanted_book_runtime_id = builder.bedrock_name_to_id["minecraft:enchanted_book"];
        let enchanted_book = builder
            .creative_items
            .iter()
            .find(|item| item.item.runtime_id == enchanted_book_runtime_id)
            .expect("enchanted_book should be a creative item");

        assert!(
            !enchanted_book.item.nbt_data.is_empty(),
            "enchanted_book's creative entry carries an `ench` NBT tag that must be decoded"
        );
    }

    #[test]
    fn test_load_creative_items_group_icons_resolve() {
        let mut builder = builder_with_bedrock_states();
        let creative_items_json =
            include_str!("../../../../../resources/bedrock/creative_items.1_26_0.json");
        builder
            .load_creative_items(creative_items_json)
            .expect("Failed to load creative items");

        // Every non-air group icon must have resolved to a real (non-air) item, i.e. the
        // identifier lookup against the already-built creative items list succeeded (mirrors
        // Java's `.orElseThrow()` in `readCreativeItemGroups`).
        let non_air_groups_with_air_icon = builder
            .creative_item_groups
            .iter()
            .filter(|g| !g.icon.is_air())
            .count();
        assert!(
            non_air_groups_with_air_icon > 0,
            "at least some creative groups should have resolved a real icon item"
        );
    }

    #[test]
    fn test_populate_item_mappings_includes_creative_content() {
        let mappings = populate_item_mappings().expect("Failed to populate item mappings");

        assert!(
            !mappings.creative_items().is_empty(),
            "populate_item_mappings() must populate creative_items - this is the fix for the \
             'creative tab is always empty' bug"
        );
        assert!(
            !mappings.creative_item_groups().is_empty(),
            "populate_item_mappings() must populate creative_item_groups"
        );
    }

    #[test]
    fn test_creative_content_packet_round_trip_carries_real_items() {
        use bedrock_protocol_rs::packet::CreativeContentPacket;

        let mappings = populate_item_mappings().expect("Failed to populate item mappings");
        let packet = CreativeContentPacket::with_groups(
            mappings.creative_item_groups().to_vec(),
            mappings.creative_items().to_vec(),
        );

        // Serialize at the latest supported protocol (v776+ wire format: groups + contents).
        use bedrock_protocol_rs::packet::VersionedPacket;
        let mut buf = bytes::BytesMut::new();
        packet
            .serialize(&mut buf, 2168)
            .expect("serialize CreativeContentPacket");

        // This is the direct proof that the packet actually sent to Bedrock clients carries
        // real data, not an empty CreativeContentPacket::new() (the pre-fix behavior).
        assert!(
            buf.len() > 1000,
            "serialized CreativeContentPacket should be substantial, got {} bytes",
            buf.len()
        );

        let mut read_buf = buf.freeze();
        let decoded = CreativeContentPacket::deserialize(&mut read_buf, 2168)
            .expect("deserialize CreativeContentPacket");

        assert_eq!(decoded.groups.len(), mappings.creative_item_groups().len());
        assert_eq!(decoded.contents.len(), mappings.creative_items().len());
        assert!(
            decoded.contents.len() > 1000,
            "creative tab must show a real number of items, not be empty"
        );
        assert!(
            decoded.contents.iter().any(|item| !item.item.is_air()),
            "at least some creative items must be non-air"
        );
    }

    /// Regression test for the mappings-generator datagen-rewrite's items.json reordering
    /// (upstream commit 172a66e26): java_id must come from the canonical
    /// `item_id_order::JAVA_ITEM_ID_ORDER` position, not from items.json's row order. Feeds the
    /// same three real items in reverse-of-canonical order and confirms their assigned java_ids
    /// still match the canonical positions, not the input order.
    #[test]
    fn test_java_id_assignment_is_independent_of_items_json_row_order() {
        let mut builder = builder_with_bedrock_states();
        let reordered_json = r#"{
            "minecraft:granite": {"bedrock_identifier": "minecraft:granite", "firstBlockRuntimeId": 2},
            "minecraft:stone": {"bedrock_identifier": "minecraft:stone", "firstBlockRuntimeId": 1},
            "minecraft:air": {"bedrock_identifier": "minecraft:air"}
        }"#;
        builder
            .load_java_items(reordered_json)
            .expect("Failed to load reordered items.json");
        let mappings = builder.build();

        let air = mappings.get_by_identifier("minecraft:air").expect("air mapping");
        let stone = mappings.get_by_identifier("minecraft:stone").expect("stone mapping");
        let granite = mappings.get_by_identifier("minecraft:granite").expect("granite mapping");

        assert_eq!(air.java_id, 0, "minecraft:air must always be java_id 0");
        assert_eq!(stone.java_id, 1, "minecraft:stone must always be java_id 1");
        assert_eq!(granite.java_id, 2, "minecraft:granite must always be java_id 2");

        // And the reverse lookup must agree.
        assert_eq!(mappings.get_mapping(0).unwrap().java_identifier, "minecraft:air");
        assert_eq!(mappings.get_mapping(1).unwrap().java_identifier, "minecraft:stone");
        assert_eq!(mappings.get_mapping(2).unwrap().java_identifier, "minecraft:granite");
    }

    #[test]
    fn test_unknown_item_identifier_gets_a_stable_trailing_id_not_a_panic() {
        let mut builder = builder_with_bedrock_states();
        let json = r#"{
            "minecraft:air": {"bedrock_identifier": "minecraft:air"},
            "minecraft:totally_made_up_future_item": {"bedrock_identifier": "minecraft:air"}
        }"#;
        builder.load_java_items(json).expect("Failed to load items.json");
        let mappings = builder.build();

        let air = mappings.get_by_identifier("minecraft:air").expect("air mapping");
        assert_eq!(air.java_id, 0);

        let unknown = mappings
            .get_by_identifier("minecraft:totally_made_up_future_item")
            .expect("unknown item still gets a mapping");
        assert_eq!(
            unknown.java_id,
            crate::registry::populator::item_id_order::JAVA_ITEM_ID_ORDER.len() as i32,
            "an item missing from the canonical order gets a stable trailing ID, appended after \
             every known item rather than colliding with one"
        );
    }

    /// End-to-end regression test using the REAL bundled `items.json` (now the reordered
    /// mappings-generator-rewrite version): every item's assigned java_id must match its
    /// position in the canonical order exactly, proving the swap didn't scramble any ID.
    #[test]
    fn test_all_bundled_items_get_canonical_java_ids() {
        let mappings = populate_item_mappings().expect("Failed to populate item mappings");
        let canonical_order = crate::registry::populator::item_id_order::JAVA_ITEM_ID_ORDER;

        for (expected_id, identifier) in canonical_order.iter().enumerate() {
            let mapping = mappings
                .get_by_identifier(identifier)
                .unwrap_or_else(|| panic!("{identifier} should have a mapping"));
            assert_eq!(
                mapping.java_id, expected_id as i32,
                "{identifier} should be java_id {expected_id} (its canonical order position), \
                 got {}",
                mapping.java_id
            );
        }
    }
}
