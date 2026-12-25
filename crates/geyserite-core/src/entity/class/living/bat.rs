//! Ported from: org/geysermc/geyser/entity/type/living/AmbientEntity.java
//! Ported from: org/geysermc/geyser/entity/type/living/BatEntity.java

use super::super::{Cx, EntityClass};
use super::MobEntity;
use crate::entity::EntityFlag;

#[derive(Default)]
pub struct BatEntity {
    parent: MobEntity,
}

impl EntityClass for BatEntity {
    inherit!();

    /// On Java nobody can put a lead on it
    fn can_be_leashed(&self, _cx: Cx) -> bool {
        false
    }
}

impl BatEntity {
    pub fn set_bat_flags(&self, cx: Cx, flags: i8) {
        cx.set_flag(EntityFlag::Resting, flags & 0x01 != 0);
    }
}
