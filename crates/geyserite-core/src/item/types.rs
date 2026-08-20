//! Item type definitions
//!
//! Ported from:
//! - org/geysermc/geyser/item/type/Item.java
//! - org/geysermc/geyser/item/type/ArmorItem.java
//! - org/geysermc/geyser/item/type/ArrowItem.java
//! - org/geysermc/geyser/item/type/AxolotlBucketItem.java
//! - org/geysermc/geyser/item/type/PotionItem.java
//!
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/item/type
//!
//! Defines the base Item type and specialized item types that have
//! custom translation behavior between Java and Bedrock.

use std::collections::HashMap;
use std::sync::RwLock;

use geyserite_protocol_java::data::{PotionContents, TrimMaterialHolder};
use geyserite_protocol_java::packets::TrimPatternHolder;

use crate::inventory::{ItemComponents, Potion};
use crate::session::cache::RegistryCache;

/// Base item definition
///
/// Represents a Minecraft item with its properties and translation behavior.
#[derive(Debug)]
pub struct Item {
    /// Java Edition identifier (e.g., "minecraft:diamond_sword")
    pub java_identifier: String,
    /// Java Edition numeric ID (set during registration)
    java_id: RwLock<Option<i32>>,
    /// Attack damage for tools/weapons
    pub attack_damage: i32,
    /// Maximum stack size
    pub max_stack_size: i32,
    /// Maximum durability (0 for items without durability)
    pub max_damage: i32,
}

impl Item {
    /// Create a new item
    pub fn new(java_identifier: impl Into<String>) -> Self {
        Self {
            java_identifier: java_identifier.into(),
            java_id: RwLock::new(None),
            attack_damage: 0,
            max_stack_size: 64,
            max_damage: 0,
        }
    }

    /// Create with builder
    pub fn with_builder(java_identifier: impl Into<String>, builder: ItemBuilder) -> Self {
        Self {
            java_identifier: java_identifier.into(),
            java_id: RwLock::new(None),
            attack_damage: builder.attack_damage,
            max_stack_size: builder.max_stack_size,
            max_damage: builder.max_damage,
        }
    }

    /// Get the Java ID
    pub fn java_id(&self) -> Option<i32> {
        *self.java_id.read().unwrap()
    }

    /// Set the Java ID (called during registration)
    pub fn set_java_id(&self, id: i32) {
        let mut guard = self.java_id.write().unwrap();
        if guard.is_some() {
            panic!("Item ID has already been set for {}", self.java_identifier);
        }
        *guard = Some(id);
    }

    /// Get the translation key for this item
    pub fn translation_key(&self) -> String {
        let (namespace, path) = self.java_identifier
            .split_once(':')
            .unwrap_or(("minecraft", &self.java_identifier));
        format!("item.{}.{}", namespace, path)
    }

    /// Whether this item should ignore damage values during translation
    ///
    /// Override in subclasses for items like arrows where damage is used for data.
    /// Matches Java: `Item.ignoreDamage()` default returns false.
    pub fn ignore_damage(&self) -> bool {
        false
    }
}

impl Clone for Item {
    fn clone(&self) -> Self {
        Self {
            java_identifier: self.java_identifier.clone(),
            java_id: RwLock::new(*self.java_id.read().unwrap()),
            attack_damage: self.attack_damage,
            max_stack_size: self.max_stack_size,
            max_damage: self.max_damage,
        }
    }
}

/// Builder for Item
#[derive(Debug, Clone, Default)]
pub struct ItemBuilder {
    /// Attack damage
    pub attack_damage: i32,
    /// Max stack size
    pub max_stack_size: i32,
    /// Max damage (durability)
    pub max_damage: i32,
}

impl ItemBuilder {
    /// Create a new builder
    pub fn new() -> Self {
        Self {
            attack_damage: 0,
            max_stack_size: 64,
            max_damage: 0,
        }
    }

    /// Set attack damage
    pub fn attack_damage(mut self, damage: f64) -> Self {
        // Bedrock edition does not support attack damage being a double
        self.attack_damage = damage as i32;
        self
    }

    /// Set max stack size
    pub fn max_stack_size(mut self, size: i32) -> Self {
        self.max_stack_size = size;
        self
    }

    /// Set max damage (durability)
    pub fn max_damage(mut self, damage: i32) -> Self {
        self.max_damage = damage;
        self
    }
}

