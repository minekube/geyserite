//! Ported from: org/geysermc/geyser/entity/type/living/monster/ZoglinEntity.java

use super::super::super::{Cx, EntityClass};
use super::MonsterEntity;
use crate::entity::{riding, EntityFlag};

#[derive(Default)]
pub struct ZoglinEntity {
    parent: MonsterEntity,
}

impl EntityClass for ZoglinEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        cx.target_player();
    }

    fn set_baby(&self, cx: Cx, baby: bool) {
        if baby != cx.flag(EntityFlag::Baby) {
            cx.set_scale(if baby { BABY_SCALE } else { 1.0 });
            cx.set_flag(EntityFlag::Baby, baby);
            riding::update_seats(cx.session, cx.entity);
        }
    }

    fn bounding_box_height(&self, cx: Cx) -> f32 {
        cx.definition().height * if cx.flag(EntityFlag::Baby) { BABY_SCALE } else { 1.0 }
    }

    fn can_be_leashed(&self, _cx: Cx) -> bool {
        true
    }

    fn use_arm_swing_attack(&self, _cx: Cx) -> bool {
        true
    }
}

const BABY_SCALE: f32 = 0.55;

impl Cx<'_> {
    /// For monsters whose babies don't have a smaller box
    pub fn set_baby_scale(self, baby: bool) {
        self.set_scale(if baby { BABY_SCALE } else { 1.0 });
        self.set_flag(EntityFlag::Baby, baby);
        riding::update_own_seat(self.session, self.entity);
    }
}
