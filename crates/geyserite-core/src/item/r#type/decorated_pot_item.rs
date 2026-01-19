//! Decorated pot item with sherd decorations
//!
//! Ported from: org/geysermc/geyser/item/type/DecoratedPotItem.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/type/DecoratedPotItem.java

use crate::item::r#type::BlockItem;
use crate::item::TooltipOptions;
use crate::level::block::r#type::Block;
use crate::session::GeyserSession;
use crate::translator::item::BedrockItemBuilder;
use geyserite_protocol_java::data::component::{DataComponents, DataComponentType};

/// Decorated pot item that stores pottery sherd decorations
pub struct DecoratedPotItem {
    base: BlockItem,
}

impl DecoratedPotItem {
    /// Creates a new decorated pot item
    pub fn new(builder: BlockItem::Builder, block: Block, other_blocks: Vec<Block>) -> Self {
        Self {
            base: BlockItem::new(builder, block, other_blocks),
        }
    }

    /// Translates components to Bedrock format with sherd list
    pub fn translate_components_to_bedrock(
        &self,
        session: &GeyserSession,
        components: &DataComponents,
        tooltip: &TooltipOptions,
        builder: &mut BedrockItemBuilder,
    ) {
        self.base.translate_components_to_bedrock(session, components, tooltip, builder);

        // Note: MCProtocolLib returns List<Integer> instead of int[] (upstream design choice)
        if let Some(decorations) = components.get(DataComponentTypes::PotDecorations) {
            let mut sherds = Vec::with_capacity(decorations.len());
            for decoration in decorations {
                let mapping = session.item_mappings().get_mapping(*decoration);
                sherds.push(mapping.bedrock_identifier().to_string());
            }
            builder.put_list("sherds", bedrockrs_nbt::NbtType::String, sherds);
        }
    }
}
