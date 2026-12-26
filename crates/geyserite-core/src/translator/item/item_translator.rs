//! Item translator - converts between Java and Bedrock item formats
//!
//! Ported from: org/geysermc/geyser/translator/item/ItemTranslator.java
//! Ported from: org/geysermc/geyser/translator/item/CustomItemTranslator.java
//! Ported from: org/geysermc/geyser/item/type/Item.java
//! Ported from: org/geysermc/geyser/item/type/EnchantedBookItem.java
//! Ported from: org/geysermc/geyser/item/type/WritableBookItem.java
//! Ported from: org/geysermc/geyser/item/type/WrittenBookItem.java
//! Ported from: org/geysermc/geyser/registry/type/ItemMappings.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/item/ItemTranslator.java
//!
//! This module handles the translation of items between Java Edition and Bedrock Edition.
//! It uses item mappings to convert item IDs and translates item components (NBT data)
//! to the appropriate format for each platform.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use crate::inventory::GeyserItemStack;
use crate::item::r#type::armor_item::translate_trim;
use crate::item::tooltip_options::{self, TooltipOptions};
use crate::registry::java::{JavaRegistries, JavaRegistryProvider};
use crate::registry::populator::data_component_registry_populator::default_components_for_item;
use crate::registry::ItemMapping;
use crate::session::GeyserSession;
use crate::translator::item::{item_details, CustomItemTranslator};
use crate::translator::item::item_name::{append, custom_name, java_custom_name, lore_line, with_fallback_style};
use crate::translator::item::potion_text::effect_info;
use crate::translator::text::{convert_legacy_message, convert_message, parse_component};
use crate::translator::text_budget::TextBudget;
use crate::item::CustomItems;
use crate::registry::populator::custom_content::{CustomBlockItem, CustomBlockItems};
use crate::registry::populator::custom_item_context::CustomItemContext;
use crate::registry::populator::get_bedrock_item_definitions;
use crate::util::item_utils::ItemUtils;
use crate::util::nbt_map::Compound;
use bedrock_protocol_rs::packet::{
    CreativeContentPacket, ItemComponentPacket, ItemDefinition, ItemVersion, VersionedPacket, BLOCKING_ITEM_IDENTIFIER,
};
use bedrock_protocol_rs::types::VarIntWrite;
use bytes::{Bytes, BytesMut};
use serde::{Serialize, Serializer};
use parking_lot::Mutex;
use geyserite_api::item::custom::v2::NonVanillaCustomItemDefinition;
use geyserite_protocol_java::data::{
    DataComponentType, DataComponentValue, DataComponents, Enchantment, HolderSet, ItemEnchantments,
};
use serde_json::json;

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
        TextBudget::ITEM.run(|| Self::translate(session, item))
    }

    fn translate(session: &GeyserSession, item: &GeyserItemStack) -> BedrockItemData {
        if item.is_empty() {
            return BedrockItemData::AIR;
        }

        // Look up the item mapping
        let mapping = session.item_mappings().get_mapping(item.java_id());
        if mapping.is_none() {
            tracing::debug!("No item mapping for java_id={}", item.java_id());
            return BedrockItemData::AIR;
        }
        let mapping = mapping.unwrap();

        // Create basic bedrock item data
        let mut result = BedrockItemData {
            runtime_id: mapping.bedrock_runtime_id,
            // Java's base `Item.translateToBedrock` universally caps a stack to Bedrock's
            // maximum network count, even when the Java item declares a larger max stack size.
            count: item.amount().min(crate::item::BEDROCK_MAX_STACK_SIZE) as u16,
            damage: mapping.bedrock_data as i16,
            net_id: item.net_id(),
            nbt: None,
            block_runtime_id: 0,
            can_place: Vec::new(),
            can_break: Vec::new(),
            has_blocking_ticks: mapping.bedrock_identifier == BLOCKING_ITEM_IDENTIFIER,
            identifier: mapping.bedrock_identifier.clone(),
        };

        // Java gathers the item's static defaults, this session's registry-resolved defaults,
        // and the per-stack patch before translating. Do this even when there is no patch: e.g.
        // default max damage, trim material, and item flags are real item state too.
        let gathered =
            item.gather_components(&mapping.java_identifier, &session.component_cache().read());
        let custom = CustomItemTranslator::get_custom_item(session, item, &gathered, mapping);
        let tooltip = tooltip_options::from_components(&gathered);
        if let Some(identifier) =
            item_details::bedrock_identifier(&mapping.java_identifier, &gathered)
        {
            if let Some(runtime_id) = session.item_mappings().get_bedrock_definition(&identifier) {
                result.runtime_id = runtime_id;
                result.identifier = identifier;
            }
        }
        if let Some(damage) = item_details::data_value(
            &session.java_registries(),
            &mapping.java_identifier,
            &gathered,
        ) {
            result.damage = damage;
        }
        translate_components_to_bedrock(
            session,
            mapping,
            &gathered,
            tooltip.as_ref(),
            item.component_patch(),
            &mut result,
        );

        result.block_runtime_id = mapping.bedrock_block_runtime_id.unwrap_or(0);
        let block_item = custom_block_item(session.item_mappings(), mapping, &gathered);
        if let Some(CustomBlockItem { definition, block_runtime_id }) = block_item {
            result.runtime_id = i32::from(definition.runtime_id);
            result.identifier = definition.identifier.clone();
            result.block_runtime_id = *block_runtime_id;
        }

        if let Some(custom) = custom {
            result.runtime_id = custom.runtime_id;
            result.identifier = custom.definition.bedrock_identifier().to_string();
            result.block_runtime_id = 0;
            result.has_blocking_ticks = false;
            if is_potion(&mapping.java_identifier) {
                result.damage = 0;
            }
        }
        result
    }

    /// The runtime id of the item that the client sees
    ///
    /// Ported from: `ItemTranslator.getBedrockItemDefinition`
    pub fn bedrock_definition(session: &GeyserSession, item: &GeyserItemStack) -> i32 {
        let mappings = session.item_mappings();
        let Some(mapping) = mappings.get_mapping(item.java_id()).filter(|_| !item.is_empty()) else {
            return BedrockItemData::AIR.runtime_id;
        };
        let components =
            item.gather_components(&mapping.java_identifier, &session.component_cache().read());
        if let Some(custom) = CustomItemTranslator::get_custom_item(session, item, &components, mapping) {
            return custom.runtime_id;
        }
        if let Some(block) = custom_block_item(mappings, mapping, &components) {
            return i32::from(block.definition.runtime_id);
        }
        item_details::bedrock_identifier(&mapping.java_identifier, &components)
            .and_then(|identifier| mappings.get_bedrock_definition(&identifier))
            .unwrap_or(mapping.bedrock_runtime_id)
    }

    /// Whether a custom item takes the place of this tool
    ///
    /// Ported from: `BlockBreakHandler.handleStartBreak`
    pub fn has_custom_tool(session: &GeyserSession, item: &GeyserItemStack) -> bool {
        let Some(mapping) = session.item_mappings().get_mapping(item.java_id()) else {
            return false;
        };
        let components =
            item.gather_components(&mapping.java_identifier, &session.component_cache().read());
        // Java still has the components that the server removed in its map, without a value
        let removed = item.component_patch().is_some_and(|patch| patch.is_removed(DataComponentType::Tool));
        (removed || components.contains(DataComponentType::Tool))
            && CustomItemTranslator::get_custom_item(session, item, &components, mapping).is_some()
    }

    /// The Java item that belongs to an item of the creative menu
    pub fn item_data_to_java(
        session: &GeyserSession,
        item: &bedrock_protocol_rs::packet::ItemData,
    ) -> GeyserItemStack {
        let registries = session.java_registries();
        super::java_item::item_data_to_java(session.item_mappings(), &registries, item)
    }

    /// An item as it is written into other NBT
    pub fn item_tag(session: &GeyserSession, item: &GeyserItemStack) -> Compound {
        let data = Self::translate_to_bedrock(session, item);
        let mappings = session.item_mappings();
        let name = match mappings.get_mapping(item.java_id()) {
            // Always the item of the mappings, even if it is shown as another one, like a compass
            // that points to a lodestone. Only custom items have their own name.
            Some(mapping) if mappings.get_bedrock_definition(&data.identifier).is_some() => {
                mapping.bedrock_identifier.clone()
            }
            _ => data.identifier,
        };
        let mut tag = Compound::from([
            ("Count".to_string(), nbtx::Value::Byte(data.count as i8)),
            ("Damage".to_string(), nbtx::Value::Short(data.damage)),
            ("Name".to_string(), nbtx::Value::String(name)),
        ]);
        let nbt = data.nbt.filter(|nbt| !nbt.is_empty());
        if let Some(nbt) = nbt.and_then(|nbt| nbtx::from_le_bytes(&mut nbt.as_slice()).ok()) {
            tag.insert("tag".to_string(), nbt);
        }
        tag
    }

    /// The item as it is written in the data of an item frame
    ///
    /// Ported from: `ItemFrameEntity.setItemInFrame`
    pub fn item_frame_tag(session: &GeyserSession, item: &GeyserItemStack) -> Compound {
        let mut tag = Self::item_tag(session, item);
        let Some(nbtx::Value::Compound(item_tag)) = tag.get_mut("tag") else { return tag };
        // A frame shows any name its item has, but on Java only the ones that players gave it
        let label = java_custom_name(item.component_patch());
        // Without the lore, which can't be seen in there
        let display = item_tag.remove("display");
        if let Some(label) = label {
            let mut display = match display {
                Some(nbtx::Value::Compound(display)) => display,
                _ => Compound::new(),
            };
            let name = convert_message(&label.to_string(), &session.locale());
            display.insert("Name".to_string(), nbtx::Value::String(name));
            item_tag.insert("display".to_string(), nbtx::Value::Compound(display));
        }
        tag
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
    /// Network ID for item stack tracking
    pub net_id: i32,
    /// NBT data (serialized)
    pub nbt: Option<Vec<u8>>,
    /// Block runtime ID for block items
    pub block_runtime_id: i32,
    /// Blocks this item can be placed on
    pub can_place: Vec<String>,
    /// Blocks this item can break
    pub can_break: Vec<String>,
    /// Whether this item's Bedrock definition is [`BLOCKING_ITEM_IDENTIFIER`], which makes every
    /// item wire format append a little-endian `blockingTicks` long to its user-data blob.
    ///
    /// Cloudburst resolves this from `item.getDefinition().getIdentifier()` at encode time; the
    /// protocol crate's `ItemData` carries no definition, so the mapping-aware layer resolves it
    /// here and hands the encoder the finished wire-level fact.
    pub has_blocking_ticks: bool,
    /// Bedrock item identifier (e.g. `minecraft:diamond_sword`).
    ///
    /// `v2168`'s `ItemDescriptorWithCount.DefaultDescriptor` wire format carries the item as a
    /// string identifier rather than a runtime ID (`BedrockCodecHelper_v2168.writeIngredient`),
    /// so `RecipeUtil`'s `ItemDescriptorWithCount.fromItem(ItemData)` callers need this alongside
    /// the runtime ID - same rationale as `has_blocking_ticks` above.
    pub identifier: String,
}

