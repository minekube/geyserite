//! Decorated pot block entity translator
//!
//! Ported from: org/geysermc/geyser/translator/level/block/entity/DecoratedPotBlockEntityTranslator.java

use super::{BlockEntityNbtBuilder, BlockEntityTranslator, NbtValue};

/// Translator for decorated pot block entities
pub struct DecoratedPotBlockEntityTranslator;

impl BlockEntityTranslator for DecoratedPotBlockEntityTranslator {
    fn translate_tag(
        &self,
        java_nbt: Option<&nbtx::Value>,
        _block_state: i32,
        builder: &mut BlockEntityNbtBuilder,
    ) {
        if let Some(nbtx::Value::Compound(compound)) = java_nbt {
            // Sherds are the decorative patterns on each side
            if let Some(nbtx::Value::List(sherds)) = compound.get("sherds") {
                let mut sherd_values = Vec::new();
                for sherd in sherds {
                    if let nbtx::Value::String(s) = sherd {
                        sherd_values.push(NbtValue::String(s.clone()));
                    }
                }
                builder.put_list("sherds", sherd_values);
            }

            // Item inside the pot (1.21+)
            if let Some(nbtx::Value::Compound(item)) = compound.get("item") {
                // Convert item to Bedrock format
                // For now, just store the ID
                if let Some(nbtx::Value::String(id)) = item.get("id") {
                    builder.put_string("item_id", id.clone());
                }
            }
        }
    }
}
