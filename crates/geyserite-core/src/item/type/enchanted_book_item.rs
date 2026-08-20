//! Enchanted book item with stored enchantments
//!
//! Ported from: org/geysermc/geyser/item/type/EnchantedBookItem.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/type/EnchantedBookItem.java

use crate::inventory::item::BedrockEnchantment;
use crate::item::r#type::Item;
use crate::item::{Enchantment, TooltipOptions};
use crate::registry::r#type::ItemMapping;
use crate::session::cache::registry::JavaRegistries;
use crate::session::GeyserSession;
use crate::translator::item::BedrockItemBuilder;
use geyserite_protocol_java::data::game::item::component::{
    DataComponents, DataComponentTypes, ItemEnchantments
};
use std::collections::HashMap;

/// Enchanted book with stored enchantments
pub struct EnchantedBookItem {
    base: Item,
}

impl EnchantedBookItem {
    /// Creates a new enchanted book item
    pub fn new(java_identifier: String, builder: Item::Builder) -> Self {
        Self {
            base: Item::new(java_identifier, builder),
        }
    }

    /// Translates components to Bedrock format with stored enchantments
    pub fn translate_components_to_bedrock(
        &self,
        session: &GeyserSession,
        components: &DataComponents,
        tooltip: &TooltipOptions,
        builder: &mut BedrockItemBuilder,
    ) {
        self.base.translate_components_to_bedrock(session, components, tooltip, builder);

        let mut bedrock_enchants = Vec::new();
        if let Some(enchantments) = components.get(DataComponentTypes::StoredEnchantments) {
            // Note: Similar logic to Item.remap_enchantment (kept separate per upstream design)
            for (&enchant_id, &level) in enchantments.enchantments() {
                if let Some(bedrock_tag) = Item::remap_enchantment(session, enchant_id, level, builder) {
                    bedrock_enchants.push(bedrock_tag);
                }
            }
        }

        if !bedrock_enchants.isEmpty() {
            builder.put_list("ench", bedrockrs_nbt::NbtType::Compound, bedrock_enchants);
        }
    }

    /// Translates NBT from Bedrock to Java components
    pub fn translate_nbt_to_java(
        &self,
        session: &GeyserSession,
        bedrock_tag: &bedrockrs_nbt::NbtMap,
        components: &mut DataComponents,
        mapping: &ItemMapping,
    ) {
        self.base.translate_nbt_to_java(session, bedrock_tag, components, mapping);

        if let Some(enchantment_tag) = bedrock_tag.get_list("ench", bedrockrs_nbt::NbtType::Compound) {
            let mut java_enchantments = HashMap::with_capacity(enchantment_tag.len());

            for bedrock_enchantment in enchantment_tag {
                if let Some(bedrock_id) = bedrock_enchantment.get_short("id") {
                    if let Some(enchantment) = BedrockEnchantment::get_by_bedrock_id(*bedrock_id) {
                        let enchantments = session
                            .registry_cache()
                            .registry(JavaRegistries::Enchantment)
                            .values();

                        for (i, java_enchant) in enchantments.iter().enumerate() {
                            if java_enchant.bedrock_enchantment() == enchantment {
                                let level = bedrock_enchantment
                                    .get_short("lvl")
                                    .copied()
                                    .unwrap_or(1) as i32;
                                java_enchantments.insert(i as i32, level);
                                break;
                            }
                        }
                    } else {
                        log::debug!("Unknown bedrock enchantment: {}", bedrock_id);
                    }
                }
            }

            if !java_enchantments.is_empty() {
                components.put(
                    DataComponentTypes::StoredEnchantments,
                    ItemEnchantments::new(java_enchantments),
                );
            }
        }
    }
}
