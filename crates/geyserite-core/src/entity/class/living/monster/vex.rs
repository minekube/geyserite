//! Ported from: org/geysermc/geyser/entity/type/living/monster/VexEntity.java

use super::super::super::{Cx, EntityClass};
use super::MonsterEntity;

#[derive(Default)]
pub struct VexEntity {
    parent: MonsterEntity,
}

impl EntityClass for VexEntity {
    inherit!();
}

impl VexEntity {
    pub fn set_vex_flags(&self, cx: Cx, flags: i8) {
        let is_attacking = flags & 0x01 != 0;
        cx.target_player_if(is_attacking);
    }
}
