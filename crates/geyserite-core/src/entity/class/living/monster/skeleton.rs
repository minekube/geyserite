//! Ported from: org/geysermc/geyser/entity/type/living/monster/AbstractSkeletonEntity.java
//! Ported from: org/geysermc/geyser/entity/type/living/monster/SkeletonEntity.java
//! Ported from: org/geysermc/geyser/entity/type/living/monster/BoggedEntity.java

use bedrock_protocol_rs::types::entity_data_id;
use geyserite_protocol_java::packets::serverbound::Hand;

use super::super::super::{Cx, EntityClass, Field};
use super::monster_entity::is_aggressive;
use super::MonsterEntity;
use crate::entity::{EntityFlag, EquipmentSlot};
use crate::inventory::GeyserItemStack;
use crate::util::{InteractionResult, InteractiveTag};

#[derive(Default)]
pub struct AbstractSkeletonEntity {
    parent: MonsterEntity,
}

impl EntityClass for AbstractSkeletonEntity {
    inherit!();

    fn set_mob_flags(&self, cx: Cx, flags: i8) {
        self.parent.set_mob_flags(cx, flags);
        let is_aggressive = is_aggressive(flags);
        // It raises its arms if it has any target, so it gets itself
        let target = if is_aggressive { cx.entity.geyser_id() as i64 } else { 0 };
        cx.put_long(entity_data_id::TARGET_EID, target);
        let has_bow = [EquipmentSlot::MainHand, EquipmentSlot::OffHand]
            .into_iter()
            .any(|slot| cx.is(&cx.equipment(slot), "bow"));
        cx.set_flag(EntityFlag::FacingTargetToRangeAttack, is_aggressive && has_bow);
    }

    fn use_arm_swing_attack(&self, _cx: Cx) -> bool {
        true
    }
}

#[derive(Default)]
pub struct SkeletonEntity {
    parent: AbstractSkeletonEntity,
    is_converting_to_stray: Field<bool>,
}

impl EntityClass for SkeletonEntity {
    inherit!();

    fn is_shaking(&self, _cx: Cx) -> bool {
        self.is_converting_to_stray.get()
    }
}

impl SkeletonEntity {
    pub fn set_converting_to_stray(&self, cx: Cx, is_converting: bool) {
        self.is_converting_to_stray.set(is_converting);
        cx.update_shaking();
    }
}

#[derive(Default)]
pub struct BoggedEntity {
    parent: AbstractSkeletonEntity,
}

impl EntityClass for BoggedEntity {
    inherit!();

    fn test_mob_interaction(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractiveTag {
        if can_be_sheared(cx, item) {
            InteractiveTag::Shear
        } else {
            self.parent.test_mob_interaction(cx, hand, item)
        }
    }

    fn mob_interact(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractionResult {
        if can_be_sheared(cx, item) {
            InteractionResult::Success
        } else {
            self.parent.mob_interact(cx, hand, item)
        }
    }
}

impl BoggedEntity {
    pub fn set_sheared(&self, cx: Cx, is_sheared: bool) {
        cx.set_flag(EntityFlag::Sheared, is_sheared);
    }
}

fn can_be_sheared(cx: Cx, item: &GeyserItemStack) -> bool {
    cx.is(item, "shears") && !cx.flag(EntityFlag::Sheared) && cx.is_alive()
}
