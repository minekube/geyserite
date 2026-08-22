//! Tipped arrow item with potion effect support
//!
//! Ported from: org/geysermc/geyser/item/type/TippedArrowItem.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/type/TippedArrowItem.java

use crate::inventory::item::Potion;
use crate::item::r#type::ArrowItem;
use crate::registry::r#type::{ItemMapping, ItemMappings};
use crate::session::GeyserSession;
use bedrock_protocol_rs::types::item_stack::ItemStack as ItemData;
use geyserite_protocol_java::data::component::{DataComponents, DataComponentType};

/// Tipped arrow item that stores potion effects in damage value
pub struct TippedArrowItem {
    base: ArrowItem,
}

impl TippedArrowItem {
    /// Creates a new tipped arrow item
    pub fn new(java_identifier: String, builder: ArrowItem::Builder) -> Self {
        Self {
            base: ArrowItem::new(java_identifier, builder),
        }
    }

    /// Translates to Bedrock format with potion damage value
    pub fn translate_to_bedrock(
        &self,
        session: &GeyserSession,
        count: i32,
        components: Option<&DataComponents>,
        mapping: &ItemMapping,
        mappings: &ItemMappings,
    ) -> ItemData {
        if let Some(components) = components {
            if let Some(potion_contents) = components.get(DataComponentTypes::PotionContents) {
                if let Some(potion) = Potion::get_by_java_id(potion_contents.potion_id()) {
                    return ItemData::builder()
                        .definition(mapping.bedrock_definition())
                        .damage(potion.tipped_arrow_id())
                        // Ported from upstream commit 9b4204538 / 38fa094ce: Bedrock rejects
                        // stacks above its own max network count even for items whose Java max
                        // stack size is larger.
                        .count(count.min(crate::item::BEDROCK_MAX_STACK_SIZE))
                        .build();
                }

                log::debug!(
                    "Unknown Java potion (tipped arrow): {}",
                    potion_contents.potion_id()
                );
            }
        }

        self.base.translate_to_bedrock(session, count, components, mapping, mappings)
    }
}
