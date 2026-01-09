//! Vault block entity translator
//!
//! Ported from: org/geysermc/geyser/translator/level/block/entity/VaultBlockEntityTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/level/block/entity/VaultBlockEntityTranslator.java
//!
//! Translates vault block entity data from Java to Bedrock format.
//! Vaults are reward blocks found in trial chambers.

use super::{BlockEntityNbtBuilder, BlockEntityTranslator, NbtValue};

/// Translator for vault block entities
pub struct VaultBlockEntityTranslator;

impl BlockEntityTranslator for VaultBlockEntityTranslator {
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
            // Get shared_data compound
            if let Some(nbtx::Value::Compound(shared_data)) = compound.get("shared_data") {
                // Display item
                if let Some(nbtx::Value::Compound(display_item)) = shared_data.get("display_item") {
                    let bedrock_item = convert_display_item(display_item);
                    builder.put_compound("display_item", bedrock_item);
                }

                // Connected players - Java uses UUID int arrays, Bedrock uses longs
                // For now, send empty list since we don't have session access for UUID conversion
                builder.put_list("connected_players", Vec::new());

                // Connected particle range
                let range = shared_data.get("connected_particles_range").and_then(|v| {
                    if let nbtx::Value::Double(d) = v { Some(*d as f32) } else { None }
                }).unwrap_or(4.5);
                builder.put_float("connected_particle_range", range);
            }
        }
    }
}

/// Convert a Java item compound to Bedrock display_item format
fn convert_display_item(item: &std::collections::HashMap<String, nbtx::Value>) -> Vec<(String, NbtValue)> {
    let mut result = Vec::new();

    // Get item ID
    if let Some(nbtx::Value::String(id)) = item.get("id") {
        result.push(("Name".to_string(), NbtValue::String(id.clone())));
    }

    // Count
    let count = item.get("count").or_else(|| item.get("Count")).and_then(|v| {
        match v {
            nbtx::Value::Byte(b) => Some(*b),
            nbtx::Value::Int(i) => Some(*i as i8),
            _ => None,
        }
    }).unwrap_or(1);
    result.push(("Count".to_string(), NbtValue::Byte(count)));

    // Damage
    result.push(("Damage".to_string(), NbtValue::Short(0)));

    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::translator::level::block::entity::BlockEntityType;
    use std::collections::HashMap;

    #[test]
    fn test_translate_vault() {
        let translator = VaultBlockEntityTranslator;
        let mut builder = BlockEntityNbtBuilder::new(BlockEntityType::Vault, 0, 64, 0);

        let mut display_item = HashMap::new();
        display_item.insert("id".to_string(), nbtx::Value::String("minecraft:diamond".to_string()));
        display_item.insert("count".to_string(), nbtx::Value::Byte(1));

        let mut shared_data = HashMap::new();
        shared_data.insert("display_item".to_string(), nbtx::Value::Compound(display_item));
        shared_data.insert("connected_particles_range".to_string(), nbtx::Value::Double(4.5));

        let mut compound = HashMap::new();
        compound.insert("shared_data".to_string(), nbtx::Value::Compound(shared_data));

        let java_nbt = nbtx::Value::Compound(compound);
        translator.translate_tag(Some(&java_nbt), 0, &mut builder);

        assert!(builder.fields.iter().any(|(k, _)| k == "display_item"));
        assert!(builder.fields.iter().any(|(k, _)| k == "connected_particle_range"));
    }
}