impl BedrockItemData {
    /// Empty/air item
    pub const AIR: BedrockItemData = BedrockItemData {
        runtime_id: 0,
        count: 0,
        damage: 0,
        net_id: 0,
        nbt: None,
        block_runtime_id: 0,
        can_place: Vec::new(),
        can_break: Vec::new(),
        has_blocking_ticks: false,
        identifier: String::new(),
    };

    /// Check if this is an empty item
    pub fn is_empty(&self) -> bool {
        // Bedrock numbers most blocks below zero, only 0 is air
        self.runtime_id == 0 || self.count == 0
    }

    /// Whether both are the same item, however many there are.
    ///
    /// Ported from: `ItemData.equals(other, false, true, true)`.
    pub fn is_same_item(&self, other: &Self) -> bool {
        self.runtime_id == other.runtime_id
            && self.damage == other.damage
            && self.block_runtime_id == other.block_runtime_id
            && self.nbt == other.nbt
            && self.can_place == other.can_place
            && self.can_break == other.can_break
    }

    /// Convert to bedrock-protocol-rs ItemData for packet sending
    pub fn to_item_data(&self) -> bedrock_protocol_rs::packet::ItemData {
        if self.is_empty() {
            return bedrock_protocol_rs::packet::ItemData::air();
        }

        let mut item = bedrock_protocol_rs::packet::ItemData::new(
            self.runtime_id,
            self.count,
            self.damage as i32,
        );
        item.net_id = self.net_id;
        item.using_net_id = self.net_id != 0;
        item.block_runtime_id = self.block_runtime_id;
        if let Some(ref nbt) = self.nbt {
            item.nbt_data = nbt.clone();
        }
        // Set can_place and can_break for adventure mode
        item.can_place = self.can_place.clone();
        item.can_break = self.can_break.clone();
        // Cloudburst appends blockingTicks to the shield's user-data blob in every item wire
        // format; the value itself is always Geyser's default zero.
        item.has_blocking_ticks = self.has_blocking_ticks;
        item
    }
}

/// The custom block that is shown for an item, like a head whose skin the server owner has defined
///
/// Ported from: `ItemTranslator.getBedrockItemDefinition`
fn custom_block_item<'a>(
    mappings: &'a ItemMappings,
    mapping: &ItemMapping,
    components: &DataComponents,
) -> Option<&'a CustomBlockItem> {
    let CustomBlockItems { items, overrides } = mappings.custom_block_items();
    let skull = (mapping.java_identifier == "minecraft:player_head")
        .then(|| item_details::custom_skull(components))
        .flatten();
    let block = match &skull {
        Some(skull) => skull.identifier(),
        None if mapping.is_block => overrides.get(&mapping.java_identifier)?,
        None => return None,
    };
    items.get(block)
}

/// Translate Java item components to Bedrock NBT format
fn translate_components_to_bedrock(
    session: &GeyserSession,
    mapping: &ItemMapping,
    data_components: &DataComponents,
    tooltip: &dyn TooltipOptions,
    patch: Option<&DataComponents>,
    result: &mut BedrockItemData,
) {
    // Build NBT tag from components
    // Bedrock uses NBT for item metadata

    // Handle can_break blocks (adventure mode)
    result.can_break = can_modify(session, data_components, DataComponentType::CanBreak);

    // Handle can_place_on blocks (adventure mode)
    result.can_place = can_modify(session, data_components, DataComponentType::CanPlaceOn);

    let nbt = build_bedrock_nbt(
        session,
        mapping,
        data_components,
        tooltip,
        patch,
    );
    if !nbt.is_empty() {
        result.nbt = Some(nbt);
    }
}

/// The names of the blocks that an item can break or be placed on in adventure mode. Bedrock has
/// them outside of the user data.
///
/// Ported from: `ItemTranslator.getCanModify`, which only knows blocks that aren't given by a tag
fn can_modify(
    session: &GeyserSession,
    components: &DataComponents,
    component: DataComponentType,
) -> Vec<String> {
    let Some(DataComponentValue::AdventureModePredicate(predicate)) = components.get(component)
    else {
        return Vec::new();
    };
    let ids = predicate.predicates.iter().flat_map(|predicate| match &predicate.blocks {
        Some(HolderSet::Direct(ids)) => ids.as_slice(),
        _ => &[],
    });
    let registries = session.java_registries();
    let blocks = registries.registry(JavaRegistries::BLOCK);
    // Millions of the same block would take all memory
    let mut seen = HashSet::new();
    ids.filter(|id| seen.insert(**id)).filter_map(|id| blocks.get(*id))
        .map(|block| {
            let state = block.states().next();
            let bedrock = state.map(|state| session.get_bedrock_block(state.java_id()));
            match bedrock.as_ref().and_then(|it| it.identifier.strip_prefix("minecraft:")) {
                Some(identifier) => identifier.to_string(),
                None => block.id().to_string(),
            }
        })
        .collect()
}

/// Armor that players wear, which can have a trim
///
/// Ported from: the items of `ArmorItem`
fn is_armor(java_identifier: &str) -> bool {
    const MATERIALS: [&str; 7] = ["leather", "copper", "chainmail", "iron", "diamond", "golden", "netherite"];
    let name = java_identifier.strip_prefix("minecraft:").unwrap_or_default();
    name == "turtle_helmet"
        || name.split_once('_').is_some_and(|(material, piece)| {
            MATERIALS.contains(&material) && ["helmet", "chestplate", "leggings", "boots"].contains(&piece)
        })
}

/// Build Bedrock NBT from Java components
///
/// Based on Java's ItemTranslator NBT building.
/// The structure for Bedrock items is:
/// - Compound root tag
///   - Compound "display"
///     - String "Name" (custom name)
///     - List "Lore" (lore lines as strings)
///   - List "ench"
///     - Compound entries with "id" (short) and "lvl" (short)
///   - Byte "Unbreakable" (1 if unbreakable)
///   - Int "Damage" (how much of the durability is used up)
///   - Int "RepairCost" (anvil repair cost)
///   - Int "GeyserHash" (keeps items apart that only differ in what Bedrock can't show)
///   - Int "customColor" (the color of a dyed item)
///   - Compound "Trim" (armor trim material/pattern)
fn build_bedrock_nbt(
    session: &GeyserSession,
    mapping: &ItemMapping,
    data_components: &DataComponents,
    tooltip: &dyn TooltipOptions,
    patch: Option<&DataComponents>,
) -> Vec<u8> {
    let java_identifier = mapping.java_identifier.as_str();
    let registries = session.java_registries();
    let locale = session.locale();
    let mut tag = HashMap::new();
    let mut lore = translate_item(&registries, java_identifier, data_components, tooltip, &locale, &mut tag);

    item_details::apply(
        session,
        java_identifier,
        data_components,
        tooltip,
        &mut tag,
        &mut lore,
    );

    if tooltip.show_in_tooltip(DataComponentType::AttributeModifiers) {
        if let Some(modifiers) = patch.and_then(DataComponents::get_attribute_modifiers) {
            lore.extend(attribute_lore(session, modifiers, &locale));
        }
    }
    lore.extend(unbreakable_lore(data_components, tooltip, &locale));
    if session.advanced_tooltips() && !tooltip_options::hide_tooltip(data_components) {
        lore.extend(advanced_tooltip(java_identifier, data_components, patch, &locale));
    }

    let mut display: HashMap<String, nbtx::Value> = HashMap::new();
    if let Some(mut name) = custom_name(patch, data_components, mapping, &locale) {
        if let Some(contents) = data_components.get_potion_contents() {
            if tooltip.show_in_tooltip(DataComponentType::PotionContents) {
                let duration_scale = match data_components.get(DataComponentType::PotionDurationScale) {
                    Some(DataComponentValue::Float(scale)) => *scale,
                    _ => 1.0,
                };
                name.push_str(&effect_info(contents, duration_scale, session.tick_rate(), &locale));
            }
        }
        display.insert("Name".to_string(), nbtx::Value::String(name));
    }
    if !lore.is_empty() {
        display.insert(
            "Lore".to_string(),
            nbtx::Value::List(lore.into_iter().map(nbtx::Value::String).collect()),
        );
    }
    if !display.is_empty() {
        tag.insert("display".to_string(), nbtx::Value::Compound(display));
    }

    // An empty list makes Bedrock show the glint. It can't be taken away from an enchanted item.
    let glint_override = matches!(
        data_components.get(DataComponentType::EnchantmentGlintOverride),
        Some(DataComponentValue::Bool(true))
    ) && !GLINT_PRESENT.contains(&java_identifier);
    if glint_override {
        add_glint(&mut tag);
    }

    if is_armor(java_identifier) {
        translate_trim(data_components, &registries, &mut tag);
    }

    apply_book_components_to_bedrock_nbt(
        java_identifier,
        data_components,
        &locale,
        &mut tag,
    );

    if tag.is_empty() {
        return Vec::new();
    }

    item_nbt_bytes(nbtx::Value::Compound(tag))
}