/// Armor item
///
/// Ported from: ArmorItem.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/type/ArmorItem.java
///
/// ## Trim NBT dispatch - how this is actually wired in (2nd investigation pass)
///
/// A prior pass here left a lengthy deferred-work note claiming the registry-value question was resolved but
/// the wiring was blocked on a "major, separate porting task" (a full polymorphic
/// `Item`/`ArmorItem` translation API). Re-verified while implementing this: that specific
/// blocker was **not actually required** for this one behavior. Java's real dispatch
/// (`ItemTranslator.translateToBedrock` in
/// `core/src/main/java/org/geysermc/geyser/translator/item/ItemTranslator.java`) resolves a
/// `javaId` to a concrete `Item`/`ArmorItem` *instance* stored once in the `Items` registry and
/// calls its virtual `translateComponentsToBedrock`. Rust's live pipeline
/// (`registry::ItemMapping` in `registry/types.rs`, populated by
/// `registry/populator/item.rs`) has **no such instance** reachable at all - `java_identifier`
/// is a plain `String`, not a reference to this crate's `types::Item`/`types::ArmorItem`.
/// Building that out for every `Item` subtype is genuinely the larger task the previous pass
/// described, and is *not* done here.
///
/// What this port does instead, since Java's `ArmorItem` dispatch only ever changes one thing
/// (whether the `TRIM` component gets read into a `"Trim"` NBT compound), and that set of
/// items is a small, closed, enumerable list (see
/// `crate::translator::item::item_translator::is_armor_trim_capable` - a literal port of every
/// `new ArmorItem(...)`/`new DyeableArmorItem(...)` registration in upstream `Items.java`, not
/// a suffix/name heuristic): `item_translator.rs`'s flat `translate_components_to_bedrock`
/// checks that identifier set and, when it matches, calls
/// [`ArmorItem::apply_trim_to_bedrock_nbt`] below. That method *is* the real, tested port of
/// `ArmorItem.java`'s trim-handling body - it just isn't reached via a Rust vtable the way
/// Java's `Item` hierarchy reaches it, because that vtable-equivalent doesn't exist for any
/// item type in this codebase yet. Whoever eventually builds the general polymorphic
/// `Item`/`BlockItem`/`ArmorItem` API (`crate::item::r#type`'s module doc has that scope) can
/// delete `is_armor_trim_capable` and call this method through it instead - the logic itself
/// won't need to change.
///
/// ## Registry values (unchanged from the prior pass, re-verified)
///
/// `session/cache/registry_cache.rs`'s `RegistryCache` (populated by
/// `translator/protocol/java/registry_data.rs` from `ClientboundRegistryDataPacket`'s
/// `minecraft:trim_material`/`minecraft:trim_pattern` entries) stores `TrimMaterial { id, .. }`
/// / `TrimPattern { id, .. }` keyed by both Java identifier and registry (network) id, where
/// `id` is the **raw Java registry identifier** (`context.id().asMinimalString()` -
/// unprefixed for the `minecraft` namespace, `namespace:value` otherwise). `ArmorItem.java`'s
/// Trim-NBT code additionally strips everything through the first `:` if one remains, so the
/// final Bedrock `"Material"`/`"Pattern"` string is always the bare path, namespace stripped
/// regardless of what that namespace was. See [`ArmorItem::apply_trim_to_bedrock_nbt`] for the
/// port of that exact logic, including the null/custom-holder-safety
/// (`trim.material().isId()`/`trim.pattern().isId()` checks, commit 811db3076) and
/// unconditional-strip (commit 57f9beccc) behaviors - both confirmed present in the current
/// pinned `upstream/GeyserMC/Geyser` source.
///
/// ## What is still genuinely blocked (found while wiring this, not guessed)
///
/// Even with the above wired, **no real gameplay armor item reaches this code with trim data
/// today**, because the Java `DataComponentPatch` that would carry a `TRIM` component is
/// discarded before it ever becomes an `ItemComponents`:
/// - `geyserite-protocol-java`'s `read_optional_item_stack` (used by every clientbound
///   item-carrying packet: `ClientboundContainerSetContentPacket`,
///   `ClientboundContainerSetSlotPacket`, `ClientboundSetEquipmentPacket`, ...) parses only
///   `item_id`/`count` and calls `skip_component_value` for every component in the patch,
///   discarding the value. `ItemStackJava.component_data` is consequently always empty.
/// - `crate::translator::protocol::java::set_equipment::convert_item_stack` (and the analogous
///   conversions in `translator/protocol/java/inventory/container_set_slot.rs` and
///   `container_set_content.rs`) build a `GeyserItemStack` via `GeyserItemStack::new(item_id,
///   count)` only - no `ItemComponents` at all - already flagged in
///   `set_equipment.rs::convert_item_stack`'s own comment ("Full implementation would also copy
///   DataComponents... via ItemTranslator.translateToBedrock()").
///
/// This is not specific to armor or trim - it blocks correct Bedrock rendering of *every* data
/// component (enchantments, custom names, lore, damage, potion effects, ...) for every item in
/// the game, and fixing it means building a general `DataComponentPatch -> ItemComponents`
/// reader plus rewiring three translator call sites. That is a separate, pre-existing,
/// crate-spanning gap, not something isolable to "just trim" - so it is intentionally left
/// untouched here (also adjacent to `inventory/click/*` and `translator/inventory/chest/*`,
/// which this task's scope explicitly excludes as other agents' concurrent work). What *is*
/// fully ported and tested below is everything from "a `DataComponents` containing a real
/// `TRIM` value exists" through to "the correct `\"Trim\"` NBT compound is produced" -
/// `ItemComponents::from_data_components` (see `inventory/item_stack.rs`) already does the
/// first half of that (reads `DataComponentType::Trim` via the protocol layer's now-real
/// `ArmorTrim` parser, see `geyserite-protocol-java/src/data/component.rs`).
#[derive(Debug, Clone)]
pub struct ArmorItem {
    /// Base item data
    pub base: Item,
    /// Armor slot (head, chest, legs, feet)
    pub slot: ArmorSlot,
}

