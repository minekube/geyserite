//! Command block entity translator
//!
//! Ported from: org/geysermc/geyser/translator/level/block/entity/CommandBlockBlockEntityTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/level/block/entity/CommandBlockBlockEntityTranslator.java
//!
//! Translates command block entity data from Java to Bedrock format.

use super::{BlockEntityNbtBuilder, BlockEntityTranslator};
use crate::translator::text::convert_message_lenient;

/// Translator for command block entities
pub struct CommandBlockBlockEntityTranslator;

impl BlockEntityTranslator for CommandBlockBlockEntityTranslator {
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
            // Check if we have enough data
            if compound.len() < 5 {
                return;
            }

            // Java infers conditional from block state, but Bedrock needs it in tag
            // Default to false since we don't have block state property access
            builder.put_bool("conditionalMode", false);

            // Copy Java values to Bedrock
            if let Some(nbtx::Value::Byte(v)) = compound.get("conditionMet") {
                builder.put_byte("conditionMet", *v);
            }

            if let Some(nbtx::Value::Byte(v)) = compound.get("auto") {
                builder.put_byte("auto", *v);
            }

            if let Some(nbtx::Value::String(v)) = compound.get("CustomName") {
                let name = convert_message_lenient(v, &builder.locale);
                builder.put_string("CustomName", name);
            }

            if let Some(nbtx::Value::Byte(v)) = compound.get("powered") {
                builder.put_byte("powered", *v);
            }

            if let Some(nbtx::Value::String(v)) = compound.get("Command") {
                builder.put_string("Command", v.clone());
            }

            if let Some(nbtx::Value::Int(v)) = compound.get("SuccessCount") {
                builder.put_int("SuccessCount", *v);
            }

            if let Some(nbtx::Value::Byte(v)) = compound.get("TrackOutput") {
                builder.put_byte("TrackOutput", *v);
            }

            if let Some(nbtx::Value::Byte(v)) = compound.get("UpdateLastExecution") {
                builder.put_byte("UpdateLastExecution", *v);
            }

            if let Some(nbtx::Value::Long(v)) = compound.get("LastExecution") {
                builder.put_long("LastExecution", *v);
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
    fn test_translate_command_block() {
        let translator = CommandBlockBlockEntityTranslator;
        let mut builder = BlockEntityNbtBuilder::new(BlockEntityType::CommandBlock, 0, 64, 0);

        let mut compound = HashMap::new();
        compound.insert("conditionMet".to_string(), nbtx::Value::Byte(1));
        compound.insert("auto".to_string(), nbtx::Value::Byte(0));
        compound.insert("CustomName".to_string(), nbtx::Value::String("Test".to_string()));
        compound.insert("powered".to_string(), nbtx::Value::Byte(1));
        compound.insert("Command".to_string(), nbtx::Value::String("say hello".to_string()));
        compound.insert("SuccessCount".to_string(), nbtx::Value::Int(5));
        compound.insert("TrackOutput".to_string(), nbtx::Value::Byte(1));

        let java_nbt = nbtx::Value::Compound(compound);
        translator.translate_tag(Some(&java_nbt), 0, &mut builder);

        assert!(builder.fields.iter().any(|(k, _)| k == "Command"));
        assert!(builder.fields.iter().any(|(k, _)| k == "SuccessCount"));
    }
}
