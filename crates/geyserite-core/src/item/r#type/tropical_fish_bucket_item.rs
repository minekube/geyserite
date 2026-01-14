//! Tropical fish bucket item with pattern and color display
//!
//! Ported from: org/geysermc/geyser/item/type/TropicalFishBucketItem.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/type/TropicalFishBucketItem.java

use crate::entity::r#type::living::animal::TropicalFishEntity;
use crate::item::r#type::Item;
use crate::item::TooltipOptions;
use crate::session::GeyserSession;
use crate::text::MinecraftLocale;
use crate::translator::item::BedrockItemBuilder;
use crate::translator::text::MessageTranslator;
use geyserite_protocol_java::protocol::data::game::item::component::{DataComponents, DataComponentTypes};

/// Tropical fish bucket with fish type and color lore
pub struct TropicalFishBucketItem {
    base: Item,
}

impl TropicalFishBucketItem {
    /// Creates a new tropical fish bucket item
    pub fn new(java_identifier: String, builder: Item::Builder) -> Self {
        Self {
            base: Item::new(java_identifier, builder),
        }
    }

    /// Translates components to Bedrock format with fish name and lore
    pub fn translate_components_to_bedrock(
        &self,
        session: &GeyserSession,
        components: &DataComponents,
        tooltip: &TooltipOptions,
        builder: &mut BedrockItemBuilder,
    ) {
        self.base.translate_components_to_bedrock(session, components, tooltip, builder);

        // Prevent name from appearing as "Bucket of"
        builder.put_byte("AppendCustomName", 1);
        builder.put_string(
            "CustomName",
            &MinecraftLocale::get_locale_string("entity.minecraft.tropical_fish", session.locale())
        );

        // Add Java's client side lore tag
        let pattern = components.get(DataComponentTypes::TropicalFishPattern);
        let base_color = components.get(DataComponentTypes::TropicalFishBaseColor);
        let pattern_color = components.get(DataComponentTypes::TropicalFishPatternColor);

        // The pattern component decides whether to show the tooltip of all 3 components, as of Java 1.21.5
        if (pattern.is_some() || (base_color.is_some() && pattern_color.is_some()))
            && tooltip.show_in_tooltip(DataComponentTypes::TropicalFishPattern)
        {
            // TODO test this for 1.21.5
            let packed_variant = Self::get_packed_variant(
                pattern.copied(),
                base_color.copied(),
                pattern_color.copied()
            );

            let lore = builder.get_or_create_lore();

            let predefined_variant_id = TropicalFishEntity::get_predefined_id(packed_variant);
            if predefined_variant_id != -1 {
                let line = Component::translatable(
                    format!("entity.minecraft.tropical_fish.predefined.{}", predefined_variant_id),
                    Style::default().color(NamedTextColor::Gray).decoration(TextDecoration::Italic, true)
                );
                lore.insert(0, MessageTranslator::convert_message(&line, session.locale()));
            } else {
                let type_tooltip = Component::translatable(
                    format!("entity.minecraft.tropical_fish.type.{}", TropicalFishEntity::get_variant_name(packed_variant)),
                    Style::default().color(NamedTextColor::Gray).decoration(TextDecoration::Italic, true)
                );
                lore.insert(0, MessageTranslator::convert_message(&type_tooltip, session.locale()));

                if let (Some(base), Some(pattern)) = (base_color, pattern_color) {
                    let mut color_tooltip = Component::translatable(
                        format!("color.minecraft.{}", TropicalFishEntity::get_color_name(*base as u8)),
                        Style::default().color(NamedTextColor::Gray).decoration(TextDecoration::Italic, true)
                    );

                    if base != pattern {
                        color_tooltip = color_tooltip
                            .append(Component::text(", ", Style::default().color(NamedTextColor::Gray).decoration(TextDecoration::Italic, true)))
                            .append(Component::translatable(
                                format!("color.minecraft.{}", TropicalFishEntity::get_color_name(*pattern as u8)),
                                Style::default().color(NamedTextColor::Gray).decoration(TextDecoration::Italic, true)
                            ));
                    }

                    lore.insert(1, MessageTranslator::convert_message(&color_tooltip, session.locale()));
                }
            }
        }
    }

    /// Gets packed variant from pattern and color components
    fn get_packed_variant(
        pattern: Option<i32>,
        base_color: Option<i32>,
        pattern_color: Option<i32>
    ) -> i32 {
        let pattern = pattern.unwrap_or(0);
        let base_color = base_color.unwrap_or(0);
        let pattern_color = pattern_color.unwrap_or(0);
        TropicalFishEntity::get_packed_variant(pattern, base_color, pattern_color)
    }
}