/// Adds what all kinds of items can have, and returns their lore.
///
/// Ported from: `Item.translateComponentsToBedrock`, `EnchantedBookItem.translateComponentsToBedrock`
fn translate_item(
    registries: &JavaRegistryProvider,
    java_identifier: &str,
    components: &DataComponents,
    tooltip: &dyn TooltipOptions,
    locale: &str,
    tag: &mut Compound,
) -> Vec<String> {
    let mut lore = translated_lore(components, tooltip, locale);
    let mut insert_enchantments = |component| {
        if let Some(DataComponentValue::Enchantments(enchantments)) = components.get(component) {
            let shown = tooltip.show_in_tooltip(component);
            translate_enchantments(registries, enchantments, shown, locale, tag, &mut lore);
        }
    };
    insert_enchantments(DataComponentType::Enchantments);
    if java_identifier == "minecraft:enchanted_book" {
        insert_enchantments(DataComponentType::StoredEnchantments);
    }
    if components.contains(DataComponentType::Unbreakable) {
        tag.insert("Unbreakable".to_string(), nbtx::Value::Byte(1));
    }
    if let Some(color) = components.get_int(DataComponentType::DyedColor) {
        tag.insert("customColor".to_string(), nbtx::Value::Int(color));
    }
    insert_item_state(java_identifier, components, tag);
    lore
}

/// Lists the enchantments that Bedrock has, and adds lines to the lore for all others.
///
/// Ported from: `Item.translateEnchantments`, `Item.remapEnchantment`
fn translate_enchantments(
    registries: &JavaRegistryProvider,
    ItemEnchantments { enchantments }: &ItemEnchantments,
    shown: bool,
    locale: &str,
    tag: &mut Compound,
    lore: &mut Vec<String>,
) {
    let mut sorted = Vec::new();
    for entry in enchantments {
        match registries.registry(JavaRegistries::ENCHANTMENT).get(entry.id) {
            Some(enchantment) => sorted.push((entry, enchantment)),
            None => tracing::debug!("Unknown Java enchantment while translating an item: {}", entry.id),
        }
    }
    let tags = registries.enchantment_tags();
    if enchantments.len() > 1 {
        // Those in the tag come first, in its order
        let place = |id| tags.tooltip_order.get(&id);
        sorted.retain(|(entry, _)| entry.level > 0 || place(entry.id).is_none());
        sorted.sort_by_key(|(entry, _)| place(entry.id).copied().unwrap_or(usize::MAX));
    }

    let mut bedrock_enchantments = Vec::new();
    let mut java_only_lines = Vec::new();
    for (entry, enchantment) in sorted {
        if let Some(bedrock) = enchantment.bedrock_enchantment {
            bedrock_enchantments.push(nbtx::Value::Compound(HashMap::from([
                ("id".to_string(), nbtx::Value::Short(bedrock.id() as i16)),
                ("lvl".to_string(), nbtx::Value::Short(entry.level as i16)),
            ])));
        } else {
            add_glint(tag);
            if shown {
                java_only_lines.push(lore_line(enchantment_name(entry, enchantment, tags.curses.contains(&entry.id)), locale));
            }
        }
    }
    if !bedrock_enchantments.is_empty() {
        tag.insert("ench".to_string(), nbtx::Value::List(bedrock_enchantments));
    }
    lore.splice(0..0, java_only_lines);
}

/// An empty list makes Bedrock show the glint
fn add_glint(tag: &mut Compound) {
    tag.entry("ench".to_string()).or_insert_with(|| nbtx::Value::List(Vec::new()));
}

/// The name has the level, unless there is only one
///
/// Ported from: `Item.enchantmentName`
fn enchantment_name(
    Enchantment { level, .. }: &Enchantment,
    enchantment: &crate::item::Enchantment,
    is_curse: bool,
) -> serde_json::Value {
    let color = if is_curse { "red" } else { "gray" };
    let description = parse_component(enchantment.description.as_deref().unwrap_or_default());
    let mut name = with_fallback_style(description, &[("color", color.into())]);
    if *level != 1 || enchantment.max_level != 1 {
        let level = json!({"text": " ", "extra": [{"translate": format!("enchantment.level.{level}")}]});
        append(&mut name, level);
    }
    name.into()
}

/// Ported from: the items of `PotionItem`
pub(super) fn is_potion(java_identifier: &str) -> bool {
    ["minecraft:potion", "minecraft:splash_potion", "minecraft:lingering_potion"]
        .contains(&java_identifier)
}

/// Items that Bedrock already shows with a glint
const GLINT_PRESENT: &[&str] = &[
    "minecraft:enchanted_golden_apple",
    "minecraft:experience_bottle",
    "minecraft:written_book",
    "minecraft:nether_star",
    "minecraft:enchanted_book",
    "minecraft:end_crystal",
];

/// Ported from: `Item.translateComponentsToBedrock`, `FishingRodItem.translateComponentsToBedrock`
fn insert_item_state(
    java_identifier: &str,
    components: &DataComponents,
    tag: &mut Compound,
) {
    if let Some(damage) = components.get_int(DataComponentType::Damage) {
        let damage = ItemUtils::get_correct_bedrock_durability(java_identifier, damage);
        tag.insert("Damage".to_string(), nbtx::Value::Int(damage));
    }

    // Java sets repair cost to 0 on all items via default components, that trips up Bedrock
    // crafting. See https://github.com/GeyserMC/Geyser/issues/5220 for more details
    if let Some(cost) = components.get_int(DataComponentType::RepairCost).filter(|cost| *cost != 0) {
        tag.insert("RepairCost".to_string(), nbtx::Value::Int(cost));
    }

    // Prevents the client from trying to stack items with untranslated components
    // However, we should only set a hash when the components differ from the default ones,
    // otherwise Bedrock can't stack these when crafting items since it's predicted recipe output
    // does not contain the GeyserHash.
    let is_default = match default_components_for_item(java_identifier) {
        Some(defaults) => defaults == components,
        None => components.is_empty(),
    };
    if !is_default {
        let hash = components.content_hash() as i32;
        tag.insert("GeyserHash".to_string(), nbtx::Value::Int(hash));
    }
}

/// Ported from: `ItemTranslator.addAdvancedTooltips`
fn advanced_tooltip(
    java_identifier: &str,
    components: &DataComponents,
    patch: Option<&DataComponents>,
    locale: &str,
) -> Vec<String> {
    let mut lore = Vec::new();
    let max = default_components_for_item(java_identifier)
        .and_then(|defaults| defaults.get_int(DataComponentType::MaxDamage))
        .unwrap_or(0);
    let damage = components.get_int(DataComponentType::Damage).unwrap_or(0);
    if max != 0 && damage != 0 {
        lore.push(convert_message(
            &format!(
                r#"{{"translate":"item.durability","color":"white","with":["{}","{max}"]}}"#,
                max - damage
            ),
            locale,
        ));
    }
    lore.push(format!("§r§8{java_identifier}"));
    // Java also counts those that the server removed
    let count = components.component_types().count() + patch.map_or(0, |it| it.removed_types().count());
    lore.push(convert_message(
        &format!(
            r#"{{"translate":"item.components","color":"dark_gray","with":["{count}"]}}"#
        ),
        locale,
    ));
    lore
}

/// The user data of a Bedrock item. Equal data always has equal bytes.
pub fn item_nbt_bytes(tag: nbtx::Value) -> Vec<u8> {
    nbtx::to_le_bytes(&Ordered(&tag)).unwrap_or_else(|e| {
        tracing::warn!("Failed to serialize item NBT: {}", e);
        Vec::new()
    })
}

/// Writes the entries of every compound sorted by their names. Java keeps the order in which they
/// were added, but a hash map has another order each time.
struct Ordered<'a>(&'a nbtx::Value);

impl Serialize for Ordered<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.0 {
            nbtx::Value::Compound(entries) => {
                let mut entries: Vec<_> = entries.iter().collect();
                entries.sort_unstable_by_key(|(name, _)| *name);
                serializer.collect_map(entries.into_iter().map(|(name, value)| (name, Ordered(value))))
            }
            nbtx::Value::List(values) => serializer.collect_seq(values.iter().map(Ordered)),
            value => value.serialize(serializer),
        }
    }
}

