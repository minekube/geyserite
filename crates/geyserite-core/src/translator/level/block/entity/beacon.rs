//! Beacon block entity translator
//!
//! Ported from: org/geysermc/geyser/translator/level/block/entity/BeaconBlockEntityTranslator.java

use super::{BlockEntityNbtBuilder, BlockEntityTranslator};

/// Translator for beacon block entities
pub struct BeaconBlockEntityTranslator;

impl BlockEntityTranslator for BeaconBlockEntityTranslator {
    fn translate_tag(
        &self,
        java_nbt: Option<&nbtx::Value>,
        _block_state: i32,
        builder: &mut BlockEntityNbtBuilder,
    ) {
        if let Some(nbtx::Value::Compound(compound)) = java_nbt {
            // Primary effect
            if let Some(nbtx::Value::Int(primary)) = compound.get("primary_effect") {
                builder.put_int("primary", *primary);
            } else {
                builder.put_int("primary", 0);
            }

            // Secondary effect
            if let Some(nbtx::Value::Int(secondary)) = compound.get("secondary_effect") {
                builder.put_int("secondary", *secondary);
            } else {
                builder.put_int("secondary", 0);
            }
        }
    }
}
