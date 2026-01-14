//! Filled map item with color-based damage values
//!
//! Ported from: org/geysermc/geyser/item/type/FilledMapItem.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/type/FilledMapItem.java

use crate::item::r#type::MapItem;
use crate::registry::r#type::{ItemMapping, ItemMappings};
use crate::session::GeyserSession;
use bedrockrs_proto_core::types::item_stack::ItemStack as ItemData;
use geyserite_protocol_java::protocol::data::game::item::component::{DataComponents, DataComponentTypes};

/// Filled map item with explorer map color types
pub struct FilledMapItem {
    base: MapItem,
}

impl FilledMapItem {
    /// Creates a new filled map item
    pub fn new(java_identifier: String, builder: MapItem::Builder) -> Self {
        Self {
            base: MapItem::new(java_identifier, builder),
        }
    }

    /// Translates to Bedrock format with map color as damage value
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
            // This is a fallback for maps with no nbt (Change added back in June 2020; is it needed in 2023?)
            // TODO if this is *still* broken, let's move it to translateComponentsToBedrock
            return builder;
        };

        if let Some(map_color) = components.get(DataComponentTypes::MapColor) {
            // Note: damage 5 treasure map, 6 ???
            // Java Edition allows any color; Bedrock only allows some. So let's take what colors we can get
            match *map_color {
                3830373 => builder.set_damage(3),  // Ocean Monument
                5393476 => builder.set_damage(4),  // Woodland explorer
                12741452 => builder.set_damage(14), // Trial Chamber
                _ => {}
            }
        }

        builder
    }
}
