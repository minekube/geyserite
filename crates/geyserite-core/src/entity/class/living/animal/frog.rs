//! Ported from: org/geysermc/geyser/entity/type/living/animal/FrogEntity.java

use bedrock_protocol_rs::types::entity_data_id;

use super::super::super::{Cx, EntityClass};
use super::AnimalEntity;
use crate::entity::class::FoodTag;
use crate::entity::{EntityFlag, Pose};
use crate::registry::java::JavaRegistries;
use crate::session::cache::tags::ItemTag;

#[derive(Default)]
pub struct FrogEntity {
    parent: AnimalEntity,
}

impl EntityClass for FrogEntity {
    inherit!();

    fn food_tag(&self, _cx: Cx) -> Option<FoodTag> {
        Some(ItemTag::FROG_FOOD)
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
        if let Some(variant) = cx.variant(JavaRegistries::FROG_VARIANT, variant) {
            cx.put_int(entity_data_id::VARIANT, variant as i32);
        }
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
