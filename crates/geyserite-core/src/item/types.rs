//! Item type definitions
//!
//! Ported from:
//! - org/geysermc/geyser/item/type/Item.java
//! - org/geysermc/geyser/item/type/ArmorItem.java
//! - org/geysermc/geyser/item/type/ArrowItem.java
//! - org/geysermc/geyser/item/type/AxolotlBucketItem.java
//!
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/item/type
//!
//! Defines the base Item type and specialized item types that have
//! custom translation behavior between Java and Bedrock.

use std::collections::HashMap;
use std::sync::RwLock;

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
/// TODO: smithing-trim handling (`DataComponentTypes.TRIM` -> Bedrock `"Trim"` NBT compound,
/// upstream `ArmorItem.translateComponentsToBedrock`) is not ported. The registry-value question
/// that previously blocked this has been resolved (traced end-to-end against upstream source,
/// not guessed); what's left is real infrastructure work outside this file's reach, not a small
/// fix. Details for whoever picks this up next:
///
/// **Registry values - resolved.** `session/cache/registry_cache.rs`'s `RegistryCache`
/// (populated by `translator/protocol/java/registry_data.rs` from
/// `ClientboundRegistryDataPacket`'s `minecraft:trim_material`/`minecraft:trim_pattern`
/// entries) already stores real data: `TrimMaterial { id, asset_name, ingredient,
/// item_model_index }` / `TrimPattern { id, asset_id, template_item, decal }`, keyed by both
/// Java identifier and registry (network) id. `id` holds the **raw Java identifier** (e.g.
/// `"minecraft:amethyst"`), not a Bedrock-mapped one - confirmed by reading
/// `TrimRecipe.readTrimMaterial`/`readTrimPattern`
/// (`core/.../inventory/recipe/TrimRecipe.java`, the readers `RegistryCache.java` registers for
/// `JavaRegistries.TRIM_MATERIAL`/`TRIM_PATTERN`) and the Bedrock-side
/// `org.cloudburstmc.protocol.bedrock.data.TrimMaterial`/`TrimPattern`
/// (`CloudburstMC/Protocol`'s `bedrock-codec/.../data/TrimMaterial.java`/`TrimPattern.java` -
/// plain Lombok `@Data` holders of whatever string was passed in, no independent Bedrock id
/// table). Java builds `materialId`/`patternId` as `context.id().asMinimalString()` - the
/// registry entry's own identifier, minimally stringified (confirmed against
/// `adventure-key:4.25.0`'s `Key.asMinimalString()`: returns just `value()` when
/// `namespace() == "minecraft"`, else the full `"namespace:value"`). `ArmorItem.java`'s
/// Trim-NBT code then *additionally* strips everything through the first `:` from
/// `materialId`/`patternId` if one remains. Net effect of both steps combined: the final
/// Bedrock `"Material"`/`"Pattern"` string is always just **the path portion of the
/// `trim_material`/`trim_pattern` registry identifier, namespace stripped regardless of what
/// that namespace is** - so porting this needs nothing more than
/// `RegistryCache::trim_materials()`/`trim_patterns()`'s existing `id` field with everything up
/// to and including the first `:` removed. The `asset_name`/`ingredient`/`item_model_index` /
/// `asset_id`/`template_item`/`decal` fields Rust already parses are irrelevant here - Java's
/// `TrimRecipe` separately computes a `color` (from the registry entry's `description` NBT) and
/// an `itemName` (via a `DataComponentTypes.PROVIDES_TRIM_MATERIAL` item-component provider
/// lookup, or a `<pattern>_armor_trim_smithing_template` item-mapping lookup) for those two
/// Bedrock objects, but `ArmorItem.java`'s Trim-NBT construction never reads either field - only
/// `getMaterialId()`/`getPatternId()`. That `color`/`itemName` machinery only matters for
/// `TrimRecipe`'s other consumer (the smithing-trim `CraftingDataPacket` recipe), not this TODO.
///
/// **Commits 811db3076 / 57f9beccc - verified against the actual diffs (`gh api
/// repos/GeyserMC/Geyser/commits/<sha>`), not the paraphrase below.** Both are already present
/// in current upstream `ArmorItem.java` (read in full above): 811db3076 ("Trim Material and
/// Pattern ID Null Check (#6157)") added `trim.material().isId()`/`trim.pattern().isId()`
/// checks before calling `.id()`, returning early (with a debug log) for non-id/custom holders
/// instead of NPE'ing; 57f9beccc ("Fix: Allow custom trim patterns and materials (#6218)")
/// replaced an earlier "discard if either identifier's namespace isn't `minecraft`" check with
/// the unconditional first-`:`-strip described above, so non-vanilla-namespaced trims (e.g.
/// `"civilization:frost_trim"`) now render instead of being silently dropped. Any future port
/// must include both behaviors, not just the base lookup.
///
/// **Why this isn't a safe single-pass port from `types.rs` alone.** Every file that would
/// actually need to change is outside `crates/geyserite-core/src/item/` and
/// `crates/geyserite-core/src/session/cache/registry/`:
/// - The item-translation pipeline actually wired into packet handling is the free function
///   `translate_components_to_bedrock(&ItemComponents, &mut BedrockItemData)` in
///   `crates/geyserite-core/src/translator/item/item_translator.rs` - flat and
///   non-polymorphic, with no per-item-type (`ArmorItem`/`BlockItem`/etc.) dispatch at all. This
///   `ArmorItem` struct (just `{ base: Item, slot: ArmorSlot }`, no
///   `translate_components_to_bedrock` method - that method has never existed here) is not in
///   that call path and isn't reachable from it today.
/// - `crates/geyserite-core/src/inventory/item_stack.rs`'s `ItemComponents` (the struct that
///   flat function actually reads) has no `trim` field, and its `from_data_components`
///   constructor never reads `DataComponentType::Trim` - even though
///   `crates/geyserite-protocol-java/src/data/component.rs` (lines ~1512-1540) already parses
///   `Trim`/`ProvidesTrimMaterial` component data at the protocol layer. That parsed value is
///   silently dropped before it ever reaches item translation.
/// - Wiring a real polymorphic `Item`/`ArmorItem` translation API onto `types::Item` that
///   mirrors Java's per-subclass `translateComponentsToBedrock(GeyserSession, DataComponents,
///   TooltipOptions, BedrockItemBuilder)` model is exactly the gap
///   `crate::item::type::mod`'s own module doc documents as "a major, separate porting task,
///   not a byproduct" (21 deferred item-type files blocked on the same missing base API).
///
/// Implementing `ArmorItem::translate_components_to_bedrock` here in isolation would be
/// unreachable dead code with no caller and no input data flowing to it - exactly what this
/// repo's TODO Policy (root `CLAUDE.md`) calls out as worse than not writing it. Real fix
/// requires, in order: (1) add a trim field to `ItemComponents` and populate it in
/// `from_data_components` from the already-parsed protocol component; (2) give the flat
/// `translate_components_to_bedrock` in `item_translator.rs` (or its eventual polymorphic
/// replacement) a way to know "this is armor" and, when so, resolve the trim id pair via
/// `RegistryCache::trim_materials()`/`trim_patterns()` using the namespace-strip rule above and
/// emit the `"Trim"` NBT compound. None of that fits this task's `item/` +
/// `session/cache/registry/` scope in one pass.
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
}
