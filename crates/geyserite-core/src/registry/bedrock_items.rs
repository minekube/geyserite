//! The items of each Bedrock version, and which of them belongs to a Java item
//!
//! Ported from: org/geysermc/geyser/registry/type/ItemMapping.java
//! Ported from: org/geysermc/geyser/registry/type/ItemMappings.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/registry/type
//!
//! What belongs to the games is read from `tables/items.bin`, which `populator::item_table` makes.
//! Only what custom items and custom blocks change is kept in memory.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, LazyLock};

use bedrock_protocol_rs::packet::{
    CreativeContentPacket, CreativeItemCategory, CreativeItemData, CreativeItemGroup, ItemComponentPacket,
    ItemData, ItemDefinition, ItemVersion, VersionedPacket, BLOCKING_ITEM_IDENTIFIER,
};
use bedrock_protocol_rs::types::VarIntWrite;
use bytes::{Bytes, BytesMut};
use geyserite_api::item::custom::v2::NonVanillaCustomItemDefinition;
use parking_lot::Mutex;

use super::populator::custom_content::CustomBlockItems;
use super::populator::custom_item_context::CustomItemContext;
use super::populator::item_id_order::JAVA_ITEM_ID_ORDER;
use super::BlockMappings;
use crate::item::CustomItems;
use crate::tables::{Numbers, Parts};

static TABLE: Parts = Parts::new(include_bytes!("../../tables/items.bin"));

/// The parts of the table
pub(super) mod part {
    /// The different identifiers of Bedrock's items, sorted
    pub const NAMES: usize = 0;
    /// The different components of Bedrock's items as network NBT, the first one is empty
    pub const COMPONENTS: usize = 1;
    /// The different user data of the creative inventory, the first one is empty
    pub const CREATIVE_NBT: usize = 2;
    /// The Java IDs in the order of their identifiers
    pub const JAVA_BY_NAME: usize = 3;
    /// The first block state of each Java item, 0 if it has no block
    pub const FIRST_STATES: usize = 4;
    /// The damage that Bedrock used before every item got its own identifier
    pub const DATA: usize = 5;
    /// See [`super::IS_BLOCK`]
    pub const JAVA_FLAGS: usize = 6;
    /// The key of the name for each Java item that some version doesn't have, otherwise empty
    pub const TRANSLATIONS: usize = 7;
    /// What is different in each version, a list in the order of `PALETTES`
    pub const VERSIONS: usize = 8;

    /// The parts of each version
    pub mod version {
        /// The items that Bedrock has: the numbers of their names, which are sorted
        pub const NAMES: usize = 0;
        /// Their runtime IDs as `i16`
        pub const IDS: usize = 1;
        pub const COMPONENTS: usize = 2;
        /// Their `ItemVersion`, and [`super::super::COMPONENT_BASED`]
        pub const FLAGS: usize = 3;
        /// For each Java item the one that is shown for it, which is itself if Bedrock has it
        pub const SHOWN: usize = 4;
        /// For each Java item the place of the Bedrock item in the lists above
        pub const ITEMS: usize = 5;
        /// For each Java item the block that Bedrock wants for it: 0 for none,
        /// [`super::super::BLOCK_OF_STATE`], or one more than its ID without custom blocks
        pub const BLOCKS: usize = 6;
        /// For each Java item whether Bedrock has nothing like it
        pub const JAVA_ONLY: usize = 7;
        /// The creative inventory: the place of each item in the lists above
        pub const CREATIVE_ITEMS: usize = 8;
        pub const CREATIVE_DAMAGE: usize = 9;
        pub const CREATIVE_GROUPS: usize = 10;
        /// 0 for none, or one more than the ID without custom blocks
        pub const CREATIVE_BLOCKS: usize = 11;
        pub const CREATIVE_NBT: usize = 12;
        /// The groups of the creative inventory
        pub const GROUP_NAMES: usize = 13;
        pub const GROUP_CATEGORIES: usize = 14;
        /// 0 for none, or one more than the place in the creative inventory
        pub const GROUP_ICONS: usize = 15;
        /// The blocks of the icons, like [`CREATIVE_BLOCKS`]
        pub const GROUP_BLOCKS: usize = 16;
        /// The NBT of the icons, like [`CREATIVE_NBT`]. A rocket doesn't have the lore here that it has there.
        pub const GROUP_NBT: usize = 17;
    }
}

