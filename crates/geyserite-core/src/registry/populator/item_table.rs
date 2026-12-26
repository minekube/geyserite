//! Makes `tables/items.bin` from the items of Bedrock and the mappings, and tests what is read from it
//!
//! `items.json` says which item of the newest Bedrock version belongs to every Java item. Older
//! versions use the entry of another Java item for those that are too new for them.
//!
//! Ported from: org/geysermc/geyser/registry/populator/ItemRegistryPopulator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/populator/ItemRegistryPopulator.java

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use base64::{engine::general_purpose::STANDARD, Engine};
use bedrock_protocol_rs::packet::{
    CreativeContentPacket, CreativeItemCategory, CreativeItemData, CreativeItemGroup, ItemComponentPacket,
    ItemData as BedrockItemData, ItemDefinition, ItemVersion, VersionedPacket, BLOCKING_ITEM_IDENTIFIER,
};
use indexmap::IndexMap;
use serde::Deserialize;

use super::conversion::ConversionHelper;
use super::item_id_order::JAVA_ITEM_ID_ORDER;
use super::network_nbt::{read_gzip_nbt, to_network_nbt};
use super::{read_resource, CustomBlockRegistryPopulator, PALETTES};
use crate::level::block::JavaBlock;
use crate::level::FireworkColor;
use crate::registry::bedrock_items::{BLOCK_OF_STATE, COMPONENT_BASED, IS_BLOCK, IS_ENTITY_PLACER};
use crate::registry::custom_types::CustomSkull;
use crate::registry::{
    BedrockBlock, BedrockBlockStates, BedrockBlockStateValue, BlockMappings, CustomBlockStates, ItemMapping,
    ItemMappings,
};
use crate::tables::making::{self, Distinct};
use crate::translator::item::{item_details, item_nbt_bytes, java_item};

/// Items without a counterpart in Bedrock, in every version and with every config
///
/// Ported from: `alwaysJavaOnlyItems` in `ItemRegistryPopulator`
const JAVA_ONLY: [&str; 4] =
    ["minecraft:spectral_arrow", "minecraft:tipped_arrow", "minecraft:knowledge_book", "minecraft:debug_stick"];

/// The ones that depend on the config, see `ItemRegistries`
const JAVA_ONLY_WITHOUT_CUSTOM_CONTENT: [&str; 3] =
    ["minecraft:furnace_minecart", "minecraft:test_block", "minecraft:test_instance_block"];

/// Bedrock runtime item state from JSON
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BedrockItemState {
    /// Item name (e.g., "minecraft:stone")
    name: String,
    /// Bedrock runtime ID
    id: i32,
    /// Version
    #[serde(default)]
    version: i32,
    /// Whether this uses component-based items
    #[serde(default)]
    component_based: bool,
    /// Its components as network NBT, empty if it has none
    #[serde(skip)]
    components: Vec<u8>,
}

/// An entry of `items.json`, which belongs to a Java item
#[derive(Debug, Clone, Deserialize)]
struct JavaItemEntry {
    bedrock_identifier: String,
    /// The damage that Bedrock used before every item got its own identifier
    #[serde(default)]
    bedrock_data: i32,
    /// The first Java state of its block, 0 if it has no block
    #[serde(rename = "firstBlockRuntimeId", default)]
    first_block_runtime_id: i32,
    /// The last Java state of its block, if it has several
    #[serde(rename = "lastBlockRuntimeId", default)]
    last_block_runtime_id: i32,
    #[serde(default)]
    is_block: bool,
    /// Whether it places an entity, such as spawn eggs. A custom item in its place does the same.
    #[serde(default)]
    is_entity_placer: bool,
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

/// The block that Bedrock wants for an item
#[derive(Debug, Clone, Copy, PartialEq)]
enum Block {
    None,
    Id(i32),
    /// The one of this Java state, which can be a custom block
    OfState(i32),
}

/// Reads the items of one Bedrock version, as the program did at its start before there was a table
struct ItemMappingsBuilder {
    /// Without any custom ones
    vanilla_blocks: BlockMappings,
    /// Runtime IDs by the names of the version
    bedrock_name_to_id: HashMap<String, i32>,
    /// By Java identifier
    java_items: Arc<IndexMap<String, JavaItemEntry>>,
    /// The block palette of the same version
    blocks: BlockMappings,
    /// The block of each identifier, as far as the creative inventory tells
    creative_blocks: HashMap<String, CreativeBlock>,
    creative_item_groups: Vec<CreativeItemGroup>,
    creative_items: Vec<CreativeItemData>,
    /// The blocks of the creative items, before the ones of `creative_items` are changed
    creative_item_blocks: Vec<Option<i32>>,
    /// The places of the icons among the creative items, with their blocks
    group_icons: Vec<Option<(usize, Option<i32>)>>,
}

/// What it reads
struct Items {
    /// In the order of the Java IDs
    mappings: Vec<ItemMapping>,
    blocks: Vec<Block>,
    /// The Java items that are shown for them
    shown: Vec<usize>,
    creative_items: Vec<CreativeItemData>,
    creative_item_blocks: Vec<Option<i32>>,
}

impl ItemMappingsBuilder {
    fn new(
        bedrock_items: &[BedrockItemState],
        java_items: Arc<IndexMap<String, JavaItemEntry>>,
        blocks: BlockMappings,
        vanilla_blocks: BlockMappings,
    ) -> Self {
        Self {
            bedrock_name_to_id: bedrock_items.iter().map(|item| (item.name.clone(), item.id)).collect(),
            java_items,
            blocks,
            vanilla_blocks,
            creative_blocks: HashMap::new(),
            creative_item_groups: Vec::new(),
            creative_items: Vec::new(),
            creative_item_blocks: Vec::new(),
            group_icons: Vec::new(),
        }
    }

