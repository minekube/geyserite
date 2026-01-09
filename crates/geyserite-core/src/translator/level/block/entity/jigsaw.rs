//! Jigsaw block entity translator
//!
//! Ported from: org/geysermc/geyser/translator/level/block/entity/JigsawBlockBlockEntityTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/level/block/entity/JigsawBlockBlockEntityTranslator.java
//!
//! Translates jigsaw block entity data from Java to Bedrock format.
//! Jigsaw blocks are used for structure generation.

use super::{BlockEntityNbtBuilder, BlockEntityTranslator};

/// Translator for jigsaw block entities
pub struct JigsawBlockEntityTranslator;

impl BlockEntityTranslator for JigsawBlockEntityTranslator {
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
            // Joint type - defaults based on orientation if not present
            // "aligned" for horizontal, "rollable" for vertical
            if let Some(nbtx::Value::String(joint)) = compound.get("joint") {
                builder.put_string("joint", joint.clone());
            } else {
                // Default to "rollable" since we can't check orientation without block state
                builder.put_string("joint", "rollable".to_string());
            }

            // Copy string properties
            if let Some(nbtx::Value::String(name)) = compound.get("name") {
                builder.put_string("name", name.clone());
            }

            if let Some(nbtx::Value::String(target_pool)) = compound.get("target_pool") {
                builder.put_string("target_pool", target_pool.clone());
            }

            if let Some(nbtx::Value::String(final_state)) = compound.get("final_state") {
                builder.put_string("final_state", final_state.clone());
            }

            if let Some(nbtx::Value::String(target)) = compound.get("target") {
                builder.put_string("target", target.clone());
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
    fn test_translate_jigsaw() {
        let translator = JigsawBlockEntityTranslator;
        let mut builder = BlockEntityNbtBuilder::new(BlockEntityType::Jigsaw, 0, 64, 0);

        let mut compound = HashMap::new();
        compound.insert("joint".to_string(), nbtx::Value::String("aligned".to_string()));
        compound.insert("name".to_string(), nbtx::Value::String("minecraft:empty".to_string()));
        compound.insert("target_pool".to_string(), nbtx::Value::String("minecraft:village/plains/houses".to_string()));
        compound.insert("final_state".to_string(), nbtx::Value::String("minecraft:air".to_string()));
        compound.insert("target".to_string(), nbtx::Value::String("minecraft:bottom".to_string()));

        let java_nbt = nbtx::Value::Compound(compound);
        translator.translate_tag(Some(&java_nbt), 0, &mut builder);

        assert!(builder.fields.iter().any(|(k, _)| k == "joint"));
        assert!(builder.fields.iter().any(|(k, _)| k == "name"));
        assert!(builder.fields.iter().any(|(k, _)| k == "target_pool"));
    }

    #[test]
    fn test_translate_jigsaw_default_joint() {
        let translator = JigsawBlockEntityTranslator;
        let mut builder = BlockEntityNbtBuilder::new(BlockEntityType::Jigsaw, 0, 64, 0);

        // No joint specified - should default
        let mut compound = HashMap::new();
        compound.insert("name".to_string(), nbtx::Value::String("test".to_string()));

        let java_nbt = nbtx::Value::Compound(compound);
        translator.translate_tag(Some(&java_nbt), 0, &mut builder);

        // Should have default joint
        assert!(builder.fields.iter().any(|(k, _)| k == "joint"));
    }
}