/// The item is a block
pub(super) const IS_BLOCK: usize = 1;
/// The item places an entity, such as spawn eggs
pub(super) const IS_ENTITY_PLACER: usize = 2;
/// Next to the version of a Bedrock item
pub(super) const COMPONENT_BASED: usize = 4;
/// The item has the block of the first Java state, which a custom block can replace
pub(super) const BLOCK_OF_STATE: usize = 0xffff;

/// Item mapping between Java and Bedrock
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemMapping {
    /// Java item ID
    pub java_id: i32,
    /// Bedrock runtime ID
    pub bedrock_runtime_id: i32,
    /// Bedrock item ID (string)
    pub bedrock_identifier: &'static str,
    /// The same, but not changed by a custom block that takes the place of the item's block
    pub vanilla_bedrock_identifier: &'static str,
    /// Java item identifier
    pub java_identifier: &'static str,
    /// Whether this is a block item
    pub is_block: bool,
    /// Whether this mapping represents a Bedrock entity placer (principally spawn eggs). A custom
    /// item in its place does the same.
    ///
    /// Ported from: `GeyserMappingItem.isEntityPlacer`
    pub is_entity_placer: bool,
    /// The Bedrock block that belongs to this item, `None` if Bedrock wants none
    ///
    /// Ported from: `ItemMapping.getBedrockBlockDefinition()`
    pub bedrock_block_runtime_id: Option<i32>,
    /// The first Java state of the block, 0 if it has none
    pub default_block_state_id: i32,
    /// The damage that Bedrock used before every item got its own identifier. Several items can
    /// still have one identifier, and differ in this. For most of them it is 0.
    ///
    /// Ported from: `ItemMapping.getBedrockData()`
    pub bedrock_data: i32,
    /// The key of the name, for items that Bedrock has no name for
    pub translation_string: Option<&'static str>,
}

/// Text that stays until the process ends, as the names in the table do
pub(super) fn keep(text: &str) -> &'static str {
    static KEPT: LazyLock<Mutex<HashSet<&'static str>>> = LazyLock::new(Mutex::default);
    let mut kept = KEPT.lock();
    kept.get(text).copied().unwrap_or_else(|| {
        let text = text.to_string().leak();
        kept.insert(text);
        text
    })
}

/// Items whose `ignoreDamage` is true, and suspicious stew
const VARYING_DAMAGE: [&str; 8] = [
    "minecraft:arrow",
    "minecraft:firework_star",
    "minecraft:goat_horn",
    "minecraft:ominous_bottle",
    "minecraft:potion",
    "minecraft:splash_potion",
    "minecraft:lingering_potion",
    "minecraft:suspicious_stew",
];

/// The Java ID of an item of vanilla
fn java_id(identifier: &str) -> Option<i32> {
    let by_name = TABLE.numbers::<2>(part::JAVA_BY_NAME);
    let index = by_name.partition_point(|id| JAVA_ITEM_ID_ORDER[id] < identifier);
    let id = by_name.get(index)?;
    (JAVA_ITEM_ID_ORDER[id] == identifier).then_some(id as i32)
}

/// The items of a Bedrock version as the table has them
#[derive(Debug, Clone, Copy)]
struct VersionItems(Parts);

impl VersionItems {
    fn column<const SIZE: usize>(self, part: usize) -> Numbers<SIZE> {
        self.0.numbers(part)
    }

