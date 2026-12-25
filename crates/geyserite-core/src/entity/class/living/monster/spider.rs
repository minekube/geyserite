//! Ported from: org/geysermc/geyser/entity/type/living/monster/SpiderEntity.java

use super::super::super::{Cx, EntityClass};
use super::MonsterEntity;
use crate::entity::EntityFlag;

#[derive(Default)]
pub struct SpiderEntity {
    parent: MonsterEntity,
}

impl EntityClass for SpiderEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        // The red eyes of an invisible one can be seen
        cx.set_flag(EntityFlag::RenderWhenInvisible, true);
    }
}

impl SpiderEntity {
    pub fn set_spider_flags(&self, cx: Cx, flags: i8) {
        cx.set_flag(EntityFlag::WallClimbing, flags & 0x01 != 0);
    }
}
