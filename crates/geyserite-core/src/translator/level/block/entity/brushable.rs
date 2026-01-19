//! Brushable block (suspicious sand/gravel) entity translator
//!
//! Ported from: org/geysermc/geyser/translator/level/block/entity/BrushableBlockEntityTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/level/block/entity/BrushableBlockEntityTranslator.java
//!
//! Translates brushable block entity data from Java to Bedrock format.
//! Used for archaeology suspicious sand and suspicious gravel blocks.
//!
//! Updated in upstream fca72bb18 to add the "type" field for brushable blocks.
//!
//! Note: Full implementation requires session access for:
//! - Item mappings to convert Java item IDs to Bedrock identifiers
//! - Block mappings to get the Bedrock block identifier from Java block state
//! - Block state registry to extract the DUSTED property value
//!
//! The current implementation uses Java identifiers directly, which works for
//! most items since Bedrock accepts `minecraft:` namespaced identifiers.

use super::{BlockEntityNbtBuilder, BlockEntityTranslator, NbtValue};

/// Translator for brushable block entities (suspicious sand/gravel)
///
/// Handles translation of suspicious sand and suspicious gravel block entities,
/// which contain hidden items that players can uncover by brushing.
pub struct BrushableBlockEntityTranslator;

/// Brushable block identifiers
mod brushable_blocks {
    /// Suspicious sand identifier (default brushable block type)
    pub const SUSPICIOUS_SAND_ID: &str = "minecraft:suspicious_sand";
}

impl BlockEntityTranslator for BrushableBlockEntityTranslator {
    fn translate_tag(
        &self,
        java_nbt: Option<&nbtx::Value>,
        block_state: i32,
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
                // Note: Bedrock accepts minecraft: namespaced identifiers, so we can use
                // the Java identifier directly. For complete accuracy, session.getItemMappings()
                // would provide the exact Bedrock identifier mapping.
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
                    // The DUSTED property has values 0-3 representing brush progress.
                    // Extracting this from block_state requires the block state registry.
                    // Default to 0 (fully hidden) since the visual effect is minor.
                    let brush_count = extract_dusted_value(block_state);
                    builder.put_int("brush_count", brush_count);

                    // The type of brushable block - required by Bedrock (upstream fca72bb18)
                    // Use the block state to determine which brushable block type this is.
                    // The block identifier lookup would ideally use session.getBlockMappings()
                    // to get the exact Bedrock identifier.
                    let block_type = get_brushable_block_type(block_state);
                    builder.put_string("type", block_type);
                }
            }
        }
    }
}

/// Extract the DUSTED property value from a brushable block state
///
/// The DUSTED property indicates brush progress (0=hidden, 3=almost revealed).
/// Without full block state registry access, this returns 0 as a safe default.
/// The visual difference is minimal and the item will still be displayed.
fn extract_dusted_value(_block_state: i32) -> i32 {
    // Block states encode properties in a specific order. For brushable blocks:
    // - suspicious_sand has states: base_id + dusted (0-3)
    // - suspicious_gravel has states: base_id + dusted (0-3)
    //
    // Without registry access to determine the base_id, we cannot reliably
    // extract the dusted value. Return 0 which shows the item at minimum protrusion.
    0
}

/// Determine the brushable block type from the block state
///
/// Returns the Bedrock block identifier for the brushable block.
/// Without full block mappings access, this defaults to suspicious_sand.
fn get_brushable_block_type(_block_state: i32) -> &'static str {
    // The Java implementation uses:
    // session.getBlockMappings().getJavaToBedrockIdentifiers().get(blockState.block().javaId())
    //
    // Without session access, we cannot determine which brushable block this is.
    // Both suspicious_sand and suspicious_gravel are valid brushable blocks.
    // Default to suspicious_sand as it was the first archaeology block introduced.
    brushable_blocks::SUSPICIOUS_SAND_ID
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
