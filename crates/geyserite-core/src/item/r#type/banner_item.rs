//! Banner item with pattern layer support
//!
//! Ported from: org/geysermc/geyser/item/type/BannerItem.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/type/BannerItem.java

use crate::inventory::item::{BannerPattern, DyeColor};
use crate::item::r#type::BlockItem;
use crate::item::TooltipOptions;
use crate::level::block::r#type::Block;
use crate::registry::r#type::ItemMapping;
use crate::session::cache::registry::JavaRegistries;
use crate::session::GeyserSession;
use crate::translator::item::BedrockItemBuilder;
use crate::util::MinecraftKey;
use geyserite_protocol_java::protocol::data::game::item::component::{
    BannerPatternLayer, DataComponents, DataComponentTypes, Holder, TooltipDisplay
};

/// Banner with pattern layers
pub struct BannerItem {
    base: BlockItem,
}

impl BannerItem {
    /// Ominous banner pattern definition
    ///
    /// Translating the patterns over to Bedrock does not work effectively, but Bedrock has a dedicated type for
    /// ominous banners that we set instead. This variable is used to detect Java ominous banner patterns, and apply
    /// the correct ominous banner pattern if Bedrock pulls the item from creative.
    const OMINOUS_BANNER_PATTERN: &'static [(BannerPattern, DyeColor)] = &[
        (BannerPattern::Rhombus, DyeColor::Cyan),
        (BannerPattern::StripeBottom, DyeColor::LightGray),
        (BannerPattern::StripeCenter, DyeColor::Gray),
        (BannerPattern::Border, DyeColor::LightGray),
        (BannerPattern::StripeMiddle, DyeColor::Black),
        (BannerPattern::HalfHorizontal, DyeColor::LightGray),
        (BannerPattern::Circle, DyeColor::LightGray),
        (BannerPattern::Border, DyeColor::Black),
    ];

    /// Creates a new banner item
    pub fn new(builder: BlockItem::Builder, block: Block, other_blocks: Vec<Block>) -> Self {
        Self {
            base: BlockItem::new(builder, block, other_blocks),
        }
    }

    /// Checks if banner patterns match ominous banner
    pub fn is_ominous(session: &GeyserSession, pattern_layers: &[BannerPatternLayer]) -> bool {
        if Self::OMINOUS_BANNER_PATTERN.len() != pattern_layers.len() {
            return false;
        }

        for (i, pattern_layer) in pattern_layers.iter().enumerate() {
            let (expected_pattern, expected_color) = &Self::OMINOUS_BANNER_PATTERN[i];
            if pattern_layer.color_id() != expected_color.ordinal() {
                return false;
            }

            if let Holder::Id(id) = pattern_layer.pattern() {
                let banner_pattern = session
                    .registry_cache()
                    .registry(JavaRegistries::BannerPattern)
                    .by_id(*id);

                if banner_pattern != *expected_pattern {
                    return false;
                }
            } else {
                return false;
            }
        }

        true
    }

    /// Checks if block entity patterns match ominous banner
    pub fn is_ominous_from_nbt(block_entity_patterns: &[bedrockrs_nbt::NbtMap]) -> bool {
        // Cannot do a simple NBT equals check here because the IDs may not be full resource locations
        // ViaVersion's fault, 1.20.4 -> 1.20.5, but it works on Java so we need to support it.
        if Self::OMINOUS_BANNER_PATTERN.len() != block_entity_patterns.len() {
            return false;
        }

        for (i, pattern_layer) in block_entity_patterns.iter().enumerate() {
            let (expected_pattern, expected_color) = &Self::OMINOUS_BANNER_PATTERN[i];

            if let Some(color_str) = pattern_layer.get_string("color") {
                let color = DyeColor::get_by_java_identifier(color_str);
                if color != Some(*expected_color) {
                    return false;
                }
            } else {
                return false;
            }

            if let Some(pattern_str) = pattern_layer.get_string("pattern") {
                let id = MinecraftKey::key(pattern_str);
                let banner_pattern = BannerPattern::get_by_java_identifier(&id);
                if banner_pattern != Some(*expected_pattern) {
                    return false;
                }
            } else {
                return false;
            }
        }

        true
    }

    /// Converts Java item component banner patterns to Bedrock item NBT
    pub fn convert_banner_pattern(
        session: &GeyserSession,
        patterns: &[BannerPatternLayer],
        builder: &mut BedrockItemBuilder,
    ) {
        if Self::is_ominous(session, patterns) {
            // Remove the current patterns and set the ominous banner type
            builder.put_int("Type", 1);
        } else {
            let mut pattern_list = Vec::with_capacity(patterns.len());
            for pattern_layer in patterns {
                if let Holder::Id(id) = pattern_layer.pattern() {
                    let banner_pattern = session
                        .registry_cache()
                        .registry(JavaRegistries::BannerPattern)
                        .by_id(*id);

                    let mut tag = bedrockrs_nbt::NbtMap::builder();
                    tag.insert(
                        "Pattern".to_string(),
                        bedrockrs_nbt::NbtValue::String(banner_pattern.bedrock_identifier().to_string()),
                    );
                    tag.insert(
                        "Color".to_string(),
                        bedrockrs_nbt::NbtValue::Int(15 - pattern_layer.color_id()),
                    );
                    pattern_list.push(bedrockrs_nbt::NbtValue::Compound(tag.build()));
                }
            }
            builder.put_list("Patterns", bedrockrs_nbt::NbtType::Compound, pattern_list);
        }
    }

    /// Converts a list of Java NBT patterns to Bedrock NBT
    pub fn convert_banner_pattern_from_nbt(
        patterns: &[bedrockrs_nbt::NbtMap],
    ) -> Vec<bedrockrs_nbt::NbtValue> {
        let mut tags_list = Vec::new();
        for pattern_tag in patterns {
            if let Some(bedrock_pattern) = Self::get_bedrock_banner_pattern(pattern_tag) {
                tags_list.push(bedrockrs_nbt::NbtValue::Compound(bedrock_pattern));
            }
        }
        tags_list
    }

    /// Converts Java banner pattern NBT to Bedrock format
    fn get_bedrock_banner_pattern(pattern: &bedrockrs_nbt::NbtMap) -> Option<bedrockrs_nbt::NbtMap> {
        // ViaVersion 1.20.4 -> 1.20.5 can send without the namespace
        let pattern_str = pattern.get_string("pattern")?;
        let color_str = pattern.get_string("color")?;

        let banner_pattern = BannerPattern::get_by_java_identifier(&MinecraftKey::key(pattern_str))?;
        let dye_color = DyeColor::get_by_java_identifier(color_str)?;

        let mut builder = bedrockrs_nbt::NbtMap::builder();
        builder.insert(
            "Pattern".to_string(),
            bedrockrs_nbt::NbtValue::String(banner_pattern.bedrock_identifier().to_string()),
        );
        builder.insert(
            "Color".to_string(),
            bedrockrs_nbt::NbtValue::Int(15 - dye_color.ordinal()),
        );
        Some(builder.build())
    }

    /// Converts Bedrock banner pattern NBT to Java format
    pub fn get_java_banner_pattern(
        session: &GeyserSession,
        pattern: &bedrockrs_nbt::NbtMap,
    ) -> Option<BannerPatternLayer> {
        let registry = session.registry_cache().registry(JavaRegistries::BannerPattern);

        let pattern_str = pattern.get_string("Pattern")?;
        let color = pattern.get_int("Color")?;

        let banner_pattern = BannerPattern::get_by_bedrock_identifier(pattern_str)?;
        let dye_color = DyeColor::get_by_id(15 - color)?;

        let id = registry.by_value(&banner_pattern);
        if id != -1 {
            Some(BannerPatternLayer::new(
                Holder::Id(id),
                dye_color.ordinal(),
            ))
        } else {
            None
        }
    }

    /// Translates components to Bedrock format with banner patterns
    pub fn translate_components_to_bedrock(
        &self,
        session: &GeyserSession,
        components: &DataComponents,
        tooltip: &TooltipOptions,
        builder: &mut BedrockItemBuilder,
    ) {
        self.base.translate_components_to_bedrock(session, components, tooltip, builder);

        if let Some(patterns) = components.get(DataComponentTypes::BannerPatterns) {
            Self::convert_banner_pattern(session, patterns, builder);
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

        if let Some(banner_type) = bedrock_tag.get_int("Type") {
            if *banner_type == 1 {
                // Ominous banner pattern
                let mut pattern_layers = Vec::new();
                for (expected_pattern, expected_color) in Self::OMINOUS_BANNER_PATTERN {
                    let registry = session.registry_cache().registry(JavaRegistries::BannerPattern);
                    let id = registry.by_value(expected_pattern);
                    pattern_layers.push(BannerPatternLayer::new(
                        Holder::Id(id),
                        expected_color.ordinal(),
                    ));
                }

                components.put(DataComponentTypes::BannerPatterns, pattern_layers);
                // The ominous banner item in the Java creative menu just has banner patterns hidden as of 1.21.5
                components.put(
                    DataComponentTypes::TooltipDisplay,
                    TooltipDisplay::new(false, vec![DataComponentTypes::BannerPatterns]),
                );
                components.put(
                    DataComponentTypes::ItemName,
                    Component::translatable("block.minecraft.ominous_banner")
                        .style(Style::default().color(TextColor::color(16755200))),
                );
            }
        }
        // Bedrock's creative inventory does not support other patterns as of 1.20.5
    }
}
