//! Ported from: org/geysermc/geyser/entity/type/living/SnowGolemEntity.java

use geyserite_protocol_java::packets::serverbound::Hand;

use super::super::{Cx, EntityClass};
use super::MobEntity;
use crate::entity::EntityFlag;
use crate::inventory::GeyserItemStack;
use crate::util::{InteractionResult, InteractiveTag};

#[derive(Default)]
pub struct SnowGolemEntity {
    parent: MobEntity,
}

impl EntityClass for SnowGolemEntity {
    inherit!();

    fn test_mob_interaction(&self, cx: Cx, _hand: Hand, item: &GeyserItemStack) -> InteractiveTag {
        if can_be_sheared(cx, item) {
            InteractiveTag::Shear
        } else {
            InteractiveTag::None
        }
    }

    fn mob_interact(&self, cx: Cx, _hand: Hand, item: &GeyserItemStack) -> InteractionResult {
        if can_be_sheared(cx, item) {
            InteractionResult::Success
        } else {
            InteractionResult::Pass
        }
    }
}

impl SnowGolemEntity {
    pub fn set_snow_golem_flags(&self, cx: Cx, flags: i8) {
        let has_pumpkin = flags & 0x10 != 0;
        cx.set_flag(EntityFlag::Sheared, !has_pumpkin);
    }
}

fn can_be_sheared(cx: Cx, item: &GeyserItemStack) -> bool {
    cx.is(item, "shears") && cx.is_alive() && !cx.flag(EntityFlag::Sheared)
}
