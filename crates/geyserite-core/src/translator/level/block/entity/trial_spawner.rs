//! Trial spawner block entity translator
//!
//! Ported from: org/geysermc/geyser/translator/level/block/entity/TrialSpawnerBlockEntityTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/level/block/entity/TrialSpawnerBlockEntityTranslator.java
//!
//! Translates trial spawner block entity data from Java to Bedrock format.
//! Trial spawners are special spawners found in trial chambers.

use super::{BlockEntityNbtBuilder, BlockEntityTranslator, NbtValue};

/// Translator for trial spawner block entities
pub struct TrialSpawnerBlockEntityTranslator;

impl BlockEntityTranslator for TrialSpawnerBlockEntityTranslator {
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
            // Get spawn_data.entity
            if let Some(nbtx::Value::Compound(spawn_data)) = compound.get("spawn_data") {
                if let Some(nbtx::Value::Compound(entity_data)) = spawn_data.get("entity") {
                    if entity_data.is_empty() {
                        return;
                    }

                    // Build Bedrock spawn_data compound
                    let mut bedrock_spawn_data = Vec::new();

                    // Get entity type ID
                    if let Some(nbtx::Value::String(entity_id)) = entity_data.get("id") {
                        // Convert Java entity ID to Bedrock identifier
                        bedrock_spawn_data.push(("TypeId".to_string(), NbtValue::String(entity_id.clone())));
                    }

                    // Weight - use Size if present, otherwise default to 1
                    let weight = entity_data.get("Size").and_then(|v| {
                        if let nbtx::Value::Int(i) = v { Some(*i) } else { None }
                    }).unwrap_or(1);
                    bedrock_spawn_data.push(("Weight".to_string(), NbtValue::Int(weight)));

                    if !bedrock_spawn_data.is_empty() {
                        builder.put_compound("spawn_data", bedrock_spawn_data);
                    }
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
    fn test_translate_trial_spawner() {
        let translator = TrialSpawnerBlockEntityTranslator;
        let mut builder = BlockEntityNbtBuilder::new(BlockEntityType::TrialSpawner, 0, 64, 0);

        let mut entity = HashMap::new();
        entity.insert("id".to_string(), nbtx::Value::String("minecraft:breeze".to_string()));
        entity.insert("Size".to_string(), nbtx::Value::Int(1));

        let mut spawn_data = HashMap::new();
        spawn_data.insert("entity".to_string(), nbtx::Value::Compound(entity));

        let mut compound = HashMap::new();
        compound.insert("spawn_data".to_string(), nbtx::Value::Compound(spawn_data));

        let java_nbt = nbtx::Value::Compound(compound);
        translator.translate_tag(Some(&java_nbt), 0, &mut builder);

        assert!(builder.fields.iter().any(|(k, _)| k == "spawn_data"));
    }

    #[test]
    fn test_translate_trial_spawner_empty() {
        let translator = TrialSpawnerBlockEntityTranslator;
        let mut builder = BlockEntityNbtBuilder::new(BlockEntityType::TrialSpawner, 0, 64, 0);

        // Empty entity data
        let entity: HashMap<String, nbtx::Value> = HashMap::new();

        let mut spawn_data = HashMap::new();
        spawn_data.insert("entity".to_string(), nbtx::Value::Compound(entity));

        let mut compound = HashMap::new();
        compound.insert("spawn_data".to_string(), nbtx::Value::Compound(spawn_data));

        let java_nbt = nbtx::Value::Compound(compound);
        translator.translate_tag(Some(&java_nbt), 0, &mut builder);

        // Should not have spawn_data for empty entity
        assert!(!builder.fields.iter().any(|(k, _)| k == "spawn_data"));
    }
}
