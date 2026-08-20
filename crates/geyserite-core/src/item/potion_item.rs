//! Potion item type
//!
//! Ported from: org/geysermc/geyser/item/type/PotionItem.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/type/PotionItem.java
//!
//! # Dead code: not part of the compiled crate
//!
//! `crates/geyserite-core/src/item/mod.rs` has no `pub mod potion_item;` (or any `mod
//! potion_item;`) declaration anywhere in the crate, so this file is not reachable from the
//! crate root and is never compiled. It's an early, self-contained draft that defines its own
//! local placeholder types (`Item`, `ItemBuilder`, `ItemMapping`, `ItemData`, `ItemDataBuilder`,
//! `DataComponents`, `PotionContents`, `CustomItemTranslator`, ...) instead of the real ones the
//! live item system now uses, and predates that system's actual architecture.
//!
//! The `potion_id()`/`damage()` stubs flagged here (`PotionContents::potion_id() -> 0`,
//! `ItemData::damage() -> 0`) are on these local placeholder types, not on any type the rest of
//! the crate actually uses - "fixing" them has zero effect on runtime behavior.
//!
//! # The real gap this draft was trying to cover is still open
//!
//! `POTION`/`SPLASH_POTION`/`LINGERING_POTION` (`item/items.rs`) are constructed as plain,
//! generic `Item`s with no potion-specific `translate_to_bedrock`/`translate_to_java` override,
//! unlike the live, working pattern already used for a structurally identical problem in
//! `item/type/tipped_arrow_item.rs` (`TippedArrowItem` reads `DataComponentTypes::PotionContents`
//! via `crate::inventory::item::Potion::get_by_java_id`/`.tipped_arrow_id()` to set the correct
//! Bedrock damage value). A real `item/type/potion_item.rs` following that exact pattern (using
//! `Potion::bedrock_id()` instead of `.tipped_arrow_id()`) still needs to be written and wired
//! into the live item dispatch (`translator/item/item_translator.rs`) for regular
//! potions/splash potions/lingering potions to show the correct type/color/name to Bedrock
//! clients. Not attempted in this pass: this is squarely "item-component-data plumbing", which
//! per this pass's task instructions was being worked on concurrently by another agent in
//! adjacent, explicitly off-limits files (`inventory/item_stack.rs`,
//! `translator/protocol/java/set_equipment.rs`, `container_set_slot.rs`,
//! `container_set_content.rs`) - building this now risked directly colliding with that work.

use crate::inventory::{GeyserItemStack, Potion};
use crate::session::GeyserSession;
use tracing::debug;

/// Potion item type
///
/// Handles translation of potions between Java and Bedrock editions.
pub struct PotionItem {
    /// Base item
    base: Item,
}

impl PotionItem {
    /// Creates a new potion item
    ///
    /// # Arguments
    /// * `java_identifier` - The Java identifier
    /// * `builder` - The item builder
    pub fn new(java_identifier: String, builder: ItemBuilder) -> Self {
        Self {
            base: Item::new(java_identifier, builder),
        }
    }

    /// Translates to Bedrock item data
    ///
    /// # Arguments
    /// * `session` - The Geyser session
    /// * `count` - The item count
    /// * `components` - The data components
    /// * `mapping` - The item mapping
    /// * `mappings` - The item mappings
    ///
    /// # Returns
    /// The Bedrock item data builder
    pub fn translate_to_bedrock(
        &self,
        session: &GeyserSession,
        count: i32,
        components: Option<&DataComponents>,
        mapping: &ItemMapping,
        mappings: &ItemMappings,
    ) -> ItemDataBuilder {
        if let Some(components) = components {
            if let Some(potion_contents) = components.get_potion_contents() {
                // Check for custom item definition
                let custom_item_definition =
                    CustomItemTranslator::get_custom_item(Some(components), mapping);

                if let Some(definition) = custom_item_definition {
                    return ItemDataBuilder::new()
                        .definition(definition)
                        .count(count);
                } else {
                    // Use vanilla potion
                    if let Some(potion) = Potion::get_by_java_id(potion_contents.potion_id()) {
                        return ItemDataBuilder::new()
                            .definition(mapping.bedrock_definition())
                            .damage(potion.bedrock_id())
                            .count(count);
                    }
                    debug!("Unknown Java potion: {}", potion_contents.potion_id());
                }
            }
        }

        self.base
            .translate_to_bedrock(session, count, components, mapping, mappings)
    }

