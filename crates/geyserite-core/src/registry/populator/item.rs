//! Item registry populator
//!
//! Ported from: org/geysermc/geyser/registry/populator/ItemRegistryPopulator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/populator/ItemRegistryPopulator.java
//!
//! `items.json` says which item of the newest Bedrock version belongs to every Java item. Older
//! versions use the entry of another Java item for those that are too new for them.

use super::conversion::ConversionHelper;
use super::network_nbt::{read_gzip_nbt, to_network_nbt};
use super::{read_resource, PALETTES};
use crate::config::GameplayConfig;
use crate::geyser::Geyser;
use crate::registry::{
    BedrockBlock, BedrockBlockStates, BedrockBlockStateValue, BlockMappings, BlockRegistries, ItemMapping,
};
use crate::translator::item::item_details::creative_rocket;
use crate::translator::item::item_translator::item_nbt_bytes;
use crate::translator::item::ItemMappings;
use base64::{engine::general_purpose::STANDARD, Engine};
use bedrock_protocol_rs::packet::{
    CreativeItemCategory, CreativeItemData, CreativeItemGroup, ItemData as BedrockItemData,
    ItemVersion, BLOCKING_ITEM_IDENTIFIER,
};
use indexmap::IndexMap;
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, OnceLock};

/// Items without a counterpart in Bedrock, in every version
///
/// Ported from: `alwaysJavaOnlyItems` in `ItemRegistryPopulator`
fn always_java_only(config: &GameplayConfig) -> Vec<&'static str> {
    let mut items = vec![
        "minecraft:spectral_arrow",
        "minecraft:tipped_arrow",
        "minecraft:knowledge_book",
        "minecraft:debug_stick",
    ];
    if !config.enable_custom_content {
        items.push("minecraft:furnace_minecart");
        if !config.enable_integrated_pack {
            items.extend(["minecraft:test_block", "minecraft:test_instance_block"]);
        }
    }
    items
}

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

/// An entry of `items.json`, which belongs to a Java item
#[derive(Debug, Clone, Deserialize)]
pub struct JavaItemEntry {
    pub bedrock_identifier: String,
    /// The damage that Bedrock used before every item got its own identifier
    #[serde(default)]
    pub bedrock_data: i32,
    /// The first Java state of its block, 0 if it has no block
    #[serde(rename = "firstBlockRuntimeId", default)]
    pub first_block_runtime_id: i32,
    /// The last Java state of its block, if it has several
    #[serde(rename = "lastBlockRuntimeId", default)]
    pub last_block_runtime_id: i32,
    #[serde(default)]
    pub is_block: bool,
    /// Whether it places an entity, such as spawn eggs. A custom item in its place does the same.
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

/// Builds the item mappings of one Bedrock version
pub struct ItemMappingsBuilder {
    /// Runtime IDs by the names of the version
    bedrock_name_to_id: HashMap<String, i32>,
    /// By Java identifier
    java_items: Arc<IndexMap<String, JavaItemEntry>>,
    /// The block palette of the same version, without it no item gets a block
    blocks: Option<Arc<BlockMappings>>,
    /// The block of each identifier, as far as the creative inventory tells
    creative_blocks: HashMap<String, CreativeBlock>,
    creative_item_groups: Vec<CreativeItemGroup>,
    creative_items: Vec<CreativeItemData>,
}

impl ItemMappingsBuilder {
    pub fn new(
        bedrock_items: &[BedrockItemState],
        java_items: Arc<IndexMap<String, JavaItemEntry>>,
        blocks: Option<Arc<BlockMappings>>,
    ) -> Self {
        Self {
            bedrock_name_to_id: bedrock_items.iter().map(|item| (item.name.clone(), item.id)).collect(),
            java_items,
            blocks,
            creative_blocks: HashMap::new(),
            creative_item_groups: Vec::new(),
            creative_items: Vec::new(),
        }
    }

