//! Ported from: org/geysermc/geyser/entity/type/living/monster/raid/PillagerEntity.java

use super::super::super::super::{Cx, EntityClass};
use super::RaidParticipantEntity;
use crate::entity::EquipmentSlot;

#[derive(Default)]
pub struct PillagerEntity {
    parent: RaidParticipantEntity,
}

impl EntityClass for PillagerEntity {
    inherit!();

    fn update_main_hand(&self, cx: Cx) {
        update_crossbow(cx);
        self.parent.update_main_hand(cx);
    }

    fn update_off_hand(&self, cx: Cx) {
        update_crossbow(cx);
        self.parent.update_off_hand(cx);
    }
}

impl PillagerEntity {
    pub fn set_charging_crossbow(&self, cx: Cx, is_charging: bool) {
        cx.set_charging_crossbow(is_charging);
    }
}

fn update_crossbow(cx: Cx) {
    let hands = [EquipmentSlot::MainHand, EquipmentSlot::OffHand].map(|slot| cx.equipment(slot));
    if let Some(crossbow) = hands.iter().find(|item| cx.is(item, "crossbow")) {
        cx.update_crossbow(crossbow);
    }
    cx.update_bedrock_metadata();
}