    /// Loads the creative inventory of the version
    ///
    /// Ported from: org/geysermc/geyser/registry/populator/CreativeItemRegistryPopulator.java
    /// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/populator/CreativeItemRegistryPopulator.java
    ///
    /// Custom items and blocks are added to it afterwards, see `custom_content`.
    fn load_creative_items(&mut self, file: CreativeItemsFile) {
        let mut states_by_name: HashMap<&str, Vec<BedrockBlock>> = HashMap::new();
        for block in self.blocks.blocks() {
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
        let mut blocks = Vec::new();

        for item_json in &file.items {
            // Java's JAVA_ONLY_ITEM_FILTER wants to leave out the `empty_map` with a damage of 2, but it
            // is asked before the damage is read and never matches. So players of Geyser see both.
            let Some(&bedrock_runtime_id) = self.bedrock_name_to_id.get(&item_json.id) else {
                panic!("Unknown item definition with identifier {} in the creative items", item_json.id);
            };

            let count = item_json.count.unwrap_or(1).clamp(0, u8::MAX as i32) as u8;
            let block = match &item_json.block_state_b64 {
                Some(b64) => {
                    let (name, states) = decode_block_state(b64);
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
                Some(b64) => STANDARD.decode(b64).unwrap(),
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

            blocks.push(block);
            item_identifiers.push(item_json.id.clone());
            items.push(CreativeItemData::with_group(
                item_data,
                net_id,
                item_json.group_id,
            ));
        }

        let mut groups: Vec<CreativeItemGroup> = Vec::with_capacity(file.groups.len());
        let mut icons = Vec::new();
        for group_json in &file.groups {
            let category = match group_json.category.as_str() {
                "construction" => CreativeItemCategory::Construction,
                "nature" => CreativeItemCategory::Nature,
                "equipment" => CreativeItemCategory::Equipment,
                "items" => CreativeItemCategory::Items,
                "all" => CreativeItemCategory::All,
                "item_command_only" | "itemCommandOnly" => CreativeItemCategory::ItemCommandOnly,
                other => panic!("Unknown creative item group category {other}"),
            };

            let icon = (group_json.icon.id != "minecraft:air").then(|| {
                let icon = item_identifiers.iter().position(|id| id == &group_json.icon.id);
                icon.unwrap_or_else(|| panic!("Creative group {} has no icon", group_json.name))
            });
            icons.push(icon.map(|icon| (icon, blocks[icon])));
            let icon = icon.map_or_else(BedrockItemData::air, |icon| items[icon].item.clone());
            groups.push(CreativeItemGroup::new(category, group_json.name.clone(), icon));
        }

        // As in Java the icons of the groups stay as they were
        for (identifier, entry) in item_identifiers.iter().zip(&mut items) {
            if identifier == "minecraft:firework_rocket" {
                entry.item.nbt_data = rocket_nbt(&entry.item.nbt_data);
            }
        }

        drop(states_by_name);
        self.creative_blocks = creative_blocks;
        self.creative_items = items;
        self.creative_item_groups = groups;
        self.creative_item_blocks = blocks;
        self.group_icons = icons;
    }

    /// The Bedrock block that belongs to an item, and the creative entry that has to use it too
    ///
    /// Ported from: the `firstBlockRuntimeId` part of `ItemRegistryPopulator.populate`.
    fn item_block(
        &self,
        java_identifier: &str,
        bedrock_identifier: &str,
    ) -> (Block, Option<usize>) {
        let blocks = &self.blocks;
        let entry = &self.java_items[java_identifier];
        let first = entry.first_block_runtime_id;
        if first == 0 {
            return (Block::None, None);
        }
        let sample = match self.creative_blocks.get(bedrock_identifier) {
            // Straight from the server, the best chance of an item without problems
            Some(CreativeBlock::One(id)) => return (Block::Id(*id), None),
            Some(CreativeBlock::Several(id)) => *id,
            _ => {
                let listed = self.creative_blocks.get(&entry.bedrock_identifier);
                return (if listed == Some(&CreativeBlock::None) { Block::None } else { Block::OfState(first) }, None);
            }
        };

        // Several blocks share this item, such as the slabs of a stone. The states that all of the
        // Java block's states have in common tell which one it is, and the first of those in the
        // palette is the one some visuals and crafting want.
        let name = blocks.block(sample).expect("it is from the palette").identifier;
        let last = entry.last_block_runtime_id.max(first);
        let mut required: Option<Vec<(&str, BedrockBlockStateValue)>> = None;
        for id in first..=last {
            // Not the custom one that may be shown for it
            let block = self.vanilla_blocks.get_bedrock_block(id);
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
            .unwrap_or_else(|| panic!("Could not find a block match for {java_identifier}"));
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
        (Block::Id(block.runtime_id), creative)
    }

    /// The mappings of a version that lacks what the helper replaces
    ///
    /// Ported from: the loop over the items in `ItemRegistryPopulator.populate`
    fn build(&self, helper: Option<&ConversionHelper>, java_only: &[&str]) -> Items {
        for java_identifier in self.java_items.keys() {
            assert!(JAVA_ITEM_ID_ORDER.contains(&java_identifier.as_str()), "Extra item in mappings? {java_identifier}");
        }
        let mut items = Items {
            mappings: Vec::new(),
            blocks: Vec::new(),
            shown: Vec::new(),
            creative_items: self.creative_items.clone(),
            creative_item_blocks: self.creative_item_blocks.clone(),
        };

        for (java_id, java_identifier) in (0..).zip(JAVA_ITEM_ID_ORDER.iter().copied()) {
            let entry = &self.java_items[java_identifier];
            let shown = helper.map_or(java_identifier, |it| it.remap_item(java_identifier));
            let used = &self.java_items[shown];
            let bedrock_identifier: &'static str = used.bedrock_identifier.clone().leak();
            let bedrock_runtime_id = *self
                .bedrock_name_to_id
                .get(bedrock_identifier)
                .unwrap_or_else(|| panic!("No {bedrock_identifier}, which {java_identifier} needs"));

            let (block, creative) = self.item_block(java_identifier, bedrock_identifier);
            if let (Block::Id(block), Some(index)) = (block, creative) {
                items.creative_items[index].item.block_runtime_id = block;
                items.creative_item_blocks[index] = Some(block);
            }
            // The client gets another item, with the name of this one.
            //
            // On purpose not like Java for the newest palette: Geyser c1372cf gives it `JavaItemRemapper.identity()`,
            // and as that returns every item, its `isJavaOnly` says that none of them exists on Bedrock. So all items
            // get their Java name as a custom name in 26.70, which none of the older palettes does.
            let is_java_only = JAVA_ONLY.contains(&java_identifier)
                || java_only.contains(&java_identifier)
                || helper.is_some_and(|helper| helper.is_java_only(java_identifier));
            items.shown.push(JAVA_ITEM_ID_ORDER.iter().position(|it| *it == shown).unwrap());
            items.blocks.push(block);
            items.mappings.push(ItemMapping {
                java_id,
                bedrock_block_runtime_id: match block {
                    Block::None => None,
                    Block::Id(id) => Some(id),
                    Block::OfState(state) => Some(self.blocks.get_bedrock_block_id(state)),
                },
                bedrock_runtime_id,
                bedrock_identifier,
                vanilla_bedrock_identifier: bedrock_identifier,
                java_identifier,
                translation_string: is_java_only.then(|| &*translation(java_identifier, entry).leak()),
                is_block: entry.is_block,
                is_entity_placer: used.is_entity_placer,
                default_block_state_id: used.first_block_runtime_id,
                bedrock_data: used.bedrock_data,
            });
        }
        items
    }
}

/// The key of the name on Java
fn translation(java_identifier: &str, entry: &JavaItemEntry) -> String {
    let kind = if entry.is_block { "block" } else { "item" };
    format!("{kind}.{}", java_identifier.replace(':', "."))
}

fn read_java_items() -> Arc<IndexMap<String, JavaItemEntry>> {
    Arc::new(serde_json::from_slice(&read_resource("resources/mappings/items.json").unwrap()).unwrap())
}

/// Ported from: `ItemMappings.getItemDefinitions`
fn read_bedrock_items(palette: &str) -> Vec<BedrockItemState> {
    let json = read_resource(&format!("resources/bedrock/runtime_item_states.{palette}.json")).unwrap();
    let mut items: Vec<BedrockItemState> = serde_json::from_slice(&json).unwrap();
    let components = read_gzip_nbt(&format!("resources/bedrock/item_components.{palette}.nbt")).unwrap();
    add_components(&mut items, &components);
    items
}

fn read_creative_items(palette: &str) -> CreativeItemsFile {
    let json = read_resource(&format!("resources/bedrock/creative_items.{palette}.json")).unwrap();
    serde_json::from_slice(&json).unwrap()
}

/// What the files have for a version, with the given blocks
fn read_version(
    palette: &str,
    java_items: &Arc<IndexMap<String, JavaItemEntry>>,
    blocks: BlockMappings,
) -> (Vec<BedrockItemState>, ItemMappingsBuilder) {
    let bedrock_items = read_bedrock_items(palette);
    let vanilla_blocks = BlockMappings::new(palette, CustomBlockStates::new([]).unwrap(), [], Arc::default()).unwrap();
    let mut builder = ItemMappingsBuilder::new(&bedrock_items, Arc::clone(java_items), blocks, vanilla_blocks);
    builder.load_creative_items(read_creative_items(palette));
    (bedrock_items, builder)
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
fn decode_block_state(b64: &str) -> (String, Vec<u8>) {
    let bytes = STANDARD.decode(b64).unwrap();
    let nbtx::Value::Compound(mut tag) = nbtx::from_le_bytes(&mut bytes.as_slice()).unwrap() else {
        panic!("not a compound")
    };
    let (Some(nbtx::Value::String(name)), Some(nbtx::Value::Compound(states))) =
        (tag.remove("name"), tag.remove("states"))
    else {
        panic!("no name or states")
    };
    let states: BTreeMap<_, _> = states
        .into_iter()
        .map(|(key, value)| {
            let value = match value {
                nbtx::Value::Byte(value) => BedrockBlockStateValue::Byte(value as i8),
                nbtx::Value::Int(value) => BedrockBlockStateValue::Int(value),
                nbtx::Value::String(value) => BedrockBlockStateValue::String(value),
                other => panic!("state {key} is {other:?}"),
            };
            (key, value)
        })
        .collect();
    (name, BedrockBlockStates::write(&states))
}

/// Bedrock's blocks of a version, without any custom ones
fn vanilla_blocks(version: usize) -> BlockMappings {
    BlockMappings::new(PALETTES[version].0, CustomBlockStates::new([]).unwrap(), [], Arc::default()).unwrap()
}

/// What stays the same for a whole table, while its versions are added
#[derive(Default)]
struct Shared {
    components: Distinct,
    creative_nbt: Distinct,
    /// The keys of the names that some version needs, by Java ID
    translations: BTreeMap<usize, String>,
}

/// 0 for none, or one more than the ID
fn block_number(block: Option<i32>) -> usize {
    let number = block.map_or(0, |id| id as usize + 1);
    assert!(number < BLOCK_OF_STATE);
    number
}

/// In the order of `bedrock_items::part::version`
fn make_version(palette: &str, version: usize, names: &[String], shared: &mut Shared) -> Vec<u8> {
    let (bedrock_items, builder) = read_version(palette, &read_java_items(), vanilla_blocks(version));
    let items = builder.build(ConversionHelper::for_protocol_version(PALETTES[version].1), &[]);

    let mut definitions: Vec<_> = bedrock_items.iter().collect();
    definitions.sort_unstable_by_key(|item| &item.name);
    let places: HashMap<i32, usize> = definitions.iter().zip(0..).map(|(item, place)| (item.id, place)).collect();
    assert_eq!(places.len(), definitions.len(), "{palette} has an ID twice");
    let place = |id: i32| places[&id];

    for (id, mapping) in items.mappings.iter().enumerate() {
        if mapping.translation_string.is_some() || JAVA_ONLY_WITHOUT_CUSTOM_CONTENT.contains(&mapping.java_identifier) {
            let entry = &builder.java_items[mapping.java_identifier];
            shared.translations.insert(id, translation(mapping.java_identifier, entry));
        }
    }
    let creative = &items.creative_items;
    for (entry, net_id) in creative.iter().zip(1..) {
        let expected = BedrockItemData {
            runtime_id: entry.item.runtime_id,
            damage: entry.item.damage,
            count: 1,
            net_id: net_id as i32,
            nbt_data: entry.item.nbt_data.clone(),
            block_runtime_id: entry.item.block_runtime_id,
            has_blocking_ticks: entry.item.has_blocking_ticks,
            ..Default::default()
        };
        // Everything else is the same for all of them, so it isn't in the table
        assert_eq!(format!("{:?}", entry.item), format!("{expected:?}"), "{palette}");
        assert_eq!(entry.net_id, net_id, "{palette}");
    }
    let groups = &builder.creative_item_groups;
    let icons = &builder.group_icons;

    making::parts([
        making::numbers::<2>(definitions.iter().map(|item| names.binary_search(&item.name).unwrap())),
        making::numbers::<2>(definitions.iter().map(|item| usize::from(i16::try_from(item.id).unwrap() as u16))),
        making::numbers::<2>(definitions.iter().map(|item| shared.components.number_of(&item.components))),
        making::numbers::<1>(definitions.iter().map(|item| {
            let version = item.version as usize;
            assert!(version < COMPONENT_BASED);
            version + if item.component_based { COMPONENT_BASED } else { 0 }
        })),
        making::numbers::<2>(items.shown.iter().copied()),
        making::numbers::<2>(items.mappings.iter().map(|mapping| place(mapping.bedrock_runtime_id))),
        making::numbers::<2>(items.blocks.iter().map(|block| match block {
            Block::None => 0,
            Block::Id(id) => block_number(Some(*id)),
            Block::OfState(_) => BLOCK_OF_STATE,
        })),
        making::numbers::<1>(items.mappings.iter().map(|mapping| usize::from(mapping.translation_string.is_some()))),
        making::numbers::<2>(creative.iter().map(|entry| place(entry.item.runtime_id))),
        making::numbers::<1>(creative.iter().map(|entry| entry.item.damage as usize)),
        making::numbers::<1>(creative.iter().map(|entry| entry.group_id as usize)),
        making::numbers::<2>(items.creative_item_blocks.iter().map(|block| block_number(*block))),
        making::numbers::<1>(creative.iter().map(|entry| shared.creative_nbt.number_of(&entry.item.nbt_data))),
        making::parts(groups.iter().map(|group| &group.name)),
        making::numbers::<1>(groups.iter().map(|group| group.category as usize)),
        making::numbers::<2>(icons.iter().map(|icon| icon.map_or(0, |(place, _)| place + 1))),
        making::numbers::<2>(icons.iter().map(|icon| block_number(icon.and_then(|(_, block)| block)))),
        making::numbers::<1>(groups.iter().map(|group| shared.creative_nbt.number_of(&group.icon.nbt_data))),
    ])
}

#[test]
fn items_table_fits() {
    let mut names: Vec<String> =
        PALETTES.iter().flat_map(|(palette, _)| read_bedrock_items(palette)).map(|item| item.name).collect();
    names.sort_unstable();
    names.dedup();
    let mut shared = Shared::default();
    // The first ones are for items without any
    assert_eq!((shared.components.number_of(b""), shared.creative_nbt.number_of(b"")), (0, 0));
    let versions = PALETTES.iter().enumerate();
    let versions: Vec<_> =
        versions.map(|(version, (palette, _))| make_version(palette, version, &names, &mut shared)).collect();

    let java_items = read_java_items();
    let java_items: Vec<_> = JAVA_ITEM_ID_ORDER.iter().map(|identifier| &java_items[*identifier]).collect();
    let mut by_name: Vec<_> = (0..JAVA_ITEM_ID_ORDER.len()).collect();
    by_name.sort_unstable_by_key(|id| JAVA_ITEM_ID_ORDER[*id]);
    // In the order of `bedrock_items::part`
    let table = making::parts([
        making::sorted_parts(&names),
        making::parts(shared.components.parts),
        making::parts(shared.creative_nbt.parts),
        making::numbers::<2>(by_name),
        making::numbers::<2>(java_items.iter().map(|item| item.first_block_runtime_id as usize)),
        making::numbers::<1>(java_items.iter().map(|item| item.bedrock_data as usize)),
        making::numbers::<1>(java_items.iter().map(|item| {
            (if item.is_block { IS_BLOCK } else { 0 }) + if item.is_entity_placer { IS_ENTITY_PLACER } else { 0 }
        })),
        making::parts((0..java_items.len()).map(|id| shared.translations.get(&id).map_or("", String::as_str))),
        making::parts(versions),
    ]);
    making::check("items.bin", include_bytes!("../../../tables/items.bin"), &table);
}

/// `ItemMappings.getMapping(ItemData)` as the program did it before there was a table
fn mapping_of(
    mappings: &[ItemMapping],
    definitions: &HashMap<&str, i32>,
    data: &BedrockItemData,
) -> Option<ItemMapping> {
    let by_identifier = |name: &str| mappings.iter().find(|mapping| mapping.java_identifier == name).copied();
    let named = |name: &str| definitions.get(name) == Some(&data.runtime_id);
    if named("minecraft:lodestone_compass") {
        return by_identifier("minecraft:compass");
    }
    if (0..16).any(|level| named(&format!("minecraft:light_block_{level}"))) {
        return by_identifier("minecraft:light");
    }
    const VARYING_DAMAGE: [&str; 8] = [
        "arrow", "firework_star", "goat_horn", "ominous_bottle", "potion", "splash_potion", "lingering_potion",
        "suspicious_stew",
    ];
    let candidates = || mappings.iter().filter(|mapping| mapping.bedrock_runtime_id == data.runtime_id);
    let is_block =
        data.block_runtime_id != 0 || candidates().any(|mapping| mapping.bedrock_block_runtime_id == Some(0));
    let found = candidates().find(|mapping| {
        let fits = if is_block && data.damage == 0 {
            mapping.bedrock_block_runtime_id == Some(data.block_runtime_id)
        } else {
            let name = mapping.java_identifier.trim_start_matches("minecraft:");
            mapping.bedrock_data == data.damage || VARYING_DAMAGE.contains(&name)
        };
        fits && mapping.translation_string.is_none() && mapping.java_identifier != "minecraft:furnace_minecart"
    });
    found.copied()
}

/// Compares everything that the program uses with what the files have
fn assert_same_items(version: usize, blocks: impl Fn() -> BlockMappings, java_only: &[&str]) {
    let (palette, protocol) = PALETTES[version];
    let (bedrock_items, builder) = read_version(palette, &read_java_items(), blocks());
    let expected = builder.build(ConversionHelper::for_protocol_version(protocol), java_only);
    let mappings = ItemMappings::new(version, Arc::new(blocks()), java_only);

    assert!(mappings.iter().eq(expected.mappings.iter().copied()), "{palette}");
    for expected in &expected.mappings {
        assert_eq!(mappings.get_mapping(expected.java_id), Some(*expected), "{palette}");
        assert_eq!(mappings.get_by_identifier(expected.java_identifier), Some(*expected), "{palette}");
    }
    for unknown in [i32::MIN, -1, JAVA_ITEM_ID_ORDER.len() as i32, i32::MAX] {
        assert_eq!(mappings.get_mapping(unknown), None);
    }
    for unknown in ["", "minecraft:nothing", "zzz"] {
        assert!(mappings.get_by_identifier(unknown).is_none() && mappings.get_bedrock_definition(unknown).is_none());
    }

    let definitions: Vec<_> = mappings.item_definitions(protocol).collect();
    let expected_definitions = bedrock_items.iter().map(|item| ItemDefinition {
        identifier: item.name.clone(),
        runtime_id: item.id as i16,
        component_based: item.component_based,
        version: ItemVersion::from_id(item.version.into()).unwrap(),
        component_data: item.components.clone(),
    });
    let expected_definitions: Vec<_> = expected_definitions.collect();
    assert_eq!(definitions, expected_definitions, "{palette}");
    let ids: HashMap<&str, i32> = bedrock_items.iter().map(|item| (item.name.as_str(), item.id)).collect();
    for (name, id) in &ids {
        assert_eq!(mappings.get_bedrock_definition(name), Some(*id), "{palette} {name}");
    }
    assert_eq!(Some(&mappings.highest_vanilla_id()), ids.values().max());

    let creative: Vec<_> = mappings.creative_items().collect();
    assert_eq!(format!("{creative:?}"), format!("{:?}", expected.creative_items), "{palette}");
    let groups: Vec<_> = mappings.creative_item_groups().collect();
    assert_eq!(format!("{groups:?}"), format!("{:?}", builder.creative_item_groups), "{palette}");
    assert!(mappings.creative_item(creative.len()).is_none());

    let packets = mappings.packets(protocol, protocol);
    let definitions = ItemComponentPacket { items: expected_definitions };
    assert_eq!(packets.definitions.unwrap(), packet(definitions, protocol), "{palette}");
    let content = CreativeContentPacket::with_groups(builder.creative_item_groups.clone(), expected.creative_items);
    assert_eq!(packets.creative_content.unwrap(), packet(content, protocol), "{palette}");

    // Everything the client has, and every item without a block, with a block and with a damage value
    let creative = creative.into_iter().map(|entry| entry.item);
    let own = expected.mappings.iter().map(|mapping| BedrockItemData {
        block_runtime_id: mapping.bedrock_block_runtime_id.unwrap_or(0),
        ..BedrockItemData::new(mapping.bedrock_runtime_id, 1, mapping.bedrock_data)
    });
    let others = ids.values().flat_map(|id| [0, 1, 3].map(|damage| BedrockItemData::new(*id, 1, damage)));
    let unknown = [i32::MIN, -5000, 0, 5000, 70_000, i32::MAX].map(|id| BedrockItemData::new(id, 1, 0));
    for item in creative.chain(own).chain(others).chain(unknown) {
        let expected = mapping_of(&expected.mappings, &ids, &item);
        assert_eq!(mappings.mapping_of(&item), expected, "{palette} {item:?}");
    }
}

/// The client doesn't show the fireworks of a rocket, as that is a data driven item, so they become lore
///
/// Ported from: the last loop over `creativeItems` in `ItemRegistryPopulator.populate`
fn rocket_nbt(nbt: &[u8]) -> Vec<u8> {
    use nbtx::Value;

    let Ok(Value::Compound(tag)) = nbtx::from_le_bytes(&mut &*nbt) else { return Vec::new() };
    let Some(fireworks) = java_item::fireworks(&tag) else { return Vec::new() };
    let (fireworks, lore) = item_details::rocket(&fireworks);
    let lore = Value::List(lore.into_iter().map(Value::String).collect());
    let display = Value::Compound(HashMap::from([("Lore".to_string(), lore)]));
    item_nbt_bytes(Value::Compound(HashMap::from([
        ("Fireworks".to_string(), fireworks),
        ("display".to_string(), display),
    ])))
}

#[test]
fn rockets_in_the_creative_menu_show_their_fireworks() {
    use nbtx::Value;

    let line = |parts: &[&str]| {
        let parts: Vec<_> = parts.iter().map(|part| format!(r#"{{"translate":"{part}"}}"#)).collect();
        format!(r#"{{"rawtext":[{}]}}"#, parts.join(","))
    };
    let flight = line(&["§r", "item.fireworks.flight", " 1"]);
    let shape = line(&["§r  ", "item.fireworksCharge.type.0"]);
    for (version, (palette, _)) in PALETTES.into_iter().enumerate() {
        let mappings = ItemMappings::new(version, Arc::new(vanilla_blocks(version)), &[]);
        let rocket = mappings.get_bedrock_definition("minecraft:firework_rocket").unwrap();
        let rockets = mappings.creative_items().filter(|entry| entry.item.runtime_id == rocket);
        let shown = rockets.map(|entry| {
            let Ok(Value::Compound(tag)) = nbtx::from_le_bytes(&mut entry.item.nbt_data.as_slice()) else {
                panic!("{palette} has a rocket without a tag")
            };
            let Value::Compound(display) = &tag["display"] else { panic!("{:?}", tag["display"]) };
            let Value::List(lore) = &display["Lore"] else { panic!("{display:?}") };
            // Whoever takes it still gets the same rocket on the server
            let fireworks = java_item::fireworks(&tag).unwrap();
            let lore = lore.iter().map(|line| match line {
                Value::String(line) => line.clone(),
                other => panic!("{other:?}"),
            });
            (lore.collect::<Vec<_>>(), fireworks.explosions.first().map(|explosion| explosion.colors.clone()))
        });
        let mut shown: Vec<_> = shown.collect();
        assert_eq!(shown.len(), 17, "{palette}");
        // Java changes the rockets after it made the groups
        let icons = mappings.creative_item_groups().map(|group| group.icon);
        let icons: Vec<_> = icons.filter(|icon| icon.runtime_id == rocket).collect();
        assert_eq!(icons.len(), 1, "{palette}");
        let icon: Value = nbtx::from_le_bytes(&mut icons[0].nbt_data.as_slice()).unwrap();
        let Value::Compound(icon) = icon else { panic!("{icon:?}") };
        assert!(icon.contains_key("Fireworks") && !icon.contains_key("display"), "{palette}: {icon:?}");
        assert_eq!(shown[0], (vec![flight.clone()], None), "{palette}");
        let black = line(&["§r  ", "item.fireworksCharge.black", " "]);
        let black = (vec![flight.clone(), shape.clone(), black], Some(vec![FireworkColor::Black.rgb_value()]));
        assert_eq!(shown[1], black, "{palette}");
        shown.sort();
        shown.dedup();
        assert_eq!(shown.len(), 17, "{palette} has rockets that look the same");

        // Java makes the lore after it chose the icons
        let icon = mappings.creative_item_groups().map(|group| group.icon).find(|icon| icon.runtime_id == rocket);
        let Ok(Value::Compound(tag)) = nbtx::from_le_bytes(&mut icon.unwrap().nbt_data.as_slice()) else {
            panic!("the icon of {palette} has no tag")
        };
        assert!(tag.contains_key("Fireworks") && !tag.contains_key("display"), "{palette} {tag:?}");
    }
}

/// A packet as a session sends it
fn packet<P: VersionedPacket>(packet: P, protocol: i32) -> bytes::Bytes {
    use bedrock_protocol_rs::types::VarIntWrite;

    let mut bytes = bytes::BytesMut::new();
    bytes.write_unsigned_var_int(P::packet_id());
    packet.serialize(&mut bytes, protocol).unwrap();
    bytes.freeze()
}

#[test]
fn every_version_has_the_items_of_its_files() {
    for version in 0..PALETTES.len() {
        for java_only in [&[][..], &JAVA_ONLY_WITHOUT_CUSTOM_CONTENT] {
            assert_same_items(version, || vanilla_blocks(version), java_only);
        }
    }
}

/// They move the blocks of Bedrock, and can replace the one of an item
#[test]
fn items_have_the_right_blocks_next_to_custom_ones() {
    let skulls = ["abc", "def", "0123"].map(|hash| CustomSkull::new(hash).unwrap());
    let states = skulls
        .iter()
        .flat_map(|skull| CustomBlockRegistryPopulator::custom_block_states(skull.block.as_ref()))
        .map(|entry| super::block::bedrock_state(&entry).unwrap());
    let states = CustomBlockStates::new(states).unwrap();
    let shown = states.find(skulls[1].identifier(), &skulls[1].floor_state(3)).unwrap();
    for (version, (palette, protocol)) in PALETTES.into_iter().enumerate() {
        let (_, builder) = read_version(palette, &read_java_items(), vanilla_blocks(version));
        let items = builder.build(ConversionHelper::for_protocol_version(protocol), &[]);
        let overridden = items.blocks.iter().find_map(|block| match block {
            Block::OfState(state) => Some(*state),
            _ => None,
        });
        let overridden = overridden.expect("an item with the block of its Java state");
        // The block that Bedrock itself has for a Java block still tells which one an item gets
        for overridden in [overridden..overridden + 1, 0..JavaBlock::vanilla_states() as i32] {
            let overrides = overridden.map(|state| (state, shown));
            let blocks = || BlockMappings::new(palette, states, overrides.clone(), Arc::default()).unwrap();
            let moved = blocks().runtime_id_of(vanilla_blocks(version).len() - 1);
            assert_ne!(moved as usize, vanilla_blocks(version).len() - 1, "{palette}");
            assert_same_items(version, blocks, &[]);

            // Only an item without an own block in the creative inventory can have the custom one
            let mappings = ItemMappings::new(version, Arc::new(blocks()), &[]);
            let (vanilla, blocks) = (vanilla_blocks(version), blocks());
            for (mapping, block) in mappings.iter().zip(&items.blocks) {
                if let Block::Id(id) = block {
                    let expected = vanilla.block(*id).unwrap();
                    let block = blocks.block(mapping.bedrock_block_runtime_id.unwrap()).unwrap();
                    assert_eq!((block.identifier, block.states), (expected.identifier, expected.states), "{palette}");
                }
            }
        }
    }
}