    /// Translates from Bedrock item data to Java
    ///
    /// # Arguments
    /// * `session` - The Geyser session
    /// * `item_data` - The Bedrock item data
    /// * `mapping` - The item mapping
    /// * `mappings` - The item mappings
    ///
    /// # Returns
    /// The Java item stack
    pub fn translate_to_java(
        &self,
        session: &GeyserSession,
        item_data: &ItemData,
        mapping: &ItemMapping,
        mappings: &ItemMappings,
    ) -> GeyserItemStack {
        let potion = Potion::get_by_bedrock_id(item_data.damage());
        let mut item_stack = self
            .base
            .translate_to_java(session, item_data, mapping, mappings);

        if let Some(potion) = potion {
            item_stack.set_potion_contents(potion.to_component());
        }

        item_stack
    }

    /// Returns whether to ignore damage value
    ///
    /// Potions use damage for potion type, not durability.
    /// Matches Java: `PotionItem.ignoreDamage()` returns true.
    pub fn ignore_damage(&self) -> bool {
        true
    }
}

/// Base item type
///
/// Provides base item translation logic. The full Item type system with
/// specialized item types (ArmorItem, BlockItem, etc.) is in item/type/.
pub struct Item;

impl Item {
    pub fn new(_java_identifier: String, _builder: ItemBuilder) -> Self {
        Self
    }

    pub fn translate_to_bedrock(
        &self,
        _session: &GeyserSession,
        _count: i32,
        _components: Option<&DataComponents>,
        _mapping: &ItemMapping,
        _mappings: &ItemMappings,
    ) -> ItemDataBuilder {
        ItemDataBuilder::new()
    }

    pub fn translate_to_java(
        &self,
        _session: &GeyserSession,
        _item_data: &ItemData,
        _mapping: &ItemMapping,
        _mappings: &ItemMappings,
    ) -> GeyserItemStack {
        GeyserItemStack::empty()
    }
}

/// Item builder for constructing Item instances
///
/// Will be expanded when the full Item type system is ported.
pub struct ItemBuilder;

/// Data components for item properties
///
/// Wraps the Minecraft data component system. Will integrate with
/// geyserite_protocol_java::data::DataComponents when fully implemented.
pub struct DataComponents;

impl DataComponents {
    /// Returns None - integration with geyserite_protocol_java::data::DataComponents pending.
    pub fn get_potion_contents(&self) -> Option<&PotionContents> {
        None
    }
}

/// Potion contents data component
///
/// Contains the potion type and any custom effects. Maps to
/// MCProtocolLib's PotionContents component type.
pub struct PotionContents;

impl PotionContents {
    pub fn potion_id(&self) -> i32 {
        0
    }
}

/// Custom item translator for handling non-vanilla items
///
/// Checks if an item should use a custom definition based on its
/// components. Will be expanded when custom item support is added.
pub struct CustomItemTranslator;

impl CustomItemTranslator {
    /// Returns None until custom item support is fully implemented.
    /// Will check item components against custom item definitions.
    pub fn get_custom_item(
        _components: Option<&DataComponents>,
        _mapping: &ItemMapping,
    ) -> Option<ItemDefinition> {
        None
    }
}

/// Item mapping between Java and Bedrock item definitions
///
/// Maps a Java item ID to its Bedrock equivalent, including
/// the Bedrock definition and any damage value translations.
pub struct ItemMapping;

impl ItemMapping {
    pub fn bedrock_definition(&self) -> ItemDefinition {
        ItemDefinition
    }
}

/// Registry of all item mappings for a protocol version
///
/// Contains the full set of Java-to-Bedrock item mappings loaded
/// from item_mappings.json for a specific Bedrock protocol version.
pub struct ItemMappings;

/// Bedrock item definition
///
/// Defines a Bedrock item with its runtime ID and other properties.
/// Used in item packets to identify items to the Bedrock client.
#[derive(Clone, Copy)]
pub struct ItemDefinition;

/// Bedrock item data
///
/// Represents a complete item stack in Bedrock format, including
/// definition, count, damage value, and any additional NBT data.
pub struct ItemData;

impl ItemData {
    pub fn damage(&self) -> i32 {
        0
    }
}

/// Builder for constructing Bedrock item data
///
/// Provides a fluent interface for creating ItemData instances
/// with the necessary properties for network serialization.
pub struct ItemDataBuilder;

impl ItemDataBuilder {
    pub fn new() -> Self {
        Self
    }

    pub fn definition(self, _definition: ItemDefinition) -> Self {
        self
    }

    pub fn damage(self, _damage: i32) -> Self {
        self
    }

    pub fn count(self, _count: i32) -> Self {
        self
    }
}
