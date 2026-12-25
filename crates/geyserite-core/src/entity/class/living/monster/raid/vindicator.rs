//! Ported from: org/geysermc/geyser/entity/type/living/monster/raid/VindicatorEntity.java

use super::super::super::super::{Cx, EntityClass};
use super::super::monster_entity::is_aggressive;
use super::RaidParticipantEntity;
use crate::entity::EntityFlag;

#[derive(Default)]
pub struct VindicatorEntity {
    parent: RaidParticipantEntity,
}

impl EntityClass for VindicatorEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        cx.target_player();
    }

    fn set_mob_flags(&self, cx: Cx, flags: i8) {
        self.parent.set_mob_flags(cx, flags);
        // It only takes out its axe while it is angry
        cx.set_flag(EntityFlag::Angry, is_aggressive(flags));
    }

    fn use_arm_swing_attack(&self, _cx: Cx) -> bool {
        true
    }
}
