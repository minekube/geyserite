//! Dyeable armor item with color support
//!
//! Ported from: org/geysermc/geyser/item/type/DyeableArmorItem.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/type/DyeableArmorItem.java

use crate::item::r#type::ArmorItem;
use crate::item::TooltipOptions;
use crate::session::GeyserSession;
use crate::translator::item::BedrockItemBuilder;
use geyserite_protocol_java::protocol::data::game::item::component::DataComponents;

/// Dyeable armor item (leather armor, horse armor)
pub struct DyeableArmorItem {
    base: ArmorItem,
}

impl DyeableArmorItem {
    /// Creates a new dyeable armor item
    pub fn new(java_identifier: String, builder: ArmorItem::Builder) -> Self {
        Self {
            base: ArmorItem::new(java_identifier, builder),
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

        // Note that this is handled as of 1.20.5 in the ItemColors class.
        // But horse leather armor and body leather armor are now both armor items. So it works!
        Item::translate_dyed_color(components, builder);
    }
}
