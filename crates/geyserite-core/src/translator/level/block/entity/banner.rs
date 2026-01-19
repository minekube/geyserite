//! Banner block entity translator
//!
//! Ported from: org/geysermc/geyser/translator/level/block/entity/BannerBlockEntityTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/level/block/entity/BannerBlockEntityTranslator.java
//!
//! Translates banner block entity data from Java to Bedrock format.
//! Handles banner patterns and base colors.

use super::{BlockEntityNbtBuilder, BlockEntityTranslator};
use crate::inventory::{convert_banner_patterns_from_nbt, is_ominous_banner_nbt};

/// Translator for banner block entities
///
/// Implements RequiresBlockState since the base color comes from the block state.
pub struct BannerBlockEntityTranslator;

impl BannerBlockEntityTranslator {
    /// Extract the dye color from a banner block state
    ///
    /// Banner blocks encode their color in the block identifier (e.g., "minecraft:white_banner").
    /// The Java implementation gets this from `BannerBlock.dyeColor()` by looking up the block
    /// type from the block state in the block registry.
    ///
    /// Currently returns None because the block registry doesn't yet provide block type
    /// information from state IDs. When BlockRegistries is fully populated with block
    /// type data, this should look up the block identifier and parse the color from it.
    ///
    /// Returns the dye color ordinal (0=white, 15=black), or None if not determinable.
    fn get_banner_dye_color(block_state: i32) -> Option<u8> {
        // Block registry lookup would go here when available:
        // let block_mapping = BlockRegistries::java_blocks().get(&block_state)?;
        // let identifier = &block_mapping.identifier;
        // parse_banner_color_from_identifier(identifier)

        // Currently returning None - Bedrock will use its default base color
        let _ = block_state;
        None
    }
}

