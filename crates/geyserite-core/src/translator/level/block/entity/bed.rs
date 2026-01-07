//! Bed block entity translator
//!
//! Ported from: org/geysermc/geyser/translator/level/block/entity/BedBlockEntityTranslator.java

use super::{BlockEntityNbtBuilder, BlockEntityTranslator};

/// Translator for bed block entities
pub struct BedBlockEntityTranslator;

impl BlockEntityTranslator for BedBlockEntityTranslator {
    fn translate_tag(
        &self,
        _java_nbt: Option<&nbtx::Value>,
        block_state: i32,
        builder: &mut BlockEntityNbtBuilder,
    ) {
        // Bed color is stored in block state, not NBT
        // Extract color from block state (bits vary by version)
        let color = (block_state >> 4) & 0xF;
        builder.put_byte("color", color as i8);
    }
}
