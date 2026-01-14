//! Wolf armor item with dye color support
//!
//! Ported from: org/geysermc/geyser/item/type/WolfArmorItem.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/type/WolfArmorItem.java

use crate::item::r#type::Item;
use crate::item::TooltipOptions;
use crate::session::GeyserSession;
use crate::translator::item::BedrockItemBuilder;
use geyserite_protocol_java::protocol::data::game::item::component::DataComponents;

/// Wolf armor item that supports dyeable colors
pub struct WolfArmorItem {
    base: Item,
}

impl WolfArmorItem {
    /// Creates a new wolf armor item
    pub fn new(java_identifier: String, builder: Item::Builder) -> Self {
        Self {
            base: Item::new(java_identifier, builder),
        }
    }

    /// Translates components to Bedrock format with dyed color
    pub fn translate_components_to_bedrock(
        &self,
        session: &GeyserSession,
        components: &DataComponents,
        tooltip: &TooltipOptions,
        builder: &mut BedrockItemBuilder,
    ) {
        self.base.translate_components_to_bedrock(session, components, tooltip, builder);

        // Note that this is handled as of 1.21 in the ItemColors class.
        Item::translate_dyed_color(components, builder);
    }
}