    fn name(self, item: usize) -> &'static str {
        TABLE.parts(part::NAMES).text(self.column::<2>(part::version::NAMES).at(item))
    }

    fn runtime_id(self, item: usize) -> i32 {
        i32::from(self.column::<2>(part::version::IDS).at(item) as u16 as i16)
    }

    fn named(self, identifier: &str) -> Option<usize> {
        let name = TABLE.parts(part::NAMES).find(identifier)?;
        let names = self.column::<2>(part::version::NAMES);
        let item = names.partition_point(|other| other < name);
        (names.get(item) == Some(name)).then_some(item)
    }

    fn with_id(self, runtime_id: i32) -> Option<usize> {
        let id = usize::from(i16::try_from(runtime_id).ok()? as u16);
        self.column::<2>(part::version::IDS).iter().position(|other| other == id)
    }

    fn definitions(self) -> impl Iterator<Item = ItemDefinition> {
        let flags = self.column::<1>(part::version::FLAGS);
        let components = self.column::<2>(part::version::COMPONENTS);
        flags.iter().enumerate().map(move |(item, flags)| ItemDefinition {
            identifier: self.name(item).to_string(),
            runtime_id: self.runtime_id(item) as i16,
            component_based: flags & COMPONENT_BASED != 0,
            version: ItemVersion::from_id((flags & !COMPONENT_BASED) as i64).unwrap_or_default(),
            component_data: TABLE.parts(part::COMPONENTS).at(components.at(item)).to_vec(),
        })
    }
}

/// What custom items and blocks change in the creative inventory
#[derive(Debug, Default)]
struct CreativeChanges {
    /// By their places
    replaced: BTreeMap<usize, CreativeItemData>,
    /// After the ones of Bedrock
    items: Vec<CreativeItemData>,
    /// After the ones of Bedrock
    groups: Vec<CreativeItemGroup>,
}

/// The packets with all items of a version, which are the same for every player that has it
#[derive(Debug, Clone)]
pub struct ItemPackets {
    protocol: i32,
    codec: i32,
    /// `ItemComponentPacket`: all items of the version, and the custom ones
    pub definitions: Option<Bytes>,
    /// `CreativeContentPacket`
    pub creative_content: Option<Bytes>,
}

/// The items of a Bedrock version. All its players share them.
#[derive(Debug)]
pub struct ItemMappings {
    version: VersionItems,
    blocks: Arc<BlockMappings>,
    /// Java items that Bedrock could have, but not with this config
    java_only: Vec<i32>,
    /// The items that vanilla doesn't have, and the ones that are shown as a custom block, by Java ID
    changed: BTreeMap<i32, ItemMapping>,
    /// The Java IDs of the items that vanilla doesn't have
    non_vanilla_ids: HashMap<&'static str, i32>,
    /// The items that vanilla Java doesn't have, by the ids the Java server has for them
    non_vanilla_items: HashMap<i32, Arc<dyn NonVanillaCustomItemDefinition>>,
    custom_block_items: CustomBlockItems,
    /// By the ids of the Java items they are shown for
    custom_items: HashMap<i32, CustomItems>,
    creative: CreativeChanges,
    packets: Mutex<Vec<ItemPackets>>,
}

impl ItemMappings {
    /// The items without any custom ones. `version` is its place in `PALETTES`, and `java_only` has
    /// the identifiers of items that Bedrock could have, but not with this config.
    pub fn new(version: usize, blocks: Arc<BlockMappings>, java_only: &[&str]) -> Self {
        Self {
            version: VersionItems(TABLE.parts(part::VERSIONS).parts(version)),
            blocks,
            java_only: java_only.iter().filter_map(|identifier| java_id(identifier)).collect(),
            changed: BTreeMap::new(),
            non_vanilla_ids: HashMap::new(),
            non_vanilla_items: HashMap::new(),
            custom_block_items: CustomBlockItems::default(),
            custom_items: HashMap::new(),
            creative: CreativeChanges::default(),
            packets: Mutex::default(),
        }
    }

    /// The runtime ID of the Bedrock item with this identifier
    ///
    /// Ported from: `ItemMappings.getDefinition(String)`
    pub fn get_bedrock_definition(&self, identifier: &str) -> Option<i32> {
        Some(self.version.runtime_id(self.version.named(identifier)?))
    }

