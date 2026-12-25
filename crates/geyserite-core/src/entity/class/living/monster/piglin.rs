//! Ported from: org/geysermc/geyser/entity/type/living/monster/BasePiglinEntity.java
//! Ported from: org/geysermc/geyser/entity/type/living/monster/PiglinEntity.java

use bedrock_protocol_rs::types::entity_data_id;
use geyserite_protocol_java::packets::serverbound::Hand;

use super::super::super::{Cx, EntityClass, Field};
use super::monster_entity::is_aggressive;
use super::MonsterEntity;
use crate::entity::{EntityFlag, EquipmentSlot};
use crate::inventory::GeyserItemStack;
use crate::session::cache::tags::ItemTag;
use crate::util::{InteractionResult, InteractiveTag};

/// With any block, Bedrock shows how it hits. With none, it aims a crossbow.
const MELEE: i32 = 1;
const CROSSBOW: i32 = 0;

#[derive(Default)]
pub struct BasePiglinEntity {
    parent: MonsterEntity,
    is_immune_to_zombification: Field<bool>,
}

impl EntityClass for BasePiglinEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        cx.put_int(entity_data_id::BLOCK, MELEE);
        cx.update_shaking();
    }

    fn set_mob_flags(&self, cx: Cx, flags: i8) {
        self.parent.set_mob_flags(cx, flags);
        cx.target_player_if(is_aggressive(flags));
    }

    fn is_shaking(&self, cx: Cx) -> bool {
        !self.is_immune_to_zombification.get() && !cx.is_piglin_safe() || self.parent.is_shaking(cx)
    }

    fn use_arm_swing_attack(&self, _cx: Cx) -> bool {
        true
    }
}

impl BasePiglinEntity {
    pub fn set_immune_to_zombification(&self, cx: Cx, is_immune: bool) {
        self.is_immune_to_zombification.set(is_immune);
        cx.update_shaking();
    }
}

#[derive(Default)]
pub struct PiglinEntity {
    parent: BasePiglinEntity,
}

impl EntityClass for PiglinEntity {
    inherit!();

    fn set_baby(&self, cx: Cx, baby: bool) {
        cx.set_baby_scale(baby);
    }

    fn set_equipment(&self, cx: Cx, slot: EquipmentSlot, item: GeyserItemStack) {
        if slot == EquipmentSlot::MainHand {
            let is_crossbow = cx.is(&item, "crossbow");
            if is_crossbow != cx.is(&cx.main_hand(), "crossbow") {
                cx.put_int(entity_data_id::BLOCK, if is_crossbow { CROSSBOW } else { MELEE });
                cx.reset_crossbow();
                cx.update_bedrock_metadata();
                if !cx.main_hand().is_empty() {
                    // Otherwise it holds the new one like the old one
                    cx.send_main_hand(&GeyserItemStack::EMPTY, u8::MAX);
                }
            }
        }
        self.parent.set_equipment(cx, slot, item);
    }

    fn update_main_hand(&self, cx: Cx) {
        self.parent.update_main_hand(cx);
        let item = cx.main_hand();
        if cx.is(&item, "crossbow") {
            cx.update_crossbow(&item);
        }
        cx.update_bedrock_metadata();
    }

    fn update_off_hand(&self, cx: Cx) {
        cx.set_flag(EntityFlag::Admiring, cx.is_in_tag(&cx.equipment(EquipmentSlot::OffHand), &ItemTag::PIGLIN_LOVED));
        cx.update_bedrock_metadata();
        self.parent.update_off_hand(cx);
    }

    fn test_mob_interaction(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractiveTag {
        match self.parent.test_mob_interaction(cx, hand, item) {
            InteractiveTag::None if takes_gold(cx, item) => InteractiveTag::Barter,
            tag => tag,
        }
    }

    fn mob_interact(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractionResult {
        let result = self.parent.mob_interact(cx, hand, item);
        if result.consumes_action() {
            result
        } else if takes_gold(cx, item) {
            InteractionResult::Success
        } else {
            InteractionResult::Pass
        }
    }
}

impl PiglinEntity {
    pub fn set_charging_crossbow(&self, cx: Cx, is_charging: bool) {
        cx.set_charging_crossbow(is_charging);
    }

    pub fn set_dancing(&self, cx: Cx, is_dancing: bool) {
        cx.set_flag(EntityFlag::Dancing, is_dancing);
    }
}

fn takes_gold(cx: Cx, item: &GeyserItemStack) -> bool {
    !cx.flag(EntityFlag::Baby) && cx.is(item, "gold_ingot") && !cx.flag(EntityFlag::Admiring)
}
