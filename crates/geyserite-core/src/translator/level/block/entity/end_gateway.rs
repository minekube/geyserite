//! End gateway block entity translator
//!
//! Ported from: org/geysermc/geyser/translator/level/block/entity/EndGatewayBlockEntityTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/level/block/entity/EndGatewayBlockEntityTranslator.java
//!
//! Translates end gateway block entity data from Java to Bedrock format.

use super::{BlockEntityNbtBuilder, BlockEntityTranslator, NbtValue};

/// Translator for end gateway block entities
pub struct EndGatewayBlockEntityTranslator;

impl BlockEntityTranslator for EndGatewayBlockEntityTranslator {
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
            // Convert Age (Java Long -> Bedrock Int)
            if let Some(nbtx::Value::Long(age)) = compound.get("Age") {
                builder.put_int("Age", *age as i32);
            }

            // Exit portal coordinates - Bedrock crashes without this
            // Java stores as compound with X, Y, Z; Bedrock wants a list of ints
            let (x, y, z) = if let Some(nbtx::Value::Compound(exit_portal)) = compound.get("ExitPortal") {
                let x = exit_portal.get("X").and_then(|v| {
                    if let nbtx::Value::Int(i) = v { Some(*i) } else { None }
                }).unwrap_or(0);
                let y = exit_portal.get("Y").and_then(|v| {
                    if let nbtx::Value::Int(i) = v { Some(*i) } else { None }
                }).unwrap_or(0);
                let z = exit_portal.get("Z").and_then(|v| {
                    if let nbtx::Value::Int(i) = v { Some(*i) } else { None }
                }).unwrap_or(0);
                (x, y, z)
            } else {
                (0, 0, 0)
            };

            // Bedrock uses an IntArray/List for ExitPortal
            builder.put_list("ExitPortal", vec![
                NbtValue::Int(x),
                NbtValue::Int(y),
                NbtValue::Int(z),
            ]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::translator::level::block::entity::BlockEntityType;
    use std::collections::HashMap;

    #[test]
    fn test_translate_end_gateway() {
        let translator = EndGatewayBlockEntityTranslator;
        let mut builder = BlockEntityNbtBuilder::new(BlockEntityType::EndGateway, 0, 64, 0);

        let mut exit_portal = HashMap::new();
        exit_portal.insert("X".to_string(), nbtx::Value::Int(100));
        exit_portal.insert("Y".to_string(), nbtx::Value::Int(50));
        exit_portal.insert("Z".to_string(), nbtx::Value::Int(-200));

        let mut compound = HashMap::new();
        compound.insert("Age".to_string(), nbtx::Value::Long(12345));
        compound.insert("ExitPortal".to_string(), nbtx::Value::Compound(exit_portal));

        let java_nbt = nbtx::Value::Compound(compound);
        translator.translate_tag(Some(&java_nbt), 0, &mut builder);

        assert!(builder.fields.iter().any(|(k, _)| k == "Age"));
        assert!(builder.fields.iter().any(|(k, _)| k == "ExitPortal"));
    }
}
