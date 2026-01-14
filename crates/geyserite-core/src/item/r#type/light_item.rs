//! Light block item
//!
//! Ported from: org/geysermc/geyser/item/type/LightItem.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/type/LightItem.java

use crate::item::r#type::BlockItem;
use crate::level::block::property::Properties;
use crate::level::block::r#type::Block;
use crate::registry::r#type::{ItemMapping, ItemMappings};
use crate::session::GeyserSession;
use bedrockrs_proto_core::types::item_stack::ItemStack as ItemData;
use geyserite_protocol_java::protocol::data::game::item::component::{BlockStateProperties, DataComponents, DataComponentTypes};

/// Light block item that maps to different light level variants
pub struct LightItem {
    base: BlockItem,
}

impl LightItem {
    /// Creates a new light item
    pub fn new(builder: BlockItem::Builder, block: Block, other_blocks: Vec<Block>) -> Self {
        Self {
            base: BlockItem::new(builder, block, other_blocks),
        }
    }

    /// Translates to Bedrock format with light level mapping
    pub fn translate_to_bedrock(
        &self,
        session: &GeyserSession,
        count: i32,
        components: Option<&DataComponents>,
        mapping: &ItemMapping,
        mappings: &ItemMappings,
    ) -> ItemData {
        if let Some(light_level_mapping) = Self::get_light_level_mapping(components, mappings) {
            return self.base.translate_to_bedrock(session, count, components, &light_level_mapping, mappings);
        }
        self.base.translate_to_bedrock(session, count, components, mapping, mappings)
    }

    /// Gets Bedrock definition with light level mapping
    pub fn to_bedrock_definition(
        &self,
        components: Option<&DataComponents>,
        mappings: &ItemMappings,
    ) -> ItemMapping {
        if let Some(light_level_mapping) = Self::get_light_level_mapping(components, mappings) {
            return light_level_mapping;
        }
        self.base.to_bedrock_definition(components, mappings)
    }

    /// Gets the light level mapping from components
    fn get_light_level_mapping(
        components: Option<&DataComponents>,
        mappings: &ItemMappings,
    ) -> Option<ItemMapping> {
        let mut light_level = "15".to_string();

        if let Some(components) = components {
            if let Some(block_state_properties) = components.get(DataComponentTypes::BlockState) {
                if let Some(level) = block_state_properties.properties().get(Properties::LEVEL.name()) {
                    light_level = level.clone();
                }
            }
        }

        let identifier = format!("minecraft:light_block_{}", light_level);
        let definition = mappings.get_definition(&identifier)?;
        mappings.light_blocks().get(&definition.runtime_id()).cloned()
    }
}
