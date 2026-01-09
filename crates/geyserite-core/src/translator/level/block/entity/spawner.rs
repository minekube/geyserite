//! Mob spawner block entity translator
//!
//! Ported from: org/geysermc/geyser/translator/level/block/entity/SpawnerBlockEntityTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/level/block/entity/SpawnerBlockEntityTranslator.java
//!
//! Translates mob spawner block entity data from Java to Bedrock format.

use super::{BlockEntityNbtBuilder, BlockEntityTranslator};

/// Translator for mob spawner block entities
pub struct SpawnerBlockEntityTranslator;

impl BlockEntityTranslator for SpawnerBlockEntityTranslator {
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
            // Copy spawner properties with same names
            copy_short_if_exists(compound, builder, "MaxNearbyEntities");
            copy_short_if_exists(compound, builder, "RequiredPlayerRange");
            copy_short_if_exists(compound, builder, "SpawnCount");
            copy_short_if_exists(compound, builder, "MaxSpawnDelay");
            copy_short_if_exists(compound, builder, "Delay");
            copy_short_if_exists(compound, builder, "SpawnRange");
            copy_short_if_exists(compound, builder, "MinSpawnDelay");

            // Translate spawn data
            if let Some(nbtx::Value::Compound(spawn_data)) = compound.get("SpawnData") {
                translate_spawn_data(spawn_data, builder);
            }

            // Bedrock requires isMovable
            builder.put_byte("isMovable", 1);
        }
    }
}

/// Copy a short value if it exists
fn copy_short_if_exists(
    compound: &std::collections::HashMap<String, nbtx::Value>,
    builder: &mut BlockEntityNbtBuilder,
    name: &str,
) {
    if let Some(value) = compound.get(name) {
        match value {
            nbtx::Value::Short(v) => builder.put_short(name, *v),
            nbtx::Value::Int(v) => builder.put_short(name, *v as i16),
            _ => {}
        }
    }
}

/// Translate spawn data from Java to Bedrock format
fn translate_spawn_data(
    spawn_data: &std::collections::HashMap<String, nbtx::Value>,
    builder: &mut BlockEntityNbtBuilder,
) {
    if let Some(nbtx::Value::Compound(entity_tag)) = spawn_data.get("entity") {
        if let Some(nbtx::Value::String(entity_id)) = entity_tag.get("id") {
            // Set the entity identifier
            builder.put_string("EntityIdentifier", entity_id.clone());

            // Set display dimensions based on entity type
            // These are defaults - full implementation would look up entity definitions
            let (width, height) = get_entity_dimensions(entity_id);
            builder.put_float("DisplayEntityWidth", width);
            builder.put_float("DisplayEntityHeight", height);
            builder.put_float("DisplayEntityScale", 1.0);
        }
    }
}

/// Get default entity dimensions for spawner display
fn get_entity_dimensions(entity_id: &str) -> (f32, f32) {
    // Common mob dimensions - full implementation would use entity registry
    match entity_id {
        "minecraft:zombie" | "minecraft:skeleton" | "minecraft:creeper" => (0.6, 1.95),
        "minecraft:spider" => (1.4, 0.9),
        "minecraft:cave_spider" => (0.7, 0.5),
        "minecraft:blaze" => (0.6, 1.8),
        "minecraft:silverfish" => (0.4, 0.3),
        "minecraft:pig" | "minecraft:sheep" | "minecraft:cow" => (0.9, 1.4),
        "minecraft:chicken" => (0.4, 0.7),
        _ => (0.6, 1.8), // Default dimensions
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::translator::level::block::entity::BlockEntityType;
    use std::collections::HashMap;

    #[test]
    fn test_translate_spawner() {
        let translator = SpawnerBlockEntityTranslator;
        let mut builder = BlockEntityNbtBuilder::new(BlockEntityType::MobSpawner, 0, 64, 0);

        let mut entity = HashMap::new();
        entity.insert("id".to_string(), nbtx::Value::String("minecraft:zombie".to_string()));

        let mut spawn_data = HashMap::new();
        spawn_data.insert("entity".to_string(), nbtx::Value::Compound(entity));

        let mut compound = HashMap::new();
        compound.insert("SpawnData".to_string(), nbtx::Value::Compound(spawn_data));
        compound.insert("SpawnCount".to_string(), nbtx::Value::Short(4));
        compound.insert("SpawnRange".to_string(), nbtx::Value::Short(4));

        let java_nbt = nbtx::Value::Compound(compound);
        translator.translate_tag(Some(&java_nbt), 0, &mut builder);

        assert!(builder.fields.iter().any(|(k, _)| k == "EntityIdentifier"));
        assert!(builder.fields.iter().any(|(k, _)| k == "SpawnCount"));
    }
}
