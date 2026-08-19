//! Goat horn item with instrument component support
//!
//! Ported from: org/geysermc/geyser/item/type/GoatHornItem.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/type/GoatHornItem.java

use crate::inventory::item::GeyserInstrument;
use crate::inventory::GeyserItemStack;
use crate::item::r#type::Item;
use crate::item::TooltipOptions;
use crate::registry::r#type::{ItemMapping, ItemMappings};
use crate::session::GeyserSession;
use crate::translator::item::BedrockItemBuilder;
use bedrock_protocol_rs::types::item_stack::ItemStack as ItemData;
use geyserite_protocol_java::data::game::item::component::{DataComponents, DataComponentTypes, InstrumentComponent};
use geyserite_protocol_java::data::game::Holder;

/// Goat horn item that stores instrument type in damage value
pub struct GoatHornItem {
    base: Item,
}

impl GoatHornItem {
    /// Creates a new goat horn item
    pub fn new(java_identifier: String, builder: Item::Builder) -> Self {
        Self {
            base: Item::new(java_identifier, builder),
        }
    }

    /// Translates to Bedrock format with instrument damage value
    pub fn translate_to_bedrock(
        &self,
        session: &GeyserSession,
        count: i32,
        components: Option<&DataComponents>,
        mapping: &ItemMapping,
        mappings: &ItemMappings,
    ) -> ItemData {
        let mut builder = self.base.translate_to_bedrock(session, count, components, mapping, mappings);

        if let Some(components) = components {
            if let Some(instrument_component) = components.get(DataComponentTypes::Instrument) {
                let instrument = GeyserInstrument::from_component(session, instrument_component);
                let bedrock_id = instrument.bedrock_id();
                if bedrock_id >= 0 {
                    builder.set_damage(bedrock_id);
                }
            }
        }

        builder
    }

    /// Translates components to Bedrock format with instrument description
    pub fn translate_components_to_bedrock(
        &self,
        session: &GeyserSession,
        components: &DataComponents,
        tooltip: &TooltipOptions,
        builder: &mut BedrockItemBuilder,
    ) {
        self.base.translate_components_to_bedrock(session, components, tooltip, builder);

        if let Some(component) = components.get(DataComponentTypes::Instrument) {
            if tooltip.show_in_tooltip(DataComponentTypes::Instrument) {
                let instrument = GeyserInstrument::from_component(session, component);
                if instrument.bedrock_instrument().is_none() {
                    builder.get_or_create_lore().push(instrument.description());
                }
            }
        }
    }

    /// Translates from Bedrock to Java format with instrument component
    pub fn translate_to_java(
        &self,
        session: &GeyserSession,
        item_data: &ItemData,
        mapping: &ItemMapping,
        mappings: &ItemMappings,
    ) -> GeyserItemStack {
        let mut item_stack = self.base.translate_to_java(session, item_data, mapping, mappings);

        let damage = item_data.damage();
        // This could cause an issue since -1 is returned for non-vanilla goat horns
        item_stack
            .get_or_create_components()
            .put(
                DataComponentTypes::Instrument,
                InstrumentComponent::new(
                    Holder::of_id(GeyserInstrument::bedrock_id_to_java(session, damage)),
                    None,
                ),
            );

        item_stack
    }

    /// Goat horns ignore damage for comparison purposes.
    /// Matches Java: `GoatHornItem.ignoreDamage()` also unconditionally returns `true`.
    pub fn ignore_damage(&self) -> bool {
        true
    }
}