/// Armor equipment slots
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ArmorSlot {
    Head,
    Chest,
    Legs,
    Feet,
}

impl ArmorItem {
    /// Create a new armor item
    pub fn new(java_identifier: impl Into<String>, slot: ArmorSlot, builder: ItemBuilder) -> Self {
        Self {
            base: Item::with_builder(java_identifier, builder),
            slot,
        }
    }

    /// Get the namespace from an identifier
    pub fn get_namespace(identifier: &str) -> &str {
        if let Some(idx) = identifier.find(':') {
            &identifier[..idx]
        } else {
            "minecraft"
        }
    }

    /// Resolve this item's `DataComponentTypes.TRIM` component (if any) into Bedrock's
    /// `"Trim"` NBT compound and insert it into `tag`.
    ///
    /// Ported from: the `ArmorTrim trim = components.get(DataComponentTypes.TRIM); if (trim !=
    /// null) { ... }` block of `ArmorItem.translateComponentsToBedrock` in upstream
    /// `ArmorItem.java` (see this struct's doc comment for the full dispatch story - this
    /// method is called directly by `item_translator.rs` rather than through a Rust vtable,
    /// since no general polymorphic `Item` dispatch exists yet).
    ///
    /// Matches Java exactly, including two upstream fixes confirmed still present in the
    /// pinned source:
    /// - commit 811db3076 ("Trim Material and Pattern ID Null Check #6157"): a non-`id` (i.e.
    ///   custom/inline) material or pattern holder is not resolvable via the registry cache at
    ///   all, so this logs at debug level and returns without emitting `"Trim"` - it does not
    ///   panic or silently emit a wrong/empty compound.
    /// - commit 57f9beccc ("Fix: Allow custom trim patterns and materials #6218"): once a
    ///   material/pattern *is* resolved by id, the namespace is stripped unconditionally
    ///   (`if idx >= 0 { strip }`), not only when the namespace is `minecraft` - so a
    ///   non-vanilla-namespaced trim (e.g. a datapack's `"civilization:frost_trim"`) still
    ///   renders instead of being dropped.
    pub fn apply_trim_to_bedrock_nbt(
        components: &ItemComponents,
        registries: &RegistryCache,
        tag: &mut HashMap<String, nbtx::Value>,
    ) {
        let Some(trim) = components.trim.as_ref() else {
            return;
        };

        // `trim.material().isId()` / `.id()` - commit 811db3076's null/custom-holder check.
        let material_id = match &trim.material {
            TrimMaterialHolder::RegistryId(id) => *id,
            TrimMaterialHolder::Custom(_) => {
                tracing::debug!("Unable to translate non-id trim material: {trim:?}");
                return;
            }
        };
        let pattern_id = match &trim.pattern {
            TrimPatternHolder::RegistryId(id) => *id,
            TrimPatternHolder::Custom(_) => {
                tracing::debug!("Unable to translate non-id trim pattern: {trim:?}");
                return;
            }
        };

        let material = registries.trim_material_by_id(material_id);
        let pattern = registries.trim_pattern_by_id(pattern_id);

        match (material, pattern) {
            (Some(material), Some(pattern)) => {
                // Strip everything through the first `:` if present (commit 57f9beccc -
                // unconditional, not gated on the namespace being `minecraft`).
                let material_id_str = strip_first_namespace(&material.id);
                let pattern_id_str = strip_first_namespace(&pattern.id);

                let mut trim_compound: HashMap<String, nbtx::Value> = HashMap::new();
                trim_compound.insert(
                    "Material".to_string(),
                    nbtx::Value::String(material_id_str.to_string()),
                );
                trim_compound.insert(
                    "Pattern".to_string(),
                    nbtx::Value::String(pattern_id_str.to_string()),
                );
                tag.insert("Trim".to_string(), nbtx::Value::Compound(trim_compound));
            }
            _ => {
                tracing::debug!(
                    "Unknown trim material/pattern: material_id={material_id}, pattern_id={pattern_id}"
                );
            }
        }
    }
}

/// Strip everything up to and including the first `:` from `id`, if present; otherwise return
/// `id` unchanged.
///
/// Ported from: `ArmorItem.java`'s inline `materialId.substring(colonIdx + 1)` /
/// `patternId.substring(colonIdx + 1)` (see commit 57f9beccc referenced above).
fn strip_first_namespace(id: &str) -> &str {
    match id.find(':') {
        Some(idx) => &id[idx + 1..],
        None => id,
    }
}

/// Arrow item with potion support
///
/// Ported from: ArrowItem.java
#[derive(Debug, Clone)]
pub struct ArrowItem {
    /// Base item data
    pub base: Item,
}

