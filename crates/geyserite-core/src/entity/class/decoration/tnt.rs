//! Lit TNT
//!
//! Ported from: org/geysermc/geyser/entity/type/TNTEntity.java

use bedrock_protocol_rs::types::entity_data_id;

use super::super::{Cx, EntityClass, Field, Root};
use crate::entity::EntityFlag;

#[derive(Default)]
pub struct TntEntity {
    parent: Root,
    fuse: Field<i32>,
}

impl EntityClass for TntEntity {
    inherit!();

    fn tick(&self, cx: Cx) {
        let fuse = self.fuse.get();
        if fuse == 0 {
            return;
        }
        if fuse % 5 == 0 {
            cx.put_int(entity_data_id::FUSE_TIME, fuse);
            cx.update_bedrock_metadata();
        }
        self.fuse.set(fuse - 1);
    }
}

impl TntEntity {
    pub fn set_fuse_length(&self, cx: Cx, ticks: i32) {
        self.fuse.set(ticks);
        cx.set_flag(EntityFlag::Ignited, true);
        cx.put_int(entity_data_id::FUSE_TIME, ticks);
    }
}
