//! Bed block entity translator
//!
//! Ported from:
//! - org/geysermc/geyser/translator/level/block/entity/BedBlockEntityTranslator.java
//! - org/geysermc/geyser/level/block/type/BedBlock.java

use super::{BlockEntityNbtBuilder, BlockEntityTranslator};

/// Returns the Bedrock dye-color ID carried by a Java bed block identifier.
///
/// Ported from the sixteen `new BedBlock(identifier, dyeColor, ...)` registrations in
/// `Blocks.java`. The color belongs to the block type, rather than its state: all occupied,
/// facing, head, and foot states of (for example) `minecraft:red_bed` use color 14.
pub fn bed_color_from_java_identifier(identifier: &str) -> Option<i8> {
    Some(match identifier {
        "minecraft:white_bed" => 0,
        "minecraft:orange_bed" => 1,
        "minecraft:magenta_bed" => 2,
        "minecraft:light_blue_bed" => 3,
        "minecraft:yellow_bed" => 4,
        "minecraft:lime_bed" => 5,
        "minecraft:pink_bed" => 6,
        "minecraft:gray_bed" => 7,
        "minecraft:light_gray_bed" => 8,
        "minecraft:cyan_bed" => 9,
        "minecraft:purple_bed" => 10,
        "minecraft:blue_bed" => 11,
        "minecraft:brown_bed" => 12,
        "minecraft:green_bed" => 13,
        "minecraft:red_bed" => 14,
        "minecraft:black_bed" => 15,
        _ => return None,
    })
}

/// Builds the Bedrock-only block-entity tag that Bedrock requires to render a Java bed.
///
/// Java's `BedBlock#createTag` starts with `BlockEntityTranslator#getConstantBedrockTag` and
/// adds only the byte `color`; in particular, it does not add `isMovable`.
pub fn get_bed_tag(position: (i32, i32, i32), color: i8) -> nbtx::Value {
    use nbtx::Value;

    let mut compound = std::collections::HashMap::new();
    compound.insert("id".to_string(), Value::String("Bed".to_string()));
    compound.insert("x".to_string(), Value::Int(position.0));
    compound.insert("y".to_string(), Value::Int(position.1));
    compound.insert("z".to_string(), Value::Int(position.2));
    compound.insert("color".to_string(), Value::Byte(color));
    Value::Compound(compound)
}

/// Translator for bed block entities
pub struct BedBlockEntityTranslator;

impl BlockEntityTranslator for BedBlockEntityTranslator {
    fn translate_tag(
        &self,
        _java_nbt: Option<&nbtx::Value>,
        block_state: i32,
        builder: &mut BlockEntityNbtBuilder,
    ) {
        // Bed color is stored in block state, not NBT
        // Extract color from block state (bits vary by version)
        let color = (block_state >> 4) & 0xF;
        builder.put_byte("color", color as i8);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_java_bed_identifiers_map_to_their_blocks_java_dye_colors() {
        let identifiers = [
            ("minecraft:white_bed", 0),
            ("minecraft:orange_bed", 1),
            ("minecraft:magenta_bed", 2),
            ("minecraft:light_blue_bed", 3),
            ("minecraft:yellow_bed", 4),
            ("minecraft:lime_bed", 5),
            ("minecraft:pink_bed", 6),
            ("minecraft:gray_bed", 7),
            ("minecraft:light_gray_bed", 8),
            ("minecraft:cyan_bed", 9),
            ("minecraft:purple_bed", 10),
            ("minecraft:blue_bed", 11),
            ("minecraft:brown_bed", 12),
            ("minecraft:green_bed", 13),
            ("minecraft:red_bed", 14),
            ("minecraft:black_bed", 15),
        ];

        for (identifier, expected_color) in identifiers {
            assert_eq!(
                bed_color_from_java_identifier(identifier),
                Some(expected_color)
            );
        }
        assert_eq!(bed_color_from_java_identifier("minecraft:bed"), None);
        assert_eq!(bed_color_from_java_identifier("minecraft:red_wool"), None);
    }

    #[test]
    fn bed_tag_matches_bed_block_create_tag() {
        let tag = get_bed_tag((12, 64, -8), 14);
        let nbtx::Value::Compound(compound) = tag else {
            panic!("bed tag must be an NBT compound");
        };

        assert_eq!(
            compound.get("id"),
            Some(&nbtx::Value::String("Bed".to_string()))
        );
        assert_eq!(compound.get("x"), Some(&nbtx::Value::Int(12)));
        assert_eq!(compound.get("y"), Some(&nbtx::Value::Int(64)));
        assert_eq!(compound.get("z"), Some(&nbtx::Value::Int(-8)));
        assert_eq!(compound.get("color"), Some(&nbtx::Value::Byte(14)));
        assert!(
            !compound.contains_key("isMovable"),
            "BedBlock#createTag adds only the constant tag fields and color"
        );
    }
}
