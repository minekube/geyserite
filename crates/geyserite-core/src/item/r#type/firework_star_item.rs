//! Firework star item with explosion color calculation
//!
//! Ported from: org/geysermc/geyser/item/type/FireworkStarItem.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/type/FireworkStarItem.java

use crate::item::r#type::{FireworkRocketItem, Item};
use crate::item::TooltipOptions;
use crate::registry::r#type::ItemMapping;
use crate::session::GeyserSession;
use crate::translator::item::BedrockItemBuilder;
use geyserite_protocol_java::data::component::{DataComponents, DataComponentType};

/// Firework star with explosion effects and color
pub struct FireworkStarItem {
    base: Item,
}

impl FireworkStarItem {
    /// Creates a new firework star item
    pub fn new(java_identifier: String, builder: Item::Builder) -> Self {
        Self {
            base: Item::new(java_identifier, builder),
        }
    }

    /// Translates components to Bedrock format with explosion and custom color
    pub fn translate_components_to_bedrock(
        &self,
        session: &GeyserSession,
        components: &DataComponents,
        tooltip: &TooltipOptions,
        builder: &mut BedrockItemBuilder,
    ) {
        self.base.translate_components_to_bedrock(session, components, tooltip, builder);

        if let Some(explosion) = components.get(DataComponentTypes::FireworkExplosion) {
            let new_explosion = FireworkRocketItem::translate_explosion_to_bedrock(explosion);
            builder.put_compound("FireworksItem", new_explosion);

            let colors = explosion.colors();
            if !colors.is_empty() {
                // Determine the custom color, if any.
                // Mostly replicates Java's own rendering code, as Java determines the final firework star color client-side
                // while Bedrock determines it server-side.
                let final_color = if colors.len() == 1 {
                    colors[0]
                } else {
                    let mut r = 0u32;
                    let mut g = 0u32;
                    let mut b = 0u32;

                    for &firework_color in colors {
                        r += (firework_color & (255 << 16)) >> 16;
                        g += (firework_color & (255 << 8)) >> 8;
                        b += firework_color & 255;
                    }

                    r /= colors.len() as u32;
                    g /= colors.len() as u32;
                    b /= colors.len() as u32;
                    r << 16 | g << 8 | b
                };

                builder.put_int("customColor", final_color as i32);
            }
        }
    }

    /// Translates NBT from Bedrock to Java components
    pub fn translate_nbt_to_java(
        &self,
        session: &GeyserSession,
        bedrock_tag: &bedrockrs_nbt::NbtMap,
        components: &mut DataComponents,
        mapping: &ItemMapping,
    ) {
        self.base.translate_nbt_to_java(session, bedrock_tag, components, mapping);

        if let Some(explosion) = bedrock_tag.get_compound("FireworksItem") {
            if !explosion.is_empty() {
                if let Some(new_explosion) = FireworkRocketItem::translate_explosion_to_java(explosion) {
                    components.put(DataComponentTypes::FireworkExplosion, new_explosion);
                }
            }
        }
    }

    /// Firework stars ignore damage for comparison purposes.
    /// Matches Java: `FireworkStarItem.ignoreDamage()` returns true.
    pub fn ignore_damage(&self) -> bool {
        true
    }
}