impl BlockEntityTranslator for BannerBlockEntityTranslator {
    fn translate_tag(
        &self,
        java_nbt: Option<&nbtx::Value>,
        block_state: i32,
        builder: &mut BlockEntityNbtBuilder,
    ) {
        // Set base color from block state
        // In Java, banners get their base color from the block type (e.g., white_banner, red_banner)
        // Bedrock uses an integer Base field: 0 = white, 15 = black (inverted from Java's dye ordinal)
        //
        // The Java implementation does: bedrockNbt.putInt("Base", 15 - banner.dyeColor())
        // where dyeColor() returns the dye ordinal (0 for white, 15 for black).
        // So Bedrock Base: 15 - 0 = 15 for white, 15 - 15 = 0 for black
        if let Some(color) = Self::get_banner_dye_color(block_state) {
            builder.put_int("Base", 15 - color as i32);
        }

        // If no Java NBT, nothing more to translate
        let java_nbt = match java_nbt {
            Some(nbt) => nbt,
            None => return,
        };

        // Extract patterns from Java NBT
        if let nbtx::Value::Compound(compound) = java_nbt {
            // Get patterns list
            if let Some(nbtx::Value::List(patterns)) = compound.get("patterns") {
                if !patterns.is_empty() {
                    // Check if this is an ominous banner
                    if is_ominous_banner_nbt(patterns) {
                        // Ominous banners are marked with Type=1 on Bedrock
                        // Don't translate the patterns - Bedrock handles this specially
                        builder.put_int("Type", 1);
                    } else {
                        // Convert regular patterns
                        let bedrock_patterns = convert_banner_patterns_from_nbt(patterns);
                        if !bedrock_patterns.is_empty() {
                            builder.put_list("Patterns", bedrock_patterns);
                        }
                    }
                }
            }

            // Copy custom name if present
            if let Some(nbtx::Value::String(custom_name)) = compound.get("CustomName") {
                builder.put_string("CustomName", custom_name.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::translator::level::NbtValue;
    use crate::translator::level::block::entity::BlockEntityType;
    use std::collections::HashMap;

    fn create_test_builder() -> BlockEntityNbtBuilder {
        BlockEntityNbtBuilder::new(BlockEntityType::Banner, 0, 64, 0)
    }

    #[test]
    fn test_translate_empty_nbt() {
        let translator = BannerBlockEntityTranslator;
        let mut builder = create_test_builder();

        translator.translate_tag(None, 0, &mut builder);

        // Should have no extra fields (just base fields from builder)
        // Base color might be added from block state
        assert!(builder.fields.iter().all(|(k, _)| k != "Patterns"));
    }

    #[test]
    fn test_translate_with_patterns() {
        let translator = BannerBlockEntityTranslator;
        let mut builder = create_test_builder();

        // Create Java NBT with a creeper pattern
        let mut pattern = HashMap::new();
        pattern.insert("pattern".to_string(), nbtx::Value::String("minecraft:creeper".to_string()));
        pattern.insert("color".to_string(), nbtx::Value::String("black".to_string()));

        let mut compound = HashMap::new();
        compound.insert(
            "patterns".to_string(),
            nbtx::Value::List(vec![nbtx::Value::Compound(pattern)]),
        );

        let java_nbt = nbtx::Value::Compound(compound);
        translator.translate_tag(Some(&java_nbt), 0, &mut builder);

        // Should have Patterns field
        let has_patterns = builder.fields.iter().any(|(k, _)| k == "Patterns");
        assert!(has_patterns, "Should have Patterns field");
    }

    #[test]
    fn test_translate_ominous_banner() {
        let translator = BannerBlockEntityTranslator;
        let mut builder = create_test_builder();

        // Create the ominous banner pattern
        let ominous_patterns = vec![
            ("minecraft:rhombus", "cyan"),
            ("minecraft:stripe_bottom", "light_gray"),
            ("minecraft:stripe_center", "gray"),
            ("minecraft:border", "light_gray"),
            ("minecraft:stripe_middle", "black"),
            ("minecraft:half_horizontal", "light_gray"),
            ("minecraft:circle", "light_gray"),
            ("minecraft:border", "black"),
        ];

        let patterns_nbt: Vec<nbtx::Value> = ominous_patterns
            .iter()
            .map(|(pattern, color)| {
                let mut m = HashMap::new();
                m.insert("pattern".to_string(), nbtx::Value::String(pattern.to_string()));
                m.insert("color".to_string(), nbtx::Value::String(color.to_string()));
                nbtx::Value::Compound(m)
            })
            .collect();

        let mut compound = HashMap::new();
        compound.insert("patterns".to_string(), nbtx::Value::List(patterns_nbt));

        let java_nbt = nbtx::Value::Compound(compound);
        translator.translate_tag(Some(&java_nbt), 0, &mut builder);

        // Should have Type=1 for ominous banner, NOT Patterns
        let has_type = builder.fields.iter().any(|(k, v)| {
            k == "Type" && matches!(v, NbtValue::Int(1))
        });
        let has_patterns = builder.fields.iter().any(|(k, _)| k == "Patterns");

        assert!(has_type, "Should have Type=1 for ominous banner");
        assert!(!has_patterns, "Should NOT have Patterns for ominous banner");
    }

    #[test]
    fn test_translate_with_custom_name() {
        let translator = BannerBlockEntityTranslator;
        let mut builder = create_test_builder();

        let mut compound = HashMap::new();
        compound.insert(
            "CustomName".to_string(),
            nbtx::Value::String(r#"{"text":"My Banner"}"#.to_string()),
        );

        let java_nbt = nbtx::Value::Compound(compound);
        translator.translate_tag(Some(&java_nbt), 0, &mut builder);

        // Should have CustomName field
        let has_name = builder.fields.iter().any(|(k, v)| {
            k == "CustomName" && matches!(v, NbtValue::String(s) if s.contains("My Banner"))
        });
        assert!(has_name, "Should have CustomName field");
    }
}
