//! Brushable block (suspicious sand/gravel) entity translator
//!
//! Ported from: org/geysermc/geyser/translator/level/block/entity/BrushableBlockEntityTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/level/block/entity/BrushableBlockEntityTranslator.java
//!
//! Translates brushable block entity data from Java to Bedrock format.
//! Used for archaeology suspicious sand and suspicious gravel blocks.
//!
//! Updated in upstream fca72bb18 to add the "type" field for brushable blocks.

use super::{BlockEntityNbtBuilder, BlockEntityTranslator, NbtValue};

/// Translator for brushable block entities (suspicious sand/gravel)
pub struct BrushableBlockEntityTranslator;

impl BlockEntityTranslator for BrushableBlockEntityTranslator {
    fn translate_tag(
        &self,
        java_nbt: Option<&nbtx::Value>,
        _block_state: i32,
        builder: &mut BlockEntityNbtBuilder,
    ) {
        let java_nbt = match java_nbt {
            Some(nbt) => nbt,
            None => return,
        };

        if let nbtx::Value::Compound(compound) = java_nbt {
            // Get the item being uncovered
            if let Some(nbtx::Value::Compound(item_tag)) = compound.get("item") {
                // Check if it's air (empty)
                let id = item_tag.get("id").and_then(|v| {
                    if let nbtx::Value::String(s) = v { Some(s.as_str()) } else { None }
                });

                if id == Some("minecraft:air") {
                    return; // Server sends air when block contains nothing
                }

                // Get hit direction - if not present, item is receding back into block
                let hit_direction = compound.get("hit_direction").and_then(|v| {
                    if let nbtx::Value::Byte(b) = v { Some(*b) } else { None }
                });

                if hit_direction.is_none() || hit_direction == Some(-1) {
                    return; // No direction means player stopped brushing
                }

                // Convert item to Bedrock format
                if let Some(id_str) = id {
                    let count = item_tag.get("Count").or_else(|| item_tag.get("count")).and_then(|v| {
                        match v {
                            nbtx::Value::Byte(b) => Some(*b),
                            nbtx::Value::Int(i) => Some(*i as i8),
                            _ => None,
                        }
                    }).unwrap_or(1);

                    let item_compound = vec![
                        ("Name".to_string(), NbtValue::String(id_str.to_string())),
                        ("Count".to_string(), NbtValue::Byte(count)),
                    ];

                    builder.put_compound("item", item_compound);

                    // Controls which side the item protrudes from
                    if let Some(dir) = hit_direction {
                        builder.put_byte("brush_direction", dir);
                    }

                    // Controls how much the item protrudes (from block state DUSTED property)
                    // Without block state access, default to 0
                    builder.put_int("brush_count", 0);

                    // The type of brushable block - required by Bedrock (upstream fca72bb18)
                    // TODO: Get actual block identifier from block mappings using block_state
                    // For now, we can infer from common brushable block types
                    // The block_state parameter contains the Java block state ID
                    let block_type = if _block_state > 0 {
                        // This would ideally use session.getBlockMappings().getJavaToBedrockIdentifiers()
                        // For now use a placeholder - common brushable blocks are:
                        // - minecraft:suspicious_sand
                        // - minecraft:suspicious_gravel
                        "minecraft:suspicious_sand"
                    } else {
                        "minecraft:suspicious_sand"
                    };
                    builder.put_string("type", block_type);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::translator::level::block::entity::BlockEntityType;
    use std::collections::HashMap;

    #[test]
    fn test_translate_brushable_with_item() {
        let translator = BrushableBlockEntityTranslator;
        let mut builder = BlockEntityNbtBuilder::new(BlockEntityType::SuspiciousSand, 0, 64, 0);

        let mut item = HashMap::new();
        item.insert("id".to_string(), nbtx::Value::String("minecraft:emerald".to_string()));
        item.insert("Count".to_string(), nbtx::Value::Byte(1));

        let mut compound = HashMap::new();
        compound.insert("item".to_string(), nbtx::Value::Compound(item));
        compound.insert("hit_direction".to_string(), nbtx::Value::Byte(2));

        let java_nbt = nbtx::Value::Compound(compound);
        translator.translate_tag(Some(&java_nbt), 0, &mut builder);

        assert!(builder.fields.iter().any(|(k, _)| k == "item"));
        assert!(builder.fields.iter().any(|(k, _)| k == "brush_direction"));
    }

    #[test]
    fn test_translate_brushable_air() {
        let translator = BrushableBlockEntityTranslator;
        let mut builder = BlockEntityNbtBuilder::new(BlockEntityType::SuspiciousSand, 0, 64, 0);

        let mut item = HashMap::new();
        item.insert("id".to_string(), nbtx::Value::String("minecraft:air".to_string()));

        let mut compound = HashMap::new();
        compound.insert("item".to_string(), nbtx::Value::Compound(item));
        compound.insert("hit_direction".to_string(), nbtx::Value::Byte(2));

        let java_nbt = nbtx::Value::Compound(compound);
        translator.translate_tag(Some(&java_nbt), 0, &mut builder);

        // Should not have item field for air
        assert!(!builder.fields.iter().any(|(k, _)| k == "item"));
    }
}
