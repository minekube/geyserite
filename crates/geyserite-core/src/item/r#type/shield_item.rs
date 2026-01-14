//! Shield item with banner pattern support
//!
//! Ported from: org/geysermc/geyser/item/type/ShieldItem.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/type/ShieldItem.java

use crate::item::r#type::{BannerItem, Item};
use crate::item::TooltipOptions;
use crate::session::GeyserSession;
use crate::translator::item::BedrockItemBuilder;
use geyserite_protocol_java::protocol::data::game::item::component::{DataComponents, DataComponentTypes};

/// Shield item that stores banner patterns and base color
pub struct ShieldItem {
    base: Item,
}

impl ShieldItem {
    /// Creates a new shield item
    pub fn new(java_identifier: String, builder: Item::Builder) -> Self {
        Self {
            base: Item::new(java_identifier, builder),
        }
    }

    /// Translates components to Bedrock format with banner patterns
    pub fn translate_components_to_bedrock(
        &self,
        session: &GeyserSession,
        components: &DataComponents,
        tooltip: &TooltipOptions,
        builder: &mut BedrockItemBuilder,
    ) {
        self.base.translate_components_to_bedrock(session, components, tooltip, builder);

        if let Some(patterns) = components.get(DataComponentTypes::BannerPatterns) {
            BannerItem::convert_banner_pattern(session, patterns, builder);
        }

        // Shield pattern backing color
        if let Some(base_color) = components.get(DataComponentTypes::BaseColor) {
            builder.put_int("Base", 15 - base_color);
        }
    }
}
