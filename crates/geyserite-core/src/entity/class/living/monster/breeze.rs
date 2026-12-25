//! Ported from: org/geysermc/geyser/entity/type/living/monster/BreezeEntity.java

use super::super::super::{Cx, EntityClass};
use super::MonsterEntity;
use crate::entity::{EntityFlag, Pose};

#[derive(Default)]
pub struct BreezeEntity {
    parent: MonsterEntity,
}

impl EntityClass for BreezeEntity {
    inherit!();

    fn set_pose(&self, cx: Cx, pose: Pose) {
        cx.set_flag(EntityFlag::FacingTargetToRangeAttack, pose == Pose::Shooting);
        cx.set_flag(EntityFlag::JumpGoalJump, pose == Pose::Inhaling);
        self.parent.set_pose(cx, pose);
    }
}
