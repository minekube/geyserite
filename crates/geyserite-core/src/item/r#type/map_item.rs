//! Map item with map ID storage
//!
//! Ported from: org/geysermc/geyser/item/type/MapItem.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/type/MapItem.java

use crate::item::r#type::Item;
use crate::item::TooltipOptions;
use crate::session::GeyserSession;
use crate::translator::item::BedrockItemBuilder;
use geyserite_protocol_java::protocol::data::game::item::component::{DataComponents, DataComponentTypes};

/// Map item that stores map ID for Bedrock
pub struct MapItem {
    base: Item,
}

impl MapItem {
    /// Creates a new map item
    pub fn new(java_identifier: String, builder: Item::Builder) -> Self {
        Self {
            base: Item::new(java_identifier, builder),
        }
    }

    /// Translates components to Bedrock format with map ID
    pub fn translate_components_to_bedrock(
        &self,
        session: &GeyserSession,
        components: &DataComponents,
        tooltip: &TooltipOptions,
        builder: &mut BedrockItemBuilder,
    ) {
        self.base.translate_components_to_bedrock(session, components, tooltip, builder);

        let Some(map_value) = components.get(DataComponentTypes::MapId) else {
            return;
        };

        builder.put_long("map_uuid", *map_value as i64);
        builder.put_int("map_name_index", *map_value);
        builder.put_byte("map_display_players", 1);
    }
}