    /// The highest runtime ID of Bedrock's own items
    pub fn highest_vanilla_id(&self) -> i32 {
        let items = 0..self.version.column::<2>(part::version::IDS).len();
        items.map(|item| self.version.runtime_id(item)).max().unwrap_or(0)
    }

    pub fn custom_block_items(&self) -> &CustomBlockItems {
        &self.custom_block_items
    }

    pub fn set_custom_block_items(&mut self, items: CustomBlockItems) {
        self.custom_block_items = items;
    }

    pub fn custom_items(&self, java_id: i32) -> Option<&CustomItems> {
        self.custom_items.get(&java_id)
    }

    pub fn set_custom_items(&mut self, items: HashMap<i32, CustomItems>) {
        self.custom_items = items;
    }

    /// Whether the item comes from a mod of the Java server
    ///
    /// Ported from: `ItemMappings.getNonVanillaCustomItemIds`
    pub fn is_non_vanilla(&self, java_id: i32) -> bool {
        self.non_vanilla_items.contains_key(&java_id)
    }

    pub fn add_non_vanilla_item(
        &mut self,
        definition: Arc<dyn NonVanillaCustomItemDefinition>,
        mapping: ItemMapping,
    ) {
        self.non_vanilla_items.insert(mapping.java_id, definition);
        self.non_vanilla_ids.insert(mapping.java_identifier, mapping.java_id);
        self.changed.insert(mapping.java_id, mapping);
    }

    /// Changes the mapping of an item that vanilla has
    pub fn replace(&mut self, mapping: ItemMapping) {
        self.changed.insert(mapping.java_id, mapping);
    }

