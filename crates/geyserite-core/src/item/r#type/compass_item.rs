//! Compass item with lodestone tracking support
//!
//! Ported from: org/geysermc/geyser/item/type/CompassItem.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/type/CompassItem.java

use crate::inventory::GeyserItemStack;
use crate::item::r#type::Item;
use crate::item::TooltipOptions;
use crate::registry::r#type::{ItemMapping, ItemMappings};
use crate::session::GeyserSession;
use crate::translator::item::BedrockItemBuilder;
use bedrockrs_proto_core::types::item_stack::ItemStack as ItemData;
use geyserite_protocol_java::protocol::data::game::item::component::{DataComponents, DataComponentTypes};

/// Compass item with lodestone variant support
pub struct CompassItem {
    base: Item,
}

impl CompassItem {
    /// Creates a new compass item
    pub fn new(java_identifier: String, builder: Item::Builder) -> Self {
        Self {
            base: Item::new(java_identifier, builder),
        }
    }

    /// Translates to Bedrock format with lodestone compass mapping
    pub fn translate_to_bedrock(
        &self,
        session: &GeyserSession,
        count: i32,
        components: Option<&DataComponents>,
        mapping: &ItemMapping,
        mappings: &ItemMappings,
    ) -> ItemData {
        if Self::is_lodestone_compass(components) {
            return self.base.translate_to_bedrock(
                session,
                count,
                components,
                mappings.lodestone_compass(),
                mappings,
            );
        }
        self.base.translate_to_bedrock(session, count, components, mapping, mappings)
    }

    /// Gets Bedrock definition for lodestone compass
    pub fn to_bedrock_definition(
        &self,
        components: Option<&DataComponents>,
        mappings: &ItemMappings,
    ) -> ItemMapping {
        if Self::is_lodestone_compass(components) {
            return mappings.lodestone_compass().clone();
        }
        self.base.to_bedrock_definition(components, mappings)
    }

    /// Translates components to Bedrock format with tracking handle
    pub fn translate_components_to_bedrock(
        &self,
        session: &GeyserSession,
        components: &DataComponents,
        tooltip: &TooltipOptions,
        builder: &mut BedrockItemBuilder,
    ) {
        self.base.translate_components_to_bedrock(session, components, tooltip, builder);

        if let Some(tracker) = components.get(DataComponentTypes::LodestoneTracker) {
            let track_id = session.lodestone_cache().store(tracker);
            // Set the bedrock tracking id - will return 0 if invalid
            builder.put_int("trackingHandle", track_id);
        }
    }

    /// Checks if compass has lodestone tracker
    fn is_lodestone_compass(components: Option<&DataComponents>) -> bool {
        if let Some(components) = components {
            return components.data_components().contains_key(&DataComponentTypes::LodestoneTracker);
        }
        false
    }

    /// Translates from Bedrock to Java format
    pub fn translate_to_java(
        &self,
        session: &GeyserSession,
        item_data: &ItemData,
        mapping: &ItemMapping,
        mappings: &ItemMappings,
    ) -> GeyserItemStack {
        let mut mapping = mapping;
        if mapping.bedrock_identifier() == "minecraft:lodestone_compass" {
            // Revert the entry back to the compass
            mapping = mappings.stored_items().compass();
        }

        self.base.translate_to_java(session, item_data, mapping, mappings)
    }
}
