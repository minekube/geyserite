//! Villagers and wandering traders
//!
//! Ported from: org/geysermc/geyser/entity/type/living/merchant/AbstractMerchantEntity.java

use geyserite_protocol_java::packets::serverbound::Hand;

use super::super::super::{Cx, EntityClass};
use super::super::AgeableEntity;
use super::VillagerEntity;
use crate::entity::EntityFlag;
use crate::inventory::GeyserItemStack;
use crate::util::{InteractionResult, InteractiveTag};

#[derive(Default)]
pub struct AbstractMerchantEntity {
    parent: AgeableEntity,
}

impl EntityClass for AbstractMerchantEntity {
    inherit!();

    /// On Java nobody can put a lead on it
    fn can_be_leashed(&self, _cx: Cx) -> bool {
        false
    }

    fn test_mob_interaction(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractiveTag {
        let villager = cx.class().find::<VillagerEntity>();
        let can_trade =
            villager.is_none_or(|villager| !cx.flag(EntityFlag::Sleeping) && villager.can_trade_with());
        if can_trade && !cx.is(item, "villager_spawn_egg") && !cx.class().is_baby(cx) {
            InteractiveTag::Trade
        } else {
            self.parent.test_mob_interaction(cx, hand, item)
        }
    }

    fn mob_interact(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractionResult {
        let is_busy = if cx.class().is::<VillagerEntity>() {
            cx.flag(EntityFlag::Sleeping)
        } else {
            cx.flag(EntityFlag::Baby)
        };
        if is_busy || cx.is(item, "villager_spawn_egg") {
            self.parent.mob_interact(cx, hand, item)
        } else {
            InteractionResult::Success
        }
    }
}