impl ArrowItem {
    /// Create a new arrow item
    pub fn new(java_identifier: impl Into<String>, builder: ItemBuilder) -> Self {
        Self {
            base: Item::with_builder(java_identifier, builder),
        }
    }

    /// Matches Java: `ArrowItem.ignoreDamage()` returns true - arrow items ignore
    /// damage values (used for potion data instead).
    pub fn ignore_damage(&self) -> bool {
        true
    }
}

/// Axolotl bucket item with custom display
///
/// Ported from: AxolotlBucketItem.java
#[derive(Debug, Clone)]
pub struct AxolotlBucketItem {
    /// Base item data
    pub base: Item,
}

impl AxolotlBucketItem {
    /// Create a new axolotl bucket item
    pub fn new(java_identifier: impl Into<String>, builder: ItemBuilder) -> Self {
        Self {
            base: Item::with_builder(java_identifier, builder),
        }
    }
}

/// Tipped arrow item
///
/// Tipped arrows are arrows with potion effects applied.
#[derive(Debug, Clone)]
pub struct TippedArrowItem {
    /// Base item data
    pub base: Item,
}

impl TippedArrowItem {
    /// Create a new tipped arrow item
    pub fn new(java_identifier: impl Into<String>, builder: ItemBuilder) -> Self {
        Self {
            base: Item::with_builder(java_identifier, builder),
        }
    }

    /// Matches Java: `TippedArrowItem extends ArrowItem` with no override, so it
    /// inherits `ignoreDamage() == true`.
    pub fn ignore_damage(&self) -> bool {
        true
    }
}

/// Potion item (regular/splash/lingering potions)
///
/// Ported from: org/geysermc/geyser/item/type/PotionItem.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/type/PotionItem.java
///
/// ## Dispatch - same flat pattern as `ArmorItem`'s trim handling
///
/// See `ArmorItem`'s doc comment for the full story of why there is no polymorphic `Item`
/// vtable in this port yet. Java's real dispatch (`ItemTranslator.translateToBedrock` ->
/// `javaItem.translateToBedrock(...)`) resolves a `javaId` to a concrete `Item`/`PotionItem`
/// *instance* and calls its virtual `translateToBedrock`, which for `PotionItem` returns a
/// Bedrock `ItemData` whose `damage` (aux value) selects which potion icon/type the Bedrock
/// client renders - instead of falling through to the base `Item.translateToBedrock`'s
/// `mapping.getBedrockData()` default. This port has no such instance dispatch; instead,
/// `item_translator.rs`'s flat `translate_components_to_bedrock` checks
/// [`PotionItem::is_potion_item`] and, when it matches, calls
/// [`PotionItem::resolve_bedrock_damage`] - the literal port of `PotionItem.translateToBedrock`'s
/// potion-resolution body (minus the `CustomItemTranslator` branch - see below). Likewise
/// `ItemTranslator::translate_to_java` calls [`PotionItem::resolve_java_potion_contents`] for
/// the reverse direction, porting `PotionItem.translateToJava`.
///
/// ## Not ported: `CustomItemTranslator` integration
///
/// Java's `PotionItem.translateToBedrock` checks `CustomItemTranslator.getCustomItem(...)`
/// first and, if a custom item definition matches, returns that instead of the vanilla potion
/// damage value. This port's `CustomItemTranslator::get_custom_item`
/// (`translator/item/custom_item_translator.rs`) takes an `ItemMappingWithCustom`, a type
/// distinct from the live `registry::ItemMapping` that `item_translator.rs`'s dispatch actually
/// has in hand - `CustomItemTranslator` is not wired into the live translate path for *any*
/// item type yet (not just potions), so this is a pre-existing, crate-wide gap, not something
/// specific to potions.
///
/// ## Not ported: potion display name/tooltip text
///
/// Java's `ItemTranslator.translateToBedrock` (the outer caller, not `PotionItem` itself) also
/// builds a localized potion display name/effect-description string for the tooltip
/// (`ItemTranslator.getCustomName`/`getPotionName`/`getPotionEffectInfo`) when the item has no
/// explicit custom name. That is a separate, much larger locale-aware text-formatting feature
/// (effect duration/amplifier strings, `MinecraftLocale` lookups) outside what `PotionItem.java`
/// itself does, and outside `ItemTranslator`'s current live pipeline in this port - not
/// attempted here. Custom potion `customColor` (mixed/dyed potions) is likewise not read by
/// Java's own `PotionItem.java` (only `getPotionId()` is), so there is nothing to port there.
#[derive(Debug, Clone, Copy)]
pub struct PotionItem;

impl PotionItem {
    /// The three Java item identifiers registered as `PotionItem` in upstream `Items.java`
    /// (`POTION`, `SPLASH_POTION`, `LINGERING_POTION` - verified via `grep -n "new PotionItem("
    /// upstream/GeyserMC/Geyser/.../item/Items.java`; no other item is registered as
    /// `PotionItem`).
    pub const POTION_ITEM_IDENTIFIERS: [&'static str; 3] = [
        "minecraft:potion",
        "minecraft:splash_potion",
        "minecraft:lingering_potion",
    ];

