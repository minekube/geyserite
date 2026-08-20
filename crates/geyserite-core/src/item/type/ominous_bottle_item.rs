//! Ominous bottle item with amplifier levels
//!
//! Ported from: org/geysermc/geyser/item/type/OminousBottleItem.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/type/OminousBottleItem.java

use crate::inventory::GeyserItemStack;
use crate::item::r#type::Item;
use crate::registry::r#type::{ItemMapping, ItemMappings};
use crate::session::GeyserSession;
use bedrock_protocol_rs::types::item_stack::ItemStack as ItemData;
use geyserite_protocol_java::data::component::{DataComponents, DataComponentType};

/// Ominous bottle with raid effect amplifier
pub struct OminousBottleItem {
    base: Item,
}

impl OminousBottleItem {
    /// Creates a new ominous bottle item
    pub fn new(java_identifier: String, builder: Item::Builder) -> Self {
        Self {
            base: Item::new(java_identifier, builder),
        }
    }

    /// Translates to Bedrock format with amplifier as damage
    pub fn translate_to_bedrock(
        &self,
        session: &GeyserSession,
        count: i32,
        components: Option<&DataComponents>,
        mapping: &ItemMapping,
        mappings: &ItemMappings,
    ) -> ItemData {
        let mut builder = self.base.translate_to_bedrock(session, count, components, mapping, mappings);

        let Some(components) = components else {
            // Level 1 ominous bottle is null components - Java 1.21.
            return builder;
        };

        if let Some(amplifier) = components.get(DataComponentTypes::OminousBottleAmplifier) {
            builder.set_damage(*amplifier);
        }

        builder
    }

    /// Translates from Bedrock to Java format with amplifier component
    pub fn translate_to_java(
        &self,
        session: &GeyserSession,
        item_data: &ItemData,
        mapping: &ItemMapping,
        mappings: &ItemMappings,
    ) -> GeyserItemStack {
        // This item can be pulled from the creative inventory with amplifiers.
        let mut item_stack = self.base.translate_to_java(session, item_data, mapping, mappings);

        let damage = item_data.damage();
        if damage == 0 {
            return item_stack;
        }

        item_stack
            .get_or_create_components()
            .put(DataComponentTypes::OminousBottleAmplifier, damage);

        item_stack
    }

    /// Ominous bottles ignore damage for comparison purposes.
    /// Matches Java: `OminousBottleItem.ignoreDamage()` also unconditionally returns `true`.
    pub fn ignore_damage(&self) -> bool {
        true
    }
}