    /// Loads the creative inventory of the version
    ///
    /// Ported from: org/geysermc/geyser/registry/populator/CreativeItemRegistryPopulator.java
    /// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/populator/CreativeItemRegistryPopulator.java
    ///
    /// Custom items and blocks are added to it afterwards, see `custom_content`.
    pub fn load_creative_items(&mut self, json: &[u8]) -> Result<(), String> {
        let file: CreativeItemsFile = serde_json::from_slice(json)
            .map_err(|e| format!("Failed to parse creative items JSON: {}", e))?;

        let mut states_by_name: HashMap<&str, Vec<BedrockBlock>> = HashMap::new();
        for block in self.blocks.iter().flat_map(|blocks| blocks.blocks()) {
            states_by_name.entry(block.identifier).or_default().push(block);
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
                        .and_then(|blocks| blocks.iter().find(|block| block.states.bytes() == states))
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

        // The groups keep the rocket as it was
        for entry in items.iter_mut().zip(&item_identifiers).filter(|(_, id)| *id == "minecraft:firework_rocket") {
            let nbt_data = &mut entry.0.item.nbt_data;
            if let Ok(nbtx::Value::Compound(tag)) = nbtx::from_le_bytes(&mut nbt_data.as_slice()) {
                *nbt_data = item_nbt_bytes(nbtx::Value::Compound(creative_rocket(&tag)));
            }
        }

        tracing::debug!(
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

    /// The Bedrock block that belongs to an item, and the creative entry that has to use it too
    ///
    /// Ported from: the `firstBlockRuntimeId` part of `ItemRegistryPopulator.populate`.
    fn item_block(
        &self,
        java_identifier: &str,
        bedrock_identifier: &str,
    ) -> Result<(Option<i32>, Option<usize>), String> {
        let Some(blocks) = &self.blocks else { return Ok((None, None)) };
        let entry = &self.java_items[java_identifier];
        let first = entry.first_block_runtime_id;
        if first == 0 {
            return Ok((None, None));
        }
        let sample = match self.creative_blocks.get(bedrock_identifier) {
            // Straight from the server, the best chance of an item without problems
            Some(CreativeBlock::One(id)) => return Ok((Some(*id), None)),
            Some(CreativeBlock::Several(id)) => *id,
            _ => {
                let listed = self.creative_blocks.get(&entry.bedrock_identifier);
                let block = (listed != Some(&CreativeBlock::None))
                    .then(|| blocks.get_bedrock_block_id(first));
                return Ok((block, None));
            }
        };

        // Several blocks share this item, such as the slabs of a stone. The states that all of the
        // Java block's states have in common tell which one it is, and the first of those in the
        // palette is the one some visuals and crafting want.
        let name = blocks.block(sample).expect("it is from the palette").identifier;
        let last = entry.last_block_runtime_id.max(first);
        let mut required: Option<Vec<(&str, BedrockBlockStateValue)>> = None;
        for id in first..=last {
            let block = blocks.get_vanilla_bedrock_block(id);
            if block.identifier != name {
                continue;
            }
            match &mut required {
                None => required = Some(block.states.iter().collect()),
                Some(required) => required.retain(|(key, value)| {
                    block.state(key).is_none_or(|other| other == *value)
                }),
            }
        }
        let required = required.unwrap_or_default();
        let fits = |block: &BedrockBlock| {
            block.identifier == name
                && required.iter().all(|(key, value)| block.state(key).as_ref() == Some(value))
        };
        let block = blocks
            .blocks()
            .find(fits)
            .ok_or_else(|| format!("Could not find a block match for {java_identifier}"))?;
        // Java stops at the first entry with a damage value
        let runtime_id = self.bedrock_name_to_id.get(bedrock_identifier);
        let creative = self
            .creative_items
            .iter()
            .enumerate()
            .filter(|(_, creative)| Some(&creative.item.runtime_id) == runtime_id)
            .take_while(|(_, creative)| creative.item.damage == 0)
            .find(|(_, creative)| blocks.block(creative.item.block_runtime_id).as_ref().is_some_and(fits))
            .map(|(index, _)| index);
        Ok((Some(block.runtime_id), creative))
    }

    /// The mappings of a version that lacks what the helper replaces
    ///
    /// Ported from: the loop over the items in `ItemRegistryPopulator.populate`
    pub fn build(self, helper: Option<&ConversionHelper>) -> Result<ItemMappings, String> {
        let java_ids: HashMap<&str, i32> =
            super::item_id_order::JAVA_ITEM_ID_ORDER.iter().copied().zip(0..).collect();
        let always_java_only = always_java_only(&Geyser::current_config().gameplay);
        let mut mappings = ItemMappings::new();
        let mut creative_items = self.creative_items.clone();

        for (java_identifier, entry) in self.java_items.iter() {
            let java_id = *java_ids
                .get(java_identifier.as_str())
                .ok_or_else(|| format!("Extra item in mappings? {java_identifier}"))?;
            let used = helper.map_or(java_identifier.as_str(), |it| it.remap_item(java_identifier));
            let used = self
                .java_items
                .get(used)
                .ok_or_else(|| format!("{java_identifier} is replaced by the unknown item {used}"))?;
            let bedrock_identifier = &used.bedrock_identifier;
            let bedrock_runtime_id = *self
                .bedrock_name_to_id
                .get(bedrock_identifier)
                .ok_or_else(|| format!("No {bedrock_identifier}, which {java_identifier} needs"))?;

            let (block, creative) = self.item_block(java_identifier, bedrock_identifier)?;
            if let (Some(block), Some(index)) = (block, creative) {
                creative_items[index].item.block_runtime_id = block;
            }
            // The client gets another item, with the name of this one.
            //
            // On purpose not like Java for the newest palette: Geyser c1372cf gives it `JavaItemRemapper.identity()`,
            // and as that returns every item, its `isJavaOnly` says that none of them exists on Bedrock. So all items
            // get their Java name as a custom name in 26.70, which none of the older palettes does.
            let is_java_only = always_java_only.contains(&java_identifier.as_str())
                || helper.is_some_and(|helper| helper.is_java_only(java_identifier));
            mappings.add(ItemMapping {
                java_id,
                bedrock_block_runtime_id: block,
                bedrock_runtime_id,
                bedrock_identifier: bedrock_identifier.clone(),
                vanilla_bedrock_identifier: bedrock_identifier.clone(),
                java_identifier: java_identifier.clone(),
                translation_string: is_java_only.then(|| {
                    let kind = if entry.is_block { "block" } else { "item" };
                    format!("{kind}.{}", java_identifier.replace(':', "."))
                }),
                is_block: entry.is_block,
                is_entity_placer: used.is_entity_placer,
                default_block_state_id: used.first_block_runtime_id,
                bedrock_data: used.bedrock_data,
            });
        }

        mappings.set_bedrock_definitions(self.bedrock_name_to_id);
        mappings.set_creative_content(self.creative_item_groups, creative_items);
        Ok(mappings)
    }
}

/// The items that a session with this protocol version has to announce in `ItemComponentPacket`
///
/// The mappings of the session use the runtime IDs of the same list.
///
/// Ported from: `ItemMappings.getItemDefinitions`
pub fn get_bedrock_item_definitions(protocol_version: i32) -> &'static [BedrockItemState] {
    static DEFINITIONS: OnceLock<Vec<(i32, Vec<BedrockItemState>)>> = OnceLock::new();
    let definitions = DEFINITIONS.get_or_init(|| {
        PALETTES
            .iter()
            .map(|(palette, protocol_version)| {
                // Like Java, we don't start without them
                let items = read_bedrock_items(palette).unwrap_or_else(|error| panic!("{error}"));
                (*protocol_version, items)
            })
            .collect()
    });
    let newer = definitions.partition_point(|(version, _)| *version <= protocol_version);
    &definitions[newer.saturating_sub(1)].1
}

fn read_bedrock_items(palette: &str) -> Result<Vec<BedrockItemState>, String> {
    let json = read_resource(&format!("resources/bedrock/runtime_item_states.{palette}.json"))?;
    let mut items: Vec<BedrockItemState> = serde_json::from_slice(&json)
        .map_err(|error| format!("Bad item states of Bedrock {palette}: {error}"))?;
    let components = read_gzip_nbt(&format!("resources/bedrock/item_components.{palette}.nbt"))?;
    add_components(&mut items, &components);
    Ok(items)
}

/// Adds the components that belong to the items of a palette.
///
/// Ported from: the `itemEntries` loop of `ItemRegistryPopulator.populate`
fn add_components(states: &mut [BedrockItemState], components: &valence_nbt::Compound) {
    for state in states {
        // Some items, e.g. food, are not component based but still have components
        if let Some(valence_nbt::Value::Compound(found)) = components.get(state.name.as_str()) {
            state.components = to_network_nbt(found);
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
    to_network_nbt(&compound! {
        "name" => state.name.clone(),
        "id" => state.id,
        "components" => components,
    })
}

/// Name and [`BedrockBlockStates`] of a `block_state_b64` entry, a little-endian NBT compound
fn decode_block_state(
    b64: &str,
) -> Result<(String, Vec<u8>), String> {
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
                nbtx::Value::Int(value) => BedrockBlockStateValue::Int(value),
                nbtx::Value::String(value) => BedrockBlockStateValue::String(value),
                other => return Err(format!("state {key} is {other:?}")),
            };
            Ok((key, value))
        })
        .collect::<Result<BTreeMap<_, _>, _>>()?;
    Ok((name, BedrockBlockStates::write(&states)))
}

/// The item mappings of all palettes, with the first protocol version of each
///
/// Ported from: `ItemRegistryPopulator.populate`
pub fn populate_item_mappings_by_protocol() -> Result<Vec<(i32, ItemMappings)>, String> {
    let java_items = Arc::new(
        serde_json::from_slice(&read_resource("resources/mappings/items.json")?)
            .map_err(|error| format!("Bad items.json: {error}"))?,
    );
    PALETTES
        .iter()
        .map(|(palette, protocol_version)| {
            let populate = || {
                let mut builder = ItemMappingsBuilder::new(
                    get_bedrock_item_definitions(*protocol_version),
                    Arc::clone(&java_items),
                    BlockRegistries::get_mappings(*protocol_version),
                );
                let creative = format!("resources/bedrock/creative_items.{palette}.json");
                builder.load_creative_items(&read_resource(&creative)?)?;
                builder.build(ConversionHelper::for_protocol_version(*protocol_version))
            };
            populate()
                .map(|mappings| (*protocol_version, mappings))
                .map_err(|error| format!("Items of Bedrock {palette}: {error}"))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::{ItemRegistries, Registries};

    fn mappings(protocol_version: i32) -> Arc<ItemMappings> {
        Registries::load();
        ItemRegistries::get_mappings(protocol_version).unwrap()
    }

    #[test]
    fn items_have_the_ids_of_java() {
        let mappings = mappings(2259);
        for (java_id, identifier) in super::super::item_id_order::JAVA_ITEM_ID_ORDER.iter().enumerate() {
            let mapping = mappings.get_by_identifier(identifier).unwrap();
            assert_eq!(mapping.java_id, java_id as i32, "{identifier}");
            assert_eq!(mappings.get_mapping(java_id as i32).unwrap().java_identifier, *identifier);
        }
        assert_eq!(mappings.len(), super::super::item_id_order::JAVA_ITEM_ID_ORDER.len());
    }

    #[test]
    fn older_versions_get_the_items_they_know() {
        let shown = |version, item: &str| {
            let mapping = mappings(version).get_by_identifier(&format!("minecraft:{item}")).cloned();
            let mapping = mapping.unwrap();
            (mapping.bedrock_identifier, mapping.translation_string.is_some())
        };
        let native = |item: &str| (format!("minecraft:{item}"), false);
        let replaced = |item: &str| (format!("minecraft:{item}"), true);
        assert_eq!(shown(2168, "sulfur"), native("sulfur"));
        assert_eq!(shown(2168, "red_wool_stairs"), replaced("crimson_stairs"));
        assert_eq!(shown(2193, "red_wool_stairs"), native("red_wool_stairs"));
        for item in ["spectral_arrow", "debug_stick"] {
            assert!(shown(2259, item).1, "{item}");
        }
    }

    #[test]
    fn items_without_a_counterpart_depend_on_the_config() {
        let count = |custom_content, integrated_pack| {
            always_java_only(&GameplayConfig {
                enable_custom_content: custom_content,
                enable_integrated_pack: integrated_pack,
                ..Default::default()
            })
            .len()
        };
        assert_eq!((count(true, true), count(false, true), count(false, false)), (4, 5, 7));

        let mappings = mappings(2259);
        let is_java_only = |name| mappings.get_by_identifier(name).unwrap().translation_string.is_some();
        assert!(is_java_only("minecraft:tipped_arrow") && !is_java_only("minecraft:furnace_minecart"));
    }

    /// Bedrock has to know that a custom item for it places something
    #[test]
    fn an_item_that_is_shown_as_a_block_places_that_block() {
        let json = read_resource("resources/mappings/items.json").unwrap();
        let own: IndexMap<String, JavaItemEntry> = serde_json::from_slice(&json).unwrap();
        let mut differ = 0;
        for (palette, version) in PALETTES {
            let Some(helper) = ConversionHelper::for_protocol_version(version) else { continue };
            let mappings = mappings(version);
            for mapping in mappings.iter() {
                let used = mappings.get_by_identifier(helper.remap_item(&mapping.java_identifier)).unwrap();
                let block = mapping.default_block_state_id;
                assert_eq!(block, used.default_block_state_id, "{palette} {}", mapping.java_identifier);
                differ += usize::from(block != own[&mapping.java_identifier].first_block_runtime_id);
            }
        }
        assert_ne!(differ, 0);
    }

    /// The client looks up all the IDs we send in the list it got when it joined
    #[test]
    fn the_announced_items_have_the_ids_we_send() {
        for (palette, version) in PALETTES {
            let mappings = mappings(version);
            let announced: HashMap<i32, &str> = get_bedrock_item_definitions(version)
                .iter()
                .map(|item| (item.id, item.name.as_str()))
                .collect();
            for mapping in mappings.iter() {
                let name = announced.get(&mapping.bedrock_runtime_id).copied();
                assert_eq!(name, Some(mapping.bedrock_identifier.as_str()), "{palette}");
            }
            for entry in mappings.creative_items() {
                let name = announced[&entry.item.runtime_id];
                // Only the shield writes more than the others
                assert_eq!(entry.item.has_blocking_ticks, name == BLOCKING_ITEM_IDENTIFIER, "{palette}");
            }
            let shields = mappings.creative_items().iter().filter(|it| it.item.has_blocking_ticks);
            assert_eq!(shields.count(), 1, "{palette}");
        }
    }

    #[test]
    fn the_creative_inventory_is_complete() {
        for (palette, version) in PALETTES {
            let mappings = mappings(version);
            let (items, groups) = (mappings.creative_items(), mappings.creative_item_groups());
            let json = read_resource(&format!("resources/bedrock/creative_items.{palette}.json")).unwrap();
            let json: CreativeItemsFile = serde_json::from_slice(&json).unwrap();
            assert_eq!(groups.len(), json.groups.len(), "{palette}");
            // Java wants to leave the map with a locator out, but it looks at the data value before
            // it has read it. So all items after it have the same ids as in Java.
            assert_eq!(items.len(), json.items.len(), "{palette}");

            for (entry, net_id) in items.iter().zip(1..) {
                assert_eq!(entry.net_id, net_id, "{palette}");
                assert!((entry.group_id as usize) < groups.len(), "{palette}");
            }
            for (group, json) in groups.iter().zip(&json.groups) {
                assert_eq!(group.icon.is_air(), json.icon.id == "minecraft:air", "{palette} {}", json.name);
            }
            let book = mappings.get_bedrock_definition("minecraft:enchanted_book").unwrap();
            let book = items.iter().find(|entry| entry.item.runtime_id == book).unwrap();
            assert!(!book.item.nbt_data.is_empty(), "{palette}");
        }
    }

    #[test]
    fn rockets_in_the_creative_menu_tell_what_is_in_them() {
        let mappings = mappings(2259);
        let rocket = mappings.get_bedrock_definition("minecraft:firework_rocket").unwrap();
        let rockets = mappings.creative_items().iter().filter(|entry| entry.item.runtime_id == rocket);
        let lore: Vec<Vec<String>> = rockets
            .map(|rocket| {
                let tag = nbtx::from_le_bytes(&mut rocket.item.nbt_data.as_slice()).unwrap();
                let nbtx::Value::Compound(tag) = tag else { panic!("{tag:?}") };
                assert!(tag.contains_key("Fireworks"));
                let nbtx::Value::Compound(display) = &tag["display"] else { panic!("{tag:?}") };
                let nbtx::Value::List(lore) = &display["Lore"] else { panic!("{display:?}") };
                let line = |line: &nbtx::Value| match line {
                    nbtx::Value::String(line) => line.clone(),
                    line => panic!("{line:?}"),
                };
                lore.iter().map(line).collect()
            })
            .collect();
        assert_eq!(
            lore[0],
            [r#"{"rawtext":[{"translate":"§r"},{"translate":"item.fireworks.flight"},{"translate":" 1"}]}"#]
        );
        // One without a star, and one for each color
        assert_eq!(lore.len(), 17);
        assert!(lore[1..].iter().all(|lore| lore.len() == 3 && lore[1].contains("item.fireworksCharge.type.0")));
    }

    #[test]
    fn the_client_can_read_the_creative_inventory() {
        use bedrock_protocol_rs::packet::{CreativeContentPacket, VersionedPacket};

        for (palette, version) in PALETTES {
            let mappings = mappings(version);
            let packet = CreativeContentPacket::with_groups(
                mappings.creative_item_groups().to_vec(),
                mappings.creative_items().to_vec(),
            );
            let mut buf = bytes::BytesMut::new();
            packet.serialize(&mut buf, version).unwrap();
            let mut buf = buf.freeze();
            let read = CreativeContentPacket::deserialize(&mut buf, version).unwrap();
            assert!(buf.is_empty(), "{palette}");
            assert_eq!(read.groups.len(), packet.groups.len(), "{palette}");
            assert_eq!(read.contents.len(), packet.contents.len(), "{palette}");
        }
    }

    #[test]
    fn an_item_we_do_not_know_stops_the_start() {
        let entry = |json| Arc::new(serde_json::from_str(json).unwrap());
        let items = get_bedrock_item_definitions(2259);
        let build = |json| ItemMappingsBuilder::new(items, entry(json), None).build(None);
        assert!(build(r#"{"minecraft:stone": {"bedrock_identifier": "minecraft:stone"}}"#).is_ok());
        assert!(build(r#"{"minecraft:new": {"bedrock_identifier": "minecraft:stone"}}"#).is_err());
        assert!(build(r#"{"minecraft:stone": {"bedrock_identifier": "minecraft:new"}}"#).is_err());
    }
}