    /// Whether `java_identifier` is one of the three items Java registers as `PotionItem`.
    pub fn is_potion_item(java_identifier: &str) -> bool {
        Self::POTION_ITEM_IDENTIFIERS.contains(&java_identifier)
    }

    /// Resolve the Bedrock `damage` (aux) value that selects the correct potion icon for the
    /// given `PotionContents` component.
    ///
    /// Ported from the `Potion potion = Potion.getByJavaId(potionContents.getPotionId()); if
    /// (potion != null) { return ...damage(potion.getBedrockId())... }` half of
    /// `PotionItem.translateToBedrock` (the `CustomItemTranslator` branch is not ported - see
    /// this struct's doc comment). Returns `None` when the potion id is unrecognized, matching
    /// Java falling through to `super.translateToBedrock`'s default damage in that case.
    pub fn resolve_bedrock_damage(potion_contents: &PotionContents) -> Option<i16> {
        Potion::from_java_id(potion_contents.potion_id()).map(Potion::bedrock_id)
    }

    /// Resolve the Java `PotionContents` component for the given Bedrock `damage` (aux) value.
    ///
    /// Ported from `PotionItem.translateToJava`'s `Potion potion =
    /// Potion.getByBedrockId(itemData.getDamage()); if (potion != null) {
    /// itemStack.getOrCreateComponents().put(POTION_CONTENTS, potion.toComponent()); }`.
    /// Returns `None` for an unrecognized damage value, matching Java adding no component in
    /// that case.
    pub fn resolve_java_potion_contents(bedrock_damage: i16) -> Option<PotionContents> {
        Potion::from_bedrock_id(bedrock_damage).map(Potion::to_component)
    }
}

/// Item trait for polymorphic item handling
pub trait ItemType: Send + Sync {
    /// Get the Java identifier
    fn java_identifier(&self) -> &str;

    /// Get the Java ID
    fn java_id(&self) -> Option<i32>;

    /// Set the Java ID
    fn set_java_id(&self, id: i32);

    /// Whether to ignore damage during translation.
    /// Matches Java: `Item.ignoreDamage()` default returns false.
    fn ignore_damage(&self) -> bool {
        false
    }

    /// Get the translation key
    fn translation_key(&self) -> String {
        let id = self.java_identifier();
        let (namespace, path) = id.split_once(':').unwrap_or(("minecraft", id));
        format!("item.{}.{}", namespace, path)
    }
}

impl ItemType for Item {
    fn java_identifier(&self) -> &str {
        &self.java_identifier
    }

    fn java_id(&self) -> Option<i32> {
        self.java_id()
    }

    fn set_java_id(&self, id: i32) {
        self.set_java_id(id);
    }
}

impl ItemType for ArmorItem {
    fn java_identifier(&self) -> &str {
        &self.base.java_identifier
    }

    fn java_id(&self) -> Option<i32> {
        self.base.java_id()
    }

    fn set_java_id(&self, id: i32) {
        self.base.set_java_id(id);
    }
}

impl ItemType for ArrowItem {
    fn java_identifier(&self) -> &str {
        &self.base.java_identifier
    }

    fn java_id(&self) -> Option<i32> {
        self.base.java_id()
    }

    fn set_java_id(&self, id: i32) {
        self.base.set_java_id(id);
    }

    /// Matches Java: `ArrowItem.ignoreDamage()` returns true.
    fn ignore_damage(&self) -> bool {
        true
    }
}

impl ItemType for AxolotlBucketItem {
    fn java_identifier(&self) -> &str {
        &self.base.java_identifier
    }

    fn java_id(&self) -> Option<i32> {
        self.base.java_id()
    }

    fn set_java_id(&self, id: i32) {
        self.base.set_java_id(id);
    }
}

/// Block item - an item that places a block
///
/// Ported from: org/geysermc/geyser/item/type/BlockItem.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/type/BlockItem.java
#[derive(Debug)]
pub struct BlockItem {
    /// Base item properties
    pub base: Item,
    /// Whether to use block translation key
    treat_like_block: bool,
    /// Associated block identifiers
    pub block_ids: Vec<String>,
}

impl BlockItem {
    /// Create from a block identifier
    pub fn new(block_identifier: impl Into<String>, builder: ItemBuilder) -> Self {
        let block_id = block_identifier.into();
        let java_identifier = block_id.clone();
        Self {
            base: Item::with_builder(java_identifier, builder),
            treat_like_block: true,
            block_ids: vec![block_id],
        }
    }

    /// Create with explicit java identifier
    pub fn with_identifier(
        java_identifier: impl Into<String>,
        builder: ItemBuilder,
        primary_block: impl Into<String>,
    ) -> Self {
        Self {
            base: Item::with_builder(java_identifier, builder),
            treat_like_block: false,
            block_ids: vec![primary_block.into()],
        }
    }