/// Plugins can create books that are larger than any edition can write. The client sends the whole
/// item back at times, and gets disconnected if that is too much. So it gets no more than it could
/// write itself, the server keeps the complete book.
///
/// See <https://github.com/GeyserMC/Geyser/issues/6098>
const MAXIMUM_BEDROCK_PAGE_COUNT: usize = 50;
pub const MAXIMUM_BEDROCK_PAGE_LENGTH: usize = 256;
/// The title and the author count as well. This is far more than any edition can write.
const MAXIMUM_BEDROCK_BOOK_FIELD_LENGTH: usize = 256;

/// The start of a text, `maximum` counts UTF-16 code units as Java does
///
/// Ported from: `WrittenBookItem.boundedText`
fn bounded_text(text: &str, maximum: usize) -> String {
    let mut length = 0;
    let fits = |c: &char| {
        length += c.len_utf16();
        length <= maximum
    };
    text.chars().take_while(fits).collect()
}

/// Ported from: `WritableBookItem.translateComponentsToBedrock`, `WrittenBookItem.translateComponentsToBedrock`
fn apply_book_components_to_bedrock_nbt(
    java_identifier: &str,
    data_components: &DataComponents,
    locale: &str,
    tag: &mut Compound,
) {
    let string = |text: &str| nbtx::Value::String(text.to_string());
    let page = |text: String| {
        let text = bounded_text(&text, MAXIMUM_BEDROCK_PAGE_LENGTH);
        nbtx::Value::Compound(HashMap::from([
            ("photoname".to_string(), string("")),
            ("text".to_string(), nbtx::Value::String(text)),
        ]))
    };
    let pages = if java_identifier == "minecraft:writable_book" {
        let Some(book) = data_components.get_writable_book() else { return };
        // These have no components, but there can be format codes in the text
        let pages = book.pages.iter().take(MAXIMUM_BEDROCK_PAGE_COUNT);
        pages.map(|it| page(convert_legacy_message(&it.raw))).collect()
    } else if java_identifier == "minecraft:written_book" {
        let Some(book) = data_components.get_written_book() else { return };
        let bounded = |text: &str| nbtx::Value::String(bounded_text(text, MAXIMUM_BEDROCK_BOOK_FIELD_LENGTH));
        tag.insert("title".to_string(), bounded(&book.title.raw));
        tag.insert("author".to_string(), bounded(&book.author));
        tag.insert("generation".to_string(), nbtx::Value::Int(book.generation));
        let pages = book.pages.iter().take(MAXIMUM_BEDROCK_PAGE_COUNT);
        pages.map(|it| page(convert_message(&it.raw, locale))).collect()
    } else {
        return;
    };
    tag.insert("pages".to_string(), nbtx::Value::List(pages));
}

