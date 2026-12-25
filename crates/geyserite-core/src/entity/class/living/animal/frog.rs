//! Ported from: org/geysermc/geyser/entity/type/living/animal/FrogEntity.java

use bedrock_protocol_rs::types::entity_data_id;

use super::super::super::{Cx, EntityClass};
use super::AnimalEntity;
use crate::entity::{EntityFlag, Pose};

/// The index is the number on Bedrock
const VARIANTS: [&str; 3] = ["temperate", "cold", "warm"];

#[derive(Default)]
pub struct FrogEntity {
    parent: AnimalEntity,
}

impl EntityClass for FrogEntity {
    inherit!();

    fn food_tag(&self, _cx: Cx) -> Option<&'static str> {
        Some("frog_food")
    }

    fn set_pose(&self, cx: Cx, pose: Pose) {
        cx.set_flag(EntityFlag::JumpGoalJump, pose == Pose::LongJumping);
        cx.set_flag(EntityFlag::Croaking, pose == Pose::Croaking);
        cx.set_flag(EntityFlag::EatMob, pose == Pose::UsingTongue);
        self.parent.set_pose(cx, pose);
    }
}

impl FrogEntity {
    pub fn set_variant(&self, cx: Cx, variant: i32) {
        cx.put_int(entity_data_id::VARIANT, cx.variant("frog_variant", variant, &VARIANTS, 0) as i32);
    }

    pub fn set_tongue_target(&self, cx: Cx, target: Option<i32>) {
        let target = match target {
            Some(target) => cx.session.entity_cache().read().get_entity_by_java_id(target).map(|it| it.geyser_id()),
            None => Some(0),
        };
        if let Some(target) = target {
            cx.put_long(entity_data_id::TARGET_EID, target as i64);
        }
    }
}