    /// Add additional associated blocks
    pub fn with_blocks(mut self, blocks: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.block_ids.extend(blocks.into_iter().map(|b| b.into()));
        self
    }

    /// Get translation key (may use block format)
    pub fn translation_key(&self) -> String {
        if self.treat_like_block {
            let (namespace, path) = self.base.java_identifier
                .split_once(':')
                .unwrap_or(("minecraft", &self.base.java_identifier));
            format!("block.{}.{}", namespace, path)
        } else {
            self.base.translation_key()
        }
    }
}

impl ItemType for BlockItem {
    fn java_identifier(&self) -> &str {
        &self.base.java_identifier
    }

    fn java_id(&self) -> Option<i32> {
        self.base.java_id()
    }

    fn set_java_id(&self, id: i32) {
        self.base.set_java_id(id);
    }
}

/// Boat item
///
/// Ported from: org/geysermc/geyser/item/type/BoatItem.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/type/BoatItem.java
#[derive(Debug)]
pub struct BoatItem {
    /// Base item properties
    pub base: Item,
}

impl BoatItem {
    /// Create a new boat item
    pub fn new(java_identifier: impl Into<String>, builder: ItemBuilder) -> Self {
        Self {
            base: Item::with_builder(java_identifier, builder),
        }
    }
}

impl ItemType for BoatItem {
    fn java_identifier(&self) -> &str {
        &self.base.java_identifier
    }

    fn java_id(&self) -> Option<i32> {
        self.base.java_id()
    }

    fn set_java_id(&self, id: i32) {
        self.base.set_java_id(id);
    }
}

/// Block to item mapping
///
/// Maps blocks to their corresponding item form.
pub struct BlockToItemMap {
    map: RwLock<HashMap<String, String>>,
}

impl BlockToItemMap {
    /// Create a new empty map
    pub fn new() -> Self {
        Self {
            map: RwLock::new(HashMap::new()),
        }
    }

    /// Register a block -> item mapping
    pub fn register(&self, block_id: impl Into<String>, item_id: impl Into<String>) {
        self.map.write().unwrap().insert(block_id.into(), item_id.into());
    }

    /// Get the item for a block
    pub fn get_item(&self, block_id: &str) -> Option<String> {
        self.map.read().unwrap().get(block_id).cloned()
    }
}

impl Default for BlockToItemMap {
    fn default() -> Self {
        Self::new()
    }
}

/// Dye item - items used for coloring other items
///
/// Ported from: org/geysermc/geyser/item/type/DyeItem.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/type/DyeItem.java
#[derive(Debug)]
pub struct DyeItem {
    /// Base item properties
    pub base: Item,
    /// The dye color ID
    dye_color: i32,
}

impl DyeItem {
    /// Create a new dye item
    pub fn new(java_identifier: impl Into<String>, dye_color: i32, builder: ItemBuilder) -> Self {
        Self {
            base: Item::with_builder(java_identifier, builder),
            dye_color,
        }
    }

    /// Get the dye color ID
    pub fn dye_color(&self) -> i32 {
        self.dye_color
    }
}

impl ItemType for DyeItem {
    fn java_identifier(&self) -> &str {
        &self.base.java_identifier
    }

    fn java_id(&self) -> Option<i32> {
        self.base.java_id()
    }

    fn set_java_id(&self, id: i32) {
        self.base.set_java_id(id);
    }
}

/// Marker trait for items that should have their NBT data kept in the recipe book
///
/// Ported from: org/geysermc/geyser/item/type/BedrockRequiresTagItem.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/type/BedrockRequiresTagItem.java
pub trait BedrockRequiresTagItem {}

/// Spawn egg item type
///
/// Ported from: org/geysermc/geyser/item/type/SpawnEggItem.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/type/SpawnEggItem.java
#[derive(Debug, Clone)]
pub struct SpawnEggItem {
    /// Base item properties
    pub base: Item,
}

