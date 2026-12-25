//! Ported from: org/geysermc/geyser/entity/type/living/monster/BlazeEntity.java

use super::super::super::{Cx, EntityClass};
use super::MonsterEntity;
use crate::entity::EntityFlag;

#[derive(Default)]
pub struct BlazeEntity {
    parent: MonsterEntity,
}

impl EntityClass for BlazeEntity {
    inherit!();
}

impl BlazeEntity {
    pub fn set_blaze_flags(&self, cx: Cx, flags: i8) {
        cx.set_flag(EntityFlag::OnFire, flags & 0x01 != 0);
    }
}
