//! Item translator - converts between Java and Bedrock item formats
//!
//! Ported from: org/geysermc/geyser/translator/item/ItemTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/item/ItemTranslator.java
//!
//! This module handles the translation of items between Java Edition and Bedrock Edition.
//! It uses item mappings to convert item IDs and translates item components (NBT data)
//! to the appropriate format for each platform.

use std::collections::{BTreeMap, HashMap};

use crate::inventory::{GeyserItemStack, ItemComponents};
use crate::item::tooltip_options::{self, TooltipOptions};
use crate::item::types::PotionItem;
use crate::item::Rarity;
use crate::registry::ItemMapping;
use crate::session::GeyserSession;
use crate::text::MinecraftLocale;
use crate::translator::text::convert_message;
use crate::translator::item::custom_item_translator::GeyserItemPredicateContext;
use bedrock_protocol_rs::packet::BLOCKING_ITEM_IDENTIFIER;
use geyserite_protocol_java::data::{DataComponentType, DataComponentValue, DataComponents};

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
            tracing::warn!("No item mapping for java_id={}", item.java_id());
            return BedrockItemData::AIR;
        }
        let mapping = mapping.unwrap();

        // Create basic bedrock item data
        let mut result = BedrockItemData {
            runtime_id: mapping.bedrock_runtime_id,
            // Java's base `Item.translateToBedrock` universally caps a stack to Bedrock's
            // maximum network count, even when the Java item declares a larger max stack size.
            count: item.amount().min(crate::item::BEDROCK_MAX_STACK_SIZE) as u16,
            damage: 0,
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
        if let (Some(geyser), Some(item_model)) = (
            crate::geyser::Geyser::try_instance(),
            gathered.get_string(DataComponentType::ItemModel),
        ) {
            if let (Ok(java_identifier), Ok(model), Ok(dimension)) = (
                geyserite_api::Identifier::parse(&mapping.java_identifier),
                geyserite_api::Identifier::parse(item_model),
                geyserite_api::Identifier::parse(&session.dimension().unwrap_or_else(|| "minecraft:overworld".to_string())),
            ) {
                let context = GeyserItemPredicateContext::new(session, &gathered, item.amount(), dimension);
                if let Some(definition) = geyser.custom_item_registry().select_definition_for_model(
                    &java_identifier,
                    Some(&model),
                    &context,
                ) {
                    if let Some(runtime_id) = geyser
                        .custom_item_registry()
                        .runtime_id_for(session.protocol_version(), &definition)
                    {
                        result.runtime_id = runtime_id;
                    }
                }
            }
        }
        let components = ItemComponents::from_data_components(&gathered);
        let tooltip = tooltip_options::from_components(&gathered);
        translate_components_to_bedrock(
            session,
            &mapping.java_identifier,
            &components,
            &gathered,
            tooltip.as_ref(),
            item.component_patch(),
            &mut result,
        );

        result.block_runtime_id = mapping.bedrock_block_runtime_id.unwrap_or(0);

        result
    }

    /// Translate a Bedrock item to Java format
    ///
    /// Based on Java's ItemTranslator.translateToJava()
    pub fn translate_to_java(
        session: &GeyserSession,
        bedrock_item: &BedrockItemData,
    ) -> GeyserItemStack {
        if bedrock_item.is_empty() {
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
        if let Some(ref nbt_bytes) = bedrock_item.nbt {
            let java_identifier = session
                .item_mappings()
                .get_mapping(java_id)
                .map(|mapping| mapping.java_identifier.clone())
                .unwrap_or_default();
            if let Some(components) =
                translate_nbt_to_components(session, &java_identifier, nbt_bytes)
            {
                *item.components_mut() = components;
            }
        }

        // Handle damage value
        if bedrock_item.damage != 0 {
            item.components_mut().damage = Some(bedrock_item.damage as i32);
        }

        // Handle can_break and can_place
        if !bedrock_item.can_break.is_empty() {
            item.components_mut().can_break = Some(bedrock_item.can_break.clone());
        }
        if !bedrock_item.can_place.is_empty() {
            item.components_mut().can_place_on = Some(bedrock_item.can_place.clone());
        }

        // Potion type - only `PotionItem` (potion/splash_potion/lingering_potion) reads the
        // Bedrock `damage` value as a potion-type selector rather than real damage. Matches
        // Java's `PotionItem.translateToJava`.
        if let Some(mapping) = session.item_mappings().get_mapping(java_id) {
            if PotionItem::is_potion_item(&mapping.java_identifier) {
                if let Some(potion_contents) =
                    PotionItem::resolve_java_potion_contents(bedrock_item.damage)
                {
                    item.set_potion_contents(potion_contents);
                }
            }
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

/// Translate Java item components to Bedrock NBT format
fn translate_components_to_bedrock(
    session: &GeyserSession,
    java_identifier: &str,
    components: &ItemComponents,
    data_components: &DataComponents,
    tooltip: &dyn TooltipOptions,
    patch: Option<&DataComponents>,
    result: &mut BedrockItemData,
) {
    // Build NBT tag from components
    // Bedrock uses NBT for item metadata

    // Handle damage value (potion items resolve it from PotionContents instead - see
    // resolve_item_damage's doc comment).
    if let Some(damage) = resolve_item_damage(java_identifier, components) {
        result.damage = damage;
    }

    // Handle can_break blocks (adventure mode)
    if let Some(ref blocks) = components.can_break {
        result.can_break = blocks.clone();
    }

    // Handle can_place_on blocks (adventure mode)
    if let Some(ref blocks) = components.can_place_on {
        result.can_place = blocks.clone();
    }

    let nbt = build_bedrock_nbt(
        session,
        java_identifier,
        components,
        data_components,
        tooltip,
        patch,
    );
    if !nbt.is_empty() {
        result.nbt = Some(nbt);
    }
}

/// Resolve the Bedrock `damage` (aux) value for an item's components.
///
/// For `PotionItem`s (`minecraft:potion`/`minecraft:splash_potion`/`minecraft:lingering_potion`)
/// this resolves from the item's `PotionContents` component instead of the generic
/// `DataComponentTypes.DAMAGE` component - matching Java's `PotionItem.ignoreDamage()` returning
/// `true` (see [`PotionItem`]'s doc comment: the Bedrock damage value is a potion-type selector
/// for these three items, not real durability, and Java's `PotionItem.translateToBedrock`
/// overrides the base `Item.translateToBedrock` entirely rather than reading `DAMAGE`). Every
/// other item falls back to the generic `Damage` component, matching the base `Item`'s default
/// (`ignoreDamage() == false`).
///
/// Returns `None` when neither a resolvable potion type nor a `Damage` component is present, in
/// which case the caller leaves `result.damage` at its prior value.
fn resolve_item_damage(java_identifier: &str, components: &ItemComponents) -> Option<i16> {
    if PotionItem::is_potion_item(java_identifier) {
        if let Some(damage) = components
            .potion_contents
            .as_ref()
            .and_then(PotionItem::resolve_bedrock_damage)
        {
            return Some(damage);
        }
    }
    components.damage.map(|d| d as i16)
}

/// The set of Java item identifiers that are registered as `ArmorItem` (or a subclass of it) in
/// upstream `Items.java` - i.e. the items whose `translateComponentsToBedrock` reads
/// `DataComponentTypes.TRIM` (see `ArmorItem.java`).
///
/// This is a **literal, exhaustive port** of every `register(new ArmorItem(...))` /
/// `register(new DyeableArmorItem(...))` call in
/// `upstream/GeyserMC/Geyser/core/src/main/java/org/geysermc/geyser/item/Items.java` - not a
/// name/suffix heuristic. Verified against that file directly (`grep -nE
/// "helmet|chestplate|leggings|boots|horse_armor"`) to make sure nothing was missed or wrongly
/// included:
/// - `turtle_helmet` and all metal-tier helmet/chestplate/leggings/boots (copper, chainmail,
///   iron, diamond, golden, netherite) are `ArmorItem`.
/// - `leather_{helmet,chestplate,leggings,boots}` and `leather_horse_armor` are
///   `DyeableArmorItem`, which `extends ArmorItem` without overriding
///   `translateComponentsToBedrock` beyond calling `super` first - so they inherit the trim
///   behavior too.
/// - `wolf_armor` is deliberately excluded: `WolfArmorItem extends Item` directly (not
///   `ArmorItem`), so Java never reads a trim component for it.
/// - `copper_horse_armor`/`iron_horse_armor`/`golden_horse_armor`/`diamond_horse_armor`/
///   `netherite_horse_armor` are deliberately excluded: they're plain `Item`, not
///   `DyeableArmorItem` (only the leather variant is).
///
/// This is a scoped-down substitute for real polymorphic `Item` dispatch (which does not exist
/// in this codebase for any item type yet - see `ArmorItem`'s doc comment in
/// `crate::item::types` for the full story of why). If that dispatch is ever built, this
/// function (and its one call site here) can be deleted in favor of a real virtual
/// `translate_components_to_bedrock` call.
fn is_armor_trim_capable(java_identifier: &str) -> bool {
    const ARMOR_TRIM_CAPABLE_ITEMS: &[&str] = &[
        "minecraft:turtle_helmet",
        "minecraft:leather_helmet",
        "minecraft:leather_chestplate",
        "minecraft:leather_leggings",
        "minecraft:leather_boots",
        "minecraft:leather_horse_armor",
        "minecraft:copper_helmet",
        "minecraft:copper_chestplate",
        "minecraft:copper_leggings",
        "minecraft:copper_boots",
        "minecraft:chainmail_helmet",
        "minecraft:chainmail_chestplate",
        "minecraft:chainmail_leggings",
        "minecraft:chainmail_boots",
        "minecraft:iron_helmet",
        "minecraft:iron_chestplate",
        "minecraft:iron_leggings",
        "minecraft:iron_boots",
        "minecraft:diamond_helmet",
        "minecraft:diamond_chestplate",
        "minecraft:diamond_leggings",
        "minecraft:diamond_boots",
        "minecraft:golden_helmet",
        "minecraft:golden_chestplate",
        "minecraft:golden_leggings",
        "minecraft:golden_boots",
        "minecraft:netherite_helmet",
        "minecraft:netherite_chestplate",
        "minecraft:netherite_leggings",
        "minecraft:netherite_boots",
    ];
    ARMOR_TRIM_CAPABLE_ITEMS.contains(&java_identifier)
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
///   - Int "RepairCost" (anvil repair cost)
///   - Int "customColor" (dyed leather armor color)
///   - Compound "Trim" (armor trim material/pattern, `ArmorItem`-capable items only)
fn build_bedrock_nbt(
    session: &GeyserSession,
    java_identifier: &str,
    components: &ItemComponents,
    data_components: &DataComponents,
    tooltip: &dyn TooltipOptions,
    patch: Option<&DataComponents>,
) -> Vec<u8> {
    use std::collections::HashMap;

    let mut tag: HashMap<String, nbtx::Value> = HashMap::new();

    let locale = session.locale();
    let mut lore = translated_lore(components, tooltip, &locale);

    // Enchanted books carry theirs in a component of their own
    let mut enchantments: Vec<nbtx::Value> = Vec::new();
    let mut glint = false;
    for source in [DataComponentType::Enchantments, DataComponentType::StoredEnchantments] {
        if source == DataComponentType::StoredEnchantments
            && java_identifier != "minecraft:enchanted_book"
        {
            continue;
        }
        let Some(DataComponentValue::Enchantments(found)) = data_components.get(source) else {
            continue;
        };
        let registries = session.registry_cache().read();
        for entry in &found.enchantments {
            let Some(enchantment) = registries.enchantment_by_id(entry.id) else {
                tracing::debug!("Unknown Java enchantment while translating an item: {}", entry.id);
                continue;
            };
            if let Some(bedrock) = enchantment.bedrock_enchantment() {
                enchantments.push(nbtx::Value::Compound(HashMap::from([
                    ("id".to_string(), nbtx::Value::Short(bedrock.id() as i16)),
                    ("lvl".to_string(), nbtx::Value::Short(entry.level as i16)),
                ])));
            } else {
                // Bedrock doesn't know it, so it becomes a line of lore
                let name = MinecraftLocale::get_locale_string(
                    enchantment.description().unwrap_or_default(),
                    &locale,
                );
                let level = MinecraftLocale::get_locale_string(
                    &format!("enchantment.level.{}", entry.level),
                    &locale,
                );
                lore.insert(0, format!("§r§7{name} {level}"));
                glint = true;
            }
        }
    }

    if tooltip.show_in_tooltip(DataComponentType::AttributeModifiers) {
        if let Some(modifiers) = patch.and_then(DataComponents::get_attribute_modifiers) {
            lore.extend(attribute_lore(session, modifiers, &locale));
        }
    }
    lore.extend(unbreakable_lore(components, tooltip, &locale));

    let rarity = Rarity::from_id(data_components.get_int(DataComponentType::Rarity).unwrap_or(0));
    let mut display: HashMap<String, nbtx::Value> = HashMap::new();
    if let Some(name) = custom_name(patch, rarity.color(), &locale) {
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
    if !enchantments.is_empty() || glint || glint_override {
        tag.insert("ench".to_string(), nbtx::Value::List(enchantments));
    }

    // Unbreakable flag
    if components.unbreakable == Some(true) {
        tag.insert("Unbreakable".to_string(), nbtx::Value::Byte(1));
    }

    // Repair cost
    if let Some(cost) = components.repair_cost {
        tag.insert("RepairCost".to_string(), nbtx::Value::Int(cost));
    }

    // Dyed color (for leather armor)
    if let Some(color) = components.dyed_color {
        tag.insert("customColor".to_string(), nbtx::Value::Int(color));
    }

    // Armor trim (smithing template result) - only for items Java registers as `ArmorItem`
    // (or a subclass); see `is_armor_trim_capable`'s doc comment for the exact set.
    if is_armor_trim_capable(java_identifier) {
        let registries = session.registry_cache().read();
        crate::item::types::ArmorItem::apply_trim_to_bedrock_nbt(components, &registries, &mut tag);
    }

    apply_book_components_to_bedrock_nbt(
        java_identifier,
        data_components,
        &session.locale(),
        &mut tag,
    );

    if tag.is_empty() {
        return Vec::new();
    }

    item_nbt_bytes(nbtx::Value::Compound(tag))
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

/// The name to show, or `None` if the client's own is right.
///
/// Ported from: `ItemTranslator.getCustomName`, without the names of potions with custom effects:
/// `PotionContents` doesn't keep those effects.
fn custom_name(patch: Option<&DataComponents>, color: char, locale: &str) -> Option<String> {
    let patch = patch?;
    if tooltip_options::hide_tooltip(patch) {
        return Some(String::new());
    }
    if let Some(name) = patch.get_text_component(DataComponentType::CustomName) {
        return Some(convert_message(name, locale));
    }
    // The reset keeps Bedrock from showing it in italics
    patch
        .get_text_component(DataComponentType::ItemName)
        .map(|name| format!("§r§{color}{}", convert_message(name, locale)))
}

/// The user data of a Bedrock item
pub fn item_nbt_bytes(tag: nbtx::Value) -> Vec<u8> {
    nbtx::to_le_bytes(&tag).unwrap_or_else(|e| {
        tracing::warn!("Failed to serialize item NBT: {}", e);
        Vec::new()
    })
}

/// Port `WritableBookItem` and `WrittenBookItem` component translation.
fn apply_book_components_to_bedrock_nbt(
    java_identifier: &str,
    data_components: &DataComponents,
    locale: &str,
    tag: &mut HashMap<String, nbtx::Value>,
) {
    // Bedrock stores each page as a compound containing text and photoname, while Java stores
    // filterable strings/text components.
    if java_identifier == "minecraft:writable_book" {
        if let Some(book) = data_components.get_writable_book() {
            let pages = book
                .pages
                .iter()
                .map(|page| {
                    nbtx::Value::Compound(HashMap::from([
                        ("photoname".to_string(), nbtx::Value::String(String::new())),
                        (
                            "text".to_string(),
                            nbtx::Value::String(crate::translator::text::convert_message_lenient(
                                &page.raw, locale,
                            )),
                        ),
                    ]))
                })
                .collect();
            tag.insert("pages".to_string(), nbtx::Value::List(pages));
        }
    } else if java_identifier == "minecraft:written_book" {
        if let Some(book) = data_components.get_written_book() {
            let pages = book
                .pages
                .iter()
                .map(|page| {
                    nbtx::Value::Compound(HashMap::from([
                        ("photoname".to_string(), nbtx::Value::String(String::new())),
                        (
                            "text".to_string(),
                            nbtx::Value::String(convert_message(&page.raw, locale)),
                        ),
                    ]))
                })
                .collect();
            tag.insert("pages".to_string(), nbtx::Value::List(pages));
            tag.insert(
                "title".to_string(),
                nbtx::Value::String(book.title.raw.clone()),
            );
            tag.insert(
                "author".to_string(),
                nbtx::Value::String(book.author.clone()),
            );
            tag.insert("generation".to_string(), nbtx::Value::Int(book.generation));
        }
    }
}

/// The line that Java shows below an unbreakable item.
fn unbreakable_lore(
    components: &ItemComponents,
    tooltip: &dyn TooltipOptions,
    locale: &str,
) -> Option<String> {
    (components.unbreakable == Some(true)
        && tooltip.show_in_tooltip(DataComponentType::Unbreakable))
    .then(|| convert_message(r#"{"color":"blue","translate":"item.unbreakable"}"#, locale))
}

/// Translate the lore of a Java item.
fn translated_lore(
    components: &ItemComponents,
    tooltip: &dyn TooltipOptions,
    locale: &str,
) -> Vec<String> {
    if tooltip.show_in_tooltip(DataComponentType::Lore) {
        components
            .lore
            .as_ref()
            .map(|lines| {
                lines
                    .iter()
                    .map(|line| convert_message(line, locale))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    } else {
        Vec::new()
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
            AttributeModifierDisplay::Override(component) => Some(convert_message(component, locale)),
            AttributeModifierDisplay::Default => attribute_modifier_text(session, entry, locale),
        };
        if let Some(text) = text { by_slot.entry(slot_order(entry.slot)).or_default().push(text); }
    }
    let mut result = Vec::new();
    for (index, (_, slot_name)) in SLOTS.iter().enumerate() {
        let Some(entries) = by_slot.get(&index) else { continue };
        result.push(convert_message(&format!(r#"{{"color":"gray","extra":[{{"text":"\\n"}},{{"translate":"item.modifiers.{slot_name}"}}],"text":""}}"#), locale));
        result.extend(entries.iter().cloned());
    }
    result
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
                amount += session.player_entity().attributes().get(&crate::entity::AttributeType::AttackDamage).map(|a| a.current as f64).unwrap_or(1.0);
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

/// Translate Bedrock NBT to Java item components
///
/// Parses the NBT and extracts component data for Java format.
/// The structure expected from Bedrock items is:
/// - Compound root tag
///   - Compound "display"
///     - String "Name" (custom name)
///     - List "Lore" (lore lines as strings)
///   - List "ench"
///     - Compound entries with "id" (short) and "lvl" (short)
///   - Byte "Unbreakable" (1 if unbreakable)
///   - Int "RepairCost" (anvil repair cost)
///   - Int "customColor" (dyed leather armor color)
///   - Int "Damage" (item damage)
fn translate_nbt_to_components(
    session: &GeyserSession,
    java_identifier: &str,
    nbt_bytes: &[u8],
) -> Option<ItemComponents> {
    use crate::inventory::Enchantment;

    // Parse NBT from bytes
    let value: nbtx::Value = match nbtx::from_le_bytes(&mut nbt_bytes.as_ref()) {
        Ok(v) => v,
        Err(e) => {
            tracing::debug!("Failed to parse item NBT: {}", e);
            return None;
        }
    };

    let compound = match value {
        nbtx::Value::Compound(c) => c,
        _ => return None,
    };

    let mut components = ItemComponents::default();

    // Extract display compound (Name and Lore)
    if let Some(nbtx::Value::Compound(display)) = compound.get("display") {
        // Custom name
        if let Some(nbtx::Value::String(name)) = display.get("Name") {
            components.custom_name = Some(name.clone());
        }

        // Lore
        if let Some(nbtx::Value::List(lore_list)) = display.get("Lore") {
            let lore: Vec<String> = lore_list
                .iter()
                .filter_map(|v| {
                    if let nbtx::Value::String(s) = v {
                        Some(s.clone())
                    } else {
                        None
                    }
                })
                .collect();
            if !lore.is_empty() {
                components.lore = Some(lore);
            }
        }
    }

    // Ported from: EnchantedBookItem.translateNbtToJava, the only item that takes them from Bedrock
    if java_identifier == "minecraft:enchanted_book" {
        if let Some(nbtx::Value::List(entries)) = compound.get("ench") {
            let registries = session.registry_cache().read();
            let number = |value: Option<&nbtx::Value>| match value {
                Some(nbtx::Value::Short(value)) => Some(*value as i32),
                Some(nbtx::Value::Int(value)) => Some(*value),
                _ => None,
            };
            let stored: Vec<Enchantment> = entries
                .iter()
                .filter_map(|entry| {
                    let nbtx::Value::Compound(entry) = entry else { return None };
                    Some(Enchantment {
                        id: registries.java_enchantment_id(number(entry.get("id"))?)?,
                        level: number(entry.get("lvl")).unwrap_or(1),
                    })
                })
                .collect();
            if !stored.is_empty() {
                components.stored_enchantments = Some(stored);
            }
        }
    }

    // Extract Unbreakable flag
    if let Some(nbtx::Value::Byte(unbreakable)) = compound.get("Unbreakable") {
        components.unbreakable = Some(*unbreakable != 0);
    }

    // Extract RepairCost
    if let Some(nbtx::Value::Int(cost)) = compound.get("RepairCost") {
        components.repair_cost = Some(*cost);
    }

    // Extract customColor (dyed leather armor)
    if let Some(nbtx::Value::Int(color)) = compound.get("customColor") {
        components.dyed_color = Some(*color);
    }

    // Extract Damage (if stored in NBT instead of meta)
    if let Some(nbtx::Value::Int(damage)) = compound.get("Damage") {
        components.damage = Some(*damage);
    }

    Some(components)
}

/// Item mappings for a session
///
/// Contains version-specific mappings between Java and Bedrock item IDs
///
/// # Two `ItemMappings` types
///
/// There is also a `registry::type::item_mappings::ItemMappings` type with builder
/// methods (`creative_items()` / `creative_item_groups()`) that mirror Java's
/// `ItemMappings` (which is a `@Builder`-based Lombok value type holding the full set of
/// registry data for one Bedrock protocol version). That type is currently **not**
/// constructed or used anywhere in this crate - it's dead scaffolding. This is the type
/// `GeyserSession::item_mappings()` actually returns and the one populated at startup by
/// [`crate::registry::populator::item::populate_item_mappings`], so the creative-item
/// fields below (`creative_items` / `creative_item_groups`) were added directly here
/// rather than resurrecting the parallel type - one live source of truth beats bridging
/// two structs that represent the same data.
#[derive(Debug, Clone)]
pub struct ItemMappings {
    /// Java ID -> ItemMapping
    java_to_bedrock: HashMap<i32, ItemMapping>,
    /// Bedrock runtime ID -> Java ID
    bedrock_to_java: HashMap<i32, i32>,
    /// Java identifier -> Java ID (for fast lookups by name)
    identifier_to_java: HashMap<String, i32>,
    /// Creative inventory item groups (categories/tabs), in display order.
    ///
    /// Ported from: `ItemMappings.getCreativeItemGroups()` (Java), populated from
    /// `resources/bedrock/creative_items.1_26_0.json`'s `groups` array.
    creative_item_groups: Vec<bedrock_protocol_rs::packet::CreativeItemGroup>,
    /// Creative inventory item contents, in display order.
    ///
    /// Ported from: `ItemMappings.getCreativeItems()` (Java), populated from
    /// `resources/bedrock/creative_items.1_26_0.json`'s `items` array.
    creative_items: Vec<bedrock_protocol_rs::packet::CreativeItemData>,
    /// Bedrock identifier -> runtime ID, of every item the version has
    bedrock_definitions: HashMap<String, i32>,
}

impl ItemMappings {
    /// The Java identifiers of all items, in the order of their ids
    pub fn java_identifiers(&self) -> Vec<String> {
        let mut entries: Vec<_> =
            self.identifier_to_java.iter().map(|(identifier, id)| (*id, identifier)).collect();
        entries.sort_unstable();
        entries.into_iter().map(|(_, identifier)| identifier.clone()).collect()
    }

    /// Create empty mappings
    pub fn new() -> Self {
        Self {
            java_to_bedrock: HashMap::new(),
            bedrock_to_java: HashMap::new(),
            identifier_to_java: HashMap::new(),
            creative_item_groups: Vec::new(),
            creative_items: Vec::new(),
            bedrock_definitions: HashMap::new(),
        }
    }

    /// Ported from: `ItemMappings.getDefinition(String)`
    pub fn get_bedrock_definition(&self, identifier: &str) -> Option<i32> {
        self.bedrock_definitions.get(identifier).copied()
    }

    pub fn set_bedrock_definitions(&mut self, definitions: HashMap<String, i32>) {
        self.bedrock_definitions = definitions;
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
    /// parsed `resources/bedrock/creative_items.1_26_0.json`.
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

    /// Get the Java ID for a Bedrock runtime ID
    pub fn get_java_id(&self, bedrock_runtime_id: i32) -> Option<i32> {
        self.bedrock_to_java.get(&bedrock_runtime_id).copied()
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
        let bedrock_id = mapping.bedrock_runtime_id;
        let identifier = mapping.java_identifier.clone();
        self.java_to_bedrock.insert(java_id, mapping);
        self.bedrock_to_java.insert(bedrock_id, java_id);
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
    fn test_air_item() {
        assert!(BedrockItemData::AIR.is_empty());
    }

    #[test]
    fn test_empty_mappings() {
        let mappings = ItemMappings::new();
        assert!(mappings.get_mapping(1).is_none());
        assert!(mappings.get_java_id(1).is_none());
    }

    #[test]
    fn test_is_armor_trim_capable() {
        // ArmorItem / DyeableArmorItem in upstream Items.java.
        assert!(is_armor_trim_capable("minecraft:turtle_helmet"));
        assert!(is_armor_trim_capable("minecraft:leather_chestplate"));
        assert!(is_armor_trim_capable("minecraft:leather_horse_armor"));
        assert!(is_armor_trim_capable("minecraft:iron_helmet"));
        assert!(is_armor_trim_capable("minecraft:netherite_boots"));
        assert!(is_armor_trim_capable("minecraft:diamond_leggings"));

        // Explicitly NOT ArmorItem: WolfArmorItem extends Item directly, and the non-leather
        // horse armors are plain Item (only leather_horse_armor is DyeableArmorItem).
        assert!(!is_armor_trim_capable("minecraft:wolf_armor"));
        assert!(!is_armor_trim_capable("minecraft:iron_horse_armor"));
        assert!(!is_armor_trim_capable("minecraft:diamond_horse_armor"));

        // Unrelated items.
        assert!(!is_armor_trim_capable("minecraft:diamond_sword"));
        assert!(!is_armor_trim_capable("minecraft:carved_pumpkin"));
    }

    #[test]
    fn test_resolve_item_damage_potion_uses_potion_contents_not_damage_component() {
        use crate::inventory::Potion;
        use geyserite_protocol_java::data::PotionContents;

        let mut components = ItemComponents::default();
        // Healing potion (Java ordinal 24). Also set a bogus `Damage` component to prove it's
        // ignored for potion items (matches PotionItem.ignoreDamage() == true).
        components.potion_contents = Some(PotionContents::new(24));
        components.damage = Some(999);

        let damage = resolve_item_damage("minecraft:splash_potion", &components);
        assert_eq!(damage, Some(Potion::Healing.bedrock_id()));
    }

    #[test]
    fn test_resolve_item_damage_potion_falls_back_when_unresolvable() {
        use geyserite_protocol_java::data::PotionContents;

        let mut components = ItemComponents::default();
        components.potion_contents = Some(PotionContents::new(9999)); // out of range
        components.damage = Some(5);

        // Unknown potion id: falls back to the generic Damage component, matching Java falling
        // through to `super.translateToBedrock`'s default handling.
        let damage = resolve_item_damage("minecraft:lingering_potion", &components);
        assert_eq!(damage, Some(5));
    }

    #[test]
    fn test_resolve_item_damage_non_potion_uses_damage_component() {
        let mut components = ItemComponents::default();
        components.damage = Some(42);
        components.potion_contents = None;

        let damage = resolve_item_damage("minecraft:diamond_sword", &components);
        assert_eq!(damage, Some(42));
    }

    #[test]
    fn test_resolve_item_damage_none_when_nothing_set() {
        let components = ItemComponents::default();
        assert_eq!(resolve_item_damage("minecraft:potion", &components), None);
        assert_eq!(
            resolve_item_damage("minecraft:diamond_sword", &components),
            None
        );
    }

    #[test]
    fn test_unbreakable_lore_honors_tooltip_display() {
        use geyserite_protocol_java::data::{DataComponentValue, TooltipDisplay};

        let components = ItemComponents {
            lore: Some(vec![r#"{"text":"Existing lore"}"#.to_string()]),
            unbreakable: Some(true),
            ..Default::default()
        };

        let visible_data = DataComponents::new();
        let visible = tooltip_options::from_components(&visible_data);
        let lore = translated_lore(&components, visible.as_ref(), "en_us");
        assert_eq!(lore, ["Existing lore"]);
        let line = unbreakable_lore(&components, visible.as_ref(), "en_us").unwrap();
        assert!(line.starts_with("§r§9") && line.ends_with("item.unbreakable"), "{line}");

        let mut hidden_data = DataComponents::new();
        hidden_data.put(
            DataComponentType::TooltipDisplay,
            DataComponentValue::TooltipDisplay(TooltipDisplay {
                hide_tooltip: false,
                hidden_components: vec![DataComponentType::Lore, DataComponentType::Unbreakable],
            }),
        );
        let hidden = tooltip_options::from_components(&hidden_data);
        assert!(translated_lore(&components, hidden.as_ref(), "en_us").is_empty());
        assert_eq!(unbreakable_lore(&components, hidden.as_ref(), "en_us"), None);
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
            Some(&nbtx::Value::String("First page".to_string()))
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
            Some(&nbtx::Value::String("Hello".to_string()))
        );
    }
}