    /// What the client has to know about the custom items. This isn't kept, as it is only sent
    /// while joining and needs a lot more memory than the items themselves.
    pub fn custom_item_definitions(&self, protocol: i32) -> impl Iterator<Item = ItemDefinition> + '_ {
        let items = self.custom_items.iter().filter_map(|(java_id, items)| {
            let mapping = self.get_mapping(*java_id)?;
            Some(items.iter().map(move |item| (mapping, item)))
        });
        let contexts = items.flatten().map(move |(mapping, item)| {
            CustomItemContext::new(item.definition.clone(), mapping, item.runtime_id, protocol)
        });
        let non_vanilla = self.non_vanilla_items.iter().filter_map(move |(java_id, definition)| {
            let runtime_id = self.get_mapping(*java_id)?.bedrock_runtime_id;
            Some(CustomItemContext::non_vanilla(definition.clone(), runtime_id, protocol))
        });
        let contexts = contexts.chain(non_vanilla);
        contexts.filter_map(Result::ok).map(|context| context.item_definition())
    }

    /// All items that a client has to know
    ///
    /// Ported from: `ItemMappings.getItemDefinitions`
    pub fn item_definitions(&self, protocol: i32) -> impl Iterator<Item = ItemDefinition> + '_ {
        let block_items = self.custom_block_items.items.values().map(|item| item.definition.clone());
        self.version.definitions().chain(self.custom_item_definitions(protocol)).chain(block_items)
    }

    /// The packets for a protocol version that has these items. They are made for the first player who
    /// needs them.
    pub fn packets(&self, protocol: i32, codec: i32) -> ItemPackets {
        let mut packets = self.packets.lock();
        if let Some(packets) = packets.iter().find(|it| (it.protocol, it.codec) == (protocol, codec)) {
            return packets.clone();
        }
        let made = ItemPackets {
            protocol,
            codec,
            definitions: write_packet(&ItemComponentPacket { items: self.item_definitions(protocol).collect() }, codec),
            creative_content: write_packet(
                &CreativeContentPacket::with_groups(
                    self.creative_item_groups().collect(),
                    self.creative_items().collect(),
                ),
                codec,
            ),
        };
        packets.push(made.clone());
        made
    }

    /// The runtime ID of a block, from what the table has for it
    fn block(&self, block: usize) -> Option<i32> {
        block.checked_sub(1).map(|block| self.blocks.runtime_id_of(block))
    }

    /// The groups of the creative inventory
    ///
    /// Ported from: `ItemMappings.getCreativeItemGroups`
    pub fn creative_item_groups(&self) -> impl Iterator<Item = CreativeItemGroup> + '_ {
        let icons = self.version.column::<2>(part::version::GROUP_ICONS);
        let blocks = self.version.column::<2>(part::version::GROUP_BLOCKS);
        let nbt = self.version.column::<1>(part::version::GROUP_NBT);
        let groups = self.vanilla_groups().enumerate().map(move |(group, (category, name))| {
            let icon = icons.at(group).checked_sub(1).map_or_else(ItemData::air, |index| ItemData {
                block_runtime_id: self.block(blocks.at(group)).unwrap_or(0),
                nbt_data: TABLE.parts(part::CREATIVE_NBT).at(nbt.at(group)).to_vec(),
                ..self.vanilla_creative_item(index).item
            });
            CreativeItemGroup::new(category, name, icon)
        });
        groups.chain(self.creative.groups.iter().cloned())
    }

    fn vanilla_groups(&self) -> impl ExactSizeIterator<Item = (CreativeItemCategory, &'static str)> {
        let names = self.version.0.parts(part::version::GROUP_NAMES);
        let categories = self.version.column::<1>(part::version::GROUP_CATEGORIES);
        categories.iter().enumerate().map(move |(group, category)| {
            (CreativeItemCategory::from_id(category as i64).unwrap_or_default(), names.text(group))
        })
    }

    /// The creative inventory
    ///
    /// Ported from: `ItemMappings.getCreativeItems`
    pub fn creative_items(&self) -> impl Iterator<Item = CreativeItemData> + '_ {
        (0..).map_while(|index| self.creative_item(index))
    }

    /// An entry of the creative inventory. Its `net_id` is one more than its index.
    pub fn creative_item(&self, index: usize) -> Option<CreativeItemData> {
        let vanilla = self.vanilla_creative_items();
        if index >= vanilla {
            return self.creative.items.get(index - vanilla).cloned();
        }
        let replaced = self.creative.replaced.get(&index);
        Some(replaced.cloned().unwrap_or_else(|| self.vanilla_creative_item(index)))
    }

    fn vanilla_creative_items(&self) -> usize {
        self.version.column::<2>(part::version::CREATIVE_ITEMS).len()
    }

    fn vanilla_creative_item(&self, index: usize) -> CreativeItemData {
        let bytes = |part| self.version.column::<1>(part).at(index);
        let item = self.version.column::<2>(part::version::CREATIVE_ITEMS).at(index);
        let block = self.version.column::<2>(part::version::CREATIVE_BLOCKS).at(index);
        let net_id = index as u32 + 1;
        let item = ItemData {
            runtime_id: self.version.runtime_id(item),
            damage: bytes(part::version::CREATIVE_DAMAGE) as i32,
            count: 1,
            net_id: net_id as i32,
            nbt_data: TABLE.parts(part::CREATIVE_NBT).at(bytes(part::version::CREATIVE_NBT)).to_vec(),
            block_runtime_id: self.block(block).unwrap_or(0),
            // The shield is followed by a number in every packet. A client reads the wrong bytes if
            // it's missing.
            has_blocking_ticks: self.version.name(item) == BLOCKING_ITEM_IDENTIFIER,
            ..Default::default()
        };
        CreativeItemData::with_group(item, net_id, bytes(part::version::CREATIVE_GROUPS) as u32)
    }

    /// Adds an item to the creative inventory
    pub fn add_creative_item(
        &mut self,
        item: i32,
        block: i32,
        category: CreativeItemCategory,
        group: Option<&str>,
    ) {
        let index = self.vanilla_creative_items() + self.creative.items.len();
        let entry = creative_entry(item, block, index, self.creative_group(category, group));
        self.creative.items.push(entry);
    }

    /// Changes an item that Bedrock has in its creative inventory
    pub fn replace_creative_item(
        &mut self,
        index: usize,
        item: i32,
        block: i32,
        category: CreativeItemCategory,
        group: Option<&str>,
    ) {
        let entry = creative_entry(item, block, index, self.creative_group(category, group));
        self.creative.replaced.insert(index, entry);
    }

    /// The group with this name, otherwise the last one of the category
    ///
    /// Ported from: `ItemRegistryPopulator.getCreativeIndex`
    fn creative_group(&mut self, category: CreativeItemCategory, name: Option<&str>) -> u32 {
        let (mut named, mut of_category, mut groups) = (None, None, 0);
        let mut look_at = |its_category, its_name: &str| {
            if name.is_some_and(|name| !name.is_empty() && its_name == name) {
                named = Some(groups);
            }
            if its_category == category {
                of_category = Some(groups);
            }
            groups += 1;
        };
        self.vanilla_groups().for_each(|(category, name)| look_at(category, name));
        self.creative.groups.iter().for_each(|group| look_at(group.category, &group.name));
        let index = named.or(of_category).unwrap_or_else(|| {
            // Only added when it's needed, as a group without items crashes the client
            self.creative.groups.push(CreativeItemGroup::new(category, "", ItemData::air()));
            groups
        });
        index as u32
    }

    /// The mapping of a Java item
    pub fn get_mapping(&self, java_id: i32) -> Option<ItemMapping> {
        if let Some(changed) = self.changed.get(&java_id) {
            return Some(*changed);
        }
        let id = usize::try_from(java_id).ok()?;
        let java_identifier = JAVA_ITEM_ID_ORDER.get(id)?;
        let version = self.version;
        let shown = version.column::<2>(part::version::SHOWN).at(id);
        let item = version.column::<2>(part::version::ITEMS).at(id);
        let first_states = TABLE.numbers::<2>(part::FIRST_STATES);
        let flags = |id| TABLE.numbers::<1>(part::JAVA_FLAGS).at(id);
        let bedrock_identifier = version.name(item);
        let is_java_only =
            version.column::<1>(part::version::JAVA_ONLY).at(id) != 0 || self.java_only.contains(&java_id);
        Some(ItemMapping {
            java_id,
            bedrock_runtime_id: version.runtime_id(item),
            bedrock_identifier,
            vanilla_bedrock_identifier: bedrock_identifier,
            java_identifier,
            is_block: flags(id) & IS_BLOCK != 0,
            is_entity_placer: flags(shown) & IS_ENTITY_PLACER != 0,
            bedrock_block_runtime_id: match version.column::<2>(part::version::BLOCKS).at(id) {
                BLOCK_OF_STATE => Some(self.blocks.get_bedrock_block_id(first_states.at(id) as i32)),
                block => self.block(block),
            },
            default_block_state_id: first_states.at(shown) as i32,
            bedrock_data: TABLE.numbers::<1>(part::DATA).at(shown) as i32,
            translation_string: is_java_only.then(|| TABLE.parts(part::TRANSLATIONS).text(id)),
        })
    }

    /// Get the mapping for an item by its Java identifier
    pub fn get_by_identifier(&self, identifier: &str) -> Option<ItemMapping> {
        let non_vanilla = self.non_vanilla_ids.get(identifier).copied();
        self.get_mapping(non_vanilla.or_else(|| java_id(identifier))?)
    }

    /// The mapping an item of Bedrock belongs to
    ///
    /// Ported from: `ItemMappings.getMapping(ItemData)`
    pub fn mapping_of(&self, data: &ItemData) -> Option<ItemMapping> {
        let definition = data.runtime_id;
        let item = self.version.with_id(definition);
        match item.map(|item| self.version.name(item)) {
            Some("minecraft:lodestone_compass") => return self.get_by_identifier("minecraft:compass"),
            // One for each level
            Some(name) if name.starts_with("minecraft:light_block_") => {
                return self.get_by_identifier("minecraft:light");
            }
            _ => {}
        }

        let candidates = || {
            let items = self.version.column::<2>(part::version::ITEMS).iter().zip(0..);
            let vanilla = items.filter(move |(other, _)| Some(*other) == item).map(|(_, java_id)| java_id);
            let vanilla = vanilla.filter(|java_id| !self.changed.contains_key(java_id));
            let vanilla = vanilla.filter_map(|java_id| self.get_mapping(java_id));
            let changed = self.changed.values().filter(move |mapping| mapping.bedrock_runtime_id == definition);
            vanilla.chain(changed.copied())
        };
        // For the block with the runtime id 0, Bedrock sends the same as for none
        let is_block = data.block_runtime_id != 0
            || candidates().any(|mapping| mapping.bedrock_block_runtime_id == Some(0));
        candidates()
            .filter(|mapping| {
                if is_block && data.damage == 0 {
                    mapping.bedrock_block_runtime_id == Some(data.block_runtime_id)
                } else {
                    mapping.bedrock_data == data.damage
                        // Make exceptions for items whose damage values can vary
                        || VARYING_DAMAGE.contains(&mapping.java_identifier)
                }
            })
            // The client never means an item that it doesn't have and only sees as this one. Java leaves out just
            // the few that no version of Bedrock has, so a player with 26.66 who takes quartz bricks out of the
            // creative menu gets polished calcite bricks there, which have the lowest ID.
            .filter(|mapping| mapping.translation_string.is_none() || self.is_non_vanilla(mapping.java_id))
            // Java gives players the furnace instead of the hopper minecart they took, unless custom
            // content is turned off
            .filter(|mapping| mapping.java_identifier != "minecraft:furnace_minecart")
            .min_by_key(|mapping| mapping.java_id)
    }

    /// All item mappings in the order of the Java IDs
    pub fn iter(&self) -> impl Iterator<Item = ItemMapping> + '_ {
        let vanilla = 0..JAVA_ITEM_ID_ORDER.len() as i32;
        let others = self.changed.range(vanilla.end..).map(|(_, mapping)| *mapping);
        vanilla.filter_map(|java_id| self.get_mapping(java_id)).chain(others)
    }

    /// Check if a Java item ID is an elytra
    pub fn is_elytra(&self, java_id: i32) -> bool {
        self.get_mapping(java_id).is_some_and(|mapping| mapping.java_identifier == "minecraft:elytra")
    }

    /// Check if the given Java item ID is a totem of undying
    pub fn is_totem_of_undying(&self, java_id: i32) -> bool {
        self.get_mapping(java_id).is_some_and(|mapping| mapping.java_identifier == "minecraft:totem_of_undying")
    }

    /// Get Bedrock ItemData for a totem of undying
    ///
    /// Returns a single totem item for use in inventory workarounds.
    /// Used by the totem animation workaround when the player's inventory was full.
    pub fn get_totem_item_data(&self) -> ItemData {
        let mapping = self.get_by_identifier("minecraft:totem_of_undying");
        mapping.map_or_else(ItemData::air, |mapping| ItemData::new(mapping.bedrock_runtime_id, 1, 0))
    }
}

fn creative_entry(item: i32, block: i32, index: usize, group: u32) -> CreativeItemData {
    let net_id = index as u32 + 1;
    let item = ItemData { block_runtime_id: block, net_id: net_id as i32, ..ItemData::new(item, 1, 0) };
    CreativeItemData::with_group(item, net_id, group)
}

/// A packet with its id, as it is sent. `None` if it has more than Bedrock can read, which only happens with
/// too much custom content.
pub(crate) fn write_packet<P: VersionedPacket>(packet: &P, codec: i32) -> Option<Bytes> {
    let mut bytes = BytesMut::new();
    bytes.write_unsigned_var_int(P::packet_id());
    let result = packet.serialize(&mut bytes, codec);
    result.inspect_err(|error| tracing::error!("Failed to serialize packet {}: {error}", P::packet_id())).ok()?;
    // Without the space it grew into, as it is kept
    Some(Bytes::copy_from_slice(&bytes))
}