/// The line that Java shows below an unbreakable item.
fn unbreakable_lore(
    components: &DataComponents,
    tooltip: &dyn TooltipOptions,
    locale: &str,
) -> Option<String> {
    (components.contains(DataComponentType::Unbreakable)
        && tooltip.show_in_tooltip(DataComponentType::Unbreakable))
    .then(|| convert_message(r#"{"color":"blue","translate":"item.unbreakable"}"#, locale))
}

/// The lore, which is dark purple and italic unless a line has its own style
fn translated_lore(
    components: &DataComponents,
    tooltip: &dyn TooltipOptions,
    locale: &str,
) -> Vec<String> {
    match components.get(DataComponentType::Lore) {
        Some(DataComponentValue::StringList(lines))
            if tooltip.show_in_tooltip(DataComponentType::Lore) =>
        {
            let style = [("color", "dark_purple".into()), ("italic", true.into())];
            let line = |line: &String| lore_line(with_fallback_style(parse_component(line), &style).into(), locale);
            lines.iter().map(line).collect()
        }
        _ => Vec::new(),
    }
}

/// Port of Java `ItemTranslator.addAttributeLore`/`attributeToLore`.
fn attribute_lore(
    session: &GeyserSession,
    modifiers: &geyserite_protocol_java::data::ItemAttributeModifiers,
    locale: &str,
) -> Vec<String> {
    use geyserite_protocol_java::data::{AttributeModifierDisplay, EquipmentSlotGroup};
    const SLOTS: [(EquipmentSlotGroup, &str); 10] = [
        (EquipmentSlotGroup::Any, "any"), (EquipmentSlotGroup::MainHand, "mainhand"),
        (EquipmentSlotGroup::OffHand, "offhand"), (EquipmentSlotGroup::Hand, "hand"),
        (EquipmentSlotGroup::Feet, "feet"), (EquipmentSlotGroup::Legs, "legs"),
        (EquipmentSlotGroup::Chest, "chest"), (EquipmentSlotGroup::Head, "head"),
        (EquipmentSlotGroup::Armor, "armor"), (EquipmentSlotGroup::Body, "body"),
    ];
    let mut by_slot: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    for entry in &modifiers.modifiers {
        let text = match &entry.display {
            AttributeModifierDisplay::Hidden => None,
            AttributeModifierDisplay::Override(component) => {
                Some(convert_message(&override_line(component).to_string(), locale))
            }
            AttributeModifierDisplay::Default => attribute_modifier_text(session, entry, locale),
        };
        if let Some(text) = text { by_slot.entry(slot_order(entry.slot)).or_default().push(text); }
    }
    let mut result = Vec::new();
    for (index, (_, slot_name)) in SLOTS.iter().enumerate() {
        let Some(entries) = by_slot.get(&index) else { continue };
        result.push(convert_message(&format!(r#"{{"color":"gray","extra":[{{"text":"\n"}},{{"translate":"item.modifiers.{slot_name}"}}],"text":""}}"#), locale));
        result.extend(entries.iter().cloned());
    }
    result
}

/// A line that replaces the one of an attribute, which is white unless the component says otherwise
fn override_line(component: &str) -> serde_json::Value {
    let style = [("color", "white".into()), ("italic", false.into())];
    with_fallback_style(parse_component(component), &style).into()
}

fn slot_order(slot: geyserite_protocol_java::data::EquipmentSlotGroup) -> usize {
    use geyserite_protocol_java::data::EquipmentSlotGroup::*;
    match slot { Any => 0, MainHand => 1, OffHand => 2, Hand => 3, Feet => 4, Legs => 5, Chest => 6, Head => 7, Armor => 8, Body => 9, Saddle => 10 }
}

fn attribute_modifier_text(
    session: &GeyserSession,
    entry: &geyserite_protocol_java::data::ItemAttributeModifierEntry,
    locale: &str,
) -> Option<String> {
    use geyserite_protocol_java::data::AttributeModifierOperation;
    let mut amount = entry.amount;
    if amount == 0.0 { return None; }
    let name = geyserite_protocol_java::data::AttributeType::from_id(entry.attribute as u32)?.identifier().trim_start_matches("minecraft:");
    let mut base = false;
    let value = match entry.operation {
        AttributeModifierOperation::Add => {
            if name == "knockback_resistance" { amount *= 10.0; }
            if entry.id == "minecraft:base_attack_damage" || entry.id == "base_attack_damage" {
                amount += f64::from(session.player_entity().attribute_value(crate::entity::GeyserAttributeType::AttackDamage));
                base = true;
            } else if entry.id == "minecraft:base_attack_speed" || entry.id == "base_attack_speed" {
                amount += session.attack_speed(); base = true;
            }
            format_decimal(amount)
        }
        AttributeModifierOperation::AddMultipliedBase | AttributeModifierOperation::AddMultipliedTotal => format!("{}%", format_decimal(amount * 100.0)),
    };
    let prefix = if amount > 0.0 && !base { "+" } else { "" };
    let color = if base { "dark_green" } else if amount > 0.0 { "blue" } else { "red" };
    Some(convert_message(&format!(r#"{{"color":"{color}","extra":[{{"text":"{prefix}{value} "}},{{"translate":"attribute.name.{name}"}}],"text":""}}"#), locale))
}

fn format_decimal(value: f64) -> String {
    let mut out = format!("{value:.5}");
    while out.contains('.') && out.ends_with('0') { out.pop(); }
    if out.ends_with('.') { out.pop(); }
    out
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

/// The packets with all items of a version, which are the same for every player that has it
#[derive(Debug, Clone)]
pub struct ItemPackets {
    protocol: i32,
    codec: i32,
    /// `ItemComponentPacket`
    pub definitions: Option<Bytes>,
    /// `CreativeContentPacket`
    pub creative_content: Option<Bytes>,
}

/// The packets that were needed since the start. A copy of the mappings makes its own ones, as it is
/// only made to change something.
#[derive(Debug, Default)]
struct MadePackets(Mutex<Vec<ItemPackets>>);

impl Clone for MadePackets {
    fn clone(&self) -> Self {
        Self::default()
    }
}

/// A packet with its id, as it is sent
pub(crate) fn write_packet<P: VersionedPacket>(packet: &P, codec: i32) -> Option<Bytes> {
    let mut bytes = BytesMut::new();
    bytes.write_unsigned_var_int(P::packet_id());
    let result = packet.serialize(&mut bytes, codec);
    result.inspect_err(|error| tracing::error!("Failed to serialize packet {}: {error}", P::packet_id())).ok()?;
    // Without the space it grew into, as it is kept
    Some(Bytes::copy_from_slice(&bytes))
}

/// Item mappings for a session
///
/// Contains version-specific mappings between Java and Bedrock item IDs
#[derive(Debug, Clone)]
pub struct ItemMappings {
    /// Java ID -> ItemMapping
    java_to_bedrock: HashMap<i32, ItemMapping>,
    /// Java identifier -> Java ID (for fast lookups by name)
    identifier_to_java: HashMap<String, i32>,
    /// Creative inventory item groups (categories/tabs), in display order.
    ///
    /// Ported from: `ItemMappings.getCreativeItemGroups()` (Java), populated from
    /// `resources/bedrock/creative_items.*.json`'s `groups` array.
    creative_item_groups: Vec<bedrock_protocol_rs::packet::CreativeItemGroup>,
    /// Creative inventory item contents, in display order.
    ///
    /// Ported from: `ItemMappings.getCreativeItems()` (Java), populated from
    /// `resources/bedrock/creative_items.*.json`'s `items` array.
    creative_items: Vec<bedrock_protocol_rs::packet::CreativeItemData>,
    /// Bedrock identifier -> runtime ID, of every item the version has
    bedrock_definitions: HashMap<String, i32>,
    custom_block_items: CustomBlockItems,
    /// By the ids of the Java items they are shown for
    custom_items: HashMap<i32, CustomItems>,
    /// The items that vanilla Java doesn't have, by the ids the Java server has for them
    non_vanilla_items: HashMap<i32, Arc<dyn NonVanillaCustomItemDefinition>>,
    packets: MadePackets,
}

impl ItemMappings {
    /// Create empty mappings
    pub fn new() -> Self {
        Self {
            java_to_bedrock: HashMap::new(),
            identifier_to_java: HashMap::new(),
            creative_item_groups: Vec::new(),
            creative_items: Vec::new(),
            bedrock_definitions: HashMap::new(),
            custom_block_items: CustomBlockItems::default(),
            custom_items: HashMap::new(),
            non_vanilla_items: HashMap::new(),
            packets: MadePackets::default(),
        }
    }

    /// Ported from: `ItemMappings.getDefinition(String)`
    pub fn get_bedrock_definition(&self, identifier: &str) -> Option<i32> {
        self.bedrock_definitions.get(identifier).copied()
    }

    pub fn set_bedrock_definitions(&mut self, definitions: HashMap<String, i32>) {
        self.bedrock_definitions = definitions;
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
        self.add(mapping);
    }

    /// What the client has to know about the custom items. This isn't kept, as it is only sent
    /// while joining and needs a lot more memory than the items themselves.
    pub fn custom_item_definitions(
        &self,
        protocol: i32,
    ) -> impl Iterator<Item = ItemDefinition> + '_ {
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

    /// All items that a client with this protocol version has to know
    ///
    /// Ported from: `ItemMappings.getItemDefinitions`
    pub fn item_definitions(&self, protocol: i32) -> impl Iterator<Item = ItemDefinition> + '_ {
        let vanilla = get_bedrock_item_definitions(protocol).iter().map(|state| ItemDefinition {
            identifier: state.name.clone(),
            runtime_id: state.id as i16,
            component_based: state.component_based,
            version: ItemVersion::from_id(state.version as i64).unwrap_or_default(),
            component_data: state.components.clone(),
        });
        let block_items = self.custom_block_items.items.values().map(|item| item.definition.clone());
        vanilla.chain(self.custom_item_definitions(protocol)).chain(block_items)
    }

    /// The packets with all items for a protocol version that has these ones. The first player who needs
    /// them makes them, for all others they are ready.
    pub fn packets(&self, protocol: i32, codec: i32) -> ItemPackets {
        let mut packets = self.packets.0.lock();
        if let Some(packets) = packets.iter().find(|it| (it.protocol, it.codec) == (protocol, codec)) {
            return packets.clone();
        }
        let definitions = ItemComponentPacket { items: self.item_definitions(protocol).collect() };
        let definitions = write_packet(&definitions, codec);
        let (groups, items) = (self.creative_item_groups.clone(), self.creative_items.clone());
        let creative_content = write_packet(&CreativeContentPacket::with_groups(groups, items), codec);
        packets.push(ItemPackets { protocol, codec, definitions, creative_content });
        packets.last().expect("it was just added").clone()
    }

    /// Get the creative inventory item groups (categories/tabs), in display order.
    pub fn creative_item_groups(&self) -> &[bedrock_protocol_rs::packet::CreativeItemGroup] {
        &self.creative_item_groups
    }

    /// Get the creative inventory item contents, in display order.
    pub fn creative_items(&self) -> &[bedrock_protocol_rs::packet::CreativeItemData] {
        &self.creative_items
    }

    /// Set the creative inventory groups and items. Used by the populator once it has
    /// parsed `resources/bedrock/creative_items.*.json`.
    pub fn set_creative_content(
        &mut self,
        groups: Vec<bedrock_protocol_rs::packet::CreativeItemGroup>,
        items: Vec<bedrock_protocol_rs::packet::CreativeItemData>,
    ) {
        self.creative_item_groups = groups;
        self.creative_items = items;
    }

    /// Get the mapping for a Java item ID
    pub fn get_mapping(&self, java_id: i32) -> Option<&ItemMapping> {
        self.java_to_bedrock.get(&java_id)
    }

    /// Get the mapping for an item by its Java identifier
    pub fn get_by_identifier(&self, identifier: &str) -> Option<&ItemMapping> {
        self.identifier_to_java
            .get(identifier)
            .and_then(|java_id| self.java_to_bedrock.get(java_id))
    }

    /// The mapping an item of Bedrock belongs to
    ///
    /// Ported from: `ItemMappings.getMapping(ItemData)`
    pub fn mapping_of(&self, data: &bedrock_protocol_rs::packet::ItemData) -> Option<&ItemMapping> {
        let definition = data.runtime_id;
        let named = |name: &str| self.get_bedrock_definition(name) == Some(definition);
        if named("minecraft:lodestone_compass") {
            return self.get_by_identifier("minecraft:compass");
        }
        if (0..16).any(|level| named(&format!("minecraft:light_block_{level}"))) {
            return self.get_by_identifier("minecraft:light");
        }

        let candidates = || {
            self.java_to_bedrock
                .values()
                .filter(|mapping| mapping.bedrock_runtime_id == definition)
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
                        || VARYING_DAMAGE.contains(&mapping.java_identifier.as_str())
                }
            })
            .filter(|mapping| mapping.translation_string.is_none() || self.is_non_vanilla(mapping.java_id))
            // Java gives players the furnace instead of the hopper minecart they took, unless custom
            // content is turned off
            .filter(|mapping| mapping.java_identifier != "minecraft:furnace_minecart")
            .min_by_key(|mapping| mapping.java_id)
    }

    /// Number of item mappings
    pub fn len(&self) -> usize {
        self.java_to_bedrock.len()
    }

    /// Iterate over all item mappings.
    ///
    /// Matches Java's linear scan over `mappings.getItems()` in
    /// `TagRegistryPopulator.populate()`'s "search the long way around" fallback (used when a
    /// Bedrock tag entry's identifier string doesn't match any known Java identifier directly).
    pub fn iter(&self) -> impl Iterator<Item = &ItemMapping> {
        self.java_to_bedrock.values()
    }

    /// Add a mapping
    pub fn add(&mut self, mapping: ItemMapping) {
        let java_id = mapping.java_id;
        let identifier = mapping.java_identifier.clone();
        self.java_to_bedrock.insert(java_id, mapping);
        self.identifier_to_java.insert(identifier, java_id);
    }

    /// Check if a Java item ID is an elytra
    pub fn is_elytra(&self, java_id: i32) -> bool {
        if let Some(mapping) = self.java_to_bedrock.get(&java_id) {
            mapping.java_identifier == "minecraft:elytra"
        } else {
            false
        }
    }

    /// Check if the given Java item ID is a totem of undying
    pub fn is_totem_of_undying(&self, java_id: i32) -> bool {
        if let Some(mapping) = self.java_to_bedrock.get(&java_id) {
            mapping.java_identifier == "minecraft:totem_of_undying"
        } else {
            false
        }
    }

    /// Get Bedrock ItemData for a totem of undying
    ///
    /// Returns a single totem item for use in inventory workarounds.
    /// Used by the totem animation workaround when the player's inventory was full.
    pub fn get_totem_item_data(&self) -> bedrock_protocol_rs::packet::ItemData {
        if let Some(mapping) = self.get_by_identifier("minecraft:totem_of_undying") {
            bedrock_protocol_rs::packet::ItemData::new(
                mapping.bedrock_runtime_id,
                1, // count
                0, // damage
            )
        } else {
            // Fallback: create with hardcoded Bedrock runtime ID for totem
            // This shouldn't normally be needed if mappings are loaded
            tracing::warn!("Totem of undying mapping not found, using fallback");
            bedrock_protocol_rs::packet::ItemData::air()
        }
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
    fn lines_that_replace_an_attribute_are_white() {
        let line = |component: &str| convert_message(&override_line(component).to_string(), "en_us");
        assert_eq!(line(r#""Very sharp""#), line(r#"{"text":"Very sharp","color":"white"}"#));
        assert_eq!(line("Very sharp"), "§r§fVery sharp");
        assert_eq!(line(r#"{"text":"a","color":"red"}"#), "§r§ca");
        assert_eq!(line(r#"["a",{"text":"b","color":"red"}]"#), "§r§fa§r§cb");
        let own_style = override_line(r#"{"text":"a","italic":true}"#);
        assert_eq!((&own_style["italic"], &own_style["color"]), (&true.into(), &"white".into()));
        assert_eq!(override_line("a")["italic"], false);
    }

    #[tokio::test]
    async fn attributes_are_listed_below_the_slot_they_count_for() {
        use geyserite_protocol_java::data::{
            AttributeModifierDisplay, AttributeModifierOperation, AttributeType, EquipmentSlotGroup,
            ItemAttributeModifierEntry, ItemAttributeModifiers,
        };
        let modifier = |attribute: AttributeType, id: &str, amount, slot| ItemAttributeModifierEntry {
            attribute: attribute as i32,
            id: id.to_string(),
            amount,
            operation: AttributeModifierOperation::Add,
            slot,
            display: AttributeModifierDisplay::Default,
        };
        let modifiers = ItemAttributeModifiers {
            modifiers: vec![
                modifier(AttributeType::Armor, "armor", 3.0, EquipmentSlotGroup::Head),
                modifier(AttributeType::AttackDamage, "minecraft:base_attack_damage", 6.0, EquipmentSlotGroup::MainHand),
            ],
        };
        // An unknown language shows the keys
        let lore = attribute_lore(&GeyserSession::for_test().await, &modifiers, "none");
        assert_eq!(
            lore,
            [
                "§r§7\n§7item.modifiers.mainhand",
                "§r§27 attribute.name.attack_damage",
                "§r§7\n§7item.modifiers.head",
                "§r§9+3 attribute.name.armor",
            ]
        );
    }

    #[test]
    fn test_air_item() {
        assert!(BedrockItemData::AIR.is_empty());
    }

    #[test]
    fn test_empty_mappings() {
        let mappings = ItemMappings::new();
        assert!(mappings.get_mapping(1).is_none());
    }

    #[test]
    fn only_armor_of_players_has_trims() {
        for armor in ["turtle_helmet", "leather_chestplate", "copper_helmet", "netherite_boots"] {
            assert!(is_armor(&format!("minecraft:{armor}")), "{armor}");
        }
        for other in ["leather_horse_armor", "wolf_armor", "diamond_sword", "carved_pumpkin", "turtle_boots_"] {
            assert!(!is_armor(&format!("minecraft:{other}")), "{other}");
        }
    }

    fn text(text: &str) -> nbtx::Value {
        nbtx::Value::String(text.to_string())
    }

    /// The registry has `Breach` with the ID 1 and the given maximum level, which is a curse if
    /// that is 1, then `Second`, `First` and `Untagged`, and an enchantment of Bedrock with the ID 5
    fn enchantments(breach: nbtx::Value, max_level: i32) -> JavaRegistryProvider {
        use crate::session::cache::registry::JavaRegistryTagCache;
        use geyserite_protocol_java::data::ResourceKey;

        let enchantment = |description: nbtx::Value, max_level| {
            Some(nbtx::Value::Compound(HashMap::from([
                ("description".to_string(), description),
                ("max_level".to_string(), nbtx::Value::Int(max_level)),
                ("anvil_cost".to_string(), nbtx::Value::Int(1)),
                ("supported_items".to_string(), nbtx::Value::List(Vec::new())),
            ])))
        };
        let cache = JavaRegistryTagCache::default();
        cache.set_for_test(&[(
            JavaRegistries::ENCHANTMENT.name,
            &[
                ("test:unused", enchantment(text("Unused"), 1)),
                ("test:breach", enchantment(breach, max_level)),
                ("test:second", enchantment(text("Second"), 1)),
                ("test:first", enchantment(text("First"), 1)),
                ("test:untagged", enchantment(text("Untagged"), 1)),
                ("minecraft:sharpness", enchantment(text("Sharpness"), 5)),
            ],
        )]);
        let curses = if max_level == 1 { vec![1] } else { vec![] };
        let tags = HashMap::from([
            (ResourceKey::minecraft("tooltip_order"), vec![3, 2]),
            (ResourceKey::minecraft("curse"), curses),
        ]);
        cache.load_tags(HashMap::from([(ResourceKey::parse(JavaRegistries::ENCHANTMENT.name), tags)]));
        cache.get()
    }

    /// Ported from: `ItemNameStyleTest.lore`
    fn lore_and_tag(registries: &JavaRegistryProvider, components: &DataComponents) -> (Vec<String>, Compound) {
        let mut tag = Compound::new();
        let tooltip = tooltip_options::from_components(components);
        let lore =
            translate_item(registries, "minecraft:test", components, tooltip.as_ref(), "en_us", &mut tag);
        (lore, tag)
    }

    fn enchanted(entries: &[(i32, i32)]) -> DataComponents {
        let enchantments = entries.iter().map(|(id, level)| Enchantment { id: *id, level: *level }).collect();
        let mut components = DataComponents::new();
        components.put(
            DataComponentType::Enchantments,
            DataComponentValue::Enchantments(ItemEnchantments { enchantments }),
        );
        components
    }

    /// Many texts that are small in the packet, each of them far smaller than the limit of one text
    /// Every entry is a few bytes, but far more for the client
    #[tokio::test]
    async fn repeated_parts_of_an_item_are_limited() {
        use geyserite_protocol_java::data::component::{
            AdventureModePredicate, BlockPredicate, DataComponentMatchers, FireworkExplosion, Fireworks,
        };
        crate::registry::Registries::load();
        let session = GeyserSession::for_test().await;
        let explosion = FireworkExplosion {
            shape_id: 0,
            colors: vec![],
            fade_colors: vec![],
            has_trail: false,
            has_twinkle: false,
        };
        let mut components = DataComponents::new();
        let fireworks = Fireworks { flight_duration: 1, explosions: vec![explosion; 5000] };
        components.put(DataComponentType::Fireworks, DataComponentValue::Fireworks(fireworks));
        let blocks = BlockPredicate {
            blocks: Some(HolderSet::Direct([1, 2].repeat(5000))),
            properties: None,
            nbt: None,
            components: DataComponentMatchers::default(),
        };
        let predicate = AdventureModePredicate { predicates: vec![blocks] };
        components.put(DataComponentType::CanBreak, DataComponentValue::AdventureModePredicate(predicate));

        let id = session.item_mappings().get_by_identifier("minecraft:firework_rocket").unwrap().java_id;
        let item = ItemTranslator::translate_to_bedrock(&session, &GeyserItemStack::with_data_components(id, 1, components));
        assert_eq!(item.can_break.len(), 2);
        assert!(item.nbt.as_ref().map_or(0, |nbt| nbt.len()) < 100_000);
    }

    #[tokio::test]
    async fn the_texts_of_an_item_are_limited_together() {
        use crate::translator::text_budget::growing_text;
        use geyserite_protocol_java::data::{
            AttributeModifierDisplay, AttributeModifierOperation, EquipmentSlotGroup, ItemAttributeModifierEntry,
            ItemAttributeModifiers, ItemStackTemplate,
        };
        crate::registry::Registries::load();
        let session = GeyserSession::for_test().await;
        let text = growing_text(2);
        let description = geyserite_protocol_java::data::NbtComponentSerializer::json_component_to_tag(&text.to_string());
        let enchantment = nbtx::Value::Compound(HashMap::from([
            ("description".to_string(), description),
            ("max_level".to_string(), nbtx::Value::Int(1)),
            ("anvil_cost".to_string(), nbtx::Value::Int(1)),
            ("supported_items".to_string(), nbtx::Value::List(Vec::new())),
        ]));
        session
            .java_registry_cache()
            .set_for_test(&[(JavaRegistries::ENCHANTMENT.name, &[("test:long", Some(enchantment))])]);

        let modifier = ItemAttributeModifierEntry {
            attribute: 0,
            id: "a".to_string(),
            amount: 1.0,
            operation: AttributeModifierOperation::Add,
            slot: EquipmentSlotGroup::Any,
            display: AttributeModifierDisplay::Override(text.to_string()),
        };
        let mut named = DataComponents::new();
        named.put(DataComponentType::CustomName, DataComponentValue::TextComponent(text.to_string()));
        let mappings = session.item_mappings();
        let id = |name: &str| mappings.get_by_identifier(name).unwrap().java_id;
        let content = ItemStackTemplate { item_id: id("minecraft:stone"), count: 1, data_components: named };
        for (item, component, value) in [
            ("minecraft:stone", DataComponentType::Lore, DataComponentValue::StringList(vec![text.to_string(); 100])),
            (
                "minecraft:stone",
                DataComponentType::AttributeModifiers,
                DataComponentValue::AttributeModifiers(ItemAttributeModifiers { modifiers: vec![modifier; 100] }),
            ),
            (
                "minecraft:stone",
                DataComponentType::Enchantments,
                DataComponentValue::Enchantments(ItemEnchantments {
                    enchantments: vec![Enchantment { id: 0, level: 1 }; 100],
                }),
            ),
            (
                "minecraft:shulker_box",
                DataComponentType::Container,
                DataComponentValue::Container(vec![Some(content); 100]),
            ),
        ] {
            let mut components = DataComponents::new();
            components.put(component, value);
            let stack = GeyserItemStack::with_data_components(id(item), 1, components);
            let nbt = ItemTranslator::translate_to_bedrock(&session, &stack).nbt.unwrap();
            assert!((5000..300_000).contains(&nbt.len()), "{component:?}: {}", nbt.len());
        }
    }

    fn put_lore(components: &mut DataComponents, lines: &[serde_json::Value]) {
        let lines = lines.iter().map(serde_json::Value::to_string).collect();
        components.put(DataComponentType::Lore, DataComponentValue::StringList(lines));
    }

    /// Ported from: `ItemNameStyleTest`
    #[test]
    fn lore_only_has_the_codes_that_the_client_does_not_add() {
        let lore = |lines: &[serde_json::Value]| {
            let mut components = DataComponents::new();
            put_lore(&mut components, lines);
            lore_and_tag(&JavaRegistryProvider::default(), &components).0
        };
        let line = |line: serde_json::Value| lore(&[line]).remove(0);
        assert_eq!(line(json!({"text": "lore"})), "lore");
        assert_eq!(line(json!({"text": "lore", "color": "red"})), "§clore");
        assert_eq!(line(json!({"text": "lore", "bold": true})), "§llore");
        assert_eq!(line(json!({"text": "lore", "italic": false})), "§r§5lore");
        let colored =
            json!({"text": "custom", "extra": [{"text": "Lore", "color": "green"}, {"text": "Test"}]});
        assert_eq!(line(colored), "custom§aLore§5Test");
        let bold = json!({"text": "a", "extra": [{"text": "b", "bold": true}, {"text": "c"}]});
        assert_eq!(line(bold), "a§lb§r§5§oc");
        assert_eq!(lore(&[json!("a"), json!(""), json!("b")]), ["a", "", "b"]);
        let rawtext = r#"{"rawtext":[{"text":"x"}]}"#;
        assert_eq!(line(json!({"text": rawtext})), format!("§5{rawtext}"));
    }

    /// Ported from: `ItemNameStyleTest`
    #[test]
    fn enchantments_that_bedrock_does_not_have_are_lines_of_the_lore() {
        crate::text::MinecraftLocale::load_locale_from_string(
            "zz_enchantments",
            r#"{"enchantment.level.1":"I","enchantment.level.2":"II"}"#,
        )
        .unwrap();
        let lore = |breach: nbtx::Value, max_level, level| {
            let components = enchanted(&[(1, level)]);
            let tooltip = tooltip_options::from_components(&components);
            let registries = enchantments(breach, max_level);
            translate_item(
                &registries,
                "minecraft:test",
                &components,
                tooltip.as_ref(),
                "zz_enchantments",
                &mut Compound::new(),
            )
        };
        assert_eq!(lore(text("Breach"), 4, 2), ["§r§7Breach II"]);
        assert_eq!(lore(text("Breach"), 4, 1), ["§r§7Breach I"]);
        assert_eq!(lore(text("Curse of Test"), 1, 1), ["§r§cCurse of Test"]);
        let green = HashMap::from([
            ("text".to_string(), text("Breach")),
            ("color".to_string(), text("green")),
        ]);
        assert_eq!(lore(nbtx::Value::Compound(green), 4, 2), ["§r§aBreach II"]);

        let registries = enchantments(text("Breach"), 4);
        let (lines, tag) = lore_and_tag(&registries, &enchanted(&[(2, 1), (3, 1), (4, 1)]));
        assert_eq!(lines, ["§r§7First", "§r§7Second", "§r§7Untagged"]);
        assert_eq!(tag["ench"], nbtx::Value::List(Vec::new()), "it still glints");

        let mut components = enchanted(&[(4, 1), (5, 3)]);
        put_lore(&mut components, &[json!("lore")]);
        let (lines, tag) = lore_and_tag(&registries, &components);
        assert_eq!(lines, ["§r§7Untagged", "lore"]);
        let sharpness = HashMap::from([
            ("id".to_string(), nbtx::Value::Short(9)),
            ("lvl".to_string(), nbtx::Value::Short(3)),
        ]);
        assert_eq!(tag["ench"], nbtx::Value::List(vec![nbtx::Value::Compound(sharpness)]));

        let mut hidden = enchanted(&[(1, 2)]);
        hidden.put(
            DataComponentType::TooltipDisplay,
            DataComponentValue::TooltipDisplay(Box::new(geyserite_protocol_java::data::TooltipDisplay {
                split_lines: true,
                hide_tooltip: false,
                hidden_components: vec![DataComponentType::Enchantments],
            })),
        );
        let (lines, tag) = lore_and_tag(&registries, &hidden);
        assert!(lines.is_empty() && tag.contains_key("ench"));
    }

    /// A server can send as many as it wants, also those that don't exist. This took more than a
    /// minute when each of them was searched for in the tags.
    #[test]
    fn many_enchantments_are_sorted_quickly() {
        use crate::session::cache::registry::TagCache;
        use crate::util::interner::Interned;
        use geyserite_protocol_java::data::ResourceKey;
        const KNOWN: i32 = 6;
        const MANY: i32 = 100_000;
        let order: Vec<_> = (0..MANY).rev().collect();
        let curses = (KNOWN..MANY).collect();
        let tags = HashMap::from([
            (ResourceKey::minecraft("tooltip_order"), order),
            (ResourceKey::minecraft("curse"), curses),
        ]);
        let tags = HashMap::from([(ResourceKey::parse(JavaRegistries::ENCHANTMENT.name), tags)]);
        let registries = enchantments(text("Breach"), 4).with_tags(Interned::own(TagCache::new(tags)));
        let entries: Vec<_> = (0..MANY).map(|id| (id, 1)).collect();
        let components = enchanted(&entries);

        let started = std::time::Instant::now();
        let (lore, tag) = lore_and_tag(&registries, &components);
        // Items with few enchantments don't go through the whole tags either
        let usual = enchanted(&[(1, 1), (3, 1)]);
        for _ in 0..500 {
            assert_eq!(lore_and_tag(&registries, &usual).0.len(), 2);
        }
        let seconds = started.elapsed().as_secs_f32();

        assert!(seconds < 5.0, "{seconds} s");
        assert_eq!(lore.len(), 5);
        assert!(lore[0].contains("Untagged") && lore[4].contains("Unused"), "{lore:?}");
        assert!(matches!(&tag["ench"], nbtx::Value::List(list) if list.len() == 1));
    }

    /// The ids mean something else on each server, even if the tags and everything else are the same
    #[test]
    fn players_who_share_tags_see_the_enchantments_of_their_own_server() {
        use bytes::BytesMut;
        use geyserite_protocol_java::data::{read_data_component_patch, write_data_component_patch};

        let servers = ["Breach", "Drill"].map(|name| enchantments(text(name), 1));
        let [one, other] = &servers;
        assert!(std::ptr::eq(one.enchantment_tags(), other.enchantment_tags()));
        assert!(!std::sync::Arc::ptr_eq(one.networked(), other.networked()));

        // They also share the item. What one of them was shown must not be there for the other.
        let mut item = BytesMut::new();
        write_data_component_patch(&mut item, &enchanted(&[(1, 1), (3, 1)]), false);
        let item = item.freeze();
        let items = [(); 2].map(|()| read_data_component_patch(&mut item.clone()).unwrap());
        for _ in 0..2 {
            let lore = [(one, &items[0]), (other, &items[1])].map(|(registries, item)| lore_and_tag(registries, item).0);
            assert_eq!(lore, [["§r§7First", "§r§cBreach"], ["§r§7First", "§r§cDrill"]]);
        }
    }

    #[test]
    fn enchanted_books_show_what_they_store_and_every_item_can_be_dyed() {
        let mut components = enchanted(&[]);
        components.put(
            DataComponentType::StoredEnchantments,
            DataComponentValue::Enchantments(ItemEnchantments {
                enchantments: vec![Enchantment { id: 5, level: 2 }],
            }),
        );
        components.put(DataComponentType::DyedColor, DataComponentValue::Int(0x102030));
        let registries = enchantments(text("Breach"), 4);
        let translate = |java_identifier: &str| {
            let mut tag = Compound::new();
            let tooltip = tooltip_options::from_components(&components);
            translate_item(&registries, java_identifier, &components, tooltip.as_ref(), "en_us", &mut tag);
            assert_eq!(tag["customColor"], nbtx::Value::Int(0x102030));
            tag.contains_key("ench")
        };
        assert!(translate("minecraft:enchanted_book"));
        assert!(!translate("minecraft:stick"));
    }

    fn state_of(java_identifier: &str, patch: DataComponents) -> HashMap<String, nbtx::Value> {
        let mut components =
            default_components_for_item(java_identifier).cloned().unwrap_or_default();
        patch.apply_patch_to(&mut components);
        let mut tag = HashMap::new();
        insert_item_state(java_identifier, &components, &mut tag);
        tag
    }

    #[test]
    fn items_that_are_as_java_makes_them_stack_with_crafted_ones() {
        assert!(state_of("minecraft:cobblestone", DataComponents::new()).is_empty());
        let sword = state_of("minecraft:diamond_sword", DataComponents::new());
        assert_eq!(sword, HashMap::from([("Damage".to_string(), nbtx::Value::Int(0))]));
    }

    #[test]
    fn durability_goes_into_the_user_data() {
        let mut patch = DataComponents::new();
        patch.set_damage(30);
        let sword = state_of("minecraft:diamond_sword", patch.clone());
        assert_eq!(sword["Damage"], nbtx::Value::Int(30));
        assert!(sword.contains_key("GeyserHash"));
        // Those of Bedrock last six times as long
        let rod = state_of("minecraft:fishing_rod", patch);
        assert_eq!(rod["Damage"], nbtx::Value::Int(180));
    }

    #[test]
    fn different_components_have_different_hashes() {
        let with_model = |model: &str| {
            let mut patch = DataComponents::new();
            patch.put(DataComponentType::ItemModel, DataComponentValue::String(model.to_string()));
            state_of("minecraft:stick", patch)["GeyserHash"].clone()
        };
        assert_eq!(with_model("a:b"), with_model("a:b"));
        assert_ne!(with_model("a:b"), with_model("a:c"));
    }

    #[test]
    fn test_unbreakable_lore_honors_tooltip_display() {
        use geyserite_protocol_java::data::{DataComponentValue, TooltipDisplay};

        let mut components = DataComponents::new();
        components.put(DataComponentType::Lore, DataComponentValue::StringList(vec![r#"{"text":"Existing lore"}"#.to_string()]));
        components.put(DataComponentType::Unbreakable, DataComponentValue::Unit);

        let visible_data = DataComponents::new();
        let visible = tooltip_options::from_components(&visible_data);
        let lore = translated_lore(&components, visible.as_ref(), "en_us");
        assert_eq!(lore, ["Existing lore"]);
        let line = unbreakable_lore(&components, visible.as_ref(), "en_us").unwrap();
        assert!(line.starts_with("§r§9") && line.ends_with("item.unbreakable"), "{line}");

        let mut hidden_data = DataComponents::new();
        hidden_data.put(
            DataComponentType::TooltipDisplay,
            DataComponentValue::TooltipDisplay(Box::new(TooltipDisplay {
                split_lines: true,
                hide_tooltip: false,
                hidden_components: vec![DataComponentType::Lore, DataComponentType::Unbreakable],
            })),
        );
        let hidden = tooltip_options::from_components(&hidden_data);
        assert!(translated_lore(&components, hidden.as_ref(), "en_us").is_empty());
        assert_eq!(unbreakable_lore(&components, hidden.as_ref(), "en_us"), None);
    }

    #[tokio::test]
    async fn item_frames_only_know_the_names_of_players() {
        use crate::util::nbt_map::NbtMapExt;
        use geyserite_protocol_java::data::component::{Filterable, WrittenBookContent};

        crate::registry::Registries::load();
        let session = GeyserSession::for_test().await;
        let id = |name| session.item_mappings().get_by_identifier(name).unwrap().java_id;
        let frame = |id: i32, component: Option<(DataComponentType, &str)>| {
            let mut components = DataComponents::new();
            if let Some((component, text)) = component {
                let text = DataComponentValue::TextComponent(format!("\"{text}\""));
                components.put(component, text);
            }
            let item = GeyserItemStack::with_data_components(id, 3, components);
            ItemTranslator::item_frame_tag(&session, &item)
        };
        let name_of = |tag: &Compound| {
            let display = tag.compound("tag")?.compound("display")?;
            Some(display.string("Name").to_string())
        };

        let named = frame(id("minecraft:stick"), Some((DataComponentType::CustomName, "Wand")));
        assert_eq!((named.string("Name"), named.byte("Count")), ("minecraft:stick", 3));
        assert_eq!(name_of(&named).as_deref(), Some("§rWand"));
        let renamed = frame(id("minecraft:stick"), Some((DataComponentType::ItemName, "Wand")));
        assert_eq!(name_of(&renamed), None);
        // Bedrock doesn't have it, but Java doesn't show a name for it either
        assert_eq!(name_of(&frame(id("minecraft:spectral_arrow"), None)), None);

        for (title, name) in [("My \"book\"", Some("§rMy \"book\"")), (" ", None)] {
            let mut components = DataComponents::new();
            components.set_written_book(WrittenBookContent {
                title: Filterable::new(title.to_string()),
                ..Default::default()
            });
            let book = GeyserItemStack::with_data_components(id("minecraft:written_book"), 1, components);
            assert_eq!(name_of(&ItemTranslator::item_frame_tag(&session, &book)).as_deref(), name);
        }
    }

    #[tokio::test]
    async fn potions_show_their_custom_effects() {
        use crate::inventory::Potion;
        use geyserite_protocol_java::data::component::{MobEffectDetails, MobEffectInstance};
        use geyserite_protocol_java::data::{Effect, TooltipDisplay};

        crate::registry::Registries::load();
        let session = GeyserSession::for_test().await;
        let details = MobEffectDetails {
            amplifier: 0,
            duration: 1,
            ambient: false,
            show_particles: true,
            show_icon: true,
            hidden_effect: None,
        };
        let mut contents = Potion::Healing.to_component();
        contents.custom_effects.push(MobEffectInstance { effect: Effect::Poison, details });
        let mut patch = DataComponents::new();
        patch.set_potion_contents(contents);

        let translate = |patch: &DataComponents| {
            let potion = session.item_mappings().get_by_identifier("minecraft:splash_potion").unwrap();
            let stack = GeyserItemStack::with_data_components(potion.java_id, 1, patch.clone());
            let item = ItemTranslator::translate_to_bedrock(&session, &stack);
            assert_eq!(item.damage, Potion::Healing.bedrock_id());
            let tag = nbtx::from_le_bytes(&mut item.nbt.unwrap().as_slice()).unwrap();
            let nbtx::Value::Compound(mut tag) = tag else { panic!("{tag:?}") };
            let nbtx::Value::Compound(display) = tag.remove("display")? else { panic!("{tag:?}") };
            let nbtx::Value::String(name) = &display["Name"] else { panic!("{display:?}") };
            Some(name.clone())
        };
        let name = translate(&patch).unwrap();
        let (name, effects) = name.split_once('\n').unwrap();
        assert!(name.starts_with("§r§f") && name.ends_with("item.minecraft.splash_potion.effect.healing"));
        assert!(effects.contains("§c") && effects.ends_with("effect.minecraft.poison"), "{effects}");

        patch.put(
            DataComponentType::TooltipDisplay,
            DataComponentValue::TooltipDisplay(Box::new(TooltipDisplay {
                hide_tooltip: false,
                hidden_components: vec![DataComponentType::PotionContents],
                split_lines: true,
            })),
        );
        assert_eq!(translate(&patch), None, "Bedrock has the right name");
    }

    #[test]
    fn writable_book_components_become_bedrock_pages() {
        use geyserite_protocol_java::data::component::{Filterable, WritableBookContent};

        let mut components = DataComponents::new();
        components.set_writable_book(WritableBookContent {
            pages: vec![Filterable::new("First page".to_string())],
        });
        let mut tag = HashMap::new();

        apply_book_components_to_bedrock_nbt(
            "minecraft:writable_book",
            &components,
            "en_us",
            &mut tag,
        );

        let nbtx::Value::List(pages) = tag.get("pages").unwrap() else {
            panic!("expected pages list");
        };
        let nbtx::Value::Compound(page) = &pages[0] else {
            panic!("expected page compound");
        };
        assert_eq!(
            page.get("text"),
            Some(&nbtx::Value::String("§rFirst page".to_string()))
        );
        assert_eq!(
            page.get("photoname"),
            Some(&nbtx::Value::String(String::new()))
        );
    }

    #[test]
    fn written_book_components_include_metadata_and_translated_pages() {
        use geyserite_protocol_java::data::component::{Filterable, WrittenBookContent};

        let mut components = DataComponents::new();
        components.set_written_book(WrittenBookContent {
            title: Filterable::new("A title".to_string()),
            author: "An author".to_string(),
            generation: 2,
            pages: vec![Filterable::new(r#"{"text":"Hello"}"#.to_string())],
            resolved: true,
        });
        let mut tag = HashMap::new();

        apply_book_components_to_bedrock_nbt(
            "minecraft:written_book",
            &components,
            "en_us",
            &mut tag,
        );

        assert_eq!(
            tag.get("title"),
            Some(&nbtx::Value::String("A title".to_string()))
        );
        assert_eq!(
            tag.get("author"),
            Some(&nbtx::Value::String("An author".to_string()))
        );
        assert_eq!(tag.get("generation"), Some(&nbtx::Value::Int(2)));
        let nbtx::Value::List(pages) = tag.get("pages").unwrap() else {
            panic!("expected pages list");
        };
        let nbtx::Value::Compound(page) = &pages[0] else {
            panic!("expected page compound");
        };
        assert_eq!(
            page.get("text"),
            Some(&nbtx::Value::String("§rHello".to_string()))
        );
    }

    /// A client that gets more is disconnected as soon as it sends the item back
    #[test]
    fn books_are_no_larger_than_what_bedrock_can_write() {
        use geyserite_protocol_java::data::component::{Filterable, WritableBookContent, WrittenBookContent};

        // Two code units each, so one doesn't fit completely
        let long = format!("a{}", "🙂".repeat(300));
        let length = |value: &nbtx::Value| match value {
            nbtx::Value::String(text) => text.encode_utf16().count(),
            other => panic!("{other:?}"),
        };
        let check_pages = |tag: &Compound| {
            let nbtx::Value::List(pages) = &tag["pages"] else { panic!("{tag:?}") };
            assert_eq!(pages.len(), 50);
            for page in pages {
                let nbtx::Value::Compound(page) = page else { panic!("{page:?}") };
                assert!((255..=256).contains(&length(&page["text"])));
            }
        };
        let pages = vec![Filterable::new(long.clone()); 100];

        let mut components = DataComponents::new();
        components.set_writable_book(WritableBookContent { pages: pages.clone() });
        let mut tag = Compound::new();
        apply_book_components_to_bedrock_nbt("minecraft:writable_book", &components, "en_us", &mut tag);
        check_pages(&tag);

        components.set_written_book(WrittenBookContent {
            title: Filterable::new(long.clone()),
            author: long,
            generation: 0,
            pages,
            resolved: true,
        });
        let mut tag = Compound::new();
        apply_book_components_to_bedrock_nbt("minecraft:written_book", &components, "en_us", &mut tag);
        check_pages(&tag);
        assert_eq!((length(&tag["title"]), length(&tag["author"])), (255, 255));
    }
}