impl SpawnEggItem {
    /// Create a new spawn egg item
    pub fn new(java_identifier: impl Into<String>, builder: ItemBuilder) -> Self {
        Self {
            base: Item::with_builder(java_identifier, builder),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_item_creation() {
        let item = Item::new("minecraft:diamond_sword");
        assert_eq!(item.java_identifier, "minecraft:diamond_sword");
        assert!(item.java_id().is_none());
    }

    #[test]
    fn test_item_builder() {
        let builder = ItemBuilder::new()
            .attack_damage(7.0)
            .max_stack_size(1)
            .max_damage(1561);
        
        let item = Item::with_builder("minecraft:diamond_sword", builder);
        assert_eq!(item.attack_damage, 7);
        assert_eq!(item.max_stack_size, 1);
        assert_eq!(item.max_damage, 1561);
    }

    #[test]
    fn test_translation_key() {
        let item = Item::new("minecraft:diamond_sword");
        assert_eq!(item.translation_key(), "item.minecraft.diamond_sword");
    }

    #[test]
    fn test_armor_namespace() {
        assert_eq!(ArmorItem::get_namespace("minecraft:leather"), "minecraft");
        assert_eq!(ArmorItem::get_namespace("custom:armor"), "custom");
        assert_eq!(ArmorItem::get_namespace("no_namespace"), "minecraft");
    }

    #[test]
    fn test_arrow_ignore_damage() {
        let arrow = ArrowItem::new("minecraft:arrow", ItemBuilder::new());
        assert!(arrow.ignore_damage());
    }

    mod armor_trim {
        use super::*;
        use crate::session::cache::RegistryCache;
        use geyserite_protocol_java::data::{ArmorTrim, TrimMaterial as ProtoTrimMaterial};
        use geyserite_protocol_java::packets::{TrimPattern as ProtoTrimPattern, TrimPatternHolder};

        fn registries_with(
            material_id: i32,
            material_identifier: &str,
            pattern_id: i32,
            pattern_identifier: &str,
        ) -> RegistryCache {
            let mut registries = RegistryCache::new();
            registries.load_trim_materials(vec![(
                material_identifier.to_string(),
                material_id,
                crate::session::cache::TrimMaterial {
                    id: String::new(),
                    registry_id: 0,
                    asset_name: String::new(),
                    ingredient: String::new(),
                    item_model_index: 0.0,
                },
            )]);
            registries.load_trim_patterns(vec![(
                pattern_identifier.to_string(),
                pattern_id,
                crate::session::cache::TrimPattern {
                    id: String::new(),
                    registry_id: 0,
                    asset_id: String::new(),
                    template_item: String::new(),
                    decal: false,
                },
            )]);
            registries
        }

        /// A real armor item with a resolvable trim produces the exact Bedrock `"Trim"` NBT
        /// compound Java's `ArmorItem.translateComponentsToBedrock` would - proving the full
        /// path, not just that the code compiles/runs. Also exercises commit 57f9beccc's
        /// unconditional namespace strip: the material is vanilla (no namespace prefix stored,
        /// per `RegistryCache`'s documented `asMinimalString()` convention) while the pattern
        /// carries a non-vanilla namespace, and both must end up as the bare path.
        #[test]
        fn test_apply_trim_emits_correct_material_and_pattern() {
            let registries = registries_with(5, "amethyst", 3, "civilization:frost_trim");
            let mut components = ItemComponents::default();
            components.trim = Some(ArmorTrim {
                material: TrimMaterialHolder::RegistryId(5),
                pattern: TrimPatternHolder::RegistryId(3),
            });

            let mut tag: HashMap<String, nbtx::Value> = HashMap::new();
            ArmorItem::apply_trim_to_bedrock_nbt(&components, &registries, &mut tag);

            let trim = match tag.get("Trim") {
                Some(nbtx::Value::Compound(c)) => c,
                other => panic!("expected Trim compound, got {other:?}"),
            };
            assert_eq!(
                trim.get("Material"),
                Some(&nbtx::Value::String("amethyst".to_string()))
            );
            assert_eq!(
                trim.get("Pattern"),
                Some(&nbtx::Value::String("frost_trim".to_string()))
            );
        }

        /// No trim component at all -> no "Trim" key, and nothing else in `tag` is touched.
        #[test]
        fn test_apply_trim_noop_when_no_trim_component() {
            let registries = RegistryCache::new();
            let components = ItemComponents::default();
            let mut tag: HashMap<String, nbtx::Value> = HashMap::new();
            tag.insert("Unbreakable".to_string(), nbtx::Value::Byte(1));

            ArmorItem::apply_trim_to_bedrock_nbt(&components, &registries, &mut tag);

            assert!(!tag.contains_key("Trim"));
            assert_eq!(tag.len(), 1);
        }

        /// A non-id (custom/inline) material holder must not resolve - matches commit
        /// 811db3076's null-check (`trim.material().isId()`), not a panic or a bogus compound.
        #[test]
        fn test_apply_trim_skips_custom_material_holder() {
            let registries = registries_with(5, "amethyst", 3, "coast");
            let mut components = ItemComponents::default();
            components.trim = Some(ArmorTrim {
                material: TrimMaterialHolder::Custom(ProtoTrimMaterial {
                    asset_base: "custom_material".to_string(),
                    asset_overrides: vec![],
                    description: vec![0],
                }),
                pattern: TrimPatternHolder::RegistryId(3),
            });

            let mut tag: HashMap<String, nbtx::Value> = HashMap::new();
            ArmorItem::apply_trim_to_bedrock_nbt(&components, &registries, &mut tag);

            assert!(!tag.contains_key("Trim"));
        }

        /// A non-id (custom/inline) pattern holder must not resolve either.
        #[test]
        fn test_apply_trim_skips_custom_pattern_holder() {
            let registries = registries_with(5, "amethyst", 3, "coast");
            let mut components = ItemComponents::default();
            components.trim = Some(ArmorTrim {
                material: TrimMaterialHolder::RegistryId(5),
                pattern: TrimPatternHolder::Custom(ProtoTrimPattern {
                    asset_id: "custom_pattern".to_string(),
                    description: vec![0],
                    decal: false,
                }),
            });

            let mut tag: HashMap<String, nbtx::Value> = HashMap::new();
            ArmorItem::apply_trim_to_bedrock_nbt(&components, &registries, &mut tag);

            assert!(!tag.contains_key("Trim"));
        }

        /// A registry id that isn't actually loaded (e.g. stale/unknown) must not resolve -
        /// matches Java's `material != null && pattern != null` guard.
        #[test]
        fn test_apply_trim_skips_unresolvable_id() {
            let registries = registries_with(5, "amethyst", 3, "coast");
            let mut components = ItemComponents::default();
            components.trim = Some(ArmorTrim {
                material: TrimMaterialHolder::RegistryId(999),
                pattern: TrimPatternHolder::RegistryId(3),
            });

            let mut tag: HashMap<String, nbtx::Value> = HashMap::new();
            ArmorItem::apply_trim_to_bedrock_nbt(&components, &registries, &mut tag);

            assert!(!tag.contains_key("Trim"));
        }

        /// End-to-end from a real wire-shaped `DataComponents` (as `ItemStackJava` would
        /// eventually feed in once the wider component pipeline is wired - see this module's
        /// `ArmorItem` doc comment) through `ItemComponents::from_data_components` to the final
        /// Bedrock NBT compound.
        #[test]
        fn test_from_data_components_to_bedrock_nbt_end_to_end() {
            use geyserite_protocol_java::data::{DataComponents};

            let mut data = DataComponents::new();
            data.set_trim(ArmorTrim {
                material: TrimMaterialHolder::RegistryId(5),
                pattern: TrimPatternHolder::RegistryId(3),
            });

            let components = ItemComponents::from_data_components(&data);
            assert!(components.trim.is_some());

            let registries = registries_with(5, "netherite", 3, "silence");
            let mut tag: HashMap<String, nbtx::Value> = HashMap::new();
            ArmorItem::apply_trim_to_bedrock_nbt(&components, &registries, &mut tag);

            let trim = match tag.get("Trim") {
                Some(nbtx::Value::Compound(c)) => c,
                other => panic!("expected Trim compound, got {other:?}"),
            };
            assert_eq!(
                trim.get("Material"),
                Some(&nbtx::Value::String("netherite".to_string()))
            );
            assert_eq!(
                trim.get("Pattern"),
                Some(&nbtx::Value::String("silence".to_string()))
            );
        }
    }

    mod potion_item {
        use super::*;

        #[test]
        fn test_is_potion_item() {
            assert!(PotionItem::is_potion_item("minecraft:potion"));
            assert!(PotionItem::is_potion_item("minecraft:splash_potion"));
            assert!(PotionItem::is_potion_item("minecraft:lingering_potion"));

            // Unrelated items, including other potion-adjacent items that are NOT PotionItem
            // in upstream Items.java.
            assert!(!PotionItem::is_potion_item("minecraft:tipped_arrow"));
            assert!(!PotionItem::is_potion_item("minecraft:glass_bottle"));
            assert!(!PotionItem::is_potion_item("minecraft:diamond_sword"));
        }

        #[test]
        fn test_resolve_bedrock_damage_known_potion() {
            // Healing (Java ordinal 24, per Potion.java's declaration order) -> bedrockId 21.
            let contents = PotionContents::new(24);
            assert_eq!(
                PotionItem::resolve_bedrock_damage(&contents),
                Some(Potion::Healing.bedrock_id())
            );
        }

        #[test]
        fn test_resolve_bedrock_damage_unknown_potion_returns_none() {
            // Out of range for the 46-entry Potion.VALUES array.
            let contents = PotionContents::new(9999);
            assert_eq!(PotionItem::resolve_bedrock_damage(&contents), None);
        }

        #[test]
        fn test_resolve_java_potion_contents_known_damage() {
            let contents = PotionItem::resolve_java_potion_contents(Potion::Water.bedrock_id())
                .expect("bedrock id 0 (Water) should resolve");
            assert_eq!(contents.potion_id(), Potion::Water.to_component().potion_id());
        }

        #[test]
        fn test_resolve_java_potion_contents_unknown_damage_returns_none() {
            assert_eq!(PotionItem::resolve_java_potion_contents(9999), None);
        }

        #[test]
        fn test_bedrock_and_java_resolution_round_trip_for_every_potion() {
            for potion in Potion::VALUES {
                let bedrock_damage = PotionItem::resolve_bedrock_damage(&potion.to_component())
                    .unwrap_or_else(|| panic!("{potion:?} should resolve a bedrock damage"));
                assert_eq!(bedrock_damage, potion.bedrock_id());

                let java_contents = PotionItem::resolve_java_potion_contents(bedrock_damage)
                    .unwrap_or_else(|| panic!("bedrock damage {bedrock_damage} should resolve back"));
                assert_eq!(java_contents.potion_id(), potion.to_component().potion_id());
            }
        }
    }
}
