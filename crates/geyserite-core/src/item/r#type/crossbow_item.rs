//! Crossbow item with charged projectile support
//!
//! Ported from: org/geysermc/geyser/item/type/CrossbowItem.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/type/CrossbowItem.java

use crate::item::r#type::Item;
use crate::item::TooltipOptions;
use crate::session::GeyserSession;
use crate::translator::item::{BedrockItemBuilder, ItemTranslator};
use geyserite_protocol_java::protocol::data::game::item::component::{DataComponents, DataComponentTypes};

/// Crossbow item that stores charged projectiles
pub struct CrossbowItem {
    base: Item,
}

impl CrossbowItem {
    /// Creates a new crossbow item
    pub fn new(java_identifier: String, builder: Item::Builder) -> Self {
        Self {
            base: Item::new(java_identifier, builder),
        }
    }

    /// Translates components to Bedrock format with charged projectile
    pub fn translate_components_to_bedrock(
        &self,
        session: &GeyserSession,
        components: &DataComponents,
        tooltip: &TooltipOptions,
        builder: &mut BedrockItemBuilder,
    ) {
        self.base.translate_components_to_bedrock(session, components, tooltip, builder);

        if let Some(charged_projectiles) = components.get(DataComponentTypes::ChargedProjectiles) {
            if !charged_projectiles.is_empty() {
                let java_projectile = &charged_projectiles[0];

                let item_data = ItemTranslator::translate_to_bedrock(session, java_projectile);
                let new_projectile = BedrockItemBuilder::create_item_nbt(&item_data);
                builder.put_compound("chargedItem", new_projectile);
            }
        }
    }
}
