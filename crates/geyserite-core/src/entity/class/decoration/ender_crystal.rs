//! End crystals
//!
//! Ported from: org/geysermc/geyser/entity/type/EnderCrystalEntity.java

use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue};

use super::super::{Cx, EntityClass, Root};
use crate::entity::EntityFlag;

#[derive(Default)]
pub struct EnderCrystalEntity {
    parent: Root,
}

impl EntityClass for EnderCrystalEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        // Otherwise it burns together with the fire below it
        cx.set_flag(EntityFlag::FireImmune, true);
    }
}

impl EnderCrystalEntity {
    /// Shows a beam to the block. The client only does that by itself for crystals that heal the
    /// dragon, and not for those that bring it back.
    pub fn set_block_target(&self, cx: Cx, target: Option<(i32, i32, i32)>) {
        let (x, y, z) = target.unwrap_or_default();
        cx.put(entity_data_id::BLOCK_TARGET_POS, EntityDataValue::Vector3i(x, y, z));
    }
}
